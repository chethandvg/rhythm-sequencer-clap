// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! A small CLAP host for the tests: it runs a song, sends events and listens.
#![allow(dead_code)] // no test file uses all of it

use clack_extensions::log::{HostLog, HostLogImpl, LogSeverity};
use clack_extensions::note_ports::NoteDialects;
use clack_extensions::params::{
    HostParams, HostParamsImplMainThread, HostParamsImplShared, ParamClearFlags, ParamRescanFlags,
};
use clack_extensions::preset_discovery::HostPresetLoadImpl;
use clack_extensions::preset_discovery::prelude::*;
use clack_extensions::state::{HostState, HostStateImpl};
use clack_host::events::event_types::{TransportEvent, TransportFlags};
use clack_host::events::io::EventBuffer;
use clack_host::events::{EventFlags, EventHeader};
use clack_host::prelude::*;
use rhythm_sequencer_clap::plugin::PLUGIN_ID;
use std::cell::{Cell, RefCell};
use std::ffi::{CStr, CString};
use std::sync::Mutex;

pub const RATE: f64 = 48_000.0;

pub struct TestHost;

#[derive(Default)]
pub struct Shared {
    /// What the plugin wrote into the host's log.
    pub log: Mutex<Vec<String>>,
}

impl HostLogImpl for Shared {
    fn log(&self, severity: LogSeverity, message: &str) {
        // No assertion here: a panic inside a call of the plugin would itself be logged, and so on.
        let mut log = self.log.lock().unwrap();
        log.push(match severity {
            LogSeverity::Warning => message.to_owned(),
            _ => format!("{severity}: {message}"),
        });
    }
}

impl SharedHandler<'_> for Shared {
    fn request_restart(&self) {}
    fn request_process(&self) {}
    fn request_callback(&self) {}
}

impl HostParamsImplShared for Shared {
    fn request_flush(&self) {}
}

/// What the plugin told the host on the main thread.
#[derive(Default)]
pub struct MainThread {
    pub dialects: Option<NoteDialects>,
    pub rescans: Cell<u32>,
    pub dirty: Cell<u32>,
    pub loaded: RefCell<Vec<String>>,
    pub errors: RefCell<Vec<String>>,
}

impl MainThreadHandler<'_> for MainThread {}

impl HostParamsImplMainThread for MainThread {
    fn rescan(&self, flags: ParamRescanFlags) {
        assert!(flags.contains(ParamRescanFlags::VALUES));
        self.rescans.set(self.rescans.get() + 1);
    }
    fn clear(&self, _: ClapId, _: ParamClearFlags) {}
}

/// The host's side of the note ports. clack-extensions 0.2.0 has one too, but gives plugins a pointer
/// to a pointer where they expect the functions, and the first call of the plugin crashes.
#[derive(Clone, Copy)]
struct NotePorts;

#[allow(unsafe_code)]
mod note_ports {
    use super::{MainThread, NoteDialects, NotePorts, TestHost};
    use clack_host::extensions::prelude::*;
    use clap_sys::ext::note_ports::{CLAP_EXT_NOTE_PORTS, clap_host_note_ports};
    use std::ffi::CStr;

    // SAFETY: the identifier is that of the struct below.
    unsafe impl Extension for NotePorts {
        const IDENTIFIERS: &[&CStr] = &[CLAP_EXT_NOTE_PORTS];
        type ExtensionSide = HostExtensionSide;
        unsafe fn from_raw(_: RawExtension<Self::ExtensionSide>) -> Self {
            Self
        }
    }

    // SAFETY: the struct is the one CLAP names for this side of this extension.
    unsafe impl ExtensionImplementation<TestHost> for NotePorts {
        const IMPLEMENTATION: RawExtensionImplementation =
            RawExtensionImplementation::new(&clap_host_note_ports {
                supported_dialects: Some(supported_dialects),
                rescan: Some(rescan),
            });
    }

    unsafe extern "C" fn supported_dialects(host: *const clap_host) -> u32 {
        let dialects = |main: &MainThread| {
            main.dialects
                .unwrap_or(NoteDialects::CLAP | NoteDialects::MIDI)
        };
        // SAFETY: the plugin calls it with the host it was given, on the main thread.
        unsafe { HostWrapper::<TestHost>::handle_main_thread(host, |m| Ok(dialects(m).bits())) }
            .unwrap_or(0)
    }

    unsafe extern "C" fn rescan(_: *const clap_host, _: u32) {}
}

impl HostStateImpl for MainThread {
    fn mark_dirty(&self) {
        self.dirty.set(self.dirty.get() + 1);
    }
}

impl HostPresetLoadImpl for MainThread {
    fn on_error(&self, _: Location, _: Option<&CStr>, _: i32, message: Option<&CStr>) {
        let message = message.unwrap_or_default().to_string_lossy().into_owned();
        self.errors.borrow_mut().push(message);
    }
    fn loaded(&self, _: Location, key: Option<&CStr>) {
        let key = key.unwrap_or_default().to_string_lossy().into_owned();
        self.loaded.borrow_mut().push(key);
    }
}

impl HostHandlers for TestHost {
    type Shared<'a> = Shared;
    type MainThread<'a> = MainThread;
    type AudioProcessor<'a> = ();

    fn declare_extensions(builder: &mut HostExtensions<Self>, _: &Shared) {
        builder
            .register::<HostLog>()
            .register::<HostParams>()
            .register::<NotePorts>()
            .register::<HostState>()
            .register::<HostPresetLoad>();
    }
}

/// The transport of a steady song, `samples` after its start.
pub fn song(samples: f64, bpm: f64) -> TransportEvent {
    let seconds = samples / RATE;
    TransportEvent {
        header: EventHeader::new_core(0, EventFlags::empty()),
        flags: TransportFlags::HAS_TEMPO
            | TransportFlags::HAS_BEATS_TIMELINE
            | TransportFlags::HAS_SECONDS_TIMELINE
            | TransportFlags::HAS_TIME_SIGNATURE
            | TransportFlags::IS_PLAYING,
        song_pos_beats: (seconds * bpm / 60.0).into(),
        song_pos_seconds: seconds.into(),
        tempo: bpm,
        tempo_inc: 0.0,
        loop_start_beats: Default::default(),
        loop_end_beats: Default::default(),
        loop_start_seconds: Default::default(),
        loop_end_seconds: Default::default(),
        bar_start: Default::default(),
        bar_number: 0,
        time_signature_numerator: 4,
        time_signature_denominator: 4,
    }
}

pub fn at(mut transport: TransportEvent, time: u32) -> TransportEvent {
    transport.header.set_time(time);
    transport
}

pub fn stopped(mut transport: TransportEvent) -> TransportEvent {
    transport.flags.remove(TransportFlags::IS_PLAYING);
    transport
}

/// One plugin, running.
pub struct Rig {
    pub instance: PluginInstance<TestHost>,
    pub processor: Option<StartedPluginAudioProcessor<TestHost>>,
    pub output: EventBuffer,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    ports: (AudioPorts, AudioPorts),
}

impl Rig {
    pub fn new(entry: &PluginEntry, dialects: Option<NoteDialects>) -> Self {
        let host = HostInfo::new("Test host", "", "", "1").unwrap();
        let instance = PluginInstance::<TestHost>::new(
            |_| Shared::default(),
            |_| MainThread {
                dialects,
                ..MainThread::default()
            },
            entry,
            &CString::new(PLUGIN_ID).unwrap(),
            &host,
        )
        .expect("the plugin starts");
        let mut rig = Self {
            instance,
            processor: None,
            output: EventBuffer::with_capacity(4096),
            left: vec![0.0; 4096],
            right: vec![0.0; 4096],
            ports: (
                AudioPorts::with_capacity(2, 1),
                AudioPorts::with_capacity(2, 1),
            ),
        };
        rig.activate();
        rig
    }

    pub fn activate(&mut self) {
        let config = PluginAudioConfiguration {
            sample_rate: RATE,
            min_frames_count: 1,
            max_frames_count: 4096,
        };
        let stopped = self
            .instance
            .activate(|_, _| (), config)
            .expect("the plugin activates");
        self.processor = Some(stopped.start_processing().expect("processing starts"));
    }

    pub fn deactivate(&mut self) {
        let started = self.processor.take().expect("it is active");
        self.instance.deactivate(started.stop_processing());
    }

    /// Runs one block. What the plugin sent is in `output`, what it sounded in `left` and `right`.
    pub fn block(
        &mut self,
        frames: usize,
        input: &EventBuffer,
        transport: Option<&TransportEvent>,
    ) {
        self.output.clear();
        let (inputs, outputs) = &mut self.ports;
        let no_input = inputs.with_input_buffers(std::iter::empty::<
            AudioPortBuffer<
                std::iter::Empty<InputChannel<f32>>,
                std::iter::Empty<InputChannel<f64>>,
            >,
        >());
        let mut sound = outputs.with_output_buffers([AudioPortBuffer {
            latency: 0,
            channels: AudioPortBufferType::f32_output_only(
                [&mut self.left[..frames], &mut self.right[..frames]].into_iter(),
            ),
        }]);
        self.processor
            .as_mut()
            .expect("it is active")
            .process(
                &no_input,
                &mut sound,
                &input.as_input(),
                &mut self.output.as_output(),
                None,
                transport,
            )
            .expect("the plugin processes");
    }

    /// The warnings that the plugin wrote into the log since the last call. Errors are there too: clack
    /// logs whatever a call of the plugin gives back as one.
    pub fn warnings(&self) -> Vec<String> {
        self.instance
            .access_shared_handler(|shared| std::mem::take(&mut *shared.log.lock().unwrap()))
            .into_iter()
            .filter(|line| !line.starts_with("ERROR"))
            .collect()
    }

    pub fn told<R>(&self, look: impl FnOnce(&MainThread) -> R) -> R {
        self.instance.access_handler(|main| look(main))
    }
}
