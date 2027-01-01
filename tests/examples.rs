// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! What the examples write: the sound and the MIDI file of `play`, and the file of `bundle`.

#[allow(dead_code)] // its command line is not used here
#[path = "../examples/bundle.rs"]
mod bundle;
#[allow(dead_code)]
#[path = "../examples/play.rs"]
mod play;

use biological_harmony::{Drum, Role};
use rhythm_sequencer_clap::{PRESETS, Patch, RHYTHMS, score};
use sonification_core::{MidiSettings, read_midi, score_to_midi};
use std::path::Path;

/// The MIDI file holds the notes of the song at their exact places, read back by sonification-core.
#[test]
fn the_midi_file_holds_the_notes() {
    let mut compared = 0;
    for (id, _) in PRESETS {
        let mut options = play::Options::new(Patch::preset(id).unwrap(), id);
        (options.bpm, options.seconds) = (97.0, 12.0);
        let (sound, notes) =
            play::play(&options.patch.values, options.bpm, options.seconds).unwrap();
        let peak = sound.iter().fold(0f64, |m, x| m.max(x.abs()));
        assert!((0.05..0.99).contains(&peak), "{id}: peak {peak}");
        let score = play::score_json(&options, &notes).unwrap();
        // It reads back only when nothing is wrong with it.
        let parts = biological_harmony::Score::from_json(&score).unwrap().parts;
        assert_eq!(
            parts.iter().map(|p| p.notes.len()).sum::<usize>(),
            notes.len()
        );
        let midi = score_to_midi(&score, &MidiSettings::default()).unwrap();
        let mut found: Vec<f64> = read_midi(&midi)
            .unwrap()
            .notes
            .iter()
            .map(|n| n.start_s)
            .collect();
        let mut wanted: Vec<f64> = notes
            .iter()
            .map(|n| n.beats(options.bpm).0 * 60.0 / options.bpm)
            .filter(|t| (0.0..12.0).contains(t))
            .collect();
        found.sort_by(f64::total_cmp);
        wanted.sort_by(f64::total_cmp);
        assert_eq!(found.len(), wanted.len(), "{id}");
        for (f, w) in found.iter().zip(&wanted) {
            assert!(
                (f - w).abs() < 0.001,
                "{id}: a note at {f} s, wanted at {w} s"
            );
        }
        compared += found.len();
    }
    assert!(compared > 500);
}

/// Every note of a score names the claim of its rhythm, and lanes on channel 10 are drums.
#[test]
fn the_score_names_its_sources() {
    let values = Patch::preset("minimal-techno").unwrap().values;
    let (_, notes) = play::play(&values, 120.0, 4.0).unwrap();
    let score = score("Kit", &values, &notes, 120.0, 8.0).unwrap();
    let wanted = [
        (Role::Drums, Some(Drum::Kick), "clap:HUMAN-CARDIAC-6W"),
        (Role::Drums, Some(Drum::Clap), "clap:HUMAN-CARDIAC-6W"),
        (Role::Drums, Some(Drum::HatClosed), "clap:HUMAN-CARDIAC-6W"),
        (Role::Pluck, None, "clap:HUMAN-CILIA-BEAT"),
    ];
    assert_eq!(score.parts.len(), wanted.len());
    for (part, (role, drum, claim)) in score.parts.iter().zip(wanted) {
        assert_eq!(part.role, role);
        assert!(!part.notes.is_empty());
        for note in &part.notes {
            assert_eq!((note.drum, note.hz.is_some()), (drum, drum.is_none()));
            assert_eq!(note.claim.as_deref(), Some(claim));
            assert!(note.why.as_ref().unwrap().contains("of the tempo") || drum.is_some());
            assert_eq!(note.pan, if drum.is_some() { 0.0 } else { 0.25 });
        }
    }
}

/// The README shows what `play` prints, every preset and the source of every rhythm.
#[test]
fn the_readme_is_up_to_date() {
    let readme = include_str!("../README.md").replace("\r\n", "\n");
    let mut options = play::options(&[]).unwrap().unwrap();
    options.out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("play");
    let printed = play::write(&options).unwrap();
    let folder = options.out.display().to_string().replace('\\', "/");
    let printed = printed.replace(&folder, "target/play");
    assert!(
        readme.contains(&printed),
        "the README shows something else than\n{printed}"
    );
    for (id, _) in PRESETS {
        let patch = Patch::preset(id).unwrap();
        let row = format!(
            "| [{}](presets/{id}.json) | {} | {} |",
            patch.name.as_ref().unwrap(),
            patch.about.as_ref().unwrap(),
            patch.made_for().unwrap()
        );
        assert!(readme.contains(&row), "missing: {row}");
    }
    for rhythm in RHYTHMS {
        let doi = rhythm.doi.replace('(', "%28").replace(')', "%29");
        assert!(
            readme.contains(&format!("https://doi.org/{doi}")),
            "{}",
            rhythm.id
        );
        for hours in rhythm.moments() {
            assert!(readme.contains(&format!("{hours:.2}")));
        }
    }
}

/// `docs/parameters.md` is what `play --params` prints.
#[test]
fn the_list_of_parameters_is_up_to_date() {
    let page = include_str!("../docs/parameters.md").replace("\r\n", "\n");
    assert!(
        page == play::parameters(),
        "run: cargo run --example play -- --params > docs/parameters.md"
    );
}

#[test]
fn the_command_line_says_what_it_cannot_use() {
    let error = |args: &[&str]| play::options(args).err().unwrap().to_string();
    assert!(error(&["three-weeks", "tresillo"]).contains("three-weeks and tresillo"));
    assert!(error(&["nope"]).contains("there are three-weeks"));
    assert!(error(&["--bpm", "fast"]).contains("from 20 to 400"));
    assert!(error(&["--set", "lane1.scale=c"]).contains("--params"));
    assert!(error(&["--set", "lane1.time=folded"]).contains("real, speed, fold"));

    // A setting that waits for another one is named, and one that counts is not.
    let idle = |args: &[&str]| play::idle(&play::options(args).unwrap().unwrap().patch.values);
    let speed = ["--set", "lane1.speed=600", "--set", "lane1.gate=50"];
    assert_eq!(
        idle(&speed),
        ["lane1.speed counts only when lane1.time is speed"]
    );
    let on = [&speed[..], &["--set", "lane1.time=speed"]].concat();
    assert_eq!(idle(&on), [""; 0]);

    // The preset's own tempo and sound, unless the command line has others.
    let tide = play::options(&["slow-tide"]).unwrap().unwrap();
    assert_eq!(tide.patch.voice, Some("sine"));
    let swing = play::options(&["lo-fi-swing", "--sound", "off"])
        .unwrap()
        .unwrap();
    assert_eq!(swing.patch.tempo, Some(swing.bpm));
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("silent");
    let _ = std::fs::remove_file(out.join("lo-fi-swing.wav"));
    let printed = play::write(&play::Options {
        out: out.clone(),
        ..swing
    })
    .unwrap();
    assert!(printed.contains("no sound file"), "{printed}");
    assert!(!out.join("lo-fi-swing.wav").exists() && out.join("lo-fi-swing.mid").exists());
}

/// One version in every file that has one.
#[test]
fn the_version_is_the_same_everywhere() {
    let version = env!("CARGO_PKG_VERSION");
    let changes = include_str!("../CHANGELOG.md");
    let citation = include_str!("../CITATION.cff");
    let date = changes
        .split(&format!("## [{version}] - "))
        .nth(1)
        .and_then(|rest| rest.lines().next())
        .expect("the changelog has this version")
        .trim();
    assert!(citation.contains(&format!("version: {version}")));
    assert!(citation.contains(&format!("date-released: \"{date}\"")));
    let lake = include_str!("../proofs/lakefile.toml");
    assert!(lake.contains(&format!("version = \"{version}\"")));
    let readme = include_str!("../README.md");
    assert!(readme.contains(&format!(
        "rhythm-sequencer-clap = {{ version = \"{version}\""
    )));
}

#[test]
fn the_sound_is_heard_and_dies_away() {
    let patch = Patch::preset("first-divisions").unwrap();
    let values = play::Options::new(patch, "").patch.values;
    let (sound, notes) = play::play(&values, 120.0, 40.0).unwrap();
    assert_eq!(notes.len(), 14);
    let peak = |part: &[f64]| part.iter().fold(0f64, |m, x| m.max(x.abs()));
    assert!((0.02..1.0).contains(&peak(&sound)));
    assert_eq!(peak(&sound[sound.len() - 9600..]), 0.0);
}

/// The text in the download names the folder of each system as the README does.
#[test]
fn a_download_says_how_to_install_it() {
    let text = bundle::install_text();
    let readme = include_str!("../README.md");
    for folder in [
        r"%LOCALAPPDATA%\Programs\Common\CLAP",
        "~/Library/Audio/Plug-Ins/CLAP",
        "~/.clap",
        rhythm_sequencer_clap::plugin::PRESET_FOLDER,
        "64-bit Intel and AMD",
        "glibc 2.35",
        "Open Anyway",
    ] {
        assert!(text.contains(folder) && readme.contains(folder), "{folder}");
    }
    assert!(text.lines().all(|l| l.chars().count() <= 100));
}

/// The macOS folder is made on every system, so that a mistake in it shows on every system.
#[test]
fn a_bundle_is_complete() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("bundles");
    let library = folder.join("library");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(&library, b"code").unwrap();
    let file = bundle::bundle(&library, &folder.join("file"), false).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), b"code");
    assert_eq!(file.file_name().unwrap(), "Rhythm Sequencer.clap");
    let contents = bundle::bundle(&library, &folder.join("mac"), true)
        .unwrap()
        .join("Contents");
    let plist = std::fs::read_to_string(contents.join("Info.plist")).unwrap();
    let program = plist
        .split("<key>CFBundleExecutable</key>")
        .nth(1)
        .and_then(|rest| rest.split("<string>").nth(1)?.split("</string>").next())
        .unwrap();
    assert_eq!(
        std::fs::read(contents.join("MacOS").join(program)).unwrap(),
        b"code"
    );
    assert!(plist.contains("<string>io.github.chethandvg.rhythm-sequencer</string>"));
    assert_eq!(
        plist.matches("<key>").count(),
        plist.matches("<string>").count()
    );
}
