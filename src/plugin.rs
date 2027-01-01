// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! The CLAP plugin: what a host sees of the [`Player`].
//!
//! The process function takes no memory, takes no lock and calls nothing but the host's own list of
//! events. The two threads share the parameters as atomic numbers.

use crate::params::{GLOBAL_PARAMS, Global, LANE_PARAMS, Lane, PARAMS, Param, Unit, Values, param};
use crate::patch::{MAX_PATCH_BYTES, PRESETS, Patch};
use crate::sequencer::{Loop, NoteEvent, Transport};
use crate::{LANES, Player, Result, SequencerError, lane_text, param_id, param_index};
use clack_extensions::audio_ports::{
    AudioPortFlags, AudioPortInfo, AudioPortInfoWriter, AudioPortType, PluginAudioPorts,
    PluginAudioPortsImpl,
};
use clack_extensions::log::{HostLog, LogSeverity};
use clack_extensions::note_ports::{
    HostNotePorts, NoteDialect, NoteDialects, NotePortInfo, NotePortInfoWriter, PluginNotePorts,
    PluginNotePortsImpl,
};
use clack_extensions::params::{
    HostParams, ParamDisplayWriter, ParamInfo, ParamInfoFlags, ParamInfoWriter, ParamRescanFlags,
    PluginAudioProcessorParams, PluginMainThreadParams, PluginParams,
};
use clack_extensions::preset_discovery::prelude::*;
use clack_extensions::remote_controls::{
    PluginRemoteControls, PluginRemoteControlsImpl, RemoteControlsPage, RemoteControlsPageWriter,
};
use clack_extensions::state::{HostState, PluginState, PluginStateImpl};
use clack_plugin::entry::prelude::*;
use clack_plugin::events::Match;
use clack_plugin::events::event_types::{
    MidiEvent, NoteExpressionEvent, NoteExpressionType, NoteOffEvent, NoteOnEvent, ParamValueEvent,
    TransportEvent, TransportFlags,
};
use clack_plugin::events::spaces::CoreEventSpace;
use clack_plugin::plugin::features;
use clack_plugin::prelude::*;
use clack_plugin::stream::{InputStream, OutputStream};
use std::cell::RefCell;
use std::ffi::{CStr, CString};
use std::fmt::Write as _;
use std::io::{Read, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

/// The plugin's id. Hosts save it in their projects, so it never changes.
pub const PLUGIN_ID: &str = "io.github.chethandvg.rhythm-sequencer";
const PLUGIN_ID_C: &CStr = c"io.github.chethandvg.rhythm-sequencer";
/// The folder beside the plugin file where a user's own preset files are found.
pub const PRESET_FOLDER: &str = "Rhythm Sequencer Presets";
/// The tempo where no host has told one.
const TEMPO: f64 = 120.0;
const REPOSITORY: &str = "https://github.com/chethandvg/rhythm-sequencer-clap";

/// The plugin, for clack.
pub struct RhythmSequencer;

impl Plugin for RhythmSequencer {
    type AudioProcessor<'a> = Processor<'a>;
    type Shared<'a> = Shared;
    type MainThread<'a> = Main<'a>;

    fn declare_extensions(builder: &mut PluginExtensions<Self>, _: Option<&Shared>) {
        builder
            .register::<PluginAudioPorts>()
            .register::<PluginNotePorts>()
            .register::<PluginParams>()
            .register::<PluginPresetLoad>()
            .register::<PluginRemoteControls>()
            .register::<PluginState>();
    }
}

/// What both threads see.
pub struct Shared {
    /// The parameters, as the bits of their numbers, and whether the host set them since the last state
    /// was loaded.
    values: [(AtomicU64, AtomicBool); PARAMS],
    /// Counts the times that the main thread changed the parameters.
    version: AtomicU32,
    /// The last tempo, for the texts.
    tempo: AtomicU64,
    /// Whether the host takes only MIDI notes.
    only_midi: AtomicBool,
}

impl PluginShared<'_> for Shared {}

impl Shared {
    fn new() -> Self {
        let new = Self {
            values: std::array::from_fn(|_| Default::default()),
            version: AtomicU32::new(0),
            tempo: AtomicU64::new(TEMPO.to_bits()),
            only_midi: AtomicBool::new(false),
        };
        new.replace(&Values::default());
        new
    }

    fn get(&self, index: usize) -> f64 {
        f64::from_bits(self.values[index].0.load(Ordering::Relaxed))
    }

    fn put(&self, index: usize, value: f64, chosen: bool) {
        self.values[index]
            .0
            .store(value.to_bits(), Ordering::Relaxed);
        self.values[index].1.store(chosen, Ordering::Relaxed);
    }

    fn values(&self) -> Values {
        Values::restore(
            std::array::from_fn(|i| self.get(i)),
            std::array::from_fn(|i| self.values[i].1.load(Ordering::Relaxed)),
        )
    }

    /// Takes over new values from the main thread.
    fn replace(&self, values: &Values) {
        for i in 0..PARAMS {
            self.put(i, values.get(i), values.is_chosen(i));
        }
        self.version.fetch_add(1, Ordering::Release);
    }

    fn tempo(&self) -> f64 {
        f64::from_bits(self.tempo.load(Ordering::Relaxed))
    }
}

/// The parameter and the value of an event that sets one.
fn param_event(event: &UnknownEvent) -> Option<(usize, f64)> {
    match event.as_core_event()? {
        CoreEventSpace::ParamValue(e) => Some((param_index(e.param_id()?.get())?, e.value())),
        _ => None,
    }
}

/// The main thread's part: parameters, states and presets.
pub struct Main<'a> {
    host: HostMainThreadHandle<'a>,
    shared: &'a Shared,
    /// The last state that was loaded, for what this version does not know in it.
    patch: RefCell<Patch>,
    /// The player of the last activation, with the notes it left sounding, and whether they went out
    /// as MIDI.
    last: RefCell<Option<(Player, bool)>>,
}

impl<'a> PluginMainThread<'a, Shared> for Main<'a> {}

impl<'a> Main<'a> {
    fn new(host: HostMainThreadHandle<'a>, shared: &'a Shared) -> Self {
        if let Some(ports) = host.shared().get_extension::<HostNotePorts>() {
            let takes = ports.supported_dialects(&host);
            shared.only_midi.store(
                takes.supports(NoteDialect::Midi) && !takes.supports(NoteDialect::Clap),
                Ordering::Relaxed,
            );
        }
        Self {
            host,
            shared,
            patch: RefCell::default(),
            last: RefCell::default(),
        }
    }

    /// Takes over a state or a preset and tells the host, also what in it is unknown here.
    fn take(&self, patch: Patch, values: &Values) {
        self.shared.replace(values);
        if let (Some(log), Some(left_out)) = (
            self.host.shared().get_extension::<HostLog>(),
            left_out(&patch),
        ) {
            let message = CString::new(left_out).unwrap_or_default();
            log.log(&self.host.shared(), LogSeverity::Warning, &message);
        }
        *self.patch.borrow_mut() = patch;
        if let Some(params) = self.host.shared().get_extension::<HostParams>() {
            params.rescan(
                &self.host,
                ParamRescanFlags::VALUES | ParamRescanFlags::TEXT,
            );
        }
    }

    fn load_preset(&self, location: Location, key: Option<&CStr>) -> Result<()> {
        let patch = match location {
            Location::Plugin => {
                let key = key.ok_or_else(|| SequencerError::new("preset", "needs a name"))?;
                Patch::preset(&key.to_string_lossy())?
            }
            Location::File { path } => read_preset(path)?,
        };
        let values = patch.over(&self.shared.values());
        self.take(patch, &values);
        Ok(())
    }
}

/// The names in a file that this version does not know or whose value it cannot take, as a sentence.
fn left_out(patch: &Patch) -> Option<String> {
    const MOST: usize = 12;
    // A name can be anything: only what fits into a line of a log.
    let short = |name: &str| name.chars().filter(|c| !c.is_control()).take(60).collect();
    let mut names: Vec<String> = patch.unknown().take(MOST + 1).map(short).collect();
    if names.len() > MOST {
        names[MOST] = "and more".to_owned();
    }
    (!names.is_empty()).then(|| {
        format!(
            "Unknown here, left out or moved into range: {}.",
            names.join(", ")
        )
    })
}

/// Reads a user's preset file.
fn read_preset(path: &CStr) -> Result<Patch> {
    let path = path.to_string_lossy();
    let wrong = |why: &dyn std::fmt::Display| {
        SequencerError::new("preset file", format_args!("{path}: {why}"))
    };
    let mut text = String::new();
    std::fs::File::open(&*path)
        .and_then(|file| {
            file.take(MAX_PATCH_BYTES as u64 + 1)
                .read_to_string(&mut text)
        })
        .map_err(|e| wrong(&e))?;
    Patch::from_json(&text).map_err(|e| wrong(&e))
}

impl PluginStateImpl for Main<'_> {
    fn save(&self, output: &mut OutputStream) -> std::result::Result<(), PluginError> {
        let state = self.patch.borrow().as_state(self.shared.values());
        Ok(output.write_all(state.to_json().as_bytes())?)
    }

    fn load(&self, input: &mut InputStream) -> std::result::Result<(), PluginError> {
        let mut text = String::new();
        input
            .take(MAX_PATCH_BYTES as u64 + 1)
            .read_to_string(&mut text)?;
        let patch = Patch::from_json(&text)?;
        let values = patch.values.clone();
        self.take(patch, &values);
        Ok(())
    }
}

impl PluginPresetLoadImpl for Main<'_> {
    fn load_from_location(
        &self,
        location: Location,
        load_key: Option<&CStr>,
    ) -> std::result::Result<(), PluginError> {
        let host = self.host.shared().get_extension::<HostPresetLoad>();
        match self.load_preset(location, load_key) {
            Ok(()) => {
                if let Some(state) = self.host.shared().get_extension::<HostState>() {
                    state.mark_dirty(&self.host);
                }
                if let Some(host) = host {
                    host.loaded(&self.host, location, load_key);
                }
                Ok(())
            }
            Err(e) => {
                let message = CString::new(e.to_string()).unwrap_or_default();
                if let Some(host) = host {
                    host.on_error(&self.host, location, load_key, 0, Some(&message));
                }
                Err(e.into())
            }
        }
    }
}

/// Whether a host may add to a parameter: bypass and the kind of notes are the user's alone.
fn is_modulatable(index: usize) -> bool {
    index != Global::Bypass.index() && index != Global::Dialect.index()
}

/// The value of parameter `index` in `values`; what a lane plays is worked out for the tempo `bpm`.
fn value(values: &Values, index: usize, bpm: f64) -> f64 {
    match param(index) {
        (p, Some(lane)) if p.unit == Unit::Plays => lane_text(&values.lane(lane), bpm).0,
        _ => values.get(index),
    }
}

/// The name of a parameter in a host's list: "Lane 1: Rhythm".
fn full_name(param: &Param, lane: Option<usize>) -> String {
    match lane {
        Some(lane) => format!("Lane {}: {}", lane + 1, param.name),
        None => param.name.to_owned(),
    }
}

impl PluginMainThreadParams for Main<'_> {
    fn count(&self) -> u32 {
        PARAMS as u32
    }

    fn get_info(&self, index: u32, info: &mut ParamInfoWriter) {
        let index = index as usize;
        if index >= PARAMS {
            return;
        }
        let (param, lane) = param(index);
        let mut flags = match param.unit {
            Unit::Plays => ParamInfoFlags::IS_READONLY,
            _ if index == Global::Bypass.index() => {
                ParamInfoFlags::IS_AUTOMATABLE | ParamInfoFlags::IS_BYPASS
            }
            _ if !is_modulatable(index) => ParamInfoFlags::IS_AUTOMATABLE,
            _ => ParamInfoFlags::IS_AUTOMATABLE | ParamInfoFlags::IS_MODULATABLE,
        };
        if param.is_stepped() {
            flags |= ParamInfoFlags::IS_STEPPED;
        }
        if matches!(param.unit, Unit::Choice(_) | Unit::Rhythm) {
            flags |= ParamInfoFlags::IS_ENUM;
        }
        info.set(&ParamInfo {
            id: ClapId::new(param_id(index)),
            flags,
            cookie: Default::default(),
            name: full_name(param, lane).as_bytes(),
            module: lane
                .map_or_else(String::new, |l| format!("Lane {}", l + 1))
                .as_bytes(),
            min_value: param.min,
            max_value: param.max,
            default_value: value(&Values::default(), index, TEMPO),
        });
    }

    fn get_value(&self, id: ClapId) -> Option<f64> {
        let index = param_index(id.get())?;
        Some(value(&self.shared.values(), index, self.shared.tempo()))
    }

    fn value_to_text(
        &self,
        id: ClapId,
        value: f64,
        writer: &mut ParamDisplayWriter,
    ) -> std::fmt::Result {
        let index = param_index(id.get()).ok_or(std::fmt::Error)?;
        let text = self.shared.values().text(index, value, self.shared.tempo());
        writer.write_str(&text)
    }

    fn text_to_value(&self, id: ClapId, text: &CStr) -> Option<f64> {
        let (param, _) = param(param_index(id.get())?);
        param
            .read(text.to_str().ok()?)
            .and_then(|v| param.accept(v))
    }

    fn flush(&self, input: &InputEvents, _output: &mut OutputEvents) {
        let mut values = self.shared.values();
        let mut changed = false;
        for (index, value) in input.iter().filter_map(param_event) {
            changed |= values.set(index, value);
        }
        if changed {
            self.shared.replace(&values);
        }
    }
}

impl PluginRemoteControlsImpl for Main<'_> {
    fn count(&self) -> u32 {
        (1 + LANES * LANE_PARAMS.len().div_ceil(8)) as u32
    }

    /// Page 0 holds the plugin's own parameters, then come four pages for each lane.
    fn get(&self, index: u32, writer: &mut RemoteControlsPageWriter) {
        let pages = LANE_PARAMS.len().div_ceil(8);
        let place = index as usize;
        if place > LANES * pages {
            return;
        }
        let (section, name, first, count) = match place.checked_sub(1) {
            None => (
                "All lanes".to_owned(),
                "Key, tuning, sound",
                0,
                GLOBAL_PARAMS.len(),
            ),
            Some(i) => {
                let (lane, page) = (i / pages, i % pages);
                (
                    format!("Lane {}", lane + 1),
                    ["Rhythm", "Pattern", "Notes", "Output"][page],
                    Lane::On.index(lane) + 8 * page,
                    (LANE_PARAMS.len() - 8 * page).min(8),
                )
            }
        };
        let page_name = if place == 0 {
            name.to_owned()
        } else {
            format!("{section}: {name}")
        };
        writer.set(&RemoteControlsPage {
            section_name: section.as_bytes(),
            page_id: ClapId::new(index),
            page_name: page_name.as_bytes(),
            param_ids: std::array::from_fn(|i| {
                (i < count).then(|| ClapId::new(param_id(first + i)))
            }),
            is_for_preset: false,
        });
    }
}

impl PluginAudioPortsImpl for Main<'_> {
    fn count(&self, is_input: bool) -> u32 {
        u32::from(!is_input)
    }

    fn get(&self, index: u32, is_input: bool, writer: &mut AudioPortInfoWriter) {
        if index == 0 && !is_input {
            writer.set(&AudioPortInfo {
                id: ClapId::new(0),
                name: b"Built-in sound",
                channel_count: 2,
                flags: AudioPortFlags::IS_MAIN,
                port_type: Some(AudioPortType::STEREO),
                in_place_pair: None,
            });
        }
    }
}

impl PluginNotePortsImpl for Main<'_> {
    fn count(&self, is_input: bool) -> u32 {
        u32::from(!is_input)
    }

    fn get(&self, index: u32, is_input: bool, writer: &mut NotePortInfoWriter) {
        if index == 0 && !is_input {
            writer.set(&NotePortInfo {
                id: ClapId::new(0),
                name: b"Notes",
                supported_dialects: NoteDialects::CLAP | NoteDialects::MIDI,
                preferred_dialect: Some(NoteDialect::Clap),
            });
        }
    }
}

/// The audio thread's part.
pub struct Processor<'a> {
    shared: &'a Shared,
    player: Player,
    /// The version of the shared parameters that the player has.
    version: u32,
    /// Whether notes go out as MIDI.
    midi: bool,
    /// What the host was last told that each lane plays.
    told: [f64; LANES],
}

/// Hands a note to the host.
fn send(output: &mut OutputEvents, midi: bool, note: &NoteEvent) {
    let (at, channel, key) = (note.offset, note.channel, note.key);
    // A full list is the host's trouble: there is nobody else to tell.
    if midi {
        let velocity = (note.velocity * 127.0).round().clamp(1.0, 127.0) as u8;
        let data = if note.on {
            [0x90 | channel, key, velocity]
        } else {
            [0x80 | channel, key, 64]
        };
        let _ = output.try_push(MidiEvent::new(at, 0, data));
        return;
    }
    let who = Pckn {
        port_index: Match::Specific(0),
        channel: Match::Specific(channel.into()),
        key: Match::Specific(key.into()),
        note_id: Match::Specific(note.id),
    };
    if note.on {
        let _ = output.try_push(NoteOnEvent::new(at, who, note.velocity));
        if note.detune != 0.0 {
            let tuning = NoteExpressionType::Tuning;
            let _ = output.try_push(NoteExpressionEvent::new(at, who, tuning, note.detune));
        }
    } else {
        let _ = output.try_push(NoteOffEvent::new(at, who, 0.5));
    }
}

/// The host's transport in this crate's terms.
fn transport(t: &TransportEvent) -> Transport {
    let has = |flag| t.flags.contains(flag);
    let beats = has(TransportFlags::HAS_BEATS_TIMELINE);
    let seconds = has(TransportFlags::HAS_SECONDS_TIMELINE);
    Transport {
        playing: has(TransportFlags::IS_PLAYING),
        tempo: if has(TransportFlags::HAS_TEMPO) {
            t.tempo
        } else {
            0.0
        },
        tempo_change: if has(TransportFlags::HAS_TEMPO) {
            t.tempo_inc
        } else {
            0.0
        },
        beats: beats.then(|| t.song_pos_beats.to_float()),
        seconds: seconds.then(|| t.song_pos_seconds.to_float()),
        looped: (beats && has(TransportFlags::IS_LOOP_ACTIVE)).then(|| Loop {
            beats: (t.loop_start_beats.to_float(), t.loop_end_beats.to_float()),
            seconds: seconds.then(|| {
                (
                    t.loop_start_seconds.to_float(),
                    t.loop_end_seconds.to_float(),
                )
            }),
        }),
    }
}

impl Processor<'_> {
    /// Takes over what the main thread changed.
    fn pull(&mut self, at: u32, output: &mut OutputEvents) {
        let version = self.shared.version.load(Ordering::Acquire);
        if version != self.version {
            self.version = version;
            for i in 0..PARAMS {
                self.set(i, self.shared.get(i), at, output);
            }
        }
    }

    fn set(&mut self, index: usize, value: f64, at: u32, output: &mut OutputEvents) {
        self.player.set(index, value);
        if index == Global::Dialect.index() {
            let midi = match self.player.sequencer().value(index) as u32 {
                0 => self.shared.only_midi.load(Ordering::Relaxed),
                kind => kind == 2,
            };
            if midi != self.midi {
                // A note ends in the language it began in.
                let old = self.midi;
                self.player.end_all(at, &mut |note| send(output, old, note));
                self.midi = midi;
            }
        }
    }

    /// Follows an event of the host.
    fn hear(&mut self, event: &UnknownEvent, at: u32, output: &mut OutputEvents) {
        match event.as_core_event() {
            Some(CoreEventSpace::ParamValue(e)) => {
                let index = e.param_id().and_then(|id| param_index(id.get()));
                if let Some(index) = index {
                    self.set(index, e.value(), at, output);
                    // NaN and infinity changed nothing.
                    if e.value().is_finite() {
                        let value = self.player.sequencer().values().get(index);
                        self.shared.put(index, value, true);
                    }
                }
            }
            Some(CoreEventSpace::ParamMod(e)) => {
                let index = e.param_id().and_then(|id| param_index(id.get()));
                if let Some(index) = index.filter(|&i| is_modulatable(i)) {
                    self.player.modulate(index, e.amount());
                }
            }
            Some(CoreEventSpace::Transport(t)) => self.player.transport(&transport(t)),
            _ => {}
        }
    }

    /// Tells the host what the lanes play when it changed, so that it asks for the text again.
    fn tell(&mut self, changed: u8, at: u32, output: &mut OutputEvents) {
        let sequencer = self.player.sequencer();
        self.shared
            .tempo
            .store(sequencer.tempo().to_bits(), Ordering::Relaxed);
        for (lane, told) in self.told.iter_mut().enumerate() {
            let plays = sequencer.plays(lane);
            if changed & 1 << lane != 0 || plays != *told {
                *told = plays;
                let id = ClapId::new(param_id(Lane::Plays.index(lane)));
                let _ = output.try_push(ParamValueEvent::new(at, id, Pckn::match_all(), plays));
            }
        }
    }
}

impl<'a> PluginAudioProcessor<'a, Shared, Main<'a>> for Processor<'a> {
    fn activate(
        _host: HostAudioProcessorHandle<'a>,
        main: &Main<'a>,
        shared: &'a Shared,
        config: PluginAudioConfiguration,
    ) -> std::result::Result<Self, PluginError> {
        let mut player = Player::new(config.sample_rate)?;
        player.set_all(&shared.values());
        let mut midi = shared.only_midi.load(Ordering::Relaxed);
        if let Some((mut last, was_midi)) = main.last.take() {
            player.take_over(&mut last);
            midi = was_midi;
        }
        Ok(Self {
            shared,
            player,
            version: 0,
            midi,
            told: [f64::NAN; LANES],
        })
    }

    fn deactivate(self, main: &Main<'a>) {
        *main.last.borrow_mut() = Some((self.player, self.midi));
    }

    fn process(
        &mut self,
        process: Process,
        mut audio: Audio,
        events: Events,
    ) -> std::result::Result<ProcessStatus, PluginError> {
        let frames = audio.frames_count();
        let output = events.output;
        self.pull(0, output);
        // A host without a transport runs freely: the plugin plays on its own time.
        let free = Transport {
            playing: true,
            tempo: TEMPO,
            ..Transport::default()
        };
        self.player
            .transport(&process.transport.map_or(free, transport));

        let mut port = audio.output_port(0);
        let mut channels = port
            .as_mut()
            .and_then(|p| p.channels().ok())
            .and_then(|c| c.into_f32());
        let mut pair = channels
            .as_mut()
            .filter(|c| c.channel_count() >= 2)
            .map(|c| c.split_at_mut(1));
        let mut sound = pair
            .as_mut()
            .and_then(|(l, r)| Some((l.channel_mut(0)?, r.channel_mut(0)?)));

        let (mut done, mut changed) = (0, 0);
        let mut run = |this: &mut Self, to: u32, output: &mut OutputEvents| {
            changed |= this.player.update();
            let (from, midi) = (done, this.midi);
            done = to.clamp(from, frames);
            let part = sound.as_mut().map(|(l, r)| {
                (
                    &mut l[from as usize..done as usize],
                    &mut r[from as usize..done as usize],
                )
            });
            this.player.run(from, done - from, part, &mut |note| {
                send(output, midi, note)
            });
            done
        };
        for event in events.input {
            let at = run(self, event.header().time(), output);
            self.hear(event, at, output);
        }
        run(self, frames, output);
        self.tell(changed, frames.saturating_sub(1), output);
        Ok(ProcessStatus::Continue)
    }

    fn reset(&mut self) {
        self.player.reset();
    }
}

impl PluginAudioProcessorParams for Processor<'_> {
    fn flush(&mut self, input: &InputEvents, output: &mut OutputEvents) {
        self.pull(0, output);
        for event in input {
            self.hear(event, 0, output);
        }
        let changed = self.player.update();
        self.tell(changed, 0, output);
    }
}

/// The library's entry: the plugin and the list of its presets.
pub struct SequencerEntry {
    plugins: PluginFactoryWrapper<Plugins>,
    presets: PresetDiscoveryFactoryWrapper<PresetProviders>,
}

impl Entry for SequencerEntry {
    fn new(path: Option<&CStr>) -> std::result::Result<Self, EntryLoadError> {
        let beside = path
            .map(|p| PathBuf::from(&*p.to_string_lossy()))
            .and_then(|p| Some(p.parent()?.join(PRESET_FOLDER)))
            .filter(|p| p.is_dir());
        Ok(Self {
            plugins: PluginFactoryWrapper::new(Plugins(
                PluginDescriptor::new(PLUGIN_ID, "Rhythm Sequencer")
                    .with_vendor("Frequencies of Life")
                    .with_url(REPOSITORY)
                    .with_manual_url(&format!("{REPOSITORY}#readme"))
                    .with_support_url(&format!("{REPOSITORY}/issues"))
                    .with_version(env!("CARGO_PKG_VERSION"))
                    .with_description(
                        "Plays measured biological rhythms as notes, on up to eight lanes",
                    )
                    .with_features([
                        features::NOTE_EFFECT,
                        features::INSTRUMENT,
                        features::STEREO,
                    ]),
            )),
            presets: PresetDiscoveryFactoryWrapper::new(PresetProviders {
                descriptor: ProviderDescriptor::new(
                    // The plugin's own id: a report says that REAPER makes no provider with another one.
                    PLUGIN_ID,
                    "Rhythm Sequencer presets",
                )
                .with_vendor("Frequencies of Life"),
                beside,
            }),
        })
    }

    fn declare_factories<'a>(&'a self, builder: &mut EntryFactories<'a>) {
        builder
            .register_factory(&self.plugins)
            .register_factory(&self.presets);
    }
}

struct Plugins(PluginDescriptor);

impl PluginFactoryImpl for Plugins {
    fn plugin_count(&self) -> u32 {
        1
    }

    fn plugin_descriptor(&self, index: u32) -> Option<&PluginDescriptor> {
        (index == 0).then_some(&self.0)
    }

    fn create_plugin<'a>(&'a self, host: HostInfo<'a>, id: &CStr) -> Option<PluginInstance<'a>> {
        (id == PLUGIN_ID_C).then(|| {
            PluginInstance::new::<RhythmSequencer>(
                host,
                &self.0,
                |_| Ok(Shared::new()),
                |host, shared| Ok(Main::new(host, shared)),
            )
        })
    }
}

struct PresetProviders {
    descriptor: ProviderDescriptor,
    /// The user's folder, if there is one.
    beside: Option<PathBuf>,
}

impl PresetDiscoveryFactoryImpl for PresetProviders {
    fn provider_count(&self) -> u32 {
        1
    }

    fn provider_descriptor(&self, index: u32) -> Option<&ProviderDescriptor> {
        (index == 0).then_some(&self.descriptor)
    }

    fn create_provider<'a>(
        &'a self,
        host: IndexerInfo<'a>,
        id: &CStr,
    ) -> Option<ProviderInstance<'a>> {
        (Some(id) == self.descriptor.id()).then(|| {
            ProviderInstance::new(host, &self.descriptor, |mut indexer| {
                indexer.declare_location(LocationInfo {
                    name: c"Built in",
                    flags: Flags::IS_FACTORY_CONTENT,
                    location: Location::Plugin,
                })?;
                if let Some(folder) = self.beside.as_deref().and_then(Path::to_str) {
                    let folder = CString::new(folder)?;
                    indexer.declare_filetype(FileType {
                        name: c"Rhythm Sequencer preset",
                        description: None,
                        file_extension: Some(c"json"),
                    })?;
                    indexer.declare_location(LocationInfo {
                        name: c"Your presets",
                        flags: Flags::IS_USER_CONTENT,
                        location: Location::File { path: &folder },
                    })?;
                }
                Ok(PresetProvider)
            })
        })
    }
}

struct PresetProvider;

/// Describes one preset to the host.
fn describe(
    receiver: &mut MetadataReceiver,
    patch: &Patch,
    fallback: &str,
    key: Option<&str>,
) -> std::result::Result<(), PluginError> {
    let name = CString::new(patch.name.as_deref().unwrap_or(fallback))?;
    let key = key.map(CString::new).transpose()?;
    receiver
        .begin_preset(Some(&name), key.as_deref())?
        .add_plugin_id(UniversalPluginId::clap(PLUGIN_ID_C));
    if key.is_some() {
        receiver.add_creator(c"Chethan Dandebala Venkatarama");
    }
    // The text, how it is meant to be heard, and what in it is unknown here.
    let made_for = patch.made_for().map(|m| format!("Made for {m}."));
    let about: Vec<String> = [patch.about.clone(), made_for, left_out(patch)]
        .into_iter()
        .flatten()
        .collect();
    if !about.is_empty() {
        receiver.set_description(&CString::new(about.join(" "))?);
    }
    if let Some(source) = &patch.source {
        receiver.add_extra_info(c"source", &CString::new(source.as_str())?);
    }
    Ok(())
}

impl ProviderImpl<'_> for PresetProvider {
    fn get_metadata(
        &mut self,
        location: Location,
        receiver: &mut MetadataReceiver,
    ) -> std::result::Result<(), PluginError> {
        match location {
            Location::Plugin => {
                for (id, text) in PRESETS {
                    describe(receiver, &Patch::from_json(text)?, id, Some(id))?;
                }
                Ok(())
            }
            Location::File { path } => {
                let patch = read_preset(path)?;
                let path = path.to_string_lossy();
                let stem = Path::new(&*path).file_stem().unwrap_or_default();
                describe(receiver, &patch, &stem.to_string_lossy(), None)
            }
        }
    }
}

clack_export_entry!(SequencerEntry);
