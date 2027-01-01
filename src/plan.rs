// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! What is done to a measured rate before it plays, and the sentence that says so.

use crate::params::{LANE_PARAMS, Lane, factor_text, rate_text, short};
use crate::rhythm::{RHYTHMS, Rhythm};
use crate::{Result, SequencerError};
use biological_harmony::{Ratio, approximate};
use pitch_math::octave_fold;

/// The most steps a lane plays in a minute, 200 a second. A faster lane is silent and says so.
pub const MAX_STEPS_PER_MINUTE: f64 = 12_000.0;

/// How a rate is brought into the range where it can be heard as a rhythm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Time {
    /// Not at all.
    Real,
    /// Multiplied by a factor; below 1 is slower.
    Factor(f64),
    /// Doubled or halved until it is at least this many a minute and below twice as many.
    Octaves(f64),
}

/// A rate tied to the tempo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lock {
    /// Beats of the lane for each beat of the tempo.
    pub ratio: Ratio,
    /// The locked rate divided by the rate before, less 1: 0.02 is 2 % faster.
    pub error: f64,
}

/// What a rate becomes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    /// What the measured rate was multiplied by.
    pub factor: f64,
    /// The factor as octaves, when it came from moving by octaves.
    pub octaves: Option<i64>,
    /// Beats a minute after the factor, before the lock.
    pub per_minute: f64,
    /// The lock to the tempo, if there is one.
    pub lock: Option<Lock>,
    /// Beats a minute as they play.
    pub plays: f64,
}

/// The ratio nearest to `per_minute / bpm` whose smaller number is at most `largest`.
///
/// Of a rate faster than the tempo the ratio itself is approximated, of a slower one its inverse.
/// The locked rate is never more than `1/(2·largest)` of the rate away from it
/// (`clap:LOCK-ERROR-FAST`, `clap:LOCK-ERROR-SLOW`): at most 12.5 % with numbers up to 4, and up to
/// 50 % with whole multiples only, `largest` = 1.
///
/// ```
/// // 73 a minute (146 halved) against 120: three beats in the time of five.
/// let lock = rhythm_sequencer_clap::nearest_lock(73.0, 120.0, 4)?;
/// assert_eq!(lock.ratio.to_string(), "3/5");
/// assert!((lock.error + 0.0137).abs() < 1e-4); // 1.4 % slower
/// # Ok::<(), rhythm_sequencer_clap::SequencerError>(())
/// ```
pub fn nearest_lock(per_minute: f64, bpm: f64, largest: u32) -> Result<Lock> {
    let x = positive("per_minute", per_minute)? / positive("bpm", bpm)?;
    if !(1e-9..=1e9).contains(&x) {
        return Err(SequencerError::new(
            "per_minute",
            format_args!("must be within a factor of 1e9 of the tempo, got {per_minute} at {bpm}"),
        ));
    }
    let wrong = |e: biological_harmony::HarmonyError| SequencerError::new("largest", e);
    let ratio = if x >= 1.0 {
        approximate(x, largest).map_err(wrong)?.ratio
    } else {
        approximate(1.0 / x, largest)
            .map_err(wrong)?
            .ratio
            .inverse()
    };
    Ok(Lock {
        ratio,
        error: ratio.value() / x - 1.0,
    })
}

fn positive(name: &str, x: f64) -> Result<f64> {
    if x > 0.0 && x.is_finite() {
        Ok(x)
    } else {
        Err(SequencerError::new(
            name,
            format_args!("must be a finite number above 0, got {x}"),
        ))
    }
}

/// What becomes of a rate of `per_minute` with `time`, and with a lock to the tempo `bpm` by a
/// ratio whose smaller number is at most `lock`.
///
/// ```
/// use rhythm_sequencer_clap::{Time, plan};
///
/// // One event every 10 minutes, 600 times faster, is one a second.
/// let p = plan(0.1, Time::Factor(600.0), None, 120.0)?;
/// assert_eq!(p.plays, 60.0);
/// # Ok::<(), rhythm_sequencer_clap::SequencerError>(())
/// ```
pub fn plan(per_minute: f64, time: Time, lock: Option<u32>, bpm: f64) -> Result<Plan> {
    let measured = positive("per_minute", per_minute)?;
    let (factor, octaves, per_minute) = match time {
        Time::Real => (1.0, None, measured),
        Time::Factor(factor) => {
            let factor = positive("factor", factor)?;
            (factor, None, positive("result", measured * factor)?)
        }
        Time::Octaves(low) => {
            let (octaves, folded) = octave_fold(measured, positive("octave", low)?)
                .map_err(|e| SequencerError::new("octave", e))?;
            (folded / measured, Some(octaves), folded)
        }
    };
    let lock = lock
        .map(|largest| nearest_lock(per_minute, bpm, largest))
        .transpose()?;
    Ok(Plan {
        factor,
        octaves,
        per_minute,
        lock,
        plays: lock.map_or(per_minute, |l| bpm * l.ratio.value()),
    })
}

/// The measured rhythm a lane plays, or nothing for a typed rate.
pub fn lane_rhythm(lane: &[f64; LANE_PARAMS.len()]) -> Option<&'static Rhythm> {
    (lane[Lane::Rhythm as usize] as usize)
        .checked_sub(1)
        .and_then(|i| RHYTHMS.get(i))
}

/// The plan of a lane with these values at the tempo `bpm`, whether it is on or not. Nothing when
/// the values give a rate that is far too fast to play.
///
/// It takes no memory, so the audio thread calls it too.
pub fn lane_plan(lane: &[f64; LANE_PARAMS.len()], bpm: f64) -> Option<Plan> {
    let of = |p: Lane| lane[p as usize];
    let measured = lane_rhythm(lane).map_or_else(|| of(Lane::Rate).exp2(), Rhythm::per_minute);
    let time = match of(Lane::Time) as u32 {
        0 => Time::Real,
        1 => Time::Factor(of(Lane::Speed).exp2()),
        _ => Time::Octaves(of(Lane::Octave).exp2()),
    };
    // Errors carry a text, which takes memory: leave before one can arise.
    if let Time::Factor(factor) = time
        && measured * factor > 1e6
    {
        return None;
    }
    let lock = (of(Lane::Sync) != 0.0).then_some(of(Lane::Largest) as u32);
    plan(measured, time, lock, bpm).ok()
}

/// What a lane plays, in beats a minute and in words, at the tempo `bpm`: "146 a minute, 1 octave
/// (2 times) slower, then 1.37 % slower to 3/5 of the tempo". 0 and nothing for a lane that is off.
pub fn lane_text(lane: &[f64; LANE_PARAMS.len()], bpm: f64) -> (f64, Option<String>) {
    if lane[Lane::On as usize] == 0.0 {
        return (0.0, None);
    }
    let rhythm = lane_rhythm(lane);
    let once = rhythm.is_some_and(|r| !r.moments().is_empty());
    let mut text = match rhythm {
        Some(rhythm) if once => rhythm.measured.text() + ", one hour is one beat",
        Some(rhythm) => rhythm.measured.text(),
        None => rate_text(lane[Lane::Rate as usize].exp2()) + " typed in",
    };
    let Some(plan) = lane_plan(lane, bpm) else {
        return (0.0, Some(text + ", but so much faster is too fast to play"));
    };
    text += &match plan.octaves {
        None | Some(0) => match factor_text(plan.factor) {
            // Only a measured rate can be "as measured": nobody measured a typed one.
            same if same == "unchanged" => match rhythm {
                None => String::new(),
                Some(_) if once => ", in real time".to_owned(),
                Some(_) => ", as measured".to_owned(),
            },
            moved => format!(", {moved}"),
        },
        Some(n) => {
            let word = if n.abs() == 1 { "octave" } else { "octaves" };
            let way = if n < 0 { "slower" } else { "faster" };
            let times = short(2f64.powi(n.abs() as i32));
            format!(", {} {word} ({times} times) {way}", n.abs())
        }
    };
    if let Some(lock) = plan.lock {
        text += &match short(lock.error.abs() * 100.0).as_str() {
            "0" => ", which is ".to_owned(),
            _ if lock.error.abs() < 5e-5 => ", within 0.005 % of ".to_owned(),
            off => {
                let way = if lock.error < 0.0 { "slower" } else { "faster" };
                format!(", then {off} % {way} to ")
            }
        };
        text += &match (lock.ratio.numerator(), lock.ratio.denominator()) {
            (1, 1) => "the tempo".to_owned(),
            (n, 1) => format!("{n} times the tempo"),
            _ => format!("{} of the tempo", lock.ratio),
        };
    }
    if plan.plays * steps_in_a_beat(lane) > MAX_STEPS_PER_MINUTE {
        return (0.0, Some(text + ": too fast to play"));
    }
    if once {
        text += &begins(lane[Lane::Shift as usize], &plan);
    }
    (plan.plays, Some(text))
}

/// Where the first of the moments that happen once falls: an hour is a step, and `shift` counts steps.
fn begins(shift: f64, plan: &Plan) -> String {
    let (step, unit) = match plan.lock {
        Some(lock) => (1.0 / lock.ratio.value(), "beats"),
        None => (60.0 / plan.per_minute, "s"),
    };
    let place = short((shift * step).abs());
    if place == "0" {
        ", the first at the start of the song".to_owned()
    } else if shift < 0.0 {
        format!(", the first {place} {unit} before the start of the song")
    } else {
        format!(", the first {place} {unit} into the song")
    }
}

/// The steps in one beat of the lane; a rhythm that happens once has its own moments instead.
pub(crate) fn steps_in_a_beat(lane: &[f64; LANE_PARAMS.len()]) -> f64 {
    if lane_rhythm(lane).is_some_and(|r| !r.moments().is_empty()) {
        1.0
    } else {
        lane[Lane::Split as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Values;

    fn text(settings: &[(&str, &str)], bpm: f64) -> (f64, String) {
        let mut values = Values::default();
        for (key, text) in settings {
            values.write(&format!("lane1.{key}"), text).unwrap();
        }
        let (plays, how) = lane_text(&values.lane(0), bpm);
        (plays, how.unwrap_or_default())
    }

    /// The sentences the brief of this plugin asks for: what was done to the real rate.
    #[test]
    fn every_lane_says_what_was_done() {
        let free = ("sync", "free");
        type Case<'a> = (&'a [(&'a str, &'a str)], f64, &'a str);
        let cases: &[Case] = &[
            (
                &[("rhythm", "human-cardiac-6w"), ("time", "real"), free],
                117.0,
                "117 a minute, as measured",
            ),
            (
                &[
                    ("rhythm", "human-calcium-fast"),
                    ("time", "speed"),
                    ("speed", "600"),
                    free,
                ],
                60.0,
                "every 10 min, 600 times faster",
            ),
            (
                &[("rhythm", "human-cardiac-7w")],
                72.0,
                "146 a minute, 1 octave (2 times) slower, then 1.37 % slower to 3/5 of the tempo",
            ),
            (
                &[("rhythm", "human-sperm"), free],
                71.25,
                "19 Hz, 4 octaves (16 times) slower",
            ),
            (
                &[("rhythm", "typed"), ("rate", "60"), ("time", "real")],
                60.0,
                "60 a minute typed in, which is 1/2 of the tempo",
            ),
            (
                &[("rhythm", "typed"), ("rate", "every 10 min"), free],
                102.4,
                "every 10 min typed in, 10 octaves (1024 times) faster",
            ),
            (
                &[
                    ("rhythm", "typed"),
                    ("rate", "19 Hz"),
                    ("time", "speed"),
                    ("speed", "1/16"),
                    free,
                ],
                71.25,
                "1140 a minute (19 Hz) typed in, 16 times slower",
            ),
            (
                &[
                    ("rhythm", "typed"),
                    ("rate", "100"),
                    ("time", "speed"),
                    free,
                ],
                100.0,
                "100 a minute typed in",
            ),
            (
                &[
                    ("rhythm", "cell-divisions"),
                    ("time", "speed"),
                    ("speed", "3600"),
                    free,
                ],
                60.0,
                "once, 27.48 to 61.51 h, one hour is one beat, 3600 times faster, the first at the start of the song",
            ),
            (
                &[
                    ("rhythm", "cell-divisions"),
                    ("time", "speed"),
                    ("speed", "7200"),
                    ("shift", "27.48"),
                    free,
                ],
                120.0,
                "once, 27.48 to 61.51 h, one hour is one beat, 7200 times faster, the first 13.74 s into the song",
            ),
            (
                &[
                    ("rhythm", "cell-divisions"),
                    ("time", "speed"),
                    ("speed", "3600"),
                    ("shift", "2 earlier"),
                ],
                60.0,
                "once, 27.48 to 61.51 h, one hour is one beat, 3600 times faster, which is 1/2 of the tempo, the first 4 beats before the start of the song",
            ),
            (
                &[("rhythm", "cell-divisions"), ("time", "real"), free],
                1.0 / 60.0,
                "once, 27.48 to 61.51 h, one hour is one beat, in real time, the first at the start of the song",
            ),
            (
                &[
                    ("rhythm", "human-sperm"),
                    ("time", "real"),
                    ("split", "16"),
                    free,
                ],
                0.0,
                "19 Hz, as measured: too fast to play",
            ),
            (
                &[("time", "speed"), ("speed", "1000000"), free],
                0.0,
                "146 a minute, but so much faster is too fast to play",
            ),
            (&[("on", "off")], 0.0, ""),
        ];
        for (settings, plays, how) in cases {
            let (got, said) = text(settings, 120.0);
            assert_eq!(said, *how);
            assert!((got - plays).abs() < 1e-9, "{how}: {got}");
        }
    }

    #[test]
    fn wrong_rates_are_errors() {
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(plan(bad, Time::Real, None, 120.0).is_err());
            assert!(plan(60.0, Time::Factor(bad), None, 120.0).is_err());
            assert!(plan(60.0, Time::Octaves(bad), None, 120.0).is_err());
            assert!(nearest_lock(60.0, bad, 8).is_err());
        }
        assert!(nearest_lock(60.0, 120.0, 0).is_err());
        assert!(nearest_lock(1e300, 120.0, 8).is_err());
        assert!(plan(1e300, Time::Factor(1e300), None, 120.0).is_err());
    }

    /// No setting of the parameters reaches an error in `lane_plan`, which would take memory.
    #[test]
    fn no_setting_reaches_an_error() {
        let mut values = Values::default();
        let mut rng = signal_core::SplitMix64::new(5);
        for _ in 0..20_000 {
            for (i, p) in LANE_PARAMS.iter().enumerate() {
                let edge = rng.next_f64();
                let value = match edge {
                    e if e < 0.2 => p.min,
                    e if e > 0.8 => p.max,
                    _ => rng.uniform(p.min, p.max),
                };
                values.set(crate::GLOBAL_PARAMS.len() + i, value);
            }
            let lane = values.lane(0);
            let bpm = rng.uniform(0.1, 10_000.0);
            if lane_plan(&lane, bpm).is_none() {
                let rate = lane_rhythm(&lane)
                    .map_or(lane[Lane::Rate as usize].exp2(), crate::Rhythm::per_minute);
                assert!(rate * lane[Lane::Speed as usize].exp2() > 1e6);
            }
        }
    }
}
