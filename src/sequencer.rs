// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Eight lanes of steps, turned into notes at exact samples.
//!
//! Step `k` of a lane stands at a fixed place in the song: `(k + shift)·step`, in beats for a lane
//! locked to the tempo and in seconds for a free one. Everything about it (whether it sounds, its
//! key, its velocity) follows from `k`, the settings and the seed. So the notes are a function of
//! the song position: a loop played twice, a seek and a new start all give the same notes again.
//!
//! Nothing here takes memory after [`Sequencer::new`], takes a lock or calls the system.

use crate::params::{
    GLOBAL_PARAMS, Global, LANE_PARAMS, LANES, Lane, PARAMS, SCALES, Values, param,
};
use crate::plan::{MAX_STEPS_PER_MINUTE, lane_plan, lane_rhythm, steps_in_a_beat};
use crate::{Result, SequencerError};
use biological_harmony::{Scale, Tuning, euclid, swing};
use pitch_math::midi_to_hz;
use signal_core::SplitMix64;

/// A position that is this many seconds away from the expected one is a jump: a seek or a loop.
/// Anything nearer is the same playing, and no note is lost or doubled over it.
pub const SEEK_SECONDS: f64 = 0.010;

/// A step this small a part of a sample after a sample still belongs to it. It covers the rounding
/// of the host's positions (2⁻³¹ of a beat or second).
const EPSILON: f64 = 1e-3;
/// Steps farther than this from the start of the song do not play.
const FARTHEST_STEP: i64 = 1_000_000_000;
/// Notes that can sound at once. Every lane has at most 4 steps' worth, so this is out of reach
/// unless the settings change while notes sound; then the oldest one ends.
const MOST_SOUNDING: usize = 128;
/// Loops shorter than this many seconds are left to the host.
const SHORTEST_LOOP: f64 = 2.0 * SEEK_SECONDS;

/// What a lane's time is counted in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clock {
    /// Quarter notes from the start of the song: a lane locked to the tempo.
    Beats,
    /// Seconds from the start of the song: a free lane.
    Seconds,
}

/// The part of the song that repeats, in beats and, where the host knows it, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loop {
    /// Start and end in beats.
    pub beats: (f64, f64),
    /// Start and end in seconds.
    pub seconds: Option<(f64, f64)>,
}

/// Where the song is at a sample, and how it goes on from there.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Transport {
    /// Whether the song runs.
    pub playing: bool,
    /// Quarter notes a minute. A value outside 0.1 to 10000 leaves the last one standing.
    pub tempo: f64,
    /// What each sample adds to the tempo.
    pub tempo_change: f64,
    /// Quarter notes from the start of the song.
    pub beats: Option<f64>,
    /// Seconds from the start of the song.
    pub seconds: Option<f64>,
    /// The loop, when it is on.
    pub looped: Option<Loop>,
}

/// The start or the end of a note.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteEvent {
    /// The sample it happens at, counted as the caller of `run` counts.
    pub offset: u32,
    /// Start (true) or end.
    pub on: bool,
    /// The lane, from 0.
    pub lane: u8,
    /// The MIDI channel, from 0.
    pub channel: u8,
    /// The MIDI key.
    pub key: u8,
    /// A number that this note alone has; its end has the same.
    pub id: u32,
    /// Velocity, above 0 and up to 1.
    pub velocity: f64,
    /// How far just tuning moves the note from its key, in semitones.
    pub detune: f64,
    /// −1 (left) to 1 (right), for the built-in sound.
    pub pan: f64,
    /// The number of the lane's step.
    pub step: i64,
    /// What `at` and `until` are counted in.
    pub clock: Clock,
    /// The exact place of the note in the song.
    pub at: f64,
    /// The exact place where it is meant to end.
    pub until: f64,
}

impl NoteEvent {
    /// The note's frequency.
    pub fn hz(&self) -> f64 {
        midi_to_hz(f64::from(self.key) + self.detune).unwrap_or(440.0)
    }

    /// Where the note starts in the song and how long it is meant to last, in beats of a song whose
    /// tempo is `bpm` from its start on.
    pub fn beats(&self, bpm: f64) -> (f64, f64) {
        let beat = match self.clock {
            Clock::Beats => 1.0,
            Clock::Seconds => bpm / 60.0,
        };
        (self.at * beat, (self.until - self.at) * beat)
    }
}

/// Patterns and scales, worked out once by biological-harmony.
struct Tables {
    /// Bit `i` of `euclid[n][k]` is step `i` of the Euclidean rhythm of `k` notes in `n` steps.
    euclid: [[u32; 33]; 33],
    scales: [ScaleTable; SCALES.len()],
}

#[derive(Clone, Copy, Default)]
struct ScaleTable {
    len: i64,
    /// Semitones above the root.
    keys: [i64; 12],
    /// How far the just note lies above the key, in semitones.
    detune: [f64; 12],
}

impl Tables {
    fn new() -> Result<Box<Self>> {
        let wrong = |e: biological_harmony::HarmonyError| SequencerError::new("scale", e);
        let mut tables = Box::new(Self {
            euclid: [[0; 33]; 33],
            scales: [ScaleTable::default(); SCALES.len()],
        });
        for n in 1..=32u32 {
            for k in 0..=n {
                tables.euclid[n as usize][k as usize] = euclid(k, n, 0)
                    .map_err(wrong)?
                    .iter()
                    .enumerate()
                    .fold(0, |bits, (i, &on)| bits | u32::from(on) << i);
            }
        }
        for (table, (name, _)) in tables.scales.iter_mut().zip(SCALES) {
            let equal = Scale::named(name, Tuning::Equal).map_err(wrong)?;
            let just = Scale::named(name, Tuning::Just).map_err(wrong)?;
            table.len = equal.steps.len() as i64;
            for (i, (e, j)) in equal.steps.iter().zip(&just.steps).enumerate() {
                table.keys[i] = (e.cents() / 100.0).round() as i64;
                table.detune[i] = j.cents() / 100.0 - table.keys[i] as f64;
            }
        }
        Ok(tables)
    }
}

/// Where the steps of a lane stand.
#[derive(Clone, Copy, PartialEq)]
struct Grid {
    clock: Clock,
    /// The length of a step in beats or seconds.
    step: f64,
    shift: f64,
    swing: f64,
    /// The moments of a rhythm that happens once, in steps; empty for one that repeats.
    moments: &'static [f64],
}

impl Grid {
    /// The place of step `k` in the song, if there is such a step.
    fn time(&self, k: i64) -> Option<f64> {
        let x = if self.moments.is_empty() {
            if k.abs() > FARTHEST_STEP {
                return None;
            }
            swing(k as f64, 2.0, self.swing).ok()?
        } else {
            // Counted from the first one: nobody wants to wait a day for a note.
            self.moments.get(usize::try_from(k).ok()?)? - self.moments[0]
        };
        Some((x + self.shift) * self.step)
    }

    /// A step surely before `position`, from which to look for the next one.
    fn before(&self, position: f64) -> i64 {
        if self.moments.is_empty() {
            // Swing moves a step by at most half a step.
            (position / self.step - self.shift).floor() as i64 - 2
        } else {
            0
        }
    }
}

/// A lane's settings, made ready for playing.
#[derive(Clone, Copy)]
struct Track {
    /// None for a lane that is off or too fast.
    grid: Option<Grid>,
    /// Steps in a round of the pattern, and which of them sound.
    steps: i64,
    pattern: u32,
    onsets: i64,
    accents: u32,
    accent: f64,
    pitch: u32,
    /// The degree of the scale where the lane's notes begin, or the key itself for one note.
    lowest: i64,
    span: i64,
    chance: f64,
    velocity: (f64, f64),
    gate: f64,
    repeat: i64,
    channel: u8,
    pan: f64,
    /// Where the lane's random numbers begin.
    stream: u64,
    /// Beats a minute as they play, 0 when nothing does.
    plays: f64,
    /// The next step to look at.
    next: i64,
}

#[derive(Clone, Copy)]
struct Sounding {
    note: NoteEvent,
    /// The sample of the running stretch at which it ends.
    due: u32,
    /// The sample of the running stretch at which it began, if that was in this stretch.
    begun: Option<u32>,
}

/// Turns the lanes into notes. See the crate's documentation for an example.
pub struct Sequencer {
    sample_rate: f64,
    tables: Box<Tables>,
    base: Values,
    modulation: [f64; PARAMS],
    tracks: [Track; LANES],
    /// Lanes whose settings changed, as bits.
    stale: u8,
    /// Lanes whose notes must end because they went silent or changed their clock.
    cut: u8,
    /// Lanes that must look for their next step from where the song is now.
    lost: u8,
    playing: bool,
    tempo: f64,
    tempo_change: f64,
    /// The tempo the locked lanes were worked out for.
    locked_at: f64,
    beats: f64,
    seconds: f64,
    looped: Option<Loop>,
    /// The clocks that jumped: beats, seconds.
    jumped: [bool; 2],
    sounding: [Option<Sounding>; MOST_SOUNDING],
    count: usize,
    next_id: u32,
}

impl Sequencer {
    /// A sequencer with a new plugin's settings, for a sample rate from 100 Hz to 10 MHz.
    pub fn new(sample_rate: f64) -> Result<Self> {
        if !(100.0..=1e7).contains(&sample_rate) {
            return Err(SequencerError::new(
                "sample_rate",
                format_args!("must be from 100 to 10000000, got {sample_rate}"),
            ));
        }
        let mut new = Self {
            sample_rate,
            tables: Tables::new()?,
            base: Values::default(),
            modulation: [0.0; PARAMS],
            tracks: [Track {
                grid: None,
                steps: 1,
                pattern: 1,
                onsets: 1,
                accents: 0,
                accent: 0.0,
                pitch: 0,
                lowest: 60,
                span: 1,
                chance: 1.0,
                velocity: (1.0, 1.0),
                gate: 1.0,
                repeat: 0,
                channel: 0,
                pan: 0.0,
                stream: 0,
                plays: 0.0,
                next: 0,
            }; LANES],
            stale: u8::MAX,
            cut: 0,
            lost: 0,
            playing: false,
            tempo: 120.0,
            tempo_change: 0.0,
            locked_at: 120.0,
            beats: 0.0,
            seconds: 0.0,
            looped: None,
            jumped: [true; 2],
            sounding: [None; MOST_SOUNDING],
            count: 0,
            next_id: 0,
        };
        new.update();
        Ok(new)
    }

    /// Sets parameter `index` from now on, moved into its range. NaN and infinity change nothing.
    pub fn set(&mut self, index: usize, value: f64) {
        let before = self.base.get(index);
        if self.base.set(index, value) && self.base.get(index) != before {
            self.touch(index);
        }
    }

    /// Adds `amount` to parameter `index` from now on, in place of what was added before.
    pub fn modulate(&mut self, index: usize, amount: f64) {
        if index < PARAMS && amount.is_finite() && self.modulation[index] != amount {
            self.modulation[index] = amount;
            self.touch(index);
        }
    }

    fn touch(&mut self, index: usize) {
        match param(index).1 {
            Some(lane) => self.stale |= 1 << lane,
            // The sound, its level and the kind of notes are not the lanes' affair.
            None if index < Global::Dialect.index() => self.stale = u8::MAX,
            None => {}
        }
    }

    /// Parameter `index` with its modulation.
    pub fn value(&self, index: usize) -> f64 {
        let base = self.base.get(index);
        match self.modulation[index] {
            0.0 => base,
            more => param(index).0.accept(base + more).unwrap_or(base),
        }
    }

    /// The parameters without modulation.
    pub fn values(&self) -> &Values {
        &self.base
    }

    /// The tempo at this sample.
    pub fn tempo(&self) -> f64 {
        self.tempo
    }

    /// What `lane` plays, in beats a minute; 0 when it is silent.
    pub fn plays(&self, lane: usize) -> f64 {
        self.tracks[lane].plays
    }

    /// Notes that sound now.
    pub fn sounding(&self) -> usize {
        self.count
    }

    /// Tells where the song is at the sample that the next [`run`](Self::run) starts with.
    pub fn transport(&mut self, t: &Transport) {
        if (0.1..=10_000.0).contains(&t.tempo) {
            self.tempo = t.tempo;
        }
        self.tempo_change = if t.tempo_change.is_finite() {
            t.tempo_change
        } else {
            0.0
        };
        let given = |x: Option<f64>| x.filter(|x| x.abs() < 1e9);
        let (beats, seconds) = (given(t.beats), given(t.seconds));
        let starts = t.playing && !self.playing;
        let far = |now: f64, expected: f64, each: f64| {
            starts || (now - expected).abs() * each > SEEK_SECONDS
        };
        let beat = 60.0 / self.tempo;
        let far_beats = beats.map(|b| far(b, self.beats, beat));
        let far_seconds = seconds.map(|s| far(s, self.seconds, 1.0));
        // A clock the host does not give runs on by itself and follows the other one's jumps.
        self.beats = match (beats, seconds, far_seconds) {
            (Some(b), ..) => b,
            (None, Some(s), Some(true)) => s / beat,
            _ => self.beats,
        };
        self.seconds = match (seconds, beats, far_beats) {
            (Some(s), ..) => s,
            (None, Some(b), Some(true)) => b * beat,
            _ => self.seconds,
        };
        self.jumped[0] |= far_beats.or(far_seconds).unwrap_or(starts);
        self.jumped[1] |= far_seconds.or(far_beats).unwrap_or(starts);
        self.playing = t.playing;
        // A position at or after the loop's end plays on; the loop is for one that comes from before.
        self.looped = t.looped.filter(|l| {
            let (start, end) = l.beats;
            (end - start) * beat >= SHORTEST_LOOP && self.beats < end - 1e-9 && end < 1e9
        });
        if self.tempo != self.locked_at {
            for lane in 0..LANES {
                if self.value(Lane::Sync.index(lane)) != 0.0 {
                    self.stale |= 1 << lane;
                }
            }
        }
    }

    /// Works out what changed since the last call and returns the lanes that play another rate or
    /// another rhythm now, as bits. [`run`](Self::run) does it too.
    pub fn update(&mut self) -> u8 {
        if self.stale == 0 {
            return 0;
        }
        self.locked_at = self.tempo;
        let mut changed = 0;
        for lane in 0..LANES {
            if self.stale & 1 << lane == 0 {
                continue;
            }
            let (old, mut new) = (self.tracks[lane], self.track(lane));
            new.next = old.next;
            if old.grid != new.grid {
                changed |= 1 << lane;
                self.lost |= 1 << lane;
                match (old.grid, new.grid) {
                    (Some(old), Some(grid)) if old.clock == grid.clock => {
                        self.shorten(lane, grid.clock, new.gate * grid.step);
                    }
                    _ => self.cut |= 1 << lane,
                }
            }
            self.tracks[lane] = new;
        }
        self.stale = 0;
        changed
    }

    /// No note of the lane sounds longer than one of its new notes would: without this, a note of a
    /// slow lane would go on for minutes after the lane was made fast.
    fn shorten(&mut self, lane: usize, clock: Clock, length: f64) {
        let latest = self.now(clock) + length;
        for s in self.sounding[..self.count].iter_mut().flatten() {
            if s.note.lane as usize == lane && s.note.until > latest {
                s.note.until = latest;
            }
        }
    }

    /// A lane's settings made ready.
    fn track(&self, lane: usize) -> Track {
        let v: [f64; LANE_PARAMS.len()] =
            std::array::from_fn(|i| self.value(GLOBAL_PARAMS.len() + lane * LANE_PARAMS.len() + i));
        let of = |p: Lane| v[p as usize];
        let moments = lane_rhythm(&v).map_or(&[] as &[f64], |r| r.moments());
        let split = steps_in_a_beat(&v);
        let plan = lane_plan(&v, self.tempo)
            .filter(|p| of(Lane::On) != 0.0 && p.plays * split <= MAX_STEPS_PER_MINUTE);
        let grid = plan.map(|plan| {
            let (clock, step) = match plan.lock {
                Some(lock) => (
                    Clock::Beats,
                    lock.ratio.denominator() as f64 / (lock.ratio.numerator() as f64 * split),
                ),
                None => (Clock::Seconds, 60.0 / (plan.per_minute * split)),
            };
            Grid {
                clock,
                step,
                shift: of(Lane::Shift),
                swing: of(Lane::Swing) / 100.0,
                moments,
            }
        });
        // A rhythm that happens once plays all its moments: it is one round without gaps.
        let (steps, pattern) = if moments.is_empty() {
            let n = of(Lane::Steps) as usize;
            let k = (of(Lane::Onsets) as usize).min(n);
            let turn = of(Lane::Rotate) as usize % n;
            let bits = u64::from(self.tables.euclid[n][k]);
            let turned = (bits | bits << n) >> turn;
            (n as i64, (turned & ((1 << n) - 1)) as u32)
        } else {
            (moments.len() as i64, (1 << moments.len()) - 1)
        };
        let onsets = pattern.count_ones();
        let accents = (of(Lane::Accents) as u32).min(onsets);
        let key = of(Lane::Key) as i64;
        let pitch = of(Lane::Pitch) as u32;
        let mut stream = SplitMix64::new(self.value(Global::Seed.index()) as u64);
        stream.skip(lane as u64);
        let (low, high) = (
            of(Lane::VelocityLow) / 100.0,
            of(Lane::VelocityHigh) / 100.0,
        );
        Track {
            grid,
            steps,
            pattern,
            onsets: i64::from(onsets),
            accents: self.tables.euclid[onsets as usize][accents as usize],
            accent: of(Lane::Accent) / 100.0,
            pitch,
            lowest: if pitch == 0 { key } else { self.degree(key) },
            span: of(Lane::Span) as i64,
            chance: of(Lane::Chance) / 100.0,
            velocity: (low.min(high), low.max(high)),
            gate: of(Lane::Gate) / 100.0,
            repeat: of(Lane::Repeat) as i64,
            channel: of(Lane::Channel) as u8 - 1,
            pan: of(Lane::Pan) / 100.0,
            stream: stream.next_u64(),
            plays: plan.map_or(0.0, |p| p.plays),
            next: 0,
        }
    }

    fn scale(&self) -> (&ScaleTable, i64) {
        (
            &self.tables.scales[self.value(Global::Scale.index()) as usize],
            self.value(Global::Root.index()) as i64,
        )
    }

    /// The lowest note of the scale that is not below `key`, as a degree above the root's key.
    fn degree(&self, key: i64) -> i64 {
        let (scale, root) = self.scale();
        let octave = (key - root).div_euclid(12);
        let inside = (key - root).rem_euclid(12);
        let step = scale.keys[..scale.len as usize]
            .iter()
            .position(|&k| k >= inside);
        octave * scale.len + step.map_or(scale.len, |i| i as i64)
    }

    /// The key of `degree`, and how far just tuning moves it.
    fn key(&self, degree: i64) -> (u8, f64) {
        let (scale, root) = self.scale();
        let step = degree.rem_euclid(scale.len) as usize;
        let key = root + 12 * degree.div_euclid(scale.len) + scale.keys[step];
        // Notes above the last key come down by octaves.
        let over = (key - 127).max(0);
        let key = key - 12 * ((over + 11) / 12);
        (
            key as u8,
            if self.is_just() {
                scale.detune[step]
            } else {
                0.0
            },
        )
    }

    fn is_just(&self) -> bool {
        self.value(Global::Tuning.index()) != 0.0
    }

    fn now(&self, clock: Clock) -> f64 {
        match clock {
            Clock::Beats => self.beats,
            Clock::Seconds => self.seconds,
        }
    }

    /// How many samples from now the song reaches `x`; below 0 when it is past, infinite when a
    /// falling tempo never gets there.
    fn samples_to(&self, clock: Clock, x: f64) -> f64 {
        match clock {
            Clock::Seconds => (x - self.seconds) * self.sample_rate,
            Clock::Beats => {
                let c = (x - self.beats) * 60.0 * self.sample_rate;
                if self.tempo_change == 0.0 {
                    return c / self.tempo;
                }
                // tempo·n + change·n²/2 = c
                let root = self.tempo * self.tempo + 2.0 * self.tempo_change * c;
                if root < 0.0 {
                    return f64::INFINITY.copysign(c);
                }
                2.0 * c / (self.tempo + root.sqrt())
            }
        }
    }

    /// The sample that `x` belongs to, the first one at or after it, if it is before `frames`.
    fn sample(&self, clock: Clock, x: f64, frames: u32) -> Option<u32> {
        let n = (self.samples_to(clock, x) - EPSILON).ceil();
        (n < f64::from(frames)).then_some(n.max(0.0) as u32)
    }

    /// Moves the song on by `n` samples.
    fn advance(&mut self, n: u32) {
        let n = f64::from(n);
        let gained = self.tempo_change * n;
        self.beats += n * (self.tempo + gained / 2.0) / (60.0 * self.sample_rate);
        self.seconds += n / self.sample_rate;
        self.tempo += gained;
    }

    /// Plays the next `frames` samples and hands every start and end of a note to `out`, in order;
    /// at the same sample ends come first. The first of these samples is called `at`.
    pub fn run(&mut self, at: u32, frames: u32, out: &mut dyn FnMut(&NoteEvent)) {
        self.update();
        // A tempo that would leave its range within this stretch stays where it is.
        let last = self.tempo + self.tempo_change * f64::from(frames);
        if !(0.1..=10_000.0).contains(&last) {
            self.tempo_change = 0.0;
        }
        if !self.playing || self.value(Global::Bypass.index()) != 0.0 {
            self.end_all(at, out);
            if self.playing {
                self.advance(frames);
                self.jumped = [true; 2];
            }
            return;
        }
        let (mut done, mut empty) = (0, false);
        while done < frames {
            let left = frames - done;
            let end = self
                .looped
                .and_then(|l| self.sample(Clock::Beats, l.beats.1, left));
            let span = end.unwrap_or(left);
            self.stretch(at + done, span, out);
            self.advance(span);
            done += span;
            if end.is_some() {
                self.go_round();
                if span == 0 && std::mem::replace(&mut empty, true) {
                    self.looped = None; // a loop shorter than a sample would never let go
                }
            }
        }
    }

    /// Back from the end of the loop to its start.
    fn go_round(&mut self) {
        let Some(l) = self.looped else { return };
        let over = self.beats - l.beats.1;
        self.beats = l.beats.0 + over;
        self.seconds = match l.seconds {
            Some((start, end)) => start + (self.seconds - end),
            None => self.beats * 60.0 / self.tempo,
        };
        self.jumped = [true; 2];
    }

    /// Plays `frames` samples without a jump inside.
    fn stretch(&mut self, at: u32, frames: u32, out: &mut dyn FnMut(&NoteEvent)) {
        self.settle(at, out);
        if frames == 0 {
            return;
        }
        for i in 0..self.count {
            if let Some(s) = self.sounding[i] {
                let due = self.sample(s.note.clock, s.note.until, frames);
                self.sounding[i] = Some(Sounding {
                    due: due.unwrap_or(u32::MAX),
                    begun: None,
                    ..s
                });
            }
        }
        let mut due: [u32; LANES] = std::array::from_fn(|lane| self.next_due(lane, frames));
        loop {
            let (lane, starts) = due
                .iter()
                .copied()
                .enumerate()
                .min_by_key(|&(_, n)| n)
                .expect("there are lanes");
            let (ends, i) = self.first_end();
            if starts.min(ends) == u32::MAX {
                break;
            }
            if ends <= starts {
                self.end(i, at + ends, out);
            } else {
                self.start(lane, at, starts, frames, out);
                self.tracks[lane].next += 1;
                due[lane] = self.next_due(lane, frames);
            }
        }
    }

    /// The first note to end in this stretch: its sample and its place in the list.
    fn first_end(&self) -> (u32, usize) {
        let mut first = (u32::MAX, 0);
        for (i, s) in self.sounding[..self.count].iter().flatten().enumerate() {
            if s.due < first.0 {
                first = (s.due, i);
            }
        }
        first
    }

    /// Ends what a jump or a change of the settings leaves without an end, and finds each lost
    /// lane's next step.
    fn settle(&mut self, at: u32, out: &mut dyn FnMut(&NoteEvent)) {
        if self.jumped == [false; 2] && self.cut | self.lost == 0 {
            return;
        }
        let gone = |s: &Self, n: &NoteEvent| s.jumped[n.clock as usize] || s.cut & 1 << n.lane != 0;
        let mut i = 0;
        while i < self.count {
            match self.sounding[i] {
                Some(s) if gone(self, &s.note) => self.end(i, at, out),
                _ => i += 1,
            }
        }
        for lane in 0..LANES {
            let Some(grid) = self.tracks[lane].grid else {
                continue;
            };
            if self.jumped[grid.clock as usize] || self.lost & 1 << lane != 0 {
                let mut k = grid.before(self.now(grid.clock));
                // Sample n takes what lies in (n − 1, n]: a step that began less than one sample
                // ago is still to come.
                while grid
                    .time(k)
                    .is_some_and(|x| self.samples_to(grid.clock, x) - EPSILON <= -1.0)
                {
                    k += 1;
                }
                self.tracks[lane].next = k;
            }
        }
        (self.jumped, self.cut, self.lost) = ([false; 2], 0, 0);
    }

    /// The sample of the lane's next note in a stretch of `frames` samples; none is `u32::MAX`.
    fn next_due(&mut self, lane: usize, frames: u32) -> u32 {
        let Some(grid) = self.tracks[lane].grid else {
            return u32::MAX;
        };
        loop {
            let k = self.tracks[lane].next;
            let Some(n) = grid
                .time(k)
                .and_then(|x| self.sample(grid.clock, x, frames))
            else {
                return u32::MAX;
            };
            if self.tracks[lane].sounds(k) {
                return n;
            }
            self.tracks[lane].next += 1;
        }
    }

    /// Starts the note of the lane's next step at sample `n` of the stretch that began at `at`.
    fn start(
        &mut self,
        lane: usize,
        at: u32,
        n: u32,
        frames: u32,
        out: &mut dyn FnMut(&NoteEvent),
    ) {
        let track = self.tracks[lane];
        let (k, Some(grid)) = (track.next, track.grid) else {
            return;
        };
        let Some(time) = grid.time(k) else { return };
        let (_, pitch, velocity) = track.draws(k);
        let onset = track.onset(k);
        let (key, detune) = self.pitch(&track, onset, pitch);
        let (low, high) = track.velocity;
        let mut velocity = low + (high - low) * velocity;
        if track.onsets > 0 && track.accents >> onset.rem_euclid(track.onsets) & 1 == 1 {
            velocity += (1.0 - velocity) * track.accent;
        }
        // One note on a key and channel: an older one ends before the new one starts, and of two
        // that start together the first one stays.
        for i in 0..self.count {
            if let Some(s) = self.sounding[i]
                && (s.note.key, s.note.channel) == (key, track.channel)
            {
                if s.begun == Some(n) {
                    return;
                }
                self.end(i, at + n, out);
                break;
            }
        }
        if self.count == MOST_SOUNDING {
            self.end(0, at + n, out);
        }
        let note = NoteEvent {
            offset: at + n,
            on: true,
            lane: lane as u8,
            channel: track.channel,
            key,
            id: self.next_id,
            velocity,
            detune,
            pan: track.pan,
            step: k,
            clock: grid.clock,
            at: time,
            until: time + track.gate * grid.step,
        };
        self.next_id = (self.next_id + 1) & 0x7FFF_FFFF;
        let due = self
            .sample(note.clock, note.until, frames)
            .map_or(u32::MAX, |end| end.max(n + 1));
        self.sounding[self.count] = Some(Sounding {
            note,
            // A note is at least one sample long.
            due: if due >= frames { u32::MAX } else { due },
            begun: Some(n),
        });
        self.count += 1;
        out(&note);
    }

    /// The key and detuning of the lane's note number `onset`, with a random number for it.
    fn pitch(&self, track: &Track, onset: i64, random: f64) -> (u8, f64) {
        let span = track.span;
        let place = match track.pitch {
            0 => {
                let (scale, root) = self.scale();
                let inside = (track.lowest - root).rem_euclid(12);
                let step = scale.keys[..scale.len as usize]
                    .iter()
                    .position(|&k| k == inside);
                let detune = step
                    .filter(|_| self.is_just())
                    .map_or(0.0, |i| scale.detune[i]);
                return (track.lowest as u8, detune);
            }
            1 => onset.rem_euclid(span),
            2 => span - 1 - onset.rem_euclid(span),
            3 => {
                let there = onset.rem_euclid((2 * (span - 1)).max(1));
                there.min(2 * (span - 1) - there)
            }
            _ => (random * span as f64) as i64,
        };
        self.key(track.lowest + place)
    }

    /// Ends the sounding note at place `i`.
    fn end(&mut self, i: usize, offset: u32, out: &mut dyn FnMut(&NoteEvent)) {
        if let Some(s) = self.sounding[i].take() {
            out(&NoteEvent {
                offset,
                on: false,
                ..s.note
            });
        }
        // The list stays in the order of the starts.
        self.sounding[i..self.count].rotate_left(1);
        self.count -= 1;
    }

    /// Ends every note at sample `at`.
    pub fn end_all(&mut self, at: u32, out: &mut dyn FnMut(&NoteEvent)) {
        while self.count > 0 {
            self.end(0, at, out);
        }
    }

    /// Forgets where the song was. Notes that still sound end with the next [`run`](Self::run).
    pub fn reset(&mut self) {
        self.jumped = [true; 2];
    }

    /// Takes over the notes that `other` left sounding, so that they still end.
    pub fn take_over(&mut self, other: &mut Self) {
        self.sounding = other.sounding;
        self.count = std::mem::take(&mut other.count);
        self.next_id = other.next_id;
    }
}

impl Track {
    /// Whether step `k` sounds.
    fn sounds(&self, k: i64) -> bool {
        self.pattern >> k.rem_euclid(self.steps) & 1 == 1 && self.draws(k).0 < self.chance
    }

    /// The number of the note on step `k`, counted from the start of the song over all rounds, with
    /// the ones that chance leaves out.
    fn onset(&self, k: i64) -> i64 {
        let inside = k.rem_euclid(self.steps);
        let before = (self.pattern & ((1u64 << inside) - 1) as u32).count_ones();
        k.div_euclid(self.steps) * self.onsets + i64::from(before)
    }

    /// Step `k`'s random numbers in [0, 1): for its chance, its note and its velocity. They are the
    /// numbers 4k, 4k + 1 and 4k + 2 of the lane's stream.
    fn draws(&self, k: i64) -> (f64, f64, f64) {
        let k = if self.repeat > 0 {
            k.rem_euclid(self.steps * self.repeat)
        } else {
            k
        };
        let mut stream = SplitMix64::new(self.stream);
        stream.skip((k as u64).wrapping_mul(4));
        (stream.next_f64(), stream.next_f64(), stream.next_f64())
    }
}
