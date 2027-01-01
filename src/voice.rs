// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! The built-in sound: a sine or a plucked tone for each note, so that a lane can be heard without
//! any other instrument. Every tone rises from nothing and falls to nothing, without a click.

use crate::Result;
use crate::params::{Global, Values};
use crate::sequencer::{NoteEvent, Sequencer, Transport};
use std::f64::consts::{FRAC_PI_4, TAU};

/// Tones that can sound at once. Lanes play at most 200 notes a second each and a tone dies away
/// within [`RELEASE`], so this is out of reach at any steady setting that can be heard; a note beyond
/// it is left out of the built-in sound.
const TONES: usize = 256;
/// The shortest fade at the start of a sine and of a pluck, in seconds and in waves of the tone: a fade
/// much shorter than one wave of a low note is a corner in it, which clicks.
const ATTACK: [(f64, f64); 2] = [(0.008, 0.6), (0.003, 0.25)];
/// The shortest fade at the end, in the same two.
const RELEASE: (f64, f64) = (0.06, 1.0);
/// The amplitude of one tone at full velocity, before the level.
const AMPLITUDE: f64 = 0.5;
/// The partials of a pluck.
const PARTIALS: [f64; 4] = [0.62, 0.22, 0.11, 0.05];
/// A pluck this quiet is over.
const SILENT: f64 = 1e-5;
/// Seconds in which the level follows its parameter, twice over: one glide after the other has no corner.
const GLIDE: f64 = 0.03;
/// Where the built-in sound begins to bend, and how much farther it can go: never above 0.99.
const KNEE: f64 = 0.5;
const ROOM: f64 = 0.49;

#[derive(Clone, Copy)]
struct Tone {
    id: u32,
    pluck: bool,
    /// The fundamental as a turning pointer, and its turn from one sample to the next.
    at: (f64, f64),
    turn: (f64, f64),
    left: f64,
    right: f64,
    /// Samples since the start, and since the release.
    age: f64,
    released: Option<f64>,
    /// What each sample adds to the fade at the start and at the end.
    start: f64,
    end: f64,
    /// How much of the partials is left, and what each sample leaves of the first one.
    ring: f64,
    decay: f64,
    /// Partials below half the sample rate.
    partials: usize,
}

fn times(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

/// From 0 to 1 without a corner at either end.
fn fade(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Leaves quiet sound alone and bends loud sound so that it never passes 0.99.
fn soft(x: f64) -> f64 {
    let over = x.abs() - KNEE;
    if over <= 0.0 {
        x
    } else {
        (KNEE + ROOM * (over / ROOM).tanh()).copysign(x)
    }
}

/// The sequencer with its built-in sound.
pub struct Player {
    sequencer: Sequencer,
    tones: Tones,
}

struct Tones {
    list: Box<[Option<Tone>; TONES]>,
    sample_rate: f64,
    /// The level on its way: after the first glide, and after the second, which is heard.
    level: [f64; 2],
}

impl Tones {
    fn start(&mut self, note: &NoteEvent, pluck: bool, level: f64) {
        // Nothing sounds, so nothing can click: the first note has its level at once.
        if self.list.iter().all(Option::is_none) {
            self.level = [level; 2];
        }
        let hz = note.hz();
        if hz > 0.45 * self.sample_rate {
            return;
        }
        let Some(free) = self.list.iter_mut().find(|t| t.is_none()) else {
            return;
        };
        let angle = TAU * hz / self.sample_rate;
        let side = (note.pan + 1.0) * FRAC_PI_4;
        let gain = AMPLITUDE * note.velocity;
        // A pluck rings for about a second at middle C, longer below and shorter above.
        let ring = 0.45 * (261.63 / hz).sqrt() * self.sample_rate;
        let fade =
            |(seconds, waves): (f64, f64)| 1.0 / (seconds.max(waves / hz) * self.sample_rate);
        *free = Some(Tone {
            id: note.id,
            pluck,
            at: (1.0, 0.0),
            turn: (angle.cos(), angle.sin()),
            left: gain * side.cos(),
            right: gain * side.sin(),
            age: 0.0,
            released: None,
            start: fade(ATTACK[usize::from(pluck)]),
            end: fade(RELEASE),
            ring: 1.0,
            decay: if pluck { (-1.0 / ring).exp() } else { 1.0 },
            partials: if pluck {
                PARTIALS.len().min((0.45 * self.sample_rate / hz) as usize)
            } else {
                1
            },
        });
    }

    fn release(&mut self, which: impl Fn(&Tone) -> bool) {
        for tone in self.list.iter_mut().flatten() {
            if tone.released.is_none() && which(tone) {
                tone.released = Some(0.0);
            }
        }
    }

    /// Writes the next samples to `left` and `right`.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], level: f64) {
        left.fill(0.0);
        right.fill(0.0);
        let glide = 1.0 - (-1.0 / (GLIDE * self.sample_rate)).exp();
        if self.list.iter().all(Option::is_none) {
            self.level = [level; 2];
            return;
        }
        for slot in self.list.iter_mut() {
            let Some(tone) = slot else { continue };
            let mut over = false;
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                tone.at = times(tone.at, tone.turn);
                let mut wave = 0.0;
                if tone.pluck {
                    // The partials are the powers of the pointer, and each dies faster than the last.
                    let (mut power, mut ring) = (tone.at, tone.ring);
                    for amount in &PARTIALS[..tone.partials] {
                        wave += amount * ring * power.1;
                        power = times(power, tone.at);
                        ring *= tone.ring;
                    }
                    tone.ring *= tone.decay;
                } else {
                    wave = tone.at.1;
                }
                wave *= fade(tone.age * tone.start);
                tone.age += 1.0;
                if let Some(since) = &mut tone.released {
                    wave *= 1.0 - fade(*since * tone.end);
                    *since += 1.0;
                    over = *since * tone.end >= 1.0;
                }
                *l += (wave * tone.left) as f32;
                *r += (wave * tone.right) as f32;
                if over || tone.ring < SILENT {
                    over = true;
                    break;
                }
            }
            if over {
                *slot = None;
            } else {
                // Rounding must not make the pointer longer or shorter.
                let size = (3.0 - tone.at.0 * tone.at.0 - tone.at.1 * tone.at.1) / 2.0;
                tone.at = (tone.at.0 * size, tone.at.1 * size);
            }
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let [first, heard] = &mut self.level;
            *first += (level - *first) * glide;
            *heard += (*first - *heard) * glide;
            *l = soft(f64::from(*l) * *heard) as f32;
            *r = soft(f64::from(*r) * *heard) as f32;
        }
    }
}

impl Player {
    /// A player with a new plugin's settings, for a sample rate from 100 Hz to 10 MHz.
    pub fn new(sample_rate: f64) -> Result<Self> {
        Ok(Self {
            sequencer: Sequencer::new(sample_rate)?,
            tones: Tones {
                list: Box::new([None; TONES]),
                sample_rate,
                level: [0.0; 2],
            },
        })
    }

    /// The sequencer inside.
    pub fn sequencer(&self) -> &Sequencer {
        &self.sequencer
    }

    /// Sets parameter `index` from now on; see [`Sequencer::set`].
    pub fn set(&mut self, index: usize, value: f64) {
        self.sequencer.set(index, value);
        if index == Global::Sound.index() && self.sequencer.value(index) == 0.0 {
            self.tones.release(|_| true);
        }
    }

    /// Sets every parameter.
    pub fn set_all(&mut self, values: &Values) {
        for index in 0..crate::PARAMS {
            self.set(index, values.get(index));
        }
    }

    /// Adds to a parameter; see [`Sequencer::modulate`].
    pub fn modulate(&mut self, index: usize, amount: f64) {
        self.sequencer.modulate(index, amount);
    }

    /// Tells where the song is; see [`Sequencer::transport`].
    pub fn transport(&mut self, transport: &Transport) {
        self.sequencer.transport(transport);
    }

    /// Works out what changed; see [`Sequencer::update`].
    pub fn update(&mut self) -> u8 {
        self.sequencer.update()
    }

    /// Plays the next `frames` samples: hands every start and end of a note to `out`, in order, and
    /// writes the built-in sound to `audio`, two stretches of `frames` samples. The first sample is
    /// called `at` in the events.
    pub fn run(
        &mut self,
        at: u32,
        frames: u32,
        audio: Option<(&mut [f32], &mut [f32])>,
        out: &mut dyn FnMut(&NoteEvent),
    ) {
        let sound = self.sequencer.value(Global::Sound.index());
        let level = 10f64.powf(self.sequencer.value(Global::Level.index()) / 20.0);
        let (tones, sequencer) = (&mut self.tones, &mut self.sequencer);
        let (left, right) = audio.unwrap_or_default();
        let size = left.len().min(right.len()).min(frames as usize);
        let (left, right) = (&mut left[..size], &mut right[..size]);
        let mut done = 0;
        sequencer.run(at, frames, &mut |event| {
            let here = ((event.offset - at) as usize).min(size);
            if here > done {
                tones.render(&mut left[done..here], &mut right[done..here], level);
                done = here;
            }
            if !event.on {
                tones.release(|t| t.id == event.id);
            } else if sound != 0.0 && size > 0 {
                tones.start(event, sound == 2.0, level);
            }
            out(event);
        });
        tones.render(&mut left[done..], &mut right[done..], level);
    }

    /// Ends every note at sample `at`.
    pub fn end_all(&mut self, at: u32, out: &mut dyn FnMut(&NoteEvent)) {
        let tones = &mut self.tones;
        self.sequencer.end_all(at, &mut |event| {
            tones.release(|t| t.id == event.id);
            out(event);
        });
    }

    /// Forgets where the song was and silences the built-in sound at once. Notes that still sound
    /// elsewhere end with the next [`run`](Self::run).
    pub fn reset(&mut self) {
        self.sequencer.reset();
        self.tones.list.fill(None);
    }

    /// Whether the built-in sound is silent.
    pub fn is_silent(&self) -> bool {
        self.tones.list.iter().all(Option::is_none)
    }

    /// Takes over the notes that `other` left sounding; see [`Sequencer::take_over`].
    pub fn take_over(&mut self, other: &mut Self) {
        self.sequencer.take_over(&mut other.sequencer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lane;

    const RATE: f64 = 48_000.0;

    /// Plays two bars in blocks of 100 samples with `settings`, and changes a parameter on the way. No
    /// sample may pass the ceiling.
    fn play(settings: &[(&str, &str)], change: Option<(usize, usize, f64)>) -> Vec<f32> {
        let mut values = Values::default();
        for (key, text) in settings {
            values.write(key, text).unwrap();
        }
        let mut player = Player::new(RATE).unwrap();
        player.set_all(&values);
        player.transport(&Transport {
            playing: true,
            tempo: 120.0,
            beats: Some(0.0),
            ..Transport::default()
        });
        let (mut left, mut right) = (vec![0f32; 192_000], vec![0f32; 192_000]);
        for (i, (l, r)) in left.chunks_mut(100).zip(right.chunks_mut(100)).enumerate() {
            if let Some((when, index, value)) = change
                && when == i
            {
                player.set(index, value);
            }
            player.run(0, 100, Some((l, r)), &mut |_| ());
        }
        let highest = right.iter().chain(&left).fold(0f32, |m, x| m.max(x.abs()));
        assert!(highest <= 0.99, "a sample at {highest}");
        left
    }

    fn largest_bend(sound: &[f32]) -> f64 {
        sound
            .windows(3)
            .map(|w| (f64::from(w[0]) - 2.0 * f64::from(w[1]) + f64::from(w[2])).abs())
            .fold(0.0, f64::max)
    }

    /// A click is a corner in the wave. A tone's sharpest bend stays near that of the steady tone, for
    /// low, middle and high keys, through starts, ends, a stop of the sound and a jump of the level.
    #[test]
    fn no_clicks() {
        let mut worst = [0f64; 2];
        for (which, sound) in ["sine", "pluck"].into_iter().enumerate() {
            // Several lengths for the lowest keys, so that the end falls on many places of the wave.
            let low = [0, 6]
                .into_iter()
                .flat_map(|key| [27, 34, 41, 58, 66, 73].map(|g| (key, g)));
            for (key, gate) in (0..=120).step_by(6).map(|key| (key, 50)).chain(low) {
                let (name, gate) = (key.to_string(), gate.to_string());
                let one = [
                    ("sound", sound),
                    ("level", "0"),
                    ("lane1.pitch", "one"),
                    ("lane1.key", &name),
                    ("lane1.velocity_low", "100"),
                    ("lane1.velocity_high", "100"),
                    ("lane1.pan", "-100"),
                    ("lane1.split", "4"),
                    ("lane1.gate", &gate),
                ];
                // The steady tone's own bend: each partial's amplitude times 2 − 2·cos of its turn.
                let hz = pitch_math::midi_to_hz(f64::from(key)).unwrap();
                let own: f64 = (1..)
                    .map(|n| f64::from(n) * hz)
                    .zip(if which == 0 { &[1.0][..] } else { &PARTIALS })
                    .filter(|(hz, _)| *hz <= 0.45 * RATE)
                    .map(|(hz, a)| AMPLITUDE * a * (2.0 - 2.0 * (TAU * hz / RATE).cos()))
                    .sum();
                let changes = [
                    None,
                    Some((333, Global::Sound.index(), 0.0)),
                    Some((333, Global::Level.index(), -60.0)),
                    Some((333, Global::Bypass.index(), 1.0)),
                    Some((333, Lane::Key.index(0), 60.0)),
                ];
                for change in changes {
                    // A change to C4 adds the bend of that tone.
                    if key != 60 && change.is_some_and(|c| c.1 == Lane::Key.index(0)) && hz < 262.0
                    {
                        continue;
                    }
                    let heard = play(&one, change);
                    assert!(heard.iter().any(|x| x.abs() > 0.2));
                    let bend = largest_bend(&heard) / own;
                    worst[which] = worst[which].max(bend);
                    assert!(
                        bend < 1.5,
                        "{sound}, key {key}, gate {gate}, {change:?}: {bend} times"
                    );
                }
            }
        }
        // The measure would see a corner: the tone itself bends as much as it should.
        assert!(worst.iter().all(|w| *w > 0.8), "{worst:?}");
    }

    /// The first note of a new player is as loud as the same note later on.
    #[test]
    fn the_first_note_is_as_loud_as_the_others() {
        // 72 a minute at 120: a note every 40,000 samples.
        let one = [
            ("sound", "pluck"),
            ("lane1.pitch", "one"),
            ("lane1.velocity_low", "80"),
        ];
        let heard = play(&one, None);
        assert!(heard[..4000].iter().any(|x| x.abs() > 0.1));
        assert_eq!(heard[..4000], heard[40_000..44_000]);
    }

    #[test]
    fn off_is_silence_and_many_notes_stay_below_full_scale() {
        assert!(play(&[], None).iter().all(|&x| x == 0.0));
        // Eight lanes of long, low notes at full velocity, each on a channel of its own, because on one
        // channel lanes that meet on a key share one note.
        for sound in ["sine", "pluck"] {
            let mut loud = vec![
                ("sound".to_owned(), sound.to_owned()),
                ("level".to_owned(), "0".to_owned()),
                ("scale".to_owned(), "chromatic".to_owned()),
            ];
            for lane in 1..=8 {
                for (key, text) in [
                    ("on", "on"),
                    ("velocity_low", "100"),
                    ("velocity_high", "100"),
                    ("gate", "400"),
                    ("split", "2"),
                    ("key", "C1"),
                    ("pan", "-100"),
                    ("channel", &lane.to_string()),
                ] {
                    loud.push((format!("lane{lane}.{key}"), text.to_owned()));
                }
            }
            let loud: Vec<(&str, &str)> =
                loud.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            let heard = play(&loud, None); // it checks the ceiling
            assert!(heard.iter().any(|x| x.abs() > 0.98), "{sound} is not loud");
        }
        // Whatever comes in: nothing rounds up to full scale.
        for x in [0.4, 0.5, 0.9, 1.0, 5.0, 256.0, 1e300] {
            assert!(soft(x) <= 0.99 && soft(-x) == -soft(x));
        }
    }
}
