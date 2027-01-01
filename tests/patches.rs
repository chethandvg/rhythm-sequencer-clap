// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Saved states and the built-in presets.

mod common;

use common::{is_free, random_value};
use rhythm_sequencer_clap::{
    Global, LANES, Lane, MAX_PATCH_BYTES, PARAMS, PRESETS, Patch, Player, Transport, Values,
    lane_plan, param_key,
};
use serde_json::Value;
use signal_core::SplitMix64;
use std::collections::BTreeSet;

#[test]
fn a_state_comes_back_bit_for_bit() {
    let mut rng = SplitMix64::new(4);
    for _ in 0..200 {
        let mut values = Values::default();
        for index in (0..PARAMS).filter(|&i| is_free(i)) {
            values.set(index, random_value(&mut rng, index));
        }
        let text = Patch::new(values.clone()).to_json();
        let back = Patch::from_json(&text).unwrap();
        for index in 0..PARAMS {
            assert_eq!(
                back.values.get(index).to_bits(),
                values.get(index).to_bits(),
                "{}",
                param_key(index)
            );
        }
        assert_eq!(back.to_json(), text);
    }
}

/// A number in a file is what the text with this number is: 4 is four times faster, 120 a minute.
#[test]
fn a_plain_number_means_what_its_text_means() {
    let file = r#"{"schema": "rhythm-sequencer@1", "params": {
        "lane1.speed": 4, "lane2.speed": "4", "lane1.rate": 120, "lane2.rate": "120 a minute",
        "lane1.octave": 30, "lane2.octave": "30 to 60 a minute", "lane1.gate": 50, "lane2.gate": "50 %",
        "lane1.key": 60, "lane2.key": "C4", "lane1.shift": 0.5, "lane2.shift": "1/2"
    }}"#;
    let values = Patch::from_json(file).unwrap().values;
    assert_eq!(values.lane(0), values.lane(1));
    assert_eq!(values.get(Lane::Speed.index(0)), 2.0);
    assert_eq!(values.get(Lane::Rate.index(0)), 120f64.log2());
}

/// Loads `text`, lets `change` set parameters, saves, and loads what was saved.
fn again(text: &str, change: &[(&str, &str)]) -> (Patch, Value) {
    let patch = Patch::from_json(text).unwrap();
    let mut state = patch.as_state(patch.values.clone());
    for (key, value) in change {
        state.values.write(key, value).unwrap();
    }
    let saved = state.to_json();
    let back = Patch::from_json(&saved).expect("a saved state opens again");
    assert_eq!(back.values, state.values);
    assert_eq!(
        back.as_state(back.values.clone()).to_json(),
        saved,
        "saving twice"
    );
    (back, serde_json::from_str(&saved).unwrap())
}

#[test]
fn what_a_newer_version_wrote_stays() {
    let newer = r#"{
        "schema": "rhythm-sequencer@2",
        "colours": ["red"],
        "params": {
            "lane1.on": "on", "lane1.rhythm": "human-cardiac-12w", "lane1.steps": 64, "lane1.glide": 0.5,
            "lane2.on": "on", "lane2.rhythm": "human-sperm", "lane2.split": 3, "lane2.speed": "a bit", "lane3.rhythm": 40,
            "lane9.on": "on", "scale": "just-seven", "root": "e"
        }
    }"#;
    let patch = Patch::from_json(newer).unwrap();
    assert_eq!(patch.values.get(Lane::Steps.index(0)), 32.0); // the longest pattern there is here
    assert_eq!(patch.values.get(Lane::Rhythm.index(0)), 2.0);
    assert_eq!(patch.values.get(Lane::Rhythm.index(2)), 2.0); // no entry of a list is near another
    let unknown = [
        "colours",
        "lane1.glide",
        "lane1.rhythm",
        "lane1.steps",
        "lane2.speed",
        "lane3.rhythm",
        "lane9.on",
        "scale",
    ];
    assert_eq!(patch.unknown().collect::<Vec<_>>(), unknown);

    // Nothing touched: everything goes back as it came, and the other lane plays what it played.
    let (back, file) = again(newer, &[]);
    let old: Value = serde_json::from_str(newer).unwrap();
    assert_eq!(file["schema"], "rhythm-sequencer@2");
    assert_eq!(file["colours"], old["colours"]);
    for key in &unknown[1..] {
        assert_eq!(file["params"][key], old["params"][key], "{key}");
    }
    assert_eq!(back.values.get(Lane::On.index(1)), 1.0);
    assert_eq!(back.values.get(Lane::Rhythm.index(1)), 9.0);
    assert_eq!(back.values.get(Lane::Split.index(1)), 3.0);

    // What the user sets counts, also when it is what the plugin showed in place of the unknown.
    let picked = [
        ("lane1.rhythm", "human-cardiac-6w"),
        ("lane1.rhythm", "human-cardiac-7w"),
        ("lane1.steps", "32"),
        ("scale", "major"),
    ];
    let (_, file) = again(newer, &picked);
    let params = &file["params"];
    assert_eq!(params["lane1.rhythm"], "human-cardiac-7w");
    assert_eq!(params["lane1.steps"], 32);
    assert_eq!(params["scale"], "major");
    assert_eq!(params["lane1.glide"], 0.5);
    assert_eq!(params["lane9.on"], "on");
}

/// A later release that only has more rhythms writes the same version of the format.
#[test]
fn a_new_choice_needs_no_new_version() {
    let newer = r#"{"schema": "rhythm-sequencer@1", "params": {
        "lane1.on": "on", "lane1.rhythm": "human-cardiac-12w", "lane3.on": "on", "lane3.rhythm": "typed"
    }}"#;
    let (back, file) = again(newer, &[("lane3.rate", "19 Hz")]);
    assert_eq!(back.unknown().collect::<Vec<_>>(), ["lane1.rhythm"]);
    assert_eq!(file["schema"], "rhythm-sequencer@1");
    assert_eq!(file["params"]["lane1.rhythm"], "human-cardiac-12w");
    assert_eq!(back.values.get(Lane::On.index(2)), 1.0);
    assert_eq!(back.values.get(Lane::Rate.index(2)), 1140f64.log2());
}

#[test]
fn a_preset_leaves_the_session_alone() {
    let mut now = Values::default();
    now.write("sound", "pluck").unwrap();
    now.write("level", "-20").unwrap();
    now.write("lane5.on", "on").unwrap();
    let values = Patch::preset("tresillo").unwrap().over(&now);
    assert_eq!(values.get(Global::Sound.index()), 2.0);
    assert_eq!(values.get(Global::Level.index()), -20.0);
    assert_eq!(values.get(Lane::On.index(4)), 0.0);
    let error = Patch::preset("no such preset").unwrap_err().to_string();
    assert!(error.contains("three-weeks, "), "{error}");
    // A preset that names a sound of the session sets it; one that names an unknown one does not.
    for (named, sound) in [("sine", 1.0), ("choir", 2.0)] {
        let file =
            format!(r#"{{"schema": "rhythm-sequencer@1", "params": {{"sound": "{named}"}}}}"#);
        let values = Patch::from_json(&file).unwrap().over(&now);
        assert_eq!(values.get(Global::Sound.index()), sound);
        // The project saved after it opens with the same sound and level.
        let saved = Patch::from_json(&file)
            .unwrap()
            .as_state(values.clone())
            .to_json();
        assert_eq!(Patch::from_json(&saved).unwrap().values, values);
    }
}

/// What the text of "Four, five, six" says about the tempo.
#[test]
fn four_five_six_locks_to_that_from_113_to_122() {
    let values = Patch::preset("four-five-six").unwrap().values;
    for (bpm, exact) in [
        (112.9, false),
        (113.1, true),
        (118.0, true),
        (122.7, true),
        (122.9, false),
    ] {
        let ratios: Vec<String> = (0..3)
            .map(|lane| {
                lane_plan(&values.lane(lane), bpm)
                    .unwrap()
                    .lock
                    .unwrap()
                    .ratio
                    .to_string()
            })
            .collect();
        assert_eq!(
            ratios == ["1", "5/4", "3/2"] || ratios == ["1/1", "5/4", "3/2"],
            exact,
            "{bpm}: {ratios:?}"
        );
    }
}

/// What the text of "Three weeks" says: at 120 the piece comes round every five bars of four beats.
#[test]
fn three_weeks_comes_round_every_five_bars() {
    let mut player = Player::new(48_000.0).unwrap();
    player.set_all(&Patch::preset("three-weeks").unwrap().values);
    player.transport(&Transport {
        playing: true,
        tempo: 120.0,
        beats: Some(0.0),
        ..Transport::default()
    });
    const ROUND: u32 = 10 * 48_000; // 20 beats
    let mut rounds = [const { Vec::new() }; 3];
    player.run(0, 3 * ROUND, None, &mut |n| {
        if n.on {
            rounds[(n.offset / ROUND) as usize].push((n.offset % ROUND, n.lane, n.key));
        }
    });
    assert!(rounds[0].len() > 40);
    let together = rounds[0].iter().filter(|n| n.0 == 0).count();
    assert_eq!(together, 3, "the three pulses begin together");
    assert_eq!(rounds[0], rounds[1]);
    assert_eq!(rounds[0], rounds[2]);
}

#[test]
fn oversized_and_nested_files_are_refused() {
    let long = format!(
        r#"{{"schema": "rhythm-sequencer@1", "name": "{}"}}"#,
        "x".repeat(MAX_PATCH_BYTES)
    );
    assert!(
        Patch::from_json(&long)
            .unwrap_err()
            .to_string()
            .contains("bytes")
    );
    assert!(Patch::from_json(&"[".repeat(100_000)).is_err());
    let many: Vec<String> = (0..40_000)
        .map(|i| format!(r#""lane1.x{i}": {i}"#))
        .collect();
    let many = format!(
        r#"{{"schema": "rhythm-sequencer@1", "params": {{{}}}}}"#,
        many.join(",")
    );
    assert_eq!(Patch::from_json(&many).unwrap().unknown().count(), 40_000);
}

#[test]
fn every_preset_is_built_in_names_its_sources_and_plays() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("presets");
    let files: BTreeSet<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|f| {
            f.unwrap()
                .path()
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(files, PRESETS.iter().map(|p| p.0.to_owned()).collect());
    assert!(PRESETS.len() >= 16);

    let mut names = BTreeSet::new();
    let mut used = BTreeSet::new();
    for (id, _) in PRESETS {
        let patch = Patch::preset(id).unwrap();
        assert_eq!(
            patch.unknown().count(),
            0,
            "{id}: {:?}",
            patch.unknown().collect::<Vec<_>>()
        );
        assert!(
            names.insert(patch.name.clone().unwrap()),
            "{id}: a name twice"
        );
        assert!(patch.about.as_ref().unwrap().len() > 40, "{id}");
        for index in 0..PARAMS {
            let idle = patch
                .values
                .idle(index)
                .filter(|_| patch.values.is_chosen(index));
            assert_eq!(idle, None, "{id}: {} does nothing", param_key(index));
        }
        let source = patch.source.as_ref().unwrap();
        for rhythm in patch.rhythms() {
            let cited = format!("{}, doi:{}", rhythm.source, rhythm.doi);
            assert!(source.contains(&cited), "{id} does not name {cited}");
            used.insert(rhythm.id);
        }
        assert_eq!(
            source.matches("doi:").count(),
            patch
                .rhythms()
                .iter()
                .map(|r| r.doi)
                .collect::<BTreeSet<_>>()
                .len(),
            "{id}: a source that no lane uses"
        );
        for bpm in [60.0, 90.0, 120.0, 180.0] {
            let mut player = Player::new(1000.0).unwrap();
            player.set_all(&patch.values);
            let mut heard = [0; LANES];
            for second in 0..90u32 {
                player.transport(&Transport {
                    playing: true,
                    tempo: bpm,
                    beats: Some(f64::from(second) * bpm / 60.0),
                    seconds: Some(second.into()),
                    ..Transport::default()
                });
                player.run(0, 1000, None, &mut |n| {
                    heard[n.lane as usize] += u32::from(n.on)
                });
            }
            for (lane, notes) in heard.iter().enumerate() {
                let on = patch.values.get(Lane::On.index(lane)) != 0.0;
                assert_eq!(
                    on,
                    *notes > 0,
                    "{id} at {bpm}: lane {} plays {notes}",
                    lane + 1
                );
            }
        }
    }
    assert_eq!(used.len(), 16, "a rhythm that no preset uses");
}
