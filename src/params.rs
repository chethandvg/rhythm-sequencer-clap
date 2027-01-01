// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! The parameters: their ranges, names and texts. One table serves the host, saved states and
//! presets.

use crate::plan::{MAX_STEPS_PER_MINUTE, lane_rhythm, lane_text};
use crate::rhythm::{Measured, RHYTHMS};
use crate::{Result, SequencerError};
use pitch_math::note_name;

/// How many lanes there are.
pub const LANES: usize = 8;

/// What a parameter's number means, which decides its text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Unit {
    /// One of a list, each with its name in files and its name for people.
    Choice(&'static [(&'static str, &'static str)]),
    /// 0 is the typed rate, `n` is `RHYTHMS[n - 1]`.
    Rhythm,
    /// The base-2 logarithm of a rate a minute.
    PerMinute,
    /// The base-2 logarithm of the lower end of an octave of rates a minute.
    Octave,
    /// The base-2 logarithm of a speed factor.
    Factor,
    /// A whole number of things: the word for one, for many, and for none.
    Count(&'static str, &'static str, &'static str),
    /// A whole number that is an upper limit.
    UpTo,
    /// Hundredths.
    Percent,
    /// Decibels.
    Decibel,
    /// A MIDI key.
    Key,
    /// −100 (left) to 100 (right).
    Pan,
    /// Steps later (above 0) or earlier (below 0).
    Shift,
    /// The rate a lane plays at, which only the plugin sets.
    Plays,
}

/// One parameter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Param {
    /// Its name in files; a lane's is written `lane1.steps`.
    pub key: &'static str,
    /// Its name for people.
    pub name: &'static str,
    /// The smallest value.
    pub min: f64,
    /// The largest value.
    pub max: f64,
    /// The value a new plugin has. Two of them differ from lane to lane: only lane 1 is on, and each
    /// lane begins on a note of its own; [`Values::default`] has them all.
    pub default: f64,
    /// What the number means.
    pub unit: Unit,
}

const fn p(key: &'static str, name: &'static str, range: (f64, f64, f64), unit: Unit) -> Param {
    Param {
        key,
        name,
        min: range.0,
        max: range.1,
        default: range.2,
        unit,
    }
}

const fn choice(
    key: &'static str,
    name: &'static str,
    default: f64,
    of: &'static [(&'static str, &'static str)],
) -> Param {
    p(
        key,
        name,
        (0.0, of.len() as f64 - 1.0, default),
        Unit::Choice(of),
    )
}

const OFF_ON: &[(&str, &str)] = &[("off", "Off"), ("on", "On")];

/// The scales of biological-harmony, under its names.
pub(crate) const SCALES: &[(&str, &str)] = &[
    ("major", "Major"),
    ("minor", "Minor"),
    ("harmonic-minor", "Harmonic minor"),
    ("dorian", "Dorian"),
    ("phrygian", "Phrygian"),
    ("lydian", "Lydian"),
    ("mixolydian", "Mixolydian"),
    ("major-pentatonic", "Major pentatonic"),
    ("minor-pentatonic", "Minor pentatonic"),
    ("chromatic", "All twelve notes"),
];

/// The parameters of the whole plugin, by their place in [`GLOBAL_PARAMS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)] // the table below names each one
pub enum Global {
    Bypass,
    Root,
    Scale,
    Tuning,
    Seed,
    Dialect,
    Sound,
    Level,
}

/// The parameters of the whole plugin.
pub const GLOBAL_PARAMS: [Param; 8] = [
    choice("bypass", "Bypass", 0.0, OFF_ON),
    choice(
        "root",
        "Root",
        0.0,
        &[
            ("c", "C"),
            ("c#", "C#"),
            ("d", "D"),
            ("d#", "D#"),
            ("e", "E"),
            ("f", "F"),
            ("f#", "F#"),
            ("g", "G"),
            ("g#", "G#"),
            ("a", "A"),
            ("a#", "A#"),
            ("b", "B"),
        ],
    ),
    choice("scale", "Scale", 8.0, SCALES),
    choice(
        "tuning",
        "Tuning",
        0.0,
        &[
            ("equal", "Equal: the keys as they are"),
            ("just", "Just: small ratios (CLAP notes and built-in sound)"),
        ],
    ),
    p(
        "seed",
        "Seed of the random choices",
        (0.0, 9999.0, 1.0),
        Unit::Count("", "", ""),
    ),
    choice(
        "notes_as",
        "Notes sent as",
        0.0,
        &[
            ("auto", "What the host takes"),
            ("clap", "CLAP notes"),
            ("midi", "MIDI notes"),
        ],
    ),
    choice(
        "sound",
        "Built-in sound",
        0.0,
        &[("off", "Off"), ("sine", "Sine"), ("pluck", "Pluck")],
    ),
    p(
        "level",
        "Built-in sound level",
        (-60.0, 0.0, -6.0),
        Unit::Decibel,
    ),
];

/// The parameters of a lane, by their place in [`LANE_PARAMS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)] // the table below names each one
pub enum Lane {
    On,
    Rhythm,
    Rate,
    Time,
    Speed,
    Octave,
    Sync,
    Largest,
    Split,
    Steps,
    Onsets,
    Rotate,
    Shift,
    Swing,
    Accents,
    Accent,
    Pitch,
    Key,
    Span,
    Chance,
    VelocityLow,
    VelocityHigh,
    Gate,
    Repeat,
    Channel,
    Pan,
    Plays,
}

/// The parameters of a lane. New ones go to the end: the place is part of the parameter's id.
pub const LANE_PARAMS: [Param; 27] = [
    choice("on", "On", 0.0, OFF_ON),
    p(
        "rhythm",
        "Rhythm",
        (0.0, RHYTHMS.len() as f64, 2.0),
        Unit::Rhythm,
    ),
    // log2(120)
    p(
        "rate",
        "Typed rate (needs Rhythm: Typed rate)",
        (-7.0, 13.0, 6.906_890_595_608_519),
        Unit::PerMinute,
    ),
    choice(
        "time",
        "Time",
        2.0,
        &[
            ("real", "Real: the rate as it is"),
            ("speed", "Factor: faster or slower"),
            ("fold", "Octaves: moved into the range"),
        ],
    ),
    p(
        "speed",
        "Speed factor (needs Time: Factor)",
        (-6.0, 20.0, 0.0),
        Unit::Factor,
    ),
    // log2(60)
    p(
        "octave",
        "Range for octaves (needs Time: Octaves)",
        (3.0, 9.0, 5.906_890_595_608_519),
        Unit::Octave,
    ),
    choice(
        "sync",
        "Sync",
        1.0,
        &[
            ("free", "Free: keeps its own rate"),
            ("lock", "Locked: tied to the tempo by a small ratio"),
        ],
    ),
    p(
        "largest",
        "Smaller number of the ratio (needs Sync: Locked)",
        (1.0, 16.0, 4.0),
        Unit::UpTo,
    ),
    p(
        "split",
        "Steps in a beat of the rhythm",
        (1.0, 16.0, 1.0),
        Unit::Count("step", "steps", ""),
    ),
    p(
        "steps",
        "Pattern length",
        (1.0, 32.0, 1.0),
        Unit::Count("step", "steps", ""),
    ),
    p(
        "onsets",
        "Pattern notes",
        (0.0, 32.0, 1.0),
        Unit::Count("note", "notes", "none"),
    ),
    p(
        "rotate",
        "Pattern rotation",
        (0.0, 31.0, 0.0),
        Unit::Count("step", "steps", "none"),
    ),
    p("shift", "Shift in time", (-64.0, 64.0, 0.0), Unit::Shift),
    p("swing", "Swing", (50.0, 75.0, 50.0), Unit::Percent),
    p(
        "accents",
        "Accents in the pattern",
        (0.0, 32.0, 0.0),
        Unit::Count("accent", "accents", "none"),
    ),
    p(
        "accent",
        "Accent strength",
        (0.0, 100.0, 50.0),
        Unit::Percent,
    ),
    choice(
        "pitch",
        "Pitch",
        1.0,
        &[
            ("one", "One note"),
            ("up", "Up the scale"),
            ("down", "Down the scale"),
            ("updown", "Up and down the scale"),
            ("any", "Any note of the scale"),
        ],
    ),
    p("key", "Lowest note", (0.0, 127.0, 60.0), Unit::Key),
    p(
        "span",
        "Notes of the scale in use",
        (1.0, 22.0, 5.0),
        Unit::Count("note", "notes", ""),
    ),
    p("chance", "Chance", (0.0, 100.0, 100.0), Unit::Percent),
    p(
        "velocity_low",
        "Velocity from",
        (1.0, 100.0, 60.0),
        Unit::Percent,
    ),
    p(
        "velocity_high",
        "Velocity to",
        (1.0, 100.0, 80.0),
        Unit::Percent,
    ),
    p(
        "gate",
        "Note length in steps",
        (1.0, 400.0, 80.0),
        Unit::Percent,
    ),
    p(
        "repeat",
        "Random choices repeat after",
        (0.0, 32.0, 0.0),
        Unit::Count("round", "rounds", "never"),
    ),
    p(
        "channel",
        "Channel",
        (1.0, 16.0, 1.0),
        Unit::Count("", "", ""),
    ),
    p(
        "pan",
        "Pan of the built-in sound",
        (-100.0, 100.0, 0.0),
        Unit::Pan,
    ),
    p(
        "plays",
        "Plays",
        (0.0, MAX_STEPS_PER_MINUTE, 0.0),
        Unit::Plays,
    ),
];

/// The lowest note of each lane in a new plugin: an octave of its own for every lane, so that no two
/// of them meet on one key, where only one note can sound.
const LOWEST: [f64; LANES] = [60.0, 48.0, 72.0, 36.0, 84.0, 24.0, 96.0, 108.0];

/// Parameters of a lane that count only with a certain setting of another one: which they are, the
/// condition in the words of preset files, and its test.
type Need = (
    &'static [Lane],
    &'static str,
    fn(&[f64; LANE_PARAMS.len()]) -> bool,
);
const NEEDS: &[Need] = &[
    (&[Lane::Rate], "rhythm is typed", |v| {
        v[Lane::Rhythm as usize] == 0.0
    }),
    (&[Lane::Speed], "time is speed", |v| {
        v[Lane::Time as usize] == 1.0
    }),
    (&[Lane::Octave], "time is fold", |v| {
        v[Lane::Time as usize] == 2.0
    }),
    (&[Lane::Largest], "sync is lock", |v| {
        v[Lane::Sync as usize] != 0.0
    }),
    (
        &[
            Lane::Split,
            Lane::Steps,
            Lane::Onsets,
            Lane::Rotate,
            Lane::Swing,
        ],
        "rhythm is not cell-divisions",
        |v| lane_rhythm(v).is_none_or(|r| r.moments().is_empty()),
    ),
    (&[Lane::Accent], "accents is above 0", |v| {
        v[Lane::Accents as usize] > 0.0
    }),
    (&[Lane::Span], "pitch is not one", |v| {
        v[Lane::Pitch as usize] != 0.0
    }),
];

fn need(index: usize) -> Option<&'static Need> {
    let place = index.checked_sub(GLOBAL_PARAMS.len())? % LANE_PARAMS.len();
    NEEDS
        .iter()
        .find(|(of, ..)| of.iter().any(|&p| p as usize == place))
}

/// The setting that parameter `index` needs before it does anything, such as "time is speed" for a
/// lane's speed factor. Nothing for one that always counts while its lane is on.
pub fn param_needs(index: usize) -> Option<&'static str> {
    need(index).map(|n| n.1)
}

/// How many parameters there are in all.
pub const PARAMS: usize = GLOBAL_PARAMS.len() + LANES * LANE_PARAMS.len();

/// Parameter `index` (below [`PARAMS`]) and its lane, counted from 0.
pub const fn param(index: usize) -> (&'static Param, Option<usize>) {
    if index < GLOBAL_PARAMS.len() {
        (&GLOBAL_PARAMS[index], None)
    } else {
        let i = index - GLOBAL_PARAMS.len();
        (
            &LANE_PARAMS[i % LANE_PARAMS.len()],
            Some(i / LANE_PARAMS.len()),
        )
    }
}

/// The id a host knows parameter `index` by. It never changes: 0, 1, 2 … for the plugin's own and
/// 1000, 1001 … for lane 1, 2000 … for lane 2.
pub const fn param_id(index: usize) -> u32 {
    if index < GLOBAL_PARAMS.len() {
        index as u32
    } else {
        let i = index - GLOBAL_PARAMS.len();
        (1000 * (i / LANE_PARAMS.len() + 1) + i % LANE_PARAMS.len()) as u32
    }
}

/// The index of the parameter with this id.
pub const fn param_index(id: u32) -> Option<usize> {
    let (lane, place) = ((id / 1000) as usize, (id % 1000) as usize);
    if lane == 0 && place < GLOBAL_PARAMS.len() {
        Some(place)
    } else if lane >= 1 && lane <= LANES && place < LANE_PARAMS.len() {
        Some(GLOBAL_PARAMS.len() + (lane - 1) * LANE_PARAMS.len() + place)
    } else {
        None
    }
}

/// The name of parameter `index` in saved states and presets: `seed`, `lane1.steps`.
pub fn param_key(index: usize) -> String {
    match param(index) {
        (p, None) => p.key.to_owned(),
        (p, Some(lane)) => format!("lane{}.{}", lane + 1, p.key),
    }
}

impl Global {
    /// Its index among all parameters.
    pub const fn index(self) -> usize {
        self as usize
    }
}

impl Lane {
    /// The index of this parameter of `lane`, counted from 0, among all parameters.
    pub const fn index(self, lane: usize) -> usize {
        GLOBAL_PARAMS.len() + lane * LANE_PARAMS.len() + self as usize
    }
}

/// `x` with four significant digits, or as a whole number from 1000 on.
pub(crate) fn short(x: f64) -> String {
    let size = x.abs();
    let decimals = if size >= 1000.0 || size == 0.0 {
        0
    } else {
        (3 - size.log10().floor() as i32).clamp(0, 12) as usize
    };
    let mut text = format!("{x:.decimals$}");
    if decimals > 0 {
        text.truncate(text.trim_end_matches('0').trim_end_matches('.').len());
    }
    if text == "-0" { "0".to_owned() } else { text }
}

/// The number at the start of `text` and what follows it. It has digits, a point and a sign, nothing
/// else: the rest of "1,5" or "1e3" is left over, and no parameter takes it for a unit.
fn number(text: &str) -> Option<(f64, &str)> {
    let text = text.trim_start();
    let end = text
        .char_indices()
        .find(|&(i, c)| !(c.is_ascii_digit() || c == '.' || (i == 0 && (c == '-' || c == '+'))))
        .map_or(text.len(), |(i, _)| i);
    let n = text[..end].parse::<f64>().ok()?;
    Some((n, text[end..].trim()))
}

/// The same for a number that may be written as a fraction: "1/4".
fn fraction(text: &str) -> Option<(f64, &str)> {
    let (n, rest) = number(text)?;
    let Some(below) = rest.strip_prefix('/') else {
        return Some((n, rest));
    };
    let (below, rest) = number(below)?;
    (below > 0.0).then_some((n / below, rest))
}

/// A number alone or with one of these units behind it.
fn amount(text: &str, units: &[&str]) -> Option<f64> {
    let (n, unit) = number(text)?;
    (unit.is_empty() || units.contains(&unit)).then_some(n)
}

/// A number with a sign, or with a word for its direction in place of the sign: "-0.5", "30 % left".
fn toward(number: Option<(f64, &str)>, units: &[&str], [minus, plus]: [&str; 2]) -> Option<f64> {
    let (n, rest) = number?;
    let way = units
        .iter()
        .find_map(|u| rest.strip_prefix(u))
        .map_or(rest, str::trim_start);
    match way {
        "" => Some(n),
        _ if n < 0.0 => None,
        way if way == minus => Some(-n),
        way if way == plus => Some(n),
        _ => None,
    }
}

/// A rate a minute from "117", "117 a minute", "117 bpm", "19 Hz", "1140 a minute (19 Hz)",
/// "every 10 min" or "30 s".
fn rate(text: &str) -> Option<f64> {
    // Both numbers of "1140 a minute (19 Hz)" have to say the same.
    if let Some((minute, hz)) = text.strip_suffix(')').and_then(|t| t.split_once(" (")) {
        let (minute, hz) = (rate(minute)?, amount(hz, &["hz"])? * 60.0);
        return ((minute / hz - 1.0).abs() < 1e-3).then_some(minute);
    }
    let (every, text) = match text.strip_prefix("every ") {
        Some(text) => (true, text),
        None => (false, text),
    };
    let (n, unit) = number(text)?;
    let rate = match unit {
        "" | "a minute" | "per minute" | "/min" | "bpm" if !every => n,
        "hz" | "a second" | "per second" | "/s" if !every => n * 60.0,
        "ms" => 60_000.0 / n,
        "s" | "sec" | "second" | "seconds" => 60.0 / n,
        "min" | "minute" | "minutes" => 1.0 / n,
        "h" | "hour" | "hours" => 1.0 / (60.0 * n),
        _ => return None,
    };
    (rate > 0.0 && rate.is_finite()).then_some(rate)
}

/// The lower end of an octave of rates, from "60 to 120 a minute" or from that end alone.
fn octave(text: &str) -> Option<f64> {
    let Some((low, high)) = text.split_once(" to ") else {
        return rate(text);
    };
    let top = rate(high)?;
    let low = match number(low)? {
        // The unit stands behind the upper number and is meant for both. What stands there in brackets
        // says the upper number once more, as in "300 to 600 a minute (10 Hz)".
        (n, "") => {
            let (_, unit) = number(high)?;
            rate(&format!("{n} {}", unit.split(" (").next()?))?
        }
        _ => rate(low)?,
    };
    ((top / low - 2.0).abs() < 2e-3).then_some(low)
}

/// The base-2 logarithm of a factor: "8", "1/4", "600 times faster", "2 octaves slower".
fn factor(text: &str) -> Option<f64> {
    if matches!(text, "unchanged" | "as measured") {
        return Some(0.0);
    }
    let (n, rest) = fraction(text)?;
    let (unit, way) = match rest.rsplit_once(' ') {
        Some((unit, way)) => (unit, way),
        None if matches!(rest, "faster" | "slower") => ("", rest),
        None => (rest, ""),
    };
    let size = match unit {
        "octave" | "octaves" if !way.is_empty() && n >= 0.0 => n,
        // "half as fast" is a factor below 1, but "0.5 times faster" could mean anything.
        "" | "x" | "times" if n > 0.0 && (way.is_empty() || n >= 1.0) => n.log2(),
        _ => return None,
    };
    match way {
        "" | "faster" => Some(size),
        "slower" => Some(-size),
        _ => None,
    }
}

/// The step from C of the note name that `text` begins with, and what follows: "bb2" gives 10 and "2".
fn note(text: &str) -> Option<(i32, &str)> {
    let step = match text.as_bytes().first()? {
        b'c' => 0,
        b'd' => 2,
        b'e' => 4,
        b'f' => 5,
        b'g' => 7,
        b'a' => 9,
        b'b' => 11,
        _ => return None,
    };
    let rest = &text[1..];
    Some(if let Some(rest) = rest.strip_prefix('#') {
        (step + 1, rest)
    } else if let Some(rest) = rest.strip_prefix('b') {
        (step - 1, rest)
    } else {
        (step, rest)
    })
}

/// The key of "C4", "f#3", "Bb2", "60" or "C4 (60)", where the name counts.
fn key(text: &str) -> Option<f64> {
    if number(text).is_some() {
        return amount(text, &[]);
    }
    let name = match text.split_once(" (") {
        Some((name, number)) => {
            amount(number.strip_suffix(')')?, &[])?;
            name
        }
        None => text,
    };
    let (step, octave) = note(name)?;
    let octave: i32 = octave.parse().ok().filter(|o| (-2..=10).contains(o))?;
    Some(f64::from(12 * (octave + 1) + step))
}

/// A rate as people write it: "every 10 min" below one a minute, "117 a minute", and with the beats a
/// second behind it from five a second on: "1140 a minute (19 Hz)".
pub(crate) fn rate_text(per_minute: f64) -> String {
    // Everything follows from the rounded number, so that the text reads back as the same text.
    let n: f64 = short(per_minute).parse().unwrap_or_default();
    if n < 1.0 && short(1.0 / per_minute) != "1" {
        return Measured::EveryMinutes(1.0 / per_minute).text();
    }
    let text = Measured::PerMinute(n.max(1.0)).text();
    if n < 300.0 {
        text
    } else {
        format!("{text} ({})", Measured::Hertz(n / 60.0).text())
    }
}

impl Param {
    /// Whether the value is a whole number.
    pub const fn is_stepped(&self) -> bool {
        matches!(
            self.unit,
            Unit::Choice(_) | Unit::Rhythm | Unit::Count(..) | Unit::UpTo | Unit::Key
        )
    }

    /// `value` as this parameter takes it: moved into the range, and to the nearest whole number
    /// where only whole numbers count. Nothing for NaN and infinity.
    pub fn accept(&self, value: f64) -> Option<f64> {
        if !value.is_finite() {
            return None;
        }
        let value = value.clamp(self.min, self.max);
        // + 0.0 turns −0 into 0.
        Some(
            if self.is_stepped() {
                value.round()
            } else {
                value
            } + 0.0,
        )
    }

    /// The names in files of the values of a list, else nothing.
    pub(crate) fn choice_id(&self, value: f64) -> Option<&'static str> {
        let i = value as usize;
        match self.unit {
            Unit::Choice(of) => of.get(i).map(|c| c.0),
            Unit::Rhythm if i == 0 => Some("typed"),
            Unit::Rhythm => RHYTHMS.get(i - 1).map(|r| r.id),
            _ => None,
        }
    }

    fn choice_name(&self, i: usize) -> Option<String> {
        match self.unit {
            Unit::Choice(of) => of.get(i).map(|c| c.1.to_owned()),
            Unit::Rhythm if i == 0 => Some("Typed rate".to_owned()),
            Unit::Rhythm => RHYTHMS
                .get(i - 1)
                .map(|r| format!("{}: {}", r.name, r.measured.text())),
            _ => None,
        }
    }

    /// `value` in words, with its unit: "every step", "C4 (60)", "600 times faster".
    ///
    /// ```
    /// use rhythm_sequencer_clap::{LANE_PARAMS, Lane};
    ///
    /// let speed = &LANE_PARAMS[Lane::Speed as usize];
    /// assert_eq!(speed.text(3.0), "8 times faster");
    /// assert_eq!(speed.read("600 times faster"), Some(600f64.log2()));
    /// assert_eq!(speed.read("1/4"), Some(-2.0));
    /// assert_eq!(speed.read("quick"), None);
    /// ```
    pub fn text(&self, value: f64) -> String {
        let value = self.accept(value).unwrap_or(self.default);
        match self.unit {
            Unit::Choice(_) | Unit::Rhythm => self.choice_name(value as usize).unwrap_or_default(),
            Unit::PerMinute => rate_text(value.exp2()),
            Unit::Octave => {
                let low = short(value.exp2());
                let high = short(2.0 * low.parse::<f64>().unwrap_or_default());
                format!("{low} to {high} a minute")
            }
            Unit::Factor => factor_text(value.exp2()),
            Unit::Count(one, many, none) => match value as u32 {
                0 if !none.is_empty() => none.to_owned(),
                1 if !one.is_empty() => format!("1 {one}"),
                n if !many.is_empty() => format!("{n} {many}"),
                n => n.to_string(),
            },
            Unit::UpTo => format!("up to {value}"),
            Unit::Percent => format!("{} %", short(value)),
            Unit::Decibel => format!("{} dB", short(value)),
            Unit::Key => format!("{} ({value})", note_name(value as i64)),
            Unit::Pan => match short(value).as_str() {
                "0" => "middle".to_owned(),
                n => match n.strip_prefix('-') {
                    Some(n) => format!("{n} % left"),
                    None => format!("{n} % right"),
                },
            },
            Unit::Shift => match short(value).as_str() {
                "0" => "none".to_owned(),
                n => {
                    let (n, way) = n.strip_prefix('-').map_or((n, "later"), |n| (n, "earlier"));
                    let word = if n == "1" { "step" } else { "steps" };
                    format!("{n} {word} {way}")
                }
            },
            Unit::Plays if value == 0.0 => "nothing".to_owned(),
            Unit::Plays => format!("{} a minute", short(value)),
        }
    }

    /// What it takes, in words: the names of a list as files have them, or the two ends of the range.
    ///
    /// ```
    /// use rhythm_sequencer_clap::{LANE_PARAMS, Lane};
    ///
    /// assert_eq!(LANE_PARAMS[Lane::Time as usize].allowed(), "real, speed, fold");
    /// assert_eq!(LANE_PARAMS[Lane::Steps as usize].allowed(), "from 1 step up to 32 steps");
    /// ```
    pub fn allowed(&self) -> String {
        match self.unit {
            Unit::Choice(_) | Unit::Rhythm => {
                let ids = (0..=self.max as usize).filter_map(|i| self.choice_id(i as f64));
                ids.collect::<Vec<_>>().join(", ")
            }
            Unit::Plays => "nothing: the plugin sets it".to_owned(),
            Unit::UpTo => format!("from {} up to {}", self.min, self.max),
            _ => format!("from {} up to {}", self.text(self.min), self.text(self.max)),
        }
    }

    /// The value a text stands for, as [`text`](Self::text) writes it or shorter, without moving it
    /// into the range. A list also takes the names used in files. Nothing for a text with a word or a
    /// sign that this parameter does not know.
    pub fn read(&self, text: &str) -> Option<f64> {
        let text = &*text.trim().to_lowercase();
        // How saved states write a rate or a factor, so that it comes back to the last bit.
        if let Some(power) = text.strip_prefix("2^").filter(|_| self.is_power()) {
            return amount(power, &[]).filter(|v| v.is_finite());
        }
        let value = match self.unit {
            Unit::Choice(_) | Unit::Rhythm => (0..=self.max as usize)
                .find(|&i| {
                    self.choice_id(i as f64) == Some(text)
                        || self
                            .choice_name(i)
                            .is_some_and(|name| name.to_lowercase() == text)
                })
                .map(|i| i as f64)
                // The root's list has the sharps; people also write the flats.
                .or_else(|| match note(text) {
                    Some((step, "")) if self.key == "root" => Some(step.rem_euclid(12).into()),
                    _ => None,
                }),
            Unit::PerMinute => rate(text).map(f64::log2),
            Unit::Octave => octave(text).map(f64::log2),
            Unit::Factor => factor(text),
            Unit::Count(_, _, none) if !none.is_empty() && text == none => Some(0.0),
            Unit::Count(one, many, _) => amount(text, &[one, many]),
            Unit::UpTo => amount(text.strip_prefix("up to ").unwrap_or(text), &[]),
            Unit::Percent => amount(text, &["%"]),
            Unit::Decibel => amount(text, &["db"]),
            Unit::Key => key(text),
            Unit::Pan if text == "middle" => Some(0.0),
            Unit::Pan => toward(number(text), &["%"], ["left", "right"]),
            Unit::Shift if text == "none" => Some(0.0),
            Unit::Shift => toward(fraction(text), &["steps", "step"], ["earlier", "later"]),
            // "72 a minute: 146 a minute, 1 octave …": what stands behind the colon explains.
            Unit::Plays => match text.split(':').next() {
                Some("nothing") => Some(0.0),
                plays => amount(plays.unwrap_or_default(), &["a minute"]),
            },
        };
        value.filter(|v| v.is_finite())
    }

    /// Whether the value stands in a list, where a newer version of this crate can have more.
    pub(crate) const fn is_list(&self) -> bool {
        matches!(self.unit, Unit::Choice(_) | Unit::Rhythm)
    }

    /// Whether the value is the base-2 logarithm of what people write.
    pub(crate) const fn is_power(&self) -> bool {
        matches!(self.unit, Unit::PerMinute | Unit::Octave | Unit::Factor)
    }

    /// What is wrong with `value`, if it is outside the range or no whole number where one is needed.
    fn problem(&self, value: f64) -> Option<String> {
        if self.unit == Unit::Plays {
            Some("is set by the plugin".to_owned())
        } else if !(self.min..=self.max).contains(&value) {
            Some(match self.is_list() {
                true => format!("must be one of {}", self.allowed()),
                false => format!("must be {}", self.allowed()),
            })
        } else if self.is_stepped() && value.fract() != 0.0 {
            Some("must be a whole number".to_owned())
        } else {
            None
        }
    }
}

/// "600 times faster", "4 times slower" or "unchanged".
pub(crate) fn factor_text(factor: f64) -> String {
    let (n, way) = if factor < 1.0 {
        (1.0 / factor, "slower")
    } else {
        (factor, "faster")
    };
    match short(n).as_str() {
        "1" => "unchanged".to_owned(),
        n => format!("{n} times {way}"),
    }
}

impl Measured {
    /// The number as it was reported: "146 a minute", "every 10 min", "19 Hz", "27.48 to 61.51 h".
    pub fn text(&self) -> String {
        match *self {
            Self::PerMinute(n) => format!("{} a minute", short(n)),
            Self::EveryMinutes(n) => format!("every {} min", short(n)),
            Self::Hertz(n) => format!("{} Hz", short(n)),
            Self::Once(hours) => format!(
                "once, {} to {} h",
                hours.first().copied().unwrap_or_default(),
                hours.last().copied().unwrap_or_default()
            ),
        }
    }
}

/// The values of all parameters.
#[derive(Debug, Clone)]
pub struct Values {
    numbers: [f64; PARAMS],
    /// The parameters that somebody set, as against those that only have a value to start from. A
    /// saved state needs it: see [`Patch::to_json`](crate::Patch::to_json).
    chosen: [bool; PARAMS],
}

/// Two are equal when their numbers are, whoever set them.
impl PartialEq for Values {
    fn eq(&self, other: &Self) -> bool {
        self.numbers == other.numbers
    }
}

impl Default for Values {
    /// The values of a new plugin: lane 1 is on and the others are off, and each lane begins on a note
    /// of its own, an octave or more from the next.
    fn default() -> Self {
        let mut values = Self::blank();
        values.fill(Lane::On.index(0), 1.0);
        values
    }
}

impl Values {
    /// A new plugin's values with every lane off: what a file starts from.
    pub(crate) fn blank() -> Self {
        let mut numbers = std::array::from_fn(|i| param(i).0.default);
        for (lane, key) in LOWEST.into_iter().enumerate() {
            numbers[Lane::Key.index(lane)] = key;
        }
        Self::restore(numbers, [false; PARAMS])
    }

    /// Values from numbers that were in a `Values` before.
    pub(crate) fn restore(numbers: [f64; PARAMS], chosen: [bool; PARAMS]) -> Self {
        Self { numbers, chosen }
    }

    /// Whether parameter `index` was set by a file or since, and does not only have the value of a new
    /// plugin.
    ///
    /// # Panics
    ///
    /// When there is no such parameter: `index` must be below [`PARAMS`].
    pub fn is_chosen(&self, index: usize) -> bool {
        self.chosen[index]
    }

    /// Gives parameter `index` a value to start from, moved into its range, that nobody chose.
    pub(crate) fn fill(&mut self, index: usize, value: f64) {
        if let Some(value) = param(index).0.accept(value) {
            self.numbers[index] = value;
        }
    }

    /// Why parameter `index` changes nothing with these settings, if that is so.
    ///
    /// ```
    /// use rhythm_sequencer_clap::{Lane, Values};
    ///
    /// let mut values = Values::default();
    /// values.write("lane1.speed", "600 times faster")?;
    /// let speed = Lane::Speed.index(0);
    /// assert_eq!(values.idle(speed).as_deref(), Some("counts only when lane1.time is speed"));
    /// values.write("lane1.time", "speed")?;
    /// assert_eq!(values.idle(speed), None);
    /// # Ok::<(), rhythm_sequencer_clap::SequencerError>(())
    /// ```
    ///
    /// # Panics
    ///
    /// When there is no such parameter: `index` must be below [`PARAMS`].
    pub fn idle(&self, index: usize) -> Option<String> {
        let (_, Some(lane)) = param(index) else {
            return None;
        };
        let values = self.lane(lane);
        if index == Lane::On.index(lane) {
            None
        } else if values[Lane::On as usize] == 0.0 {
            Some(format!("counts only when lane{}.on is on", lane + 1))
        } else {
            let (_, need, _) = need(index).filter(|n| !n.2(&values))?;
            Some(format!("counts only when lane{}.{need}", lane + 1))
        }
    }

    /// The value of parameter `index`.
    ///
    /// # Panics
    ///
    /// When there is no such parameter: `index` must be below [`PARAMS`].
    pub fn get(&self, index: usize) -> f64 {
        self.numbers[index]
    }

    /// Sets parameter `index` to `value`, moved into its range. False, and nothing changes, for NaN,
    /// infinity, the parameters that only the plugin sets, and an index that does not exist.
    pub fn set(&mut self, index: usize, value: f64) -> bool {
        if index >= PARAMS {
            return false;
        }
        let (param, _) = param(index);
        match param.accept(value) {
            Some(value) if param.unit != Unit::Plays => {
                self.numbers[index] = value;
                self.chosen[index] = true;
                true
            }
            _ => false,
        }
    }

    /// Sets a parameter by its name in files from a text: `values.write("lane1.rate", "every 10 min")`.
    ///
    /// ```
    /// use rhythm_sequencer_clap::{Lane, Values};
    ///
    /// let mut values = Values::default();
    /// values.write("lane2.on", "on")?;
    /// values.write("lane2.rhythm", "human-sperm")?;
    /// values.write("lane2.key", "C5")?;
    /// assert_eq!(values.get(Lane::Key.index(1)), 72.0);
    /// assert!(values.write("lane2.steps", "33").is_err()); // 32 is the longest pattern
    /// # Ok::<(), rhythm_sequencer_clap::SequencerError>(())
    /// ```
    pub fn write(&mut self, key: &str, text: &str) -> Result<()> {
        let index = index_of(key).ok_or_else(|| {
            SequencerError::new(key, "is no parameter; docs/parameters.md lists them all")
        })?;
        let value = param(index).0.read(text);
        self.put(index, value, format_args!("{text:?}"))
    }

    /// Sets parameter `index` to a value that was read from `got`, or says why not.
    pub(crate) fn put(
        &mut self,
        index: usize,
        value: Option<f64>,
        got: impl std::fmt::Display,
    ) -> Result<()> {
        let (param, _) = param(index);
        let why = match value {
            None => format!("cannot be read from {got}; it takes {}", param.allowed()),
            Some(value) => match param.problem(value) {
                Some(problem) => format!("{problem}, got {got}"),
                None => {
                    self.numbers[index] = value + 0.0;
                    self.chosen[index] = true;
                    return Ok(());
                }
            },
        };
        Err(SequencerError::new(&param_key(index), why))
    }

    /// The values of one lane (from 0), in the order of [`LANE_PARAMS`].
    ///
    /// # Panics
    ///
    /// When there is no such lane: `lane` must be below [`LANES`].
    pub fn lane(&self, lane: usize) -> [f64; LANE_PARAMS.len()] {
        std::array::from_fn(|i| self.numbers[GLOBAL_PARAMS.len() + lane * LANE_PARAMS.len() + i])
    }

    /// The text of parameter `index` at `value`. For "Plays", when `value` is what the lane plays with
    /// these settings at the tempo `bpm`, it also says what was done to the measured rate.
    pub fn text(&self, index: usize, value: f64, bpm: f64) -> String {
        let (param, lane) = param(index);
        if let (Unit::Plays, Some(lane)) = (param.unit, lane)
            && let (plays, Some(how)) = lane_text(&self.lane(lane), bpm)
            && short(value) == short(plays)
        {
            return format!("{}: {how}", param.text(value));
        }
        param.text(value)
    }
}

/// The index of the parameter called `key` in files.
pub(crate) fn index_of(key: &str) -> Option<usize> {
    match key.split_once('.') {
        None => GLOBAL_PARAMS.iter().position(|p| p.key == key),
        Some((lane, key)) => {
            let lane: usize = lane.strip_prefix("lane")?.parse().ok()?;
            let place = LANE_PARAMS.iter().position(|p| p.key == key)?;
            (1..=LANES)
                .contains(&lane)
                .then(|| GLOBAL_PARAMS.len() + (lane - 1) * LANE_PARAMS.len() + place)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_and_their_names_agree() {
        assert_eq!(Global::Level as usize + 1, GLOBAL_PARAMS.len());
        assert_eq!(Lane::Plays as usize + 1, LANE_PARAMS.len());
        assert_eq!(LANE_PARAMS[Lane::Repeat as usize].key, "repeat");
        assert_eq!(LANE_PARAMS[Lane::Gate as usize].key, "gate");
        assert_eq!(LANE_PARAMS[Lane::Shift as usize].key, "shift");
        let mut ids = std::collections::BTreeSet::new();
        for i in 0..PARAMS {
            assert!(ids.insert(param_id(i)));
            assert_eq!(param_index(param_id(i)), Some(i));
            assert_eq!(index_of(&param_key(i)), Some(i), "{}", param_key(i));
            let (p, _) = param(i);
            assert!((p.min..=p.max).contains(&p.default) && p.accept(p.default) == Some(p.default));
        }
        for id in [8, 999, 1027, 9000, 8027, u32::MAX] {
            assert_eq!(param_index(id), None, "{id}");
        }
        assert_eq!(index_of("lane0.on"), None);
        assert_eq!(index_of("lane9.on"), None);
    }

    /// Every text a host can be shown reads back as a value with the same text, across the range.
    #[test]
    fn texts_read_back() {
        for i in 0..GLOBAL_PARAMS.len() + LANE_PARAMS.len() {
            let (p, _) = param(i);
            let mut seen = std::collections::BTreeSet::new();
            for step in 0..=1000 {
                let value = p.min + (p.max - p.min) * f64::from(step) / 1000.0;
                let text = p.text(value);
                let read = p.read(&text).and_then(|v| p.accept(v));
                let read = read.unwrap_or_else(|| panic!("{}: {text:?} does not read", p.key));
                assert_eq!(p.text(read), text, "{}: {value}", p.key);
                assert_eq!(p.read(&p.text(read)).and_then(|v| p.accept(v)), Some(read));
                assert!(
                    (read - value).abs()
                        <= (p.max - p.min) * 6e-4 + 0.5 * f64::from(p.is_stepped())
                );
                seen.insert(text);
            }
            let all = if p.is_stepped() {
                p.max - p.min + 1.0
            } else {
                500.0
            };
            assert!(
                seen.len() as f64 >= all.min(1000.0),
                "{}: {} texts",
                p.key,
                seen.len()
            );
        }
    }

    #[test]
    fn what_people_type() {
        let lane = |p: Lane, text: &str| LANE_PARAMS[p as usize].read(text);
        for (text, per_minute) in [
            ("117", 117.0),
            ("117 bpm", 117.0),
            ("2 Hz", 120.0),
            ("every 10 min", 0.1),
            ("30 s", 2.0),
            ("Every 2 Hours", 1.0 / 120.0),
            ("500 ms", 120.0),
        ] {
            assert_eq!(
                lane(Lane::Rate, text),
                Some(f64::log2(per_minute)),
                "{text}"
            );
        }
        for text in [
            "",
            "fast",
            "0",
            "-3",
            "10 parsecs",
            "every",
            "1e400",
            "nan",
            "inf",
        ] {
            assert_eq!(lane(Lane::Rate, text), None, "{text}");
        }
        assert_eq!(lane(Lane::Key, "é"), None);
        assert_eq!(lane(Lane::Key, "C99999999999"), None);
        assert_eq!(lane(Lane::Rhythm, "human-sperm"), Some(9.0));
        // Longer than any text a host or a file can bring: no reader goes over it more than a few times.
        for piece in ["1 (", "every ", "1/", "9", " to ", "b"] {
            let long = piece.repeat(300_000);
            for p in &LANE_PARAMS {
                assert_eq!(p.read(&long), None, "{} from many {piece:?}", p.key);
            }
        }
    }

    #[test]
    fn values_refuse_what_is_no_number() {
        let mut values = Values::default();
        let gate = Lane::Gate.index(3);
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(!values.set(gate, bad));
        }
        assert!(values.set(gate, 1e9) && values.get(gate) == 400.0);
        assert!(values.set(Lane::Steps.index(0), 3.6) && values.get(Lane::Steps.index(0)) == 4.0);
        assert!(!values.set(Lane::Plays.index(0), 5.0));
        assert!(!values.set(PARAMS, 5.0));
        assert!(values.write("lane4.steps", "2.5").is_err());
        assert!(values.write("lane4.plays", "5").is_err());
        for (key, text, says) in [
            ("lane4.nothing", "5", "docs/parameters.md"),
            ("lane4.time", "folded", "real, speed, fold"),
            ("lane4.rhythm", "human-heart", "typed, human-cardiac-6w"),
            (
                "lane4.speed",
                "fast",
                "from 64 times slower up to 1048576 times faster",
            ),
            (
                "lane4.steps",
                "33",
                "from 1 step up to 32 steps, got \"33\"",
            ),
        ] {
            let error = values.write(key, text).unwrap_err();
            assert!(error.to_string().contains(says), "{error}");
            assert_eq!(error.name(), key);
        }
    }

    /// Every default is in its range, only lane 1 is on, and no two lanes share a note.
    #[test]
    fn each_new_lane_has_an_octave_of_its_own() {
        let values = Values::default();
        let mut taken = std::collections::BTreeSet::new();
        for lane in 0..LANES {
            assert_eq!(values.get(Lane::On.index(lane)), f64::from(lane == 0));
            assert!(taken.insert(values.get(Lane::Key.index(lane)) as u32 / 12));
        }
        assert!((0..PARAMS).all(|i| !values.is_chosen(i)));
    }
}
