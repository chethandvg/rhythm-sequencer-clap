// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! What was played, as `score@1`: the form in which the project's programs hand music to each other.

use crate::params::{Global, LANES, Values};
use crate::plan::{lane_rhythm, lane_text};
use crate::sequencer::NoteEvent;
use crate::{Result, SequencerError};
use biological_harmony::{Drum, MadeBy, Meter, Note, Part, Role, SCORE_SCHEMA, Score, Tempo};

/// The drum that General MIDI has on this key.
fn drum(key: u8) -> Option<Drum> {
    Some(match key {
        35 | 36 => Drum::Kick,
        37 => Drum::Rim,
        38 | 40 => Drum::Snare,
        39 => Drum::Clap,
        42 | 44 => Drum::HatClosed,
        46 => Drum::HatOpen,
        49 | 57 => Drum::Crash,
        51 | 59 => Drum::Ride,
        70 | 82 => Drum::Shaker,
        41 | 43 | 45 => Drum::TomLow,
        47 | 48 | 50 => Drum::TomHigh,
        _ => return None,
    })
}

/// The notes of a song with one tempo as a score: a part for each lane that played, and with each note
/// the claim of its rhythm and what was done to the measured rate.
///
/// `notes` are events of [`Sequencer::run`](crate::Sequencer::run) or [`Player::run`](crate::Player::run),
/// `values` the settings they were played with. Only starts count, from beat 0 up to `length_beats`. A
/// lane on channel 10 whose keys are all General MIDI drums becomes a part of drums.
///
/// ```
/// use rhythm_sequencer_clap::{Patch, Player, Transport, score};
///
/// let values = Patch::preset("tresillo")?.values;
/// let mut player = Player::new(48_000.0)?;
/// player.set_all(&values);
/// player.transport(&Transport { playing: true, tempo: 120.0, beats: Some(0.0), ..Transport::default() });
/// let mut notes = Vec::new();
/// player.run(0, 96_000, None, &mut |note| notes.push(*note));
///
/// let score = score("Tresillo", &values, &notes, 120.0, 4.0)?;
/// assert_eq!(score.parts[0].name, "Lane 1: Cardiac activity, human embryo, 6 weeks of gestation");
/// assert_eq!(score.parts[0].notes[1].beat, 0.75);
/// # Ok::<(), rhythm_sequencer_clap::SequencerError>(())
/// ```
pub fn score(
    title: &str,
    values: &Values,
    notes: &[NoteEvent],
    bpm: f64,
    length_beats: f64,
) -> Result<Score> {
    for (name, x) in [("bpm", bpm), ("length_beats", length_beats)] {
        if !(x > 0.0 && x.is_finite()) {
            let why = format_args!("must be a finite number above 0, got {x}");
            return Err(SequencerError::new(name, why));
        }
    }
    let mut parts = Vec::new();
    for lane in 0..LANES {
        let own = notes
            .iter()
            .filter(|n| n.on && usize::from(n.lane) == lane)
            .filter(|n| (0.0..length_beats).contains(&n.beats(bpm).0));
        let own: Vec<&NoteEvent> = own.collect();
        if own.is_empty() {
            continue;
        }
        let settings = values.lane(lane);
        let rhythm = lane_rhythm(&settings);
        let (_, why) = lane_text(&settings, bpm);
        let drums = own.iter().all(|n| n.channel == 9 && drum(n.key).is_some());
        let mut notes: Vec<Note> = own
            .iter()
            .map(|n| {
                let (beat, beats) = n.beats(bpm);
                Note {
                    beat,
                    beats,
                    hz: (!drums).then(|| n.hz()),
                    midi: (!drums).then(|| f64::from(n.key) + n.detune),
                    drum: drum(n.key).filter(|_| drums),
                    velocity: n.velocity,
                    pan: n.pan,
                    claim: rhythm.map(|r| r.claim.to_owned()),
                    why: why.clone(),
                }
            })
            .collect();
        notes.sort_by(|a, b| {
            let pitch = |n: &Note| n.midi.unwrap_or_default();
            a.beat
                .total_cmp(&b.beat)
                .then(pitch(a).total_cmp(&pitch(b)))
        });
        parts.push(Part {
            name: format!(
                "Lane {}: {}",
                lane + 1,
                rhythm.map_or("Typed rate", |r| r.name)
            ),
            role: match values.get(Global::Sound.index()) {
                _ if drums => Role::Drums,
                1.0 => Role::Pad,
                _ => Role::Pluck,
            },
            notes,
        });
    }
    Ok(Score {
        schema: SCORE_SCHEMA.to_owned(),
        title: title.to_owned(),
        tempo: vec![Tempo { beat: 0.0, bpm }],
        meter: vec![Meter {
            beat: 0.0,
            beats: 4,
            unit: 4,
        }],
        length_beats,
        parts,
        made_by: MadeBy {
            software: env!("CARGO_PKG_NAME").to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            seed: Some(values.get(Global::Seed.index()) as u64),
            settings: None,
        },
    })
}
