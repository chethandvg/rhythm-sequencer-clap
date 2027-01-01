// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! The built plugin library in a host: this program loads the file that cargo built beside it,
//! sends transport and automation, and compares what comes back with the sequencer itself.

#[path = "common/mod.rs"]
mod common;
#[path = "common/rig.rs"]
mod rig;

use clack_extensions::audio_ports::{AudioPortInfoBuffer, PluginAudioPorts};
use clack_extensions::note_ports::{NoteDialects, NotePortInfoBuffer, PluginNotePorts};
use clack_extensions::params::{ParamInfoBuffer, ParamInfoFlags, PluginParams};
use clack_extensions::preset_discovery::metadata_receiver::MetadataReceiverImpl;
use clack_extensions::preset_discovery::prelude::*;
use clack_extensions::remote_controls::{PluginRemoteControls, RemoteControlsPageBuffer};
use clack_extensions::state::PluginState;
use clack_host::events::Pckn;
use clack_host::events::event_types::{
    MidiEvent, NoteExpressionEvent, NoteOffEvent, NoteOnEvent, ParamModEvent, ParamValueEvent,
    TransportFlags,
};
use clack_host::events::io::EventBuffer;
use clack_host::prelude::*;
use clack_host::utils::Timestamp;
use common::{below, random_settings};
use rhythm_sequencer_clap::plugin::{PLUGIN_ID, PRESET_FOLDER};
use rhythm_sequencer_clap::{
    Clock, Global, LANES, Lane, NoteEvent, PARAMS, PRESETS, Patch, Player, Transport, Values,
    lane_text, param, param_id,
};
use rig::{RATE, Rig, at, song, stopped};
use signal_core::SplitMix64;
use std::ffi::{CStr, CString};
use std::path::{Path, PathBuf};

/// The plugin library that cargo built together with this test.
fn library() -> PathBuf {
    let name = format!(
        "{}rhythm_sequencer_clap{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_SUFFIX
    );
    let path = std::env::current_exe().unwrap().with_file_name(name);
    assert!(path.is_file(), "{} is not there", path.display());
    path
}

fn load(path: &Path) -> PluginEntry {
    #[allow(unsafe_code)]
    // SAFETY: the library is the one this crate builds, and nothing else changes it meanwhile.
    unsafe { PluginEntry::load(path) }.expect("the library loads")
}

fn id(index: usize) -> ClapId {
    ClapId::new(param_id(index))
}

fn set(time: u32, index: usize, value: f64) -> ParamValueEvent {
    ParamValueEvent::new(time, id(index), Pckn::match_all(), value)
}

/// Loads a state through the plugin's own state extension.
fn put(rig: &mut Rig, values: &Values) {
    let json = Patch::new(values.clone()).to_json();
    let handle = rig.instance.plugin_handle();
    let state = handle.get_extension::<PluginState>().unwrap();
    state.load(&handle, &mut json.as_bytes()).unwrap();
}

/// A note start or end as a host sees it: sample, start, channel, key, id and velocity.
type Seen = (u64, bool, u16, u16, u32, f64);

/// The notes in the plugin's output, and the detunings that follow them.
fn seen(output: &EventBuffer, block: u64) -> (Vec<Seen>, Vec<(u32, f64)>) {
    let (mut notes, mut tunings) = (Vec::new(), Vec::new());
    let mut last = 0;
    for event in output.iter() {
        let time = event.header().time();
        assert!(time >= last, "events out of order");
        last = time;
        let now = block + u64::from(time);
        if let Some(e) = event.as_event::<NoteOnEvent>() {
            let p = e.pckn();
            notes.push((
                now,
                true,
                p.raw_channel() as u16,
                p.raw_key() as u16,
                p.raw_note_id() as u32,
                e.velocity(),
            ));
        } else if let Some(e) = event.as_event::<NoteOffEvent>() {
            let p = e.pckn();
            notes.push((
                now,
                false,
                p.raw_channel() as u16,
                p.raw_key() as u16,
                p.raw_note_id() as u32,
                0.0,
            ));
        } else if let Some(e) = event.as_event::<NoteExpressionEvent>() {
            tunings.push((e.pckn().raw_note_id() as u32, e.value()));
        } else {
            assert!(event.as_event::<ParamValueEvent>().is_some(), "{event:?}");
        }
    }
    (notes, tunings)
}

fn core_seen(n: &NoteEvent, block: u64) -> Seen {
    let velocity = if n.on { n.velocity } else { 0.0 };
    (
        block + u64::from(n.offset),
        n.on,
        n.channel.into(),
        n.key.into(),
        n.id,
        velocity,
    )
}

/// The plugin sends the very events of the sequencer, through random blocks, automation inside a
/// block, transport events inside a block, stops and seeks; and each start is less than one sample
/// after its exact place.
#[test]
fn the_library_sends_what_the_sequencer_plays() {
    let entry = load(&library());
    let mut rng = SplitMix64::new(21);
    let mut starts = 0;
    for _ in 0..40 {
        let mut values = random_settings(&mut rng);
        values.set(Global::Dialect.index(), 1.0);
        let mut rig = Rig::new(&entry, None);
        put(&mut rig, &values);
        let mut player = Player::new(RATE).unwrap();
        player.set_all(&values);
        let bpm = 60.0 + f64::from(below(&mut rng, 120));
        let (mut now, mut block, mut playing) = (0.0, 0u64, true);
        let mut input = EventBuffer::new();
        for _ in 0..150 {
            match below(&mut rng, 12) {
                0 => playing = !playing,
                1 => now = f64::from(below(&mut rng, 10_000_000)),
                _ => {}
            }
            let host = |samples: f64| {
                let t = song(samples, bpm);
                if playing { t } else { stopped(t) }
            };
            let core = |samples: f64| {
                let t = host(samples);
                Transport {
                    playing,
                    tempo: bpm,
                    beats: Some(t.song_pos_beats.to_float()),
                    seconds: Some(t.song_pos_seconds.to_float()),
                    ..Transport::default()
                }
            };
            let mut wanted = Vec::new();
            let mut play = |player: &mut Player, from: u32, frames: u32, now: f64| {
                player.run(from, frames, None, &mut |n| {
                    wanted.push(core_seen(n, block));
                    if n.on {
                        let here = core(now + f64::from(n.offset - from));
                        let samples = match n.clock {
                            Clock::Beats => (here.beats.unwrap() - n.at) * 60.0 / bpm * RATE,
                            Clock::Seconds => (here.seconds.unwrap() - n.at) * RATE,
                        };
                        assert!((-0.0011..1.0).contains(&samples), "{samples} samples late");
                        starts += 1;
                    }
                });
            };
            // One event at one sample inside the block: a parameter, a modulation or a seek.
            let frames = 2 + below(&mut rng, 4000);
            let time = 1 + below(&mut rng, frames - 1);
            let began = host(now);
            input.clear();
            player.transport(&core(now));
            play(&mut player, 0, time, now);
            now += f64::from(time);
            match below(&mut rng, 4) {
                0 => {
                    let index = Lane::Gate.index(below(&mut rng, 8) as usize);
                    input.push(&set(time, index, 30.0));
                    player.set(index, 30.0);
                }
                1 => {
                    let index = Lane::Shift.index(0);
                    input.push(&ParamModEvent::new(
                        time,
                        id(index),
                        Pckn::match_all(),
                        0.25,
                    ));
                    player.modulate(index, 0.25);
                }
                2 => {
                    now = f64::from(below(&mut rng, 10_000_000));
                    input.push(&at(host(now), time));
                    player.transport(&core(now));
                }
                _ => {}
            }
            play(&mut player, time, frames - time, now);
            now += f64::from(frames - time);

            rig.block(frames as usize, &input, Some(&began));
            assert_eq!(seen(&rig.output, block).0, wanted);
            block += u64::from(frames);
        }
    }
    assert!(starts > 2000, "only {starts} notes");
}

/// Settings as the names in files and texts.
fn settings(list: &[(&str, &str)]) -> Values {
    let mut values = Values::default();
    for (key, text) in list {
        values.write(key, text).unwrap();
    }
    values
}

/// A host that takes only MIDI gets the same notes: status, channel, key and velocity.
#[test]
fn midi_notes_are_the_notes_of_the_sequencer() {
    let entry = load(&library());
    let mut rng = SplitMix64::new(22);
    let mut compared = 0;
    for _ in 0..20 {
        let values = random_settings(&mut rng);
        let mut rig = Rig::new(&entry, Some(NoteDialects::MIDI));
        let mut told = values.clone();
        told.set(Global::Dialect.index(), 0.0); // what the host takes
        put(&mut rig, &told);
        let mut player = Player::new(RATE).unwrap();
        player.set_all(&values);
        for block in 0..100 {
            let transport = song(f64::from(block * 1000), 120.0);
            player.transport(&Transport {
                playing: true,
                tempo: 120.0,
                beats: Some(transport.song_pos_beats.to_float()),
                seconds: Some(transport.song_pos_seconds.to_float()),
                ..Transport::default()
            });
            let mut wanted = Vec::new();
            player.run(0, 1000, None, &mut |n| {
                // 0x90 begins a note and 0x80 ends one; velocity 1 to 127, for 0 would end it.
                let loud = (n.velocity * 127.0).round().max(1.0) as u8;
                let (status, velocity) = if n.on { (0x90, loud) } else { (0x80, 64) };
                wanted.push((n.offset, [status + n.channel, n.key, velocity]));
            });
            rig.block(1000, &EventBuffer::new(), Some(&transport));
            let sent: Vec<(u32, [u8; 3])> = rig
                .output
                .iter()
                .filter(|e| e.as_event::<ParamValueEvent>().is_none())
                .map(|e| {
                    let midi = e.as_event::<MidiEvent>().expect("a MIDI event");
                    (e.header().time(), midi.data())
                })
                .collect();
            assert_eq!(sent, wanted);
            compared += sent.len();
        }
    }
    assert!(compared > 1000, "only {compared} events");
}

/// The host's own loop, in blocks that run over its end: every round has the notes of the first.
#[test]
fn a_loop_repeats_to_the_sample() {
    let entry = load(&library());
    let mut rig = Rig::new(&entry, None);
    // Three lanes that count in beats and one that counts in seconds, with a note at the loop's start.
    let mut values = Patch::preset("tresillo").unwrap().values;
    for (key, text) in [
        ("lane4.on", "on"),
        ("lane4.rhythm", "typed"),
        ("lane4.rate", "240"),
        ("lane4.time", "real"),
        ("lane4.sync", "free"),
        ("lane4.key", "C8"),
    ] {
        values.write(key, text).unwrap();
    }
    put(&mut rig, &values);
    let (start, length) = (96_000.0, 96_000.0); // two seconds from the second second on: 4 beats
    let mut rounds: Vec<Vec<(u64, u16)>> = vec![Vec::new(); 5];
    for block in 0..(5 * 96_000 / 700) {
        let past = f64::from(block * 700);
        let mut transport = song(start + past % length, 120.0);
        transport.flags |= TransportFlags::IS_LOOP_ACTIVE;
        (transport.loop_start_beats, transport.loop_end_beats) = (4.0.into(), 8.0.into());
        (transport.loop_start_seconds, transport.loop_end_seconds) = (2.0.into(), 4.0.into());
        rig.block(700, &EventBuffer::new(), Some(&transport));
        for (now, on, _, key, ..) in seen(&rig.output, past as u64).0 {
            if on && now < 5 * 96_000 {
                rounds[(now / 96_000) as usize].push((now % 96_000, key));
            }
        }
    }
    assert!(rounds[0].len() > 28);
    assert_eq!(rounds[0].iter().filter(|n| n.1 >= 108).count(), 8);
    for (i, round) in rounds.iter().enumerate().take(4) {
        assert_eq!(round, &rounds[0], "round {i}");
    }
}

/// A tempo that rises inside every block: each note falls on the first sample at or after the place
/// where the song reaches its beat.
#[test]
fn a_rising_tempo_is_followed_inside_a_block() {
    let entry = load(&library());
    let mut rig = Rig::new(&entry, None);
    let typed = [
        ("lane1.rhythm", "typed"),
        ("lane1.time", "real"),
        ("lane1.split", "4"),
    ];
    put(&mut rig, &settings(&typed));
    // 118 to 122 in four seconds: the ratio to 120 a minute stays 1.
    let (start, change) = (118.0, 1.0 / RATE);
    let beats = |n: f64| (start * n + change * n * n / 2.0) / (60.0 * RATE);
    let mut step = 0;
    for block in 0..48u64 {
        let now = (block * 4000) as f64;
        let mut transport = song(now, start + change * now);
        transport.tempo_inc = change;
        transport.song_pos_beats = beats(now).into();
        rig.block(4000, &EventBuffer::new(), Some(&transport));
        for (at, on, ..) in seen(&rig.output, block * 4000).0 {
            if on {
                let place = f64::from(step) / 4.0;
                let (here, before) = (beats(at as f64), beats(at as f64 - 1.0));
                assert!(
                    before < place && place <= here + 1e-7,
                    "step {step} at sample {at}: {before} to {here}"
                );
                step += 1;
            }
        }
    }
    assert!(step >= 31, "only {step} notes");
}

/// The built-in sound of a lane on the left comes out on the left, and on the right on the right.
#[test]
fn pan_moves_the_built_in_sound() {
    let entry = load(&library());
    let peak = |side: &[f32]| side[..4096].iter().fold(0f32, |m, x| m.max(x.abs()));
    let mut heard = Vec::new();
    for pan in ["100 % left", "middle", "100 % right"] {
        let mut rig = Rig::new(&entry, None);
        put(
            &mut rig,
            &settings(&[("sound", "sine"), ("lane1.pan", pan)]),
        );
        rig.block(4096, &EventBuffer::new(), Some(&song(0.0, 120.0)));
        heard.push((peak(&rig.left), peak(&rig.right)));
    }
    let [left, middle, right] = heard[..] else {
        unreachable!()
    };
    assert!(left.0 > 0.1 && left.1 < 1e-6, "{left:?}");
    assert!(
        middle.0 > 0.07 && (middle.0 - middle.1).abs() < 1e-6,
        "{middle:?}"
    );
    assert!(right.1 > 0.1 && right.0 < 1e-6, "{right:?}");
}

/// Whatever ends the playing ends the notes: a stop, bypass, a reset, and a new activation after
/// the plugin was taken out of the running song.
#[test]
fn notes_end_with_the_playing() {
    let entry = load(&library());
    // The kind of notes that the host takes, and then the one that the user picks in a host that
    // takes both.
    let (clap, midi) = (NoteDialects::CLAP, NoteDialects::MIDI);
    for (dialect, takes, picked) in [
        (clap, clap, "auto"),
        (midi, midi, "auto"),
        (clap, clap | midi, "auto"),
        (midi, clap | midi, "midi"),
    ] {
        let mut rig = Rig::new(&entry, Some(takes));
        let mut values = Values::default();
        values.write("notes_as", picked).unwrap();
        values.write("lane1.gate", "400").unwrap();
        values.write("lane1.split", "4").unwrap();
        put(&mut rig, &values);
        let none = EventBuffer::new();
        // The number of notes that sound after a block, from what the plugin sent.
        let count = |rig: &Rig| -> i32 {
            rig.output
                .iter()
                .map(|e| {
                    if e.as_event::<NoteOnEvent>().is_some() {
                        assert_eq!(dialect, NoteDialects::CLAP);
                        1
                    } else if e.as_event::<NoteOffEvent>().is_some() {
                        assert_eq!(dialect, NoteDialects::CLAP);
                        -1
                    } else if let Some(midi) = e.as_event::<MidiEvent>() {
                        assert_eq!(dialect, NoteDialects::MIDI);
                        if midi.data()[0] & 0xF0 == 0x90 { 1 } else { -1 }
                    } else {
                        0
                    }
                })
                .sum()
        };
        let mut now = 0.0;
        let mut play = |rig: &mut Rig| {
            let mut sounding = 0;
            for _ in 0..30 {
                rig.block(1000, &none, Some(&song(now, 120.0)));
                now += 1000.0;
                sounding += count(rig);
            }
            assert!(sounding > 0);
            sounding
        };

        let sounding = play(&mut rig);
        rig.block(64, &none, Some(&stopped(song(0.0, 120.0))));
        assert_eq!(sounding + count(&rig), 0, "after a stop");

        let sounding = play(&mut rig);
        let mut bypass = EventBuffer::new();
        bypass.push(&set(10, Global::Bypass.index(), 1.0));
        rig.block(64, &bypass, Some(&song(0.0, 120.0)));
        assert_eq!(sounding + count(&rig), 0, "after bypass");
        bypass.clear();
        bypass.push(&set(0, Global::Bypass.index(), 0.0));
        rig.block(64, &bypass, Some(&stopped(song(0.0, 120.0))));

        let sounding = play(&mut rig);
        rig.processor.as_mut().unwrap().reset();
        rig.block(1, &none, Some(&stopped(song(0.0, 120.0))));
        assert_eq!(sounding + count(&rig), 0, "after a reset");

        let sounding = play(&mut rig);
        rig.deactivate();
        rig.activate();
        rig.block(1, &none, Some(&stopped(song(0.0, 120.0))));
        assert_eq!(sounding + count(&rig), 0, "after a new activation");

        let sounding = play(&mut rig);
        let mut other = EventBuffer::new();
        other.push(&set(
            5,
            Global::Dialect.index(),
            if dialect == NoteDialects::CLAP {
                2.0
            } else {
                1.0
            },
        ));
        rig.block(20, &other, Some(&stopped(song(0.0, 120.0))));
        let ends = rig
            .output
            .iter()
            .filter(|e| e.as_event::<ParamValueEvent>().is_none())
            .count();
        assert_eq!(ends as i32, sounding, "after a change of the kind of notes");
        assert_eq!(count(&rig), -sounding, "in the language they began in");
    }
}

#[test]
fn a_free_running_host_gets_notes_and_just_tuning_moves_them() {
    let entry = load(&library());
    let mut rig = Rig::new(&entry, None);
    let mut values = Patch::preset("four-five-six").unwrap().values;
    values.write("sound", "sine").unwrap();
    put(&mut rig, &values);
    let (mut notes, mut loud) = (0, 0f32);
    for block in 0..100 {
        rig.block(1024, &EventBuffer::new(), None);
        let (seen, tunings) = seen(&rig.output, block * 1024);
        for (_, on, _, key, note, _) in seen {
            // The third, E, is 13.69 cents below its key in 4:5:6, and the fifth 1.96 above.
            let cents = tunings
                .iter()
                .find(|t| t.0 == note)
                .map_or(0.0, |t| t.1 * 100.0);
            // The sixth, A, is 15.64 below and the second, D, 3.91 above.
            let wanted = match key % 12 {
                2 => 3.910,
                4 => -13.686,
                7 => 1.955,
                9 => -15.641,
                _ => 0.0,
            };
            assert!(
                !on || (cents - wanted).abs() < 0.001,
                "{key}: {cents} cents"
            );
            notes += u32::from(on);
        }
        loud = rig.left[..1024]
            .iter()
            .chain(&rig.right[..1024])
            .fold(loud, |m, x| m.max(x.abs()));
    }
    assert!(
        notes > 6 && (0.02..1.0).contains(&loud),
        "{notes} notes, peak {loud}"
    );
}

/// Names, ranges, flags and texts as a host's own list of parameters shows them.
#[test]
fn the_parameters_explain_themselves() {
    let entry = load(&library());
    let mut rig = Rig::new(&entry, None);
    let handle = rig.instance.plugin_handle();
    let params = handle.get_extension::<PluginParams>().unwrap();
    assert_eq!(params.count(&handle) as usize, PARAMS);
    let mut text = [0u8; 256];
    let mut names = std::collections::BTreeSet::new();
    for index in 0..PARAMS {
        let mut buffer = ParamInfoBuffer::new();
        let info = params.get_info(&handle, index as u32, &mut buffer).unwrap();
        let (p, lane) = param(index);
        assert_eq!(
            (info.id, info.min_value, info.max_value),
            (id(index), p.min, p.max)
        );
        let value = params.get_value(&handle, info.id);
        assert_eq!(value, Some(info.default_value), "{index}");
        assert_eq!(info.flags.contains(ParamInfoFlags::IS_BYPASS), index == 0);
        // Bypass and the kind of notes are the user's alone, and "Plays" is the plugin's.
        let plays = lane.is_some() && p.key == "plays";
        let fixed = [Global::Bypass, Global::Dialect].map(Global::index);
        assert_eq!(
            info.flags.contains(ParamInfoFlags::IS_MODULATABLE),
            !plays && !fixed.contains(&index),
            "{index}"
        );
        assert_eq!(info.flags.contains(ParamInfoFlags::IS_AUTOMATABLE), !plays);
        assert_eq!(info.flags.contains(ParamInfoFlags::IS_READONLY), plays);
        assert!(names.insert(info.name.to_vec()), "a name twice");
        assert_eq!(info.module.is_empty(), lane.is_none());
        let said = params
            .value_to_text(&handle, info.id, info.default_value, &mut text)
            .unwrap();
        assert!(!said.is_empty());
        let said = CString::new(said).unwrap();
        assert!(
            params.text_to_value(&handle, info.id, &said).is_some(),
            "{said:?}"
        );
    }
    let plays = id(Lane::Plays.index(0));
    let value = params.get_value(&handle, plays).unwrap();
    let said = params
        .value_to_text(&handle, plays, value, &mut text)
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(said),
        "72 a minute: 146 a minute, 1 octave (2 times) slower, then 1.37 % slower to 3/5 of the tempo"
    );
    // Every number that reads the same has the same text, and another rate has no such story.
    let near = params
        .value_to_text(&handle, plays, 72.004, &mut text)
        .unwrap();
    assert!(String::from_utf8_lossy(near).starts_with("72 a minute: 146"));
    let said = params
        .value_to_text(&handle, plays, 500.0, &mut text)
        .unwrap();
    assert_eq!(String::from_utf8_lossy(said), "500 a minute");
    assert!(params.get_value(&handle, ClapId::new(9999)).is_none());
}

/// When a lane's rate changes, the plugin sends the new value of its "Plays", once.
#[test]
fn the_host_hears_what_a_lane_plays() {
    let entry = load(&library());
    let mut rig = Rig::new(&entry, None);
    let plays = |rig: &Rig| -> Vec<f64> {
        rig.output
            .iter()
            .filter_map(|e| e.as_event::<ParamValueEvent>())
            .filter(|e| e.param_id() == Some(id(Lane::Plays.index(0))))
            .map(ParamValueEvent::value)
            .collect()
    };
    let none = EventBuffer::new();
    rig.block(64, &none, Some(&song(0.0, 120.0)));
    assert_eq!(plays(&rig), [72.0]);
    rig.block(64, &none, Some(&song(64.0, 120.0)));
    assert!(plays(&rig).is_empty());
    let mut free = EventBuffer::new();
    free.push(&set(3, Lane::Sync.index(0), 0.0));
    rig.block(64, &free, Some(&song(128.0, 120.0)));
    assert_eq!(plays(&rig), [73.0]);

    // The text goes with the tempo of the song: at 100, 73 a minute is nearest to 3/4 of it, not 3/5.
    let mut locked = EventBuffer::new();
    locked.push(&set(3, Lane::Sync.index(0), 1.0));
    rig.block(64, &locked, Some(&song(192.0, 100.0)));
    assert_eq!(plays(&rig), [75.0]);
    let handle = rig.instance.plugin_handle();
    let params = handle.get_extension::<PluginParams>().unwrap();
    let mut text = [0u8; 256];
    let said = params
        .value_to_text(&handle, id(Lane::Plays.index(0)), 75.0, &mut text)
        .unwrap();
    let (_, how) = lane_text(&Values::default().lane(0), 100.0);
    assert!(how.as_ref().unwrap().contains("3/4 of the tempo"));
    assert_eq!(
        String::from_utf8_lossy(said),
        format!("75 a minute: {}", how.unwrap())
    );
}

/// Bypass and the kind of notes stay as they are when a host modulates them all the same.
#[test]
fn what_is_the_users_alone_is_not_modulated() {
    let entry = load(&library());
    let mut rig = Rig::new(&entry, None);
    let mut input = EventBuffer::new();
    for index in [Global::Bypass, Global::Dialect].map(Global::index) {
        input.push(&ParamModEvent::new(0, id(index), Pckn::match_all(), 2.0));
    }
    rig.block(4096, &input, Some(&song(0.0, 120.0)));
    let (notes, _) = seen(&rig.output, 0); // it takes CLAP notes only
    assert_eq!(notes.len(), 1, "the first note of lane 1");
}

#[test]
fn a_state_goes_through_the_host_and_a_broken_one_changes_nothing() {
    let entry = load(&library());
    let mut rig = Rig::new(&entry, None);
    let newer = br#"{"schema": "rhythm-sequencer@1", "later": [1, 2], "params": {"lane2.on": "on", "lane2.glow": 7}}"#;
    let save = |rig: &mut Rig| -> String {
        let handle = rig.instance.plugin_handle();
        let state = handle.get_extension::<PluginState>().unwrap();
        let mut bytes = Vec::new();
        state.save(&handle, &mut bytes).unwrap();
        String::from_utf8(bytes).unwrap()
    };
    let load_state = |rig: &mut Rig, bytes: &[u8]| -> bool {
        let handle = rig.instance.plugin_handle();
        let state = handle.get_extension::<PluginState>().unwrap();
        state.load(&handle, &mut &*bytes).is_ok()
    };
    assert!(load_state(&mut rig, newer));
    assert_eq!(rig.told(|m| m.rescans.get()), 1);
    let first = save(&mut rig);
    assert!(
        first.contains("\"later\"") && first.contains("\"lane2.glow\": 7"),
        "{first}"
    );
    for broken in [
        &b""[..],
        b"\xff\xfe",
        b"{}",
        br#"{"schema": "rhythm-sequencer@1", "params": {"seed": -1}}"#,
    ] {
        assert!(!load_state(&mut rig, broken));
    }
    assert_eq!(save(&mut rig), first);
    assert_eq!(rig.warnings().len(), 1, "for the first state alone");
    // A change on the audio thread is in the next saved state.
    let mut input = EventBuffer::new();
    input.push(&set(0, Global::Seed.index(), 1234.0));
    rig.block(64, &input, Some(&song(0.0, 120.0)));
    assert!(save(&mut rig).contains("\"seed\": 1234"));

    // A project of a later version opens, plays what is known, tells the host what is not, and opens
    // again after it was saved here. A rhythm that the user picks counts, also the one that stood in.
    let later = br#"{"schema": "rhythm-sequencer@2", "params": {"lane1.on": "on",
        "lane1.rhythm": "human-cardiac-12w", "lane1.steps": 64, "lane2.on": "on", "lane2.glow": 7}}"#;
    assert!(load_state(&mut rig, later));
    assert_eq!(
        rig.warnings(),
        ["Unknown here, left out or moved into range: lane1.rhythm, lane1.steps, lane2.glow."]
    );
    let saved = save(&mut rig);
    assert!(load_state(&mut rig, saved.as_bytes()), "{saved}");
    assert_eq!(save(&mut rig), saved);
    for part in [
        "\"rhythm-sequencer@2\"",
        "\"lane1.rhythm\": \"human-cardiac-12w\"",
        "\"lane1.steps\": 64",
        "\"lane2.on\": \"on\"",
    ] {
        assert!(saved.contains(part), "{part} in {saved}");
    }
    // NaN is no choice of the user's.
    input.clear();
    input.push(&set(0, Lane::Rhythm.index(0), f64::NAN));
    rig.block(64, &input, Some(&song(0.0, 120.0)));
    assert_eq!(save(&mut rig), saved);
    for rhythm in [1.0, 2.0] {
        input.clear();
        input.push(&set(0, Lane::Rhythm.index(0), rhythm));
        rig.block(64, &input, Some(&song(0.0, 120.0)));
    }
    let saved = save(&mut rig);
    assert!(
        saved.contains("\"lane1.rhythm\": \"human-cardiac-7w\""),
        "{saved}"
    );
    assert!(saved.contains("\"lane1.steps\": 64"), "{saved}");
}

/// The list of presets that a host collects.
#[derive(Default)]
struct Found {
    /// Name, key, description and source.
    presets: Vec<(String, Option<String>, String, String)>,
    errors: Vec<String>,
}

fn words(text: Option<&CStr>) -> String {
    text.unwrap_or_default().to_string_lossy().into_owned()
}

impl MetadataReceiverImpl for Found {
    fn on_error(&mut self, _: i32, message: Option<&CStr>) {
        self.errors.push(words(message));
    }
    fn begin_preset(&mut self, name: Option<&CStr>, key: Option<&CStr>) -> Result<(), HostError> {
        self.presets.push((
            words(name),
            key.map(|k| words(Some(k))),
            String::new(),
            String::new(),
        ));
        Ok(())
    }
    fn add_plugin_id(&mut self, plugin: UniversalPluginId) {
        assert_eq!(plugin.id.to_str(), Ok(PLUGIN_ID));
    }
    fn set_soundpack_id(&mut self, _: &CStr) {}
    fn set_flags(&mut self, _: Flags) {}
    fn add_creator(&mut self, _: &CStr) {}
    fn set_description(&mut self, about: &CStr) {
        self.presets.last_mut().unwrap().2 = words(Some(about));
    }
    fn set_timestamps(&mut self, _: Option<Timestamp>, _: Option<Timestamp>) {}
    fn add_feature(&mut self, _: &CStr) {}
    fn add_extra_info(&mut self, key: &CStr, value: &CStr) {
        assert_eq!(key, c"source");
        self.presets.last_mut().unwrap().3 = words(Some(value));
    }
}

#[derive(Default)]
struct Places {
    built_in: usize,
    folders: Vec<PathBuf>,
    extensions: Vec<String>,
}

impl IndexerImpl for Places {
    fn declare_filetype(&mut self, file_type: FileType) -> Result<(), HostError> {
        self.extensions.push(words(file_type.file_extension));
        Ok(())
    }
    fn declare_location(&mut self, info: LocationInfo) -> Result<(), HostError> {
        match info.location.file_path() {
            None => self.built_in += 1,
            Some(path) => self.folders.push(words(Some(path)).into()),
        }
        Ok(())
    }
    fn declare_soundpack(&mut self, _: Soundpack) -> Result<(), HostError> {
        Ok(())
    }
}

/// The host finds the built-in presets and the files in the folder beside the plugin, and loads both.
#[test]
fn presets_are_found_and_loaded() {
    // The plugin as a user installs it: a file of its own with a folder beside it.
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("installed");
    let folder = home.join(PRESET_FOLDER);
    std::fs::create_dir_all(&folder).unwrap();
    let installed = home.join("Rhythm Sequencer.clap");
    std::fs::copy(library(), &installed).unwrap();
    let own = folder.join("My own.json");
    std::fs::write(
        &own,
        br#"{"schema": "rhythm-sequencer@1", "about": "Mine.", "tempo": 80, "params": {"lane3.on": "on", "lane2.octve": 6}}"#,
    )
    .unwrap();
    let broken = folder.join("Broken.json");
    std::fs::write(&broken, b"{").unwrap();
    {
        let entry = load(&installed);
        let factory = entry.get_factory::<PresetDiscoveryFactory>().unwrap();
        assert_eq!(factory.provider_count(), 1);
        let provider = factory.get_provider_descriptor(0).unwrap();
        assert_eq!(provider.id().unwrap().to_str(), Ok(PLUGIN_ID)); // as REAPER wants it
        let host = HostInfo::new("Test host", "", "", "1").unwrap();
        let mut provider =
            Provider::instantiate(Places::default(), &entry, provider.id().unwrap(), &host)
                .unwrap();
        assert_eq!(provider.indexer().built_in, 1);
        assert_eq!(provider.indexer().folders, std::slice::from_ref(&folder));
        assert_eq!(provider.indexer().extensions, ["json"]);

        let mut found = Found::default();
        provider.get_metadata(Location::Plugin, &mut found);
        assert_eq!(found.presets.len(), PRESETS.len());
        assert!(found.errors.is_empty());
        for (preset, (key, _)) in found.presets.iter().zip(PRESETS) {
            assert_eq!(preset.1.as_deref(), Some(*key));
            assert!(
                preset.2.len() > 40 && preset.2.contains(" Made for ") && preset.3.contains("doi:"),
                "{preset:?}"
            );
        }
        let c = |path: &Path| CString::new(path.to_str().unwrap()).unwrap();
        let (own, broken) = (c(&own), c(&broken));
        let mut found = Found::default();
        provider.get_metadata(Location::File { path: &own }, &mut found);
        provider.get_metadata(Location::File { path: &broken }, &mut found);
        assert_eq!(found.presets.len(), 1);
        assert_eq!(found.presets[0].0, "My own");
        assert_eq!(
            found.presets[0].2,
            "Mine. Made for 80 beats a minute. Unknown here, left out or moved into range: lane2.octve."
        );
        assert_eq!(found.errors.len(), 1);

        let mut rig = Rig::new(&entry, None);
        let handle = rig.instance.plugin_handle();
        let presets = handle.get_extension::<PluginPresetLoad>().unwrap();
        for (key, _) in PRESETS {
            let key = CString::new(*key).unwrap();
            presets
                .load_from_location(&handle, Location::Plugin, Some(&key))
                .unwrap();
        }
        presets
            .load_from_location(&handle, Location::File { path: &own }, None)
            .unwrap();
        assert!(
            presets
                .load_from_location(&handle, Location::File { path: &broken }, None)
                .is_err()
        );
        assert!(
            presets
                .load_from_location(&handle, Location::Plugin, Some(c"nothing"))
                .is_err()
        );
        assert!(
            presets
                .load_from_location(&handle, Location::Plugin, None)
                .is_err()
        );
        assert_eq!(
            rig.warnings(),
            ["Unknown here, left out or moved into range: lane2.octve."]
        );
        let handle = rig.instance.plugin_handle();
        let params = handle.get_extension::<PluginParams>().unwrap();
        assert_eq!(params.get_value(&handle, id(Lane::On.index(2))), Some(1.0));
        assert_eq!(params.get_value(&handle, id(Lane::On.index(0))), Some(0.0));
        assert_eq!(rig.told(|m| m.loaded.borrow().len()), PRESETS.len() + 1);
        assert_eq!(rig.told(|m| m.errors.borrow().len()), 3);
        assert_eq!(rig.told(|m| m.dirty.get()) as usize, PRESETS.len() + 1);
    }
}

#[test]
fn ports_and_pages_are_complete() {
    let entry = load(&library());
    let mut rig = Rig::new(&entry, None);
    let handle = rig.instance.plugin_handle();
    let audio = handle.get_extension::<PluginAudioPorts>().unwrap();
    assert_eq!(
        (audio.count(&handle, true), audio.count(&handle, false)),
        (0, 1)
    );
    let mut buffer = AudioPortInfoBuffer::new();
    assert_eq!(
        audio
            .get(&handle, 0, false, &mut buffer)
            .unwrap()
            .channel_count,
        2
    );
    let notes = handle.get_extension::<PluginNotePorts>().unwrap();
    assert_eq!(
        (notes.count(&handle, true), notes.count(&handle, false)),
        (0, 1)
    );
    let mut buffer = NotePortInfoBuffer::new();
    let port = notes.get(&handle, 0, false, &mut buffer).unwrap();
    assert_eq!(
        port.supported_dialects,
        NoteDialects::CLAP | NoteDialects::MIDI
    );
    let pages = handle.get_extension::<PluginRemoteControls>().unwrap();
    let mut on_pages = std::collections::BTreeSet::new();
    for i in 0..pages.count(&handle) {
        let mut buffer = RemoteControlsPageBuffer::new();
        let page = pages.get(&handle, i, &mut buffer).unwrap();
        on_pages.extend(page.param_ids.iter().flatten().map(|id| id.get()));
    }
    assert_eq!(on_pages, (0..PARAMS).map(param_id).collect());
    assert_eq!(pages.count(&handle) as usize, 1 + 4 * LANES);
    let mut buffer = RemoteControlsPageBuffer::new();
    assert!(
        pages
            .get(&handle, 1 + 4 * LANES as u32, &mut buffer)
            .is_none()
    );
}
