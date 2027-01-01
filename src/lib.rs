// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! # Rhythm Sequencer
//!
//! A CLAP plugin that plays measured biological rhythms as notes inside a music program,
//! and the parts it is made of, for use without a host.
//!
//! - [`RHYTHMS`]: the measured rates, each with its source.
//! - [`plan`]: what is done to a rate before it plays: a factor or whole octaves, then the
//!   nearest small ratio to the tempo.
//! - [`Sequencer`]: eight lanes of steps, turned into notes at exact samples. What it plays
//!   is a function of the song position, so a loop played twice is the same both times.
//! - [`Player`]: the sequencer with its small built-in sound.
//! - [`Values`], [`Patch`] and [`PRESETS`]: parameters, saved states and presets.
//! - [`score`]: the notes as `score@1`, the project's format for composed music.
//! - `plugin` (feature `plugin`, on by default): the CLAP plugin itself.
//!
//! Part of [Frequencies of Life](https://chethandvg.github.io/frequencies-of-life/);
//! `claims.yaml` lists what is proved, tested and referenced.
//!
//! ```
//! use rhythm_sequencer_clap::{Patch, Player, Transport};
//!
//! let mut player = Player::new(48_000.0)?;
//! player.set_all(&Patch::preset("three-weeks")?.values);
//! player.transport(&Transport { playing: true, tempo: 120.0, beats: Some(0.0), ..Transport::default() });
//! player.update();
//! let mut notes = 0;
//! player.run(0, 48_000, None, &mut |event| notes += u32::from(event.on));
//! assert!(notes > 0);
//! # Ok::<(), rhythm_sequencer_clap::SequencerError>(())
//! ```

mod params;
mod patch;
mod plan;
#[cfg(feature = "plugin")]
pub mod plugin;
mod rhythm;
mod score;
mod sequencer;
mod voice;

pub use params::{
    GLOBAL_PARAMS, Global, LANE_PARAMS, LANES, Lane, PARAMS, Param, Unit, Values, param, param_id,
    param_index, param_key, param_needs,
};
pub use patch::{MAX_PATCH_BYTES, PRESETS, Patch, SCHEMA, SCHEMA_VERSION};
pub use plan::{
    Lock, MAX_STEPS_PER_MINUTE, Plan, Time, lane_plan, lane_rhythm, lane_text, nearest_lock, plan,
};
pub use rhythm::{Measured, RHYTHMS, Rhythm};
pub use score::score;
pub use sequencer::{Clock, Loop, NoteEvent, SEEK_SECONDS, Sequencer, Transport};
pub use voice::Player;

use std::fmt;

/// A value, a file or a setting that cannot be used, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequencerError {
    name: String,
    message: String,
}

impl SequencerError {
    pub(crate) fn new(name: &str, message: impl fmt::Display) -> Self {
        Self {
            name: name.to_owned(),
            message: format!("{name} {message}"),
        }
    }

    /// The argument, parameter or part of a file that was wrong.
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl fmt::Display for SequencerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for SequencerError {}

/// The result type of this crate.
pub type Result<T> = std::result::Result<T, SequencerError>;

/// The README's Rust examples, run as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeExamples;
