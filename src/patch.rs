// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Saved states and presets: one JSON format, `rhythm-sequencer@1`.
//!
//! ```
//! # let file = r#"
//! {
//!   "schema": "rhythm-sequencer@1",
//!   "name": "Ten minutes, six hundred times faster",
//!   "about": "One line for people.",
//!   "source": "Taylor et al. 1993, doi:10.1093/oxfordjournals.humrep.a137999",
//!   "tempo": 90,
//!   "voice": "sine",
//!   "params": {
//!     "lane1.on": "on", "lane1.rhythm": "human-calcium-fast",
//!     "lane1.time": "speed", "lane1.speed": "600 times faster", "lane1.sync": "free",
//!     "lane1.gate": 50
//!   }
//! }
//! # "#;
//! # let patch = rhythm_sequencer_clap::Patch::from_json(file)?;
//! # assert_eq!(patch.unknown().count(), 0);
//! # let (_, how) = rhythm_sequencer_clap::lane_text(&patch.values.lane(0), 120.0);
//! # assert_eq!(how.as_deref(), Some("every 10 min, 600 times faster"));
//! # Ok::<(), rhythm_sequencer_clap::SequencerError>(())
//! ```
//!
//! A parameter is a text (the one the plugin shows, or the name of a choice) or a number, which means
//! the same as the text with this number alone: `4` for `lane1.speed` is four times faster. A saved
//! state writes rates and factors as `"2^6.9"`, the plugin's own value. A parameter that is left out
//! has the value of a new plugin, with every lane off.
//! `tempo` and `voice` say how a preset is meant to be heard; they change nothing by themselves.
//!
//! What a file holds that this version does not know stays in it when it is saved again: whatever
//! the user did not touch goes back as it came. Only the sound, its level, the bypass and the kind of
//! notes belong to the session: where a preset has values for them that are unknown here, the session's
//! own are saved.

use crate::params::{Global, Lane, PARAMS, Unit, Values, index_of, param, param_key};
use crate::{GLOBAL_PARAMS, LANES, Result, SequencerError};
use serde_json::{Map, Value, json};

/// The name of the format.
pub const SCHEMA: &str = "rhythm-sequencer";
/// The version of the format that this crate writes for its own files.
///
/// It goes up when something old gets a new meaning or a wider range: an older version of this crate
/// then takes what it can into its own range and gives the file back with the numbers and the version
/// it had. A new parameter, a new rhythm or a new choice in any other list needs no new version: an
/// older one keeps its name aside, plays the value of a new plugin in its place and says so
/// ([`Patch::unknown`]).
pub const SCHEMA_VERSION: u32 = 1;
/// The longest file that is read, 1 MB.
pub const MAX_PATCH_BYTES: usize = 1 << 20;

/// The parameters of a session that a preset leaves as they are unless it names them.
const SESSION: [Global; 4] = [
    Global::Bypass,
    Global::Dialect,
    Global::Sound,
    Global::Level,
];

macro_rules! presets {
    ($($id:literal),* $(,)?) => {
        /// The built-in presets: the names of the files in `presets/`, and their contents.
        pub const PRESETS: &[(&str, &str)] = &[
            $(($id, include_str!(concat!("../presets/", $id, ".json")))),*
        ];
    };
}

presets![
    "three-weeks",
    "six-weeks-real-rate",
    "calcium-600-times-faster",
    "seven-against-two",
    "two-fluids",
    "cilia-shimmer",
    "slow-bass",
    "first-divisions",
    "divisions-over-a-pulse",
    "four-five-six",
    "tresillo",
    "slow-tide",
    "minimal-techno",
    "lo-fi-swing",
    "two-species",
    "glass-rain",
    "five-weeks",
    "own-speeds",
];

/// A saved state or a preset.
#[derive(Debug, Clone, PartialEq)]
pub struct Patch {
    /// The preset's name.
    pub name: Option<String>,
    /// What it is, in a line.
    pub about: Option<String>,
    /// Where its rates come from.
    pub source: Option<String>,
    /// The tempo it is meant for, in quarter notes a minute, from 20 to 400.
    pub tempo: Option<f64>,
    /// The built-in sound that suits it: `sine` for long notes, `pluck` for short ones.
    pub voice: Option<&'static str>,
    /// The parameters.
    pub values: Values,
    /// The version of the format that the file had, if that is later than this crate's.
    version: u32,
    /// What this version does not know: fields, parameters and values.
    kept: Map<String, Value>,
}

impl Default for Patch {
    fn default() -> Self {
        Self::new(Values::default())
    }
}

fn wrong(what: &str, why: impl std::fmt::Display) -> SequencerError {
    SequencerError::new(what, why)
}

impl Patch {
    /// A state with these values and nothing else.
    pub fn new(values: Values) -> Self {
        Self {
            name: None,
            about: None,
            source: None,
            tempo: None,
            voice: None,
            values,
            version: SCHEMA_VERSION,
            kept: Map::new(),
        }
    }

    /// The built-in preset called `id`, one of [`PRESETS`].
    pub fn preset(id: &str) -> Result<Self> {
        let (_, text) = PRESETS.iter().find(|p| p.0 == id).ok_or_else(|| {
            let all: Vec<&str> = PRESETS.iter().map(|p| p.0).collect();
            wrong(
                "preset",
                format_args!("{id:?} does not exist; there are {}", all.join(", ")),
            )
        })?;
        Self::from_json(text)
    }

    /// Reads a file. A parameter or a choice that this version does not know is kept aside, and
    /// [`unknown`](Self::unknown) names it. A number out of its range and a text that cannot be read are
    /// errors; in a file of a later version the number is moved into the range, and both are kept too.
    pub fn from_json(text: &str) -> Result<Self> {
        if text.len() > MAX_PATCH_BYTES {
            return Err(wrong(
                "file",
                format_args!(
                    "must have at most {MAX_PATCH_BYTES} bytes, got {}",
                    text.len()
                ),
            ));
        }
        let Value::Object(mut file) = serde_json::from_str(text)
            .map_err(|e| wrong("file", format_args!("is no JSON: {e}")))?
        else {
            return Err(wrong("file", "must hold a JSON object"));
        };
        let schema = file.remove("schema");
        let version = schema
            .as_ref()
            .and_then(Value::as_str)
            .and_then(|s| {
                s.strip_prefix(SCHEMA)?
                    .strip_prefix('@')?
                    .parse::<u32>()
                    .ok()
            })
            .filter(|&v| v >= 1)
            .ok_or_else(|| {
                wrong(
                    "schema",
                    format_args!(
                        "must be {SCHEMA:?} with a version, such as {SCHEMA}@{SCHEMA_VERSION}"
                    ),
                )
            })?;
        let mut line = |name: &str| match file.remove(name) {
            None => Ok(None),
            Some(Value::String(text)) => Ok(Some(text)),
            Some(_) => Err(wrong(name, "must be a text")),
        };
        let mut patch = Self {
            name: line("name")?,
            about: line("about")?,
            source: line("source")?,
            version: version.max(SCHEMA_VERSION),
            ..Self::new(Values::blank())
        };
        let newer = version > SCHEMA_VERSION;
        if let Some(tempo) = file.remove("tempo") {
            patch.tempo = tempo.as_f64().filter(|t| (20.0..=400.0).contains(t));
            if patch.tempo.is_none() && newer {
                file.insert("tempo".to_owned(), tempo);
            } else if patch.tempo.is_none() {
                let why = format_args!("must be from 20 to 400 beats a minute, got {tempo}");
                return Err(wrong("tempo", why));
            }
        }
        if let Some(voice) = file.remove("voice") {
            let sound = &GLOBAL_PARAMS[Global::Sound.index()];
            let read = voice.as_str().and_then(|v| sound.read(v));
            patch.voice = read.filter(|&v| v != 0.0).and_then(|v| sound.choice_id(v));
            if patch.voice.is_none() && (voice.is_string() || newer) {
                file.insert("voice".to_owned(), voice);
            } else if patch.voice.is_none() {
                return Err(wrong("voice", "must be the name of a built-in sound"));
            }
        }
        let params = match file.remove("params") {
            None => Map::new(),
            Some(Value::Object(params)) => params,
            Some(_) => return Err(wrong("params", "must be an object")),
        };
        let mut unknown = Map::new();
        for (key, value) in params {
            let known = match index_of(&key).filter(|&i| param(i).0.unit != Unit::Plays) {
                Some(index) => patch.read(index, &value, newer)?,
                None => false,
            };
            if !known {
                unknown.insert(key, value);
            }
        }
        patch.kept = file;
        if !unknown.is_empty() {
            patch
                .kept
                .insert("params".to_owned(), Value::Object(unknown));
        }
        Ok(patch)
    }

    /// Sets one parameter from a file. False when the value is to be kept as it is in the file, because
    /// a later version may know more than this one.
    fn read(&mut self, index: usize, value: &Value, newer: bool) -> Result<bool> {
        let (param, _) = param(index);
        let number = match value {
            Value::Number(n) if param.is_power() => n.as_f64().filter(|n| *n > 0.0).map(f64::log2),
            Value::Number(n) => n.as_f64(),
            Value::String(text) => param.read(text),
            _ => None,
        };
        match self.values.put(index, number, value) {
            Ok(()) => Ok(true),
            Err(_) if newer => {
                // The nearest number plays in its place, but no entry of a list is near another.
                if let Some(number) = number.filter(|_| !param.is_list()) {
                    self.values.fill(index, number);
                }
                Ok(false)
            }
            Err(_) if param.is_list() && value.is_string() => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// The names in the file that this version does not know or whose value it cannot take: fields,
    /// parameters, choices. They are kept, but do nothing. Only a number out of range, in a file of a
    /// later version, does something, unless the parameter is a list: the nearest one in range plays.
    /// In a preset they are usually misspelt.
    pub fn unknown(&self) -> impl Iterator<Item = &str> {
        let fields = self.kept.keys().filter(|key| *key != "params");
        let params = self.kept.get("params").and_then(Value::as_object);
        fields
            .chain(params.into_iter().flat_map(Map::keys))
            .map(String::as_str)
    }

    /// How the preset is meant to be heard, if it says so: "72 beats a minute, Sine".
    pub fn made_for(&self) -> Option<String> {
        let tempo = self.tempo.map(|t| format!("{t} beats a minute"));
        let sound = &GLOBAL_PARAMS[Global::Sound.index()];
        let voice = self
            .voice
            .and_then(|v| sound.read(v))
            .map(|v| sound.text(v));
        let parts: Vec<String> = tempo.into_iter().chain(voice).collect();
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    /// The values after loading this as a preset over `now`: bypass, the kind of notes, the built-in
    /// sound and its level stay as they are, unless the file gives them a value that is known here. The
    /// session's value is then saved in place of what the file had.
    pub fn over(&self, now: &Values) -> Values {
        let mut values = self.values.clone();
        for index in SESSION.map(Global::index) {
            if !values.is_chosen(index) {
                values.set(index, now.get(index));
            }
        }
        values
    }

    /// A state with `values` that keeps what this file holds and this version does not know, without
    /// the texts of a preset.
    pub fn as_state(&self, values: Values) -> Self {
        Self {
            version: self.version,
            kept: self.kept.clone(),
            ..Self::new(values)
        }
    }

    /// The whole state as JSON. What the file held and this version does not know goes back as it was,
    /// with the version of the format that the file had. A parameter that was set since the file was
    /// read has its new value, also when that is the one it had here all the time.
    ///
    /// ```
    /// use rhythm_sequencer_clap::Patch;
    ///
    /// let newer = r#"{"schema": "rhythm-sequencer@1",
    ///     "params": {"lane1.colour": "red", "lane1.rhythm": "human-cardiac-12w"}}"#;
    /// let mut patch = Patch::from_json(newer)?;
    /// assert_eq!(patch.unknown().collect::<Vec<_>>(), ["lane1.colour", "lane1.rhythm"]);
    /// assert!(patch.to_json().contains(r#""lane1.rhythm": "human-cardiac-12w""#));
    ///
    /// patch.values.write("lane1.rhythm", "human-cardiac-7w")?;
    /// assert!(patch.to_json().contains(r#""lane1.rhythm": "human-cardiac-7w""#));
    /// assert!(patch.to_json().contains(r#""lane1.colour": "red""#));
    /// # Ok::<(), rhythm_sequencer_clap::SequencerError>(())
    /// ```
    pub fn to_json(&self) -> String {
        let mut file = self.kept.clone();
        let mut params = match file.remove("params") {
            Some(Value::Object(unknown)) => unknown,
            _ => Map::new(),
        };
        for index in 0..PARAMS {
            let (p, _) = param(index);
            if p.unit == Unit::Plays {
                continue;
            }
            let (key, value) = (param_key(index), self.values.get(index));
            if params.contains_key(&key) && !self.values.is_chosen(index) {
                continue;
            }
            let value = match p.choice_id(value) {
                Some(id) => json!(id),
                None if p.is_power() => json!(format!("2^{value}")),
                None if value.fract() == 0.0 => json!(value as i64),
                None => json!(value),
            };
            params.insert(key, value);
        }
        file.insert(
            "schema".to_owned(),
            json!(format!("{SCHEMA}@{}", self.version)),
        );
        for (key, value) in [
            ("name", self.name.as_ref().map(|t| json!(t))),
            ("about", self.about.as_ref().map(|t| json!(t))),
            ("source", self.source.as_ref().map(|t| json!(t))),
            ("tempo", self.tempo.map(|t| json!(t))),
            ("voice", self.voice.map(|t| json!(t))),
        ] {
            if let Some(value) = value {
                file.insert(key.to_owned(), value);
            }
        }
        file.insert("params".to_owned(), Value::Object(params));
        serde_json::to_string_pretty(&Value::Object(file)).unwrap_or_default() + "\n"
    }

    /// The rhythms of the lanes that are on, each once.
    pub fn rhythms(&self) -> Vec<&'static crate::Rhythm> {
        let mut found: Vec<&'static crate::Rhythm> = Vec::new();
        for lane in 0..LANES {
            let values = self.values.lane(lane);
            if values[Lane::On as usize] != 0.0
                && let Some(rhythm) = crate::plan::lane_rhythm(&values)
                && !found.contains(&rhythm)
            {
                found.push(rhythm);
            }
        }
        found
    }
}
