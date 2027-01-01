// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Plays a preset without a music program and writes it as a sound file and a MIDI file.
//!
//! ```bash
//! cargo run --release --example play                       # the preset "three-weeks"
//! cargo run --release --example play -- --list             # all presets
//! cargo run --release --example play -- tresillo --bpm 100 --seconds 20 --set lane1.key=C2
//! ```
//!
//! The sound is the plugin's own, sample for sample. The MIDI file is written by sonification-core
//! from the exact places of the notes.

use rhythm_sequencer_clap::{
    GLOBAL_PARAMS, Global, LANE_PARAMS, LANES, Lane, NoteEvent, PARAMS, PRESETS, Patch, Player,
    RHYTHMS, Transport, Unit, Values, lane_text, param, param_key, param_needs, score,
};
use signal_core::write_wav;
use sonification_core::{MidiSettings, midi_report, score_to_midi};
use std::error::Error;
use std::path::{Path, PathBuf};

const RATE: u32 = 48_000;
/// Seconds after the end of the song, for the last notes to fade.
const TAIL: f64 = 1.5;

const HELP: &str = "\
Usage: play [PRESET or FILE.json] [options]

  --list            show all presets
  --params          show all parameters and what they take
  --bpm N           beats a minute, 20 to 400 (the preset's own, or 120)
  --seconds N       length, 1 to 300 (30)
  --sound NAME      sine, pluck or off (the preset's own, or pluck); off writes only the MIDI file
  --set KEY=VALUE   change a parameter, for example --set lane1.split=4 --set seed=7
  --out FOLDER      where the files go (target/play)";

/// What to play and where to put it.
pub struct Options {
    /// The preset, with what the command line changed in it.
    pub patch: Patch,
    /// The name of the files, without an ending.
    pub file: String,
    /// Quarter notes a minute.
    pub bpm: f64,
    /// The length of the song.
    pub seconds: f64,
    /// The folder of the files.
    pub out: PathBuf,
}

impl Options {
    /// A preset as it is meant to be heard: at its own tempo and with the built-in sound that suits it.
    pub fn new(mut patch: Patch, file: &str) -> Self {
        if !patch.values.is_chosen(Global::Sound.index()) {
            let sound = patch.voice.unwrap_or("pluck");
            let written = patch.values.write("sound", sound);
            written.expect("a voice is a built-in sound");
        }
        Self {
            bpm: patch.tempo.unwrap_or(120.0),
            patch,
            file: file.to_owned(),
            seconds: 30.0,
            out: "target/play".into(),
        }
    }

    fn title(&self) -> &str {
        self.patch.name.as_deref().unwrap_or(&self.file)
    }

    fn sound(&self) -> f64 {
        self.patch.values.get(Global::Sound.index())
    }
}

/// Reads the command line. Nothing when it only asked for a list.
pub fn options(args: &[&str]) -> Result<Option<Options>, Box<dyn Error>> {
    let (mut preset, mut bpm, mut seconds, mut sound) = (None, None, None, None);
    let (mut set, mut out) = (Vec::new(), None);
    let mut args = args.iter().copied();
    let number = |name: &str, text: &str, low: f64, high: f64| -> Result<f64, String> {
        text.parse()
            .ok()
            .filter(|n| (low..=high).contains(n))
            .ok_or(format!(
                "{name} must be a number from {low} to {high}, got {text:?}"
            ))
    };
    while let Some(arg) = args.next() {
        let mut next = || args.next().ok_or(format!("{arg} needs a value"));
        match arg {
            "--help" | "-h" => {
                println!("{HELP}");
                return Ok(None);
            }
            "--list" => {
                for (id, text) in PRESETS {
                    let patch = Patch::from_json(text)?;
                    let made_for = patch.made_for().unwrap_or_default();
                    println!("{id:26}{:32}{made_for}", patch.name.unwrap_or_default());
                }
                return Ok(None);
            }
            "--params" => {
                print!("{}", parameters());
                return Ok(None);
            }
            "--bpm" => bpm = Some(number(arg, next()?, 20.0, 400.0)?),
            "--seconds" => seconds = Some(number(arg, next()?, 1.0, 300.0)?),
            "--sound" => sound = Some(next()?),
            "--set" => set.push(next()?),
            "--out" => out = Some(next()?),
            option if option.starts_with('-') => {
                return Err(format!("unknown option {option}\n\n{HELP}").into());
            }
            name => {
                if let Some(first) = preset.replace(name) {
                    return Err(format!("one preset at a time, got {first} and {name}").into());
                }
            }
        }
    }
    let preset = preset.unwrap_or("three-weeks");
    let path = Path::new(preset);
    let patch = if path.extension().is_some() {
        Patch::from_json(&std::fs::read_to_string(path).map_err(|e| format!("{preset}: {e}"))?)?
    } else {
        Patch::preset(preset)?
    };
    for name in patch.unknown() {
        eprintln!(
            "{preset}: {name:?} is unknown here, left out or moved into range; --params shows what there is"
        );
    }
    let file = path.file_stem().unwrap_or_default().to_string_lossy();
    let mut options = Options::new(patch, &file);
    let values = &mut options.patch.values;
    if let Some(sound) = sound {
        values.write("sound", sound)?;
    }
    for pair in set {
        let (key, value) = pair.split_once('=').ok_or("--set needs KEY=VALUE")?;
        values
            .write(key, value)
            .map_err(|e| format!("{e}\n--params shows every parameter"))?;
    }
    options.bpm = bpm.unwrap_or(options.bpm);
    options.seconds = seconds.unwrap_or(options.seconds);
    options.out = out.map_or(options.out, PathBuf::from);
    Ok(Some(options))
}

/// What the preset or the command line set although it changes nothing with the other settings.
pub fn idle(values: &Values) -> Vec<String> {
    (0..PARAMS)
        .filter(|&i| values.is_chosen(i))
        .filter_map(|i| Some(format!("{} {}", param_key(i), values.idle(i)?)))
        .collect()
}

/// Plays the song from its start: the sound, two channels side by side, and the starts of the notes.
pub fn play(
    values: &Values,
    bpm: f64,
    seconds: f64,
) -> Result<(Vec<f64>, Vec<NoteEvent>), Box<dyn Error>> {
    const BLOCK: usize = 512;
    let mut player = Player::new(RATE.into())?;
    player.set_all(values);
    let (mut sound, mut notes) = (Vec::new(), Vec::new());
    let (mut left, mut right) = ([0f32; BLOCK], [0f32; BLOCK]);
    let samples = |seconds: f64| (seconds * f64::from(RATE)).round() as usize;
    let (stop, end) = (samples(seconds), samples(seconds + TAIL));
    let mut now = 0;
    while now < end {
        let playing = now < stop;
        let frames = BLOCK.min(if playing { stop } else { end } - now);
        let past = now as f64 / f64::from(RATE);
        player.transport(&Transport {
            playing,
            tempo: bpm,
            beats: Some(past * bpm / 60.0),
            seconds: Some(past),
            ..Transport::default()
        });
        let (left, right) = (&mut left[..frames], &mut right[..frames]);
        player.run(
            0,
            frames as u32,
            Some((&mut *left, &mut *right)),
            &mut |n| {
                if n.on {
                    notes.push(*n);
                }
            },
        );
        let pairs = left.iter().zip(right.iter());
        sound.extend(pairs.flat_map(|(&l, &r)| [f64::from(l), f64::from(r)]));
        now += frames;
    }
    Ok((sound, notes))
}

/// The notes as `score@1`, in JSON.
pub fn score_json(options: &Options, notes: &[NoteEvent]) -> Result<String, Box<dyn Error>> {
    let (title, values) = (options.title(), &options.patch.values);
    let length = options.seconds * options.bpm / 60.0;
    Ok(score(title, values, notes, options.bpm, length)?.to_json())
}

/// The preset's name, and for each lane its first eight beats and what was done to its rate.
pub fn picture(options: &Options, notes: &[NoteEvent]) -> String {
    let sound = GLOBAL_PARAMS[Global::Sound.index()].text(options.sound());
    let mut text = format!(
        "{}, {} beats a minute, sound: {sound}\n",
        options.title(),
        options.bpm
    );
    for lane in 0..LANES {
        let (plays, how) = lane_text(&options.patch.values.lane(lane), options.bpm);
        let Some(how) = how else { continue };
        // Eight columns to a beat.
        let mut roll = [b'.'; 64];
        let mut count = 0;
        for n in notes.iter().filter(|n| n.lane as usize == lane) {
            let (beat, _) = n.beats(options.bpm);
            if let Some(cell) = roll.get_mut((beat * 8.0).round() as usize) {
                *cell = b'x';
            }
            count += 1;
        }
        let roll = String::from_utf8_lossy(&roll);
        text += &format!(
            "  {} |{roll}| {count} notes\n    {plays:.4} a minute: {how}\n",
            lane + 1
        );
    }
    text
}

/// `docs/parameters.md`: every parameter with its name in files, what it takes and when it counts.
pub fn parameters() -> String {
    let defaults = Values::default();
    let row = |index: usize, key: &str, default: String| {
        let (p, _) = param(index);
        let allowed = match p.unit {
            Unit::Rhythm => "`typed`, or a name from the list below".to_owned(),
            Unit::Choice(of) => {
                let ids: Vec<String> = of.iter().map(|(id, _)| format!("`{id}`")).collect();
                ids.join(", ")
            }
            _ => p.allowed(),
        };
        let needs = param_needs(index).map_or(String::new(), |n| format!("`{n}`"));
        format!(
            "| `{key}` | {} | {allowed} | {default} | {needs} |\n",
            p.name
        )
    };
    let text_of = |index: usize| {
        let (p, _) = param(index);
        let value = defaults.get(index);
        match p.unit {
            Unit::Choice(of) => format!("`{}`", of[value as usize].0),
            Unit::Rhythm => format!("`{}`", RHYTHMS[value as usize - 1].id),
            _ => p.text(value),
        }
    };
    let head = "| Name in files | Name in the plugin | What it takes | In a new plugin | Counts only when |\n\
                |---|---|---|---|---|\n";

    let mut text = "\
# Parameters

This page is written by `cargo run --example play -- --params`, from the table that the plugin itself uses.

## How to write a value

In a preset file and after `--set`, a value is a text: a word from the list, or a number with its unit. The unit may be left out. A text that a parameter does not know is an error, and the error says what the parameter takes. One thing is left out instead: a name in a file that stands nowhere on this page, of a field, a parameter or a choice, because a later version may know it. The plugin and `play` then say so.

- **Rates:** `117`, `117 bpm`, `19 Hz`, `every 10 min`, `30 s`. A number alone is a rate a minute.
- **Speed factor:** `600 times faster`, `4 times slower`, `8`, `1/4`, `2 octaves slower`.
- **Range for octaves:** `60 to 120 a minute`, or the lower end alone.
- **Keys:** `C4`, `F#3`, `Bb2`, or the number of the key: `60` is C4. The root is a name without a number: `Eb`.
- **Left and right:** `30 % left` or `-30`.
- **Earlier and later:** `2 steps earlier` or `-2`, and parts of a step: `0.5`, `1/3 later`.

In a file, a number means the same with quotes and without: 4 for `speed` is four times faster. A project that a music program saved has rates and factors as powers of two, such as `2^6.9`, because the plugin keeps them that way.

A preset file needs `schema`, which is `rhythm-sequencer@1`, and has its values in `params`. It can also have `name`, `about` and `source`, which are texts, `tempo`, a number without quotes from 20 to 400 beats a minute, and `voice`, `sine` or `pluck`: how it is meant to be heard.

## The whole plugin

"
    .to_owned();
    text += head;
    for (index, p) in GLOBAL_PARAMS.iter().enumerate() {
        text += &row(index, p.key, text_of(index));
    }
    text += "\n## Each lane\n\nPut the lane in front: `lane1.rhythm`, `lane8.pan`.\n\n";
    text += head;
    for (place, p) in LANE_PARAMS.iter().enumerate() {
        let all: Vec<String> = (0..LANES)
            .map(|lane| text_of(Lane::On.index(lane) + place))
            .collect();
        let default = if p.unit == Unit::Plays {
            String::new()
        } else if all.iter().all(|t| *t == all[1]) {
            all[0].clone()
        } else if all[1..].iter().all(|t| *t == all[1]) {
            format!("{} in lane 1, {} in the others", all[0], all[1])
        } else {
            format!("lanes 1 to {LANES}: {}", all.join(", "))
        };
        text += &row(Lane::On.index(0) + place, p.key, default);
    }
    text += "\n## The rhythms\n\n| Name in files | Rhythm | Measured |\n|---|---|---|\n";
    for rhythm in RHYTHMS {
        let measured = rhythm.measured.text();
        text += &format!("| `{}` | {} | {measured} |\n", rhythm.id, rhythm.name);
    }
    text += "
Weeks are weeks of gestation, counted from the last period; the embryo is about two weeks younger. [`claims.yaml`](../claims.yaml) has the method and the source of each number.
";
    text
}

/// The path with one kind of slash.
fn shown(path: &Path) -> String {
    let path = path.display().to_string();
    path.replace(std::path::MAIN_SEPARATOR, "/")
}

/// Plays and writes the files, and returns what to print.
pub fn write(options: &Options) -> Result<String, Box<dyn Error>> {
    let (sound, notes) = play(&options.patch.values, options.bpm, options.seconds)?;
    let mut said = picture(options, &notes);
    std::fs::create_dir_all(&options.out)?;
    if options.sound() == 0.0 {
        said += "the sound is off: no sound file\n";
    } else {
        let wav = options.out.join(&options.file).with_extension("wav");
        std::fs::write(&wav, write_wav(&sound, 2, RATE, 0)?)?;
        let seconds = sound.len() as f64 / 2.0 / f64::from(RATE);
        said += &format!("{}: {seconds:.1} s\n", shown(&wav));
    }
    if notes.is_empty() {
        return Ok(said + "no lane played a note: no MIDI file\n");
    }
    let score = score_json(options, &notes)?;
    let settings = MidiSettings::default();
    let midi = options.out.join(&options.file).with_extension("mid");
    std::fs::write(&midi, score_to_midi(&score, &settings)?)?;
    let report = midi_report(&score, &settings)?;
    Ok(said
        + &format!(
            "{}: {} notes, each within {:.2} ms of its place\n",
            shown(&midi),
            report.notes,
            report.max_start_error_s * 1000.0
        ))
}

fn run() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if let Some(options) = options(&args)? {
        for line in idle(&options.patch.values) {
            eprintln!("{line}");
        }
        print!("{}", write(&options)?);
    }
    Ok(())
}

#[allow(dead_code)] // the test that includes this file calls the parts
fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}
