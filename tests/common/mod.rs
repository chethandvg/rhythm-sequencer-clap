// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! What several test files share: random settings.
#![allow(dead_code)] // no test file uses all of it

use rhythm_sequencer_clap::{Global, LANES, Lane, PARAMS, Unit, Values, param};
use signal_core::SplitMix64;

pub fn below(rng: &mut SplitMix64, n: u32) -> u32 {
    (rng.next_f64() * f64::from(n)) as u32
}

/// A random value of parameter `index`, at the ends of its range as often as inside.
pub fn random_value(rng: &mut SplitMix64, index: usize) -> f64 {
    let (p, _) = param(index);
    match below(rng, 8) {
        0 => p.min,
        1 => p.max,
        _ => rng.uniform(p.min, p.max),
    }
}

/// Random settings with four lanes or so, whose rates can be heard as rhythms.
pub fn random_settings(rng: &mut SplitMix64) -> Values {
    let mut values = Values::default();
    for index in 0..PARAMS {
        let value = random_value(rng, index);
        values.set(index, value);
    }
    for lane in 0..LANES {
        values.set(Lane::On.index(lane), f64::from(below(rng, 2)));
        values.set(Lane::Time.index(lane), 2.0);
        values.set(Lane::Split.index(lane), f64::from(1 + below(rng, 4)));
    }
    values.set(Lane::On.index(0), 1.0);
    values.set(Lane::Chance.index(0), 100.0);
    values.set(Lane::Onsets.index(0), 32.0);
    values.set(Global::Bypass.index(), 0.0);
    values
}

/// Whether hosts may change this parameter.
pub fn is_free(index: usize) -> bool {
    param(index).0.unit != Unit::Plays
}
