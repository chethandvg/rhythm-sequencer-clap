// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! What the sequencer does under any host: the same place gives the same notes, and no note is left
//! hanging.

mod common;

use common::{below, is_free, random_settings, random_value};
use rhythm_sequencer_clap::{
    Clock, Global, LANES, Lane, Loop, NoteEvent, PARAMS, PRESETS, Patch, Player, Transport, Values,
    param,
};
use signal_core::SplitMix64;
use std::collections::HashMap;

const RATE: f64 = 44_100.0;

/// A song at a steady tempo, as a host that knows both clocks tells it.
#[derive(Clone, Copy)]
struct Song {
    bpm: f64,
    looped: Option<(f64, f64)>,
}

impl Song {
    /// The transport `samples` after the start of the song. Positions are rounded as CLAP has them.
    fn at(self, samples: f64) -> Transport {
        let round = |x: f64| (x * f64::from(1u32 << 31)).round() / f64::from(1u32 << 31);
        let seconds = samples / RATE;
        let beats = |s: f64| s * self.bpm / 60.0;
        Transport {
            playing: true,
            tempo: self.bpm,
            tempo_change: 0.0,
            beats: Some(round(beats(seconds))),
            seconds: Some(round(seconds)),
            looped: self.looped.map(|(start, end)| {
                let (start, end) = (round(start / RATE), round(end / RATE));
                Loop {
                    beats: (round(beats(start)), round(beats(end))),
                    seconds: Some((start, end)),
                }
            }),
        }
    }
}

/// What a note is, without where it fell: lane, step, key, velocity and detuning.
type What = (u8, i64, u8, u64, u64);

fn what(n: &NoteEvent) -> What {
    (
        n.lane,
        n.step,
        n.key,
        n.velocity.to_bits(),
        n.detune.to_bits(),
    )
}

/// The starts of notes from sample `from` to `to` of the song, with their samples in the song.
fn play(
    values: &Values,
    song: Song,
    from: u32,
    to: u32,
    mut block: impl FnMut() -> u32,
) -> Vec<(What, i64)> {
    let mut player = Player::new(RATE).unwrap();
    player.set_all(values);
    let (mut now, mut found) = (from, Vec::new());
    while now < to {
        let frames = block().min(to - now);
        player.transport(&song.at(f64::from(now)));
        player.run(now, frames, None, &mut |n| {
            if n.on {
                found.push((what(n), i64::from(n.offset)));
            }
        });
        now += frames;
    }
    found
}

/// The same notes, each within a sample of the same place.
fn assert_same(got: &[(What, i64)], want: &[(What, i64)], why: &str) {
    let place = |list: &[(What, i64)]| {
        let mut list = list.to_vec();
        list.sort_unstable();
        list
    };
    let (got, want) = (place(got), place(want));
    assert_eq!(got.len(), want.len(), "{why}: another number of notes");
    for (g, w) in got.iter().zip(&want) {
        assert!(
            g.0 == w.0 && (g.1 - w.1).abs() <= 1,
            "{why}: {g:?} against {w:?}"
        );
    }
}

#[test]
fn the_same_place_gives_the_same_notes() {
    let mut rng = SplitMix64::new(1);
    let mut notes = 0;
    for case in 0..60 {
        let values = random_settings(&mut rng);
        let song = Song {
            bpm: rng.uniform(40.0, 220.0),
            looped: None,
        };
        let end = 20 * RATE as u32;
        let once = play(&values, song, 0, end, || 512);
        assert_eq!(
            once,
            play(&values, song, 0, end, || 512),
            "case {case}: once more"
        );
        notes += once.len();

        let blocks = play(&values, song, 0, end, || 1 + below(&mut rng, 4096));
        assert_same(&blocks, &once, &format!("case {case}: other blocks"));

        // From the middle, and as a loop that the host runs three times. The first sample of a
        // stretch also takes what falls less than a sample before it, so ends are compared loosely
        // by leaving out notes within two samples of them.
        let (a, b) = (below(&mut rng, end / 2), end / 2 + below(&mut rng, end / 2));
        let inside = |list: &[(What, i64)], from: u32, to: u32| -> Vec<(What, i64)> {
            let (from, to) = (i64::from(from) + 2, i64::from(to) - 2);
            list.iter()
                .copied()
                .filter(|n| (from..to).contains(&n.1))
                .collect()
        };
        let late = play(&values, song, a, end, || 512);
        assert_same(
            &inside(&late, a, end),
            &inside(&once, a, end),
            &format!("case {case}: from the middle"),
        );

        for host_cuts in [false, true] {
            let looped = Song {
                looped: Some((f64::from(a), f64::from(b))),
                ..song
            };
            let mut player = Player::new(RATE).unwrap();
            player.set_all(&values);
            let (mut now, mut round, mut rounds) = (a, 0, [vec![], vec![], vec![]]);
            while round < 3 {
                let mut frames = 1 + below(&mut rng, 2048);
                if host_cuts {
                    frames = frames.min(b - now);
                }
                player.transport(&looped.at(f64::from(now)));
                player.run(0, frames, None, &mut |n| {
                    let place = now + n.offset;
                    let (turn, place) = if place < b {
                        (round, place)
                    } else {
                        (round + 1, place - (b - a))
                    };
                    if n.on && turn < 3 {
                        rounds[turn].push((what(n), i64::from(place)));
                    }
                });
                now += frames;
                if now >= b {
                    now -= b - a;
                    round += 1;
                }
            }
            for (i, found) in rounds.iter().enumerate() {
                let why = format!("case {case}: round {i} of a loop, cut by the host: {host_cuts}");
                assert_same(&inside(found, a, b), &inside(&once, a, b), &why);
            }
        }
    }
    assert!(notes > 5000, "only {notes} notes were compared");
}

/// Two notes on one key and channel cannot sound together, so lanes that meet there swallow each other's
/// notes or cut them short. The lanes of a new plugin never do, and neither do those of a preset.
#[test]
fn lanes_leave_each_other_alone() {
    // For each lane every start and end in a minute, with its sample and key.
    let events = |values: &Values, bpm: f64| {
        let mut player = Player::new(RATE).unwrap();
        player.set_all(values);
        let mut heard = [const { Vec::new() }; LANES];
        for now in (0..60 * RATE as u32).step_by(512) {
            player.transport(&Song { bpm, looped: None }.at(f64::from(now)));
            player.run(now, 512, None, &mut |n| {
                heard[n.lane as usize].push((n.offset, n.on, n.key));
            });
        }
        heard
    };
    let mut all_on = Values::default();
    for lane in 0..LANES {
        all_on.set(Lane::On.index(lane), 1.0);
        all_on.set(Lane::Rhythm.index(lane), 1.0 + lane as f64);
    }
    let presets = PRESETS
        .iter()
        .map(|(id, _)| (*id, Patch::preset(id).unwrap().values));
    for (id, values) in presets.chain([("a new plugin", all_on)]) {
        for bpm in [72.0, 120.0] {
            for (lane, together) in events(&values, bpm).into_iter().enumerate() {
                if values.get(Lane::On.index(lane)) == 0.0 {
                    continue;
                }
                let mut alone = values.clone();
                for other in (0..LANES).filter(|&l| l != lane) {
                    alone.set(Lane::On.index(other), 0.0);
                }
                let own = &events(&alone, bpm)[lane];
                assert!(
                    !own.is_empty(),
                    "{id} at {bpm}: lane {} is silent",
                    lane + 1
                );
                assert!(
                    together == *own,
                    "{id} at {bpm}: lane {} loses notes to another lane",
                    lane + 1
                );
            }
        }
    }
}

/// The cell divisions begin with the song, an hour to a beat, and play once; the shift puts the hours
/// before the first one back.
#[test]
fn what_happens_once_begins_with_the_song() {
    let mut values = Values::default();
    values.write("lane1.rhythm", "cell-divisions").unwrap();
    values.write("lane1.sync", "free").unwrap();
    values.write("lane1.time", "speed").unwrap();
    values.write("lane1.speed", "3600").unwrap();
    let song = Song {
        bpm: 120.0,
        looped: None,
    };
    let hours = [27.48, 37.78, 40.40, 51.04, 54.25, 57.57, 61.51];
    for (shift, first) in [("none", hours[0]), ("27.48 steps later", 0.0)] {
        values.write("lane1.shift", shift).unwrap();
        let notes = play(&values, song, 0, 100 * RATE as u32, || 512);
        assert_eq!(notes.len(), 7);
        for ((_, at), hour) in notes.iter().zip(hours) {
            let late = *at as f64 - (hour - first) * RATE;
            assert!(
                (-0.01..1.0).contains(&late),
                "{hour} h: {late} samples late"
            );
        }
    }
}

/// Listens to every event and complains about a note that is out of order.
#[derive(Default)]
struct Listener {
    /// The sounding notes by id: channel, key and the sample they began at.
    sounding: HashMap<u32, (u8, u8, u64)>,
    last: u64,
    starts: u64,
    ends: u64,
}

impl Listener {
    fn hear(&mut self, n: &NoteEvent, block: u64, frames: u32) {
        let now = block + u64::from(n.offset);
        assert!(n.offset < frames, "an event outside its block");
        assert!(now >= self.last, "events out of order");
        self.last = now;
        assert!(n.velocity > 0.0 && n.velocity <= 1.0 && n.key < 128 && n.channel < 16);
        if n.on {
            self.starts += 1;
            assert!(
                !self
                    .sounding
                    .values()
                    .any(|&(c, k, _)| (c, k) == (n.channel, n.key)),
                "two notes on one key"
            );
            assert!(
                self.sounding
                    .insert(n.id, (n.channel, n.key, now))
                    .is_none(),
                "an id twice"
            );
        } else {
            self.ends += 1;
            let (channel, key, start) =
                self.sounding.remove(&n.id).expect("an end without a start");
            assert_eq!((channel, key), (n.channel, n.key));
            assert!(now > start, "a note without a length");
        }
    }
}

#[test]
fn no_note_is_left_hanging() {
    let mut rng = SplitMix64::new(2);
    let (mut starts, mut silences, mut cut_short, mut seeks) = (0, 0, 0, 0);
    for session in 0..300 {
        let mut player = Player::new(RATE).unwrap();
        player.set_all(&random_settings(&mut rng));
        let mut listener = Listener::default();
        let mut song = Song {
            bpm: 120.0,
            looped: None,
        };
        let (mut playing, mut bypass, mut now, mut block) = (true, false, 0f64, 0);
        for _ in 0..400 {
            let mut sought = false;
            match below(&mut rng, 24) {
                0 => playing = !playing,
                1 => {
                    now = 2.0 * now.abs() + rng.uniform(1.0, 300.0) * RATE;
                    now = if now > 1000.0 * RATE {
                        rng.uniform(-4.0, 0.0) * RATE
                    } else {
                        now
                    };
                    (sought, song.looped) = (true, None);
                }
                2 => bypass = !bypass,
                3 => song.bpm = rng.uniform(20.0, 300.0),
                4 => {
                    let start = now + rng.uniform(-3.0, 0.5) * RATE;
                    let length = [0.0001, 0.03, 0.5, 2.0][below(&mut rng, 4) as usize] * RATE;
                    song.looped = Some((start, start + length));
                }
                5 => song.looped = None,
                6 => player.reset(),
                7..=10 => {
                    let index = below(&mut rng, PARAMS as u32) as usize;
                    if index != Global::Bypass.index() && is_free(index) {
                        let value = random_value(&mut rng, index);
                        player.set(index, value);
                    }
                }
                11 => {
                    let index = below(&mut rng, PARAMS as u32) as usize;
                    let (p, _) = param(index);
                    if index != Global::Bypass.index() {
                        player.modulate(index, rng.uniform(p.min - p.max, p.max - p.min));
                    }
                }
                12 => {
                    // What no host should send changes nothing, or at least breaks nothing.
                    player.set(Lane::Gate.index(0), f64::NAN);
                    player.modulate(Lane::Rate.index(0), f64::INFINITY);
                }
                _ => {}
            }
            player.set(Global::Bypass.index(), f64::from(u8::from(bypass)));
            let frames = 1 + below(&mut rng, 3000);
            let mut transport = Transport {
                playing,
                ..song.at(now)
            };
            match below(&mut rng, 30) {
                _ if sought => {}
                0 => transport.tempo = f64::NAN,
                1 => transport.beats = Some(f64::INFINITY),
                2 => transport.seconds = None,
                3 => transport.beats = None,
                4 => transport.tempo_change = rng.uniform(-1.0, 1.0),
                5 => transport.tempo_change = f64::NAN,
                6 => (transport.beats, transport.seconds) = (None, None),
                _ => {}
            }
            player.transport(&transport);
            let before = listener.ends;
            let old: Vec<u32> = listener.sounding.keys().copied().collect();
            player.run(0, frames, None, &mut |n| listener.hear(n, block, frames));
            assert_eq!(player.sequencer().sounding(), listener.sounding.len());
            if sought {
                let kept = old.iter().filter(|id| listener.sounding.contains_key(id));
                assert_eq!(
                    kept.count(),
                    0,
                    "session {session}: a seek left notes behind"
                );
                seeks += u32::from(playing && !old.is_empty());
            }
            if !playing || bypass {
                assert!(
                    listener.sounding.is_empty(),
                    "session {session}: a note after the stop"
                );
                silences += 1;
                cut_short += u64::from(listener.ends > before);
            }
            block += u64::from(frames);
            if playing {
                now += f64::from(frames);
                if let Some((start, end)) = song.looped
                    && now >= end
                    && now - f64::from(frames) < end
                    && end - start > 1.0
                {
                    now = start + (now - end) % (end - start);
                }
            }
        }
        player.transport(&Transport::default());
        player.run(0, 1, None, &mut |n| listener.hear(n, block, 1));
        assert!(
            listener.sounding.is_empty(),
            "session {session}: a note after the end"
        );
        assert_eq!(listener.starts, listener.ends);
        starts += listener.starts;
    }
    assert!(starts > 20_000, "only {starts} notes");
    assert!(seeks > 500, "only {seeks} seeks while notes sounded");
    assert!(
        silences > 10_000 && cut_short > 500,
        "{silences} silences, {cut_short} cut notes off"
    );
}

/// A note of ten minutes does not outlive the lane that began it: it ends at once when the lane is
/// switched off, goes silent or changes its clock, and with the new step when the lane is made faster.
#[test]
fn a_changed_lane_takes_its_notes_along() {
    let mut slow = Values::default();
    for (key, text) in [
        ("lane1.rhythm", "human-calcium-fast"),
        ("lane1.time", "speed"),
        ("lane1.speed", "as measured"),
        ("lane1.sync", "free"),
        ("lane1.gate", "100"),
    ] {
        slow.write(key, text).unwrap();
    }
    let song = Song {
        bpm: 120.0,
        looped: None,
    };
    for (change, seconds) in [
        ((Lane::On, 0.0), 0.0),
        ((Lane::Speed, 20.0), 0.0),
        ((Lane::Sync, 1.0), 0.0),
        ((Lane::Speed, 10.0), 600.0 / 1024.0),
    ] {
        let mut player = Player::new(RATE).unwrap();
        player.set_all(&slow);
        player.transport(&song.at(0.0));
        let mut first = None;
        player.run(0, 1000, None, &mut |n| first = Some(n.id));
        player.set(change.0.index(0), change.1);
        let mut end = None;
        player.run(1000, 88_200, None, &mut |n| {
            if !n.on && Some(n.id) == first {
                end = Some(n.offset);
            }
        });
        let late = f64::from(end.expect("the note ends")) - 1000.0 - seconds * RATE;
        assert!(
            (0.0..1.0).contains(&late),
            "{change:?}: {late} samples after its time"
        );
    }
}

/// A note is at least one sample long, and ends where its gate says within a sample.
#[test]
fn notes_last_as_long_as_their_gate() {
    let mut values = Values::default();
    for (key, text) in [
        ("lane1.gate", "150"),
        ("lane1.split", "4"),
        ("lane1.sync", "free"),
        ("lane1.span", "5"),
    ] {
        values.write(key, text).unwrap();
    }
    let song = Song {
        bpm: 120.0,
        looped: None,
    };
    let mut player = Player::new(RATE).unwrap();
    player.set_all(&values);
    let mut ends = 0;
    for block in 0..2000u32 {
        player.transport(&song.at(f64::from(block * 256)));
        player.run(block * 256, 256, None, &mut |n| {
            let exact = if n.on { n.at } else { n.until } * RATE;
            assert_eq!(n.clock, Clock::Seconds);
            let late = f64::from(n.offset) - exact;
            assert!((-0.002..1.0).contains(&late), "{late} samples late");
            ends += u32::from(!n.on);
        });
    }
    assert!(ends > 50);
}

/// A tempo that rises evenly: every locked note falls on the first sample at or after the place
/// where the integral of the tempo reaches its beat.
#[test]
fn a_rising_tempo_is_followed_to_the_sample() {
    let mut values = Values::default();
    for (key, text) in [
        ("lane1.rhythm", "typed"),
        ("lane1.time", "real"),
        ("lane1.split", "4"),
    ] {
        values.write(key, text).unwrap();
    }
    // 118 to 122 in four seconds: the ratio to 120 a minute stays 1.
    let (start, change) = (118.0, 1.0 / RATE);
    let beats = |n: f64| (start * n + change * n * n / 2.0) / (60.0 * RATE);
    let mut player = Player::new(RATE).unwrap();
    player.set_all(&values);
    let mut steps = Vec::new();
    let mut now = 0u32;
    let mut rng = SplitMix64::new(3);
    while f64::from(now) < 4.0 * RATE {
        let frames = 1 + below(&mut rng, 4000);
        player.transport(&Transport {
            playing: true,
            tempo: start + change * f64::from(now),
            tempo_change: change,
            beats: Some(beats(f64::from(now))),
            seconds: Some(f64::from(now) / RATE),
            looped: None,
        });
        player.run(now, frames, None, &mut |n| {
            if n.on {
                let (here, before) = (beats(f64::from(n.offset)), beats(f64::from(n.offset) - 1.0));
                assert!(
                    before < n.at && n.at <= here + 1e-7,
                    "{} in {before}..{here}",
                    n.at
                );
                steps.push(n.step);
            }
        });
        now += frames;
    }
    assert!(steps.len() >= 31);
    assert_eq!(steps, (0..steps.len() as i64).collect::<Vec<_>>());
}

#[test]
fn rates_that_cannot_be_played_are_silent() {
    let mut values = Values::default();
    for (key, text) in [
        ("lane1.rhythm", "human-sperm"),
        ("lane1.time", "real"),
        ("lane1.split", "16"),
    ] {
        values.write(key, text).unwrap();
    }
    let song = Song {
        bpm: 120.0,
        looped: None,
    };
    assert!(play(&values, song, 0, 100_000, || 512).is_empty());
    assert!(
        Player::new(0.0).is_err() && Player::new(f64::NAN).is_err() && Player::new(1e9).is_err()
    );
    assert_eq!(LANES, 8);
}
