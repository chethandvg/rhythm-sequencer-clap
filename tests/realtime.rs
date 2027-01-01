// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! The process function takes no memory: this program's allocator counts what it is asked for.
//! The plugin runs inside this program, not from its library, because a library has an allocator of
//! its own.

#[path = "common/mod.rs"]
mod common;
#[path = "common/rig.rs"]
mod rig;

use clack_extensions::state::PluginState;
use clack_host::events::Pckn;
use clack_host::events::event_types::{
    MidiEvent, NoteOffEvent, NoteOnEvent, ParamModEvent, ParamValueEvent,
};
use clack_host::events::io::EventBuffer;
use clack_host::prelude::*;
use common::{below, is_free, random_value};
use rhythm_sequencer_clap::plugin::SequencerEntry;
use rhythm_sequencer_clap::{Global, LANES, Lane, PARAMS, Patch, Values, param_id};
use rig::{Rig, at, song};
use signal_core::SplitMix64;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

thread_local! {
    /// Calls to the allocator on this thread, and whether they are being counted.
    static CALLS: Cell<(u64, bool)> = const { Cell::new((0, false)) };
}

fn count() {
    CALLS.with(|c| {
        let (n, on) = c.get();
        c.set((n + u64::from(on), on));
    });
}

#[allow(unsafe_code)]
// SAFETY: every call goes on to the system's allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count();
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(ptr, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn counted(run: impl FnOnce()) -> u64 {
    CALLS.with(|c| c.set((0, true)));
    run();
    let (n, _) = CALLS.with(Cell::get);
    CALLS.with(|c| c.set((n, false)));
    n
}

#[test]
fn processing_takes_no_memory() {
    assert!(counted(|| drop(vec![1u8; 10])) == 2, "the counting works");

    let entry = PluginEntry::load_from_clack::<SequencerEntry>(c"").unwrap();
    let mut rig = Rig::new(&entry, None);
    let mut rng = SplitMix64::new(11);
    // Eight lanes, all of them audible, with the built-in sound.
    let mut values = Values::default();
    for lane in 0..LANES {
        for (p, x) in [
            (Lane::On, 1.0),
            (Lane::Split, 4.0),
            (Lane::Steps, 16.0),
            (Lane::Onsets, 11.0),
        ] {
            values.set(p.index(lane), x);
        }
        values.set(Lane::Key.index(lane), 40.0 + 5.0 * lane as f64);
        values.set(Lane::Rhythm.index(lane), 1.0 + lane as f64);
    }
    let state = Patch::new(values).to_json();

    let (mut now, mut notes, mut calls) = (0.0, 0, 0);
    let mut input = EventBuffer::with_capacity(4096);
    let mut heard = 0f32;
    let (mut sounding, mut bypassed) = (0, 0);
    for block in 0..3000 {
        if block % 500 == 0 {
            // A new state from the main thread while the audio runs.
            let handle = rig.instance.plugin_handle();
            let extension = handle.get_extension::<PluginState>().unwrap();
            extension.load(&handle, &mut state.as_bytes()).unwrap();
        }
        input.clear();
        let frames = 1 + below(&mut rng, 1024);
        let mut times: Vec<u32> = (0..below(&mut rng, 6))
            .map(|_| below(&mut rng, frames))
            .collect();
        times.sort_unstable();
        for time in times {
            let index = below(&mut rng, PARAMS as u32) as usize;
            // Bypass and the kind of notes have their turns below.
            if !is_free(index)
                || index == Global::Bypass.index()
                || index == Global::Dialect.index()
            {
                input.push(&at(song(now + f64::from(time), 120.0), time));
                continue;
            }
            let (id, x) = (ClapId::new(param_id(index)), random_value(&mut rng, index));
            if below(&mut rng, 2) == 0 {
                input.push(&ParamValueEvent::new(time, id, Pckn::match_all(), x));
            } else {
                input.push(&ParamModEvent::new(time, id, Pckn::match_all(), 0.1 * x));
            }
        }
        // Sound, kind of notes and bypass go round, so that each is on for a while.
        let sound = ParamValueEvent::new(
            0,
            ClapId::new(param_id(Global::Sound.index())),
            Pckn::match_all(),
            f64::from(1 + block / 100 % 2),
        );
        input.insert(&sound, 0);
        if block % 150 == 0 {
            let id = ClapId::new(param_id(Global::Dialect.index()));
            let kind = f64::from(1 + block / 150 % 2);
            input.insert(&ParamValueEvent::new(0, id, Pckn::match_all(), kind), 0);
        }
        // Bypass goes on inside a block while notes sound, and off again five blocks later.
        if block % 50 == 45 || block % 50 == 0 {
            let id = ClapId::new(param_id(Global::Bypass.index()));
            let on = f64::from(u8::from(block % 50 == 45));
            let time = frames - 1;
            input.push(&ParamValueEvent::new(time, id, Pckn::match_all(), on));
            bypassed += u32::from(on == 1.0 && sounding > 0);
        }
        if block % 40 == 0 {
            now = rng.uniform(0.0, 300.0) * rig::RATE; // a seek
        }
        let mut transport = song(now, 90.0 + f64::from(block % 7));
        transport.tempo_inc = f64::from(block % 3) * 1e-5;
        if block % 5 == 0 {
            transport.flags |= clack_host::events::event_types::TransportFlags::IS_LOOP_ACTIVE;
            transport.loop_start_beats = transport.song_pos_beats;
            transport.loop_start_seconds = transport.song_pos_seconds;
            transport.loop_end_beats = (transport.song_pos_beats.to_float() + 0.01).into();
            transport.loop_end_seconds = (transport.song_pos_seconds.to_float() + 0.0066).into();
        }
        calls += counted(|| rig.block(frames as usize, &input, Some(&transport)));
        now += f64::from(frames);
        notes += rig.output.len();
        for event in rig.output.iter() {
            let midi = event.as_event::<MidiEvent>().map(|m| m.data()[0] & 0xF0);
            if event.as_event::<NoteOnEvent>().is_some() || midi == Some(0x90) {
                sounding += 1;
            } else if event.as_event::<NoteOffEvent>().is_some() || midi == Some(0x80) {
                sounding -= 1;
            }
        }
        if (45..50).contains(&(block % 50)) {
            assert_eq!(sounding, 0, "a note goes on through bypass");
        }
        heard = rig.left[..frames as usize]
            .iter()
            .fold(heard, |m, x| m.max(x.abs()));
    }
    assert!(notes > 5000, "only {notes} events");
    assert!(bypassed > 20, "only {bypassed} times bypass cut notes off");
    assert!(
        heard > 0.05 && heard < 1.0,
        "the built-in sound was on: {heard}"
    );
    assert_eq!(calls, 0, "calls to the allocator in 3000 blocks");
}
