// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! The measured rhythms a lane can play. Every number here is an R claim in `claims.yaml`.

use rhythm_units::{bpm_from_hz, hz_from_period_minutes};

/// A rate in the unit it was reported in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Measured {
    /// Events a minute.
    PerMinute(f64),
    /// One event every so many minutes.
    EveryMinutes(f64),
    /// Events a second.
    Hertz(f64),
    /// Moments that happen once, in hours after fertilization. One beat of the lane is one hour, and
    /// the first moment stands at the start of the song.
    Once(&'static [f64]),
}

/// One measured rhythm and where its number comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rhythm {
    /// Its name in saved files.
    pub id: &'static str,
    /// What it is, for people.
    pub name: &'static str,
    /// The number.
    pub measured: Measured,
    /// The claim in `claims.yaml` that holds the number, its method and its source.
    pub claim: &'static str,
    /// The paper.
    pub source: &'static str,
    /// The paper's DOI.
    pub doi: &'static str,
}

impl Rhythm {
    /// Events a minute; for moments that happen once, hours a minute.
    pub fn per_minute(&self) -> f64 {
        let hz = match self.measured {
            Measured::PerMinute(n) => return n,
            Measured::Hertz(hz) => Ok(hz),
            Measured::EveryMinutes(minutes) => hz_from_period_minutes(minutes),
            Measured::Once(_) => hz_from_period_minutes(60.0),
        };
        hz.and_then(bpm_from_hz)
            .expect("every rate of the table is above 0")
    }

    /// The moments in hours of a rhythm that happens once, else nothing.
    pub fn moments(&self) -> &'static [f64] {
        match self.measured {
            Measured::Once(hours) => hours,
            _ => &[],
        }
    }
}

const OUYANG: (&str, &str) = (
    "Ouyang et al. 2020, BMC Pregnancy and Childbirth 20:533",
    "10.1186/s12884-020-03186-2",
);
const TAYLOR: (&str, &str) = (
    "Taylor et al. 1993, Human Reproduction 8(12):2174-2179",
    "10.1093/oxfordjournals.humrep.a137999",
);
const KLINE: (&str, &str) = (
    "Kline & Kline 1992, Developmental Biology 149(1):80-89",
    "10.1016/0012-1606(92)90265-i",
);
const GALLAGHER: (&str, &str) = (
    "Gallagher et al. 2019, Human Reproduction 34(7):1173-1185",
    "10.1093/humrep/dez056",
);
const LYONS: (&str, &str) = (
    "Lyons et al. 2002, Human Reproduction 17(3):584-588",
    "10.1093/humrep/17.3.584",
);
const BYLANDER: (&str, &str) = (
    "Bylander et al. 2010, Reproductive Biology and Endocrinology 8:48",
    "10.1186/1477-7827-8-48",
);
const REES: (&str, &str) = (
    "Rees et al. 2023, Reproductive BioMedicine Online 46(1):115-122",
    "10.1016/j.rbmo.2022.08.104",
);
const LORENZO: (&str, &str) = (
    "Lorenzo Rodríguez et al. 2026, JBRA Assisted Reproduction 30(2):258-267",
    "10.5935/1518-0557.20260005",
);

const fn rhythm(
    id: &'static str,
    name: &'static str,
    measured: Measured,
    claim: &'static str,
    (source, doi): (&'static str, &'static str),
) -> Rhythm {
    Rhythm {
        id,
        name,
        measured,
        claim,
        source,
        doi,
    }
}

/// The measured rhythms, in the order of the plugin's list. Weeks are weeks of gestation, counted from
/// the last period: the embryo itself is about two weeks younger. New ones go to the end, because a host
/// keeps the place in the list in its automation.
pub const RHYTHMS: [Rhythm; 16] = {
    use Measured::{EveryMinutes, Hertz, Once, PerMinute};
    [
        rhythm(
            "human-cardiac-6w",
            "Cardiac activity, human embryo, 6 weeks of gestation",
            PerMinute(117.0),
            "clap:HUMAN-CARDIAC-6W",
            OUYANG,
        ),
        rhythm(
            "human-cardiac-7w",
            "Cardiac activity, human embryo, 7 weeks of gestation",
            PerMinute(146.0),
            "clap:HUMAN-CARDIAC-7W",
            OUYANG,
        ),
        rhythm(
            "human-cardiac-8w",
            "Cardiac activity, human embryo, 8 weeks of gestation",
            PerMinute(174.0),
            "clap:HUMAN-CARDIAC-8W",
            OUYANG,
        ),
        rhythm(
            "human-cardiac-9w",
            "Cardiac activity, human embryo, 9 weeks of gestation",
            PerMinute(176.0),
            "clap:HUMAN-CARDIAC-9W",
            OUYANG,
        ),
        rhythm(
            "human-cardiac-10w",
            "Cardiac activity, human embryo, 10 weeks of gestation",
            PerMinute(174.0),
            "clap:HUMAN-CARDIAC-10W",
            OUYANG,
        ),
        rhythm(
            "human-calcium-fast",
            "Calcium spikes, human egg, shortest interval",
            EveryMinutes(10.0),
            "clap:HUMAN-CALCIUM-SPIKES",
            TAYLOR,
        ),
        rhythm(
            "human-calcium-slow",
            "Calcium spikes, human egg, longest interval",
            EveryMinutes(35.0),
            "clap:HUMAN-CALCIUM-SPIKES",
            TAYLOR,
        ),
        rhythm(
            "mouse-calcium",
            "Calcium spikes, mouse egg",
            EveryMinutes(3.4),
            "clap:MOUSE-CALCIUM-SPIKES",
            KLINE,
        ),
        rhythm(
            "human-sperm",
            "Sperm tail beat, human",
            Hertz(19.0),
            "clap:HUMAN-SPERM-BEAT",
            GALLAGHER,
        ),
        rhythm(
            "human-sperm-thick",
            "Sperm tail beat, human, in thick fluid",
            Hertz(10.0),
            "clap:HUMAN-SPERM-BEAT-THICK",
            GALLAGHER,
        ),
        rhythm(
            "human-cilia",
            "Cilia, human fallopian tube",
            Hertz(5.3),
            "clap:HUMAN-CILIA-BEAT",
            LYONS,
        ),
        rhythm(
            "mouse-cilia",
            "Cilia, mouse fallopian tube",
            Hertz(23.3),
            "clap:MOUSE-CILIA-BEAT",
            BYLANDER,
        ),
        rhythm(
            "uterus-late-follicular",
            "Uterine contractions, late follicular phase",
            PerMinute(1.61),
            "clap:UTERUS-LATE-FOLLICULAR",
            REES,
        ),
        rhythm(
            "uterus-menstrual",
            "Uterine contractions, menstrual phase",
            PerMinute(1.31),
            "clap:UTERUS-MENSTRUAL",
            REES,
        ),
        rhythm(
            "uterus-late-luteal",
            "Uterine contractions, late luteal phase",
            PerMinute(1.35),
            "clap:UTERUS-LATE-LUTEAL",
            REES,
        ),
        rhythm(
            "cell-divisions",
            "Cell divisions, human embryo, 2 to 8 cells",
            Once(&[27.48, 37.78, 40.40, 51.04, 54.25, 57.57, 61.51]),
            "clap:HUMAN-CELL-DIVISIONS",
            LORENZO,
        ),
    ]
};
