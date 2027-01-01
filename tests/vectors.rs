// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Golden-vector tests: the crate against the second program in `vectors/generate.py`.

use golden_vectors::{Outcome, f64_arg, str_arg};
use rhythm_sequencer_clap::{
    PARAMS, Patch, Player, RHYTHMS, Rhythm, Time, Transport, Values, param_key, plan,
};
use serde_json::{Value, json};

fn rhythm(id: &str) -> &'static Rhythm {
    RHYTHMS.iter().find(|r| r.id == id).expect("a known rhythm")
}

fn planned(args: &[Value]) -> rhythm_sequencer_clap::Result<Value> {
    let amount = || args[1][1].as_f64().expect("an amount");
    let time = match args[1][0].as_str() {
        Some("factor") => Time::Factor(amount()),
        Some("octaves") => Time::Octaves(amount()),
        _ => Time::Real,
    };
    let largest = args[2].as_u64().map(|n| n as u32);
    let p = plan(f64_arg(args, 0), time, largest, f64_arg(args, 3))?;
    Ok(json!({
        "factor": p.factor,
        "octaves": p.octaves,
        "per_minute": p.per_minute,
        "ratio": p.lock.map(|l| l.ratio.to_string()),
        "error": p.lock.map(|l| l.error),
        "plays": p.plays,
    }))
}

/// Plays a stretch in blocks of 512 samples, each told its own place, and lists the starts.
fn notes(args: &[Value]) -> rhythm_sequencer_clap::Result<Value> {
    let patch =
        Patch::from_json(&json!({"schema": "rhythm-sequencer@1", "params": args[0]}).to_string())?;
    assert_eq!(patch.unknown().count(), 0);
    let (bpm, beats, seconds) = (f64_arg(args, 1), f64_arg(args, 2), f64_arg(args, 3));
    let frames = f64_arg(args, 4) as u32;
    let mut player = Player::new(48_000.0)?;
    player.set_all(&patch.values);
    let mut found = Vec::new();
    for start in (0..frames).step_by(512) {
        let past = f64::from(start) / 48_000.0;
        player.transport(&Transport {
            playing: true,
            tempo: bpm,
            beats: Some(beats + past * bpm / 60.0),
            seconds: Some(seconds + past),
            ..Transport::default()
        });
        player.run(start, 512.min(frames - start), None, &mut |n| {
            if n.on {
                found.push(json!({
                    "lane": n.lane, "step": n.step, "offset": n.offset, "at": n.at, "until": n.until,
                    "key": n.key, "detune": n.detune, "velocity": n.velocity,
                }));
            }
        });
    }
    Ok(found.into())
}

/// The value of the parameter `key` after it was set to `text`.
fn read(key: &str, text: &str) -> rhythm_sequencer_clap::Result<Value> {
    let mut values = Values::default();
    values.write(key, text)?;
    let index = (0..PARAMS).find(|&i| param_key(i) == key);
    Ok(values.get(index.expect("it was written")).into())
}

fn dispatch(name: &str, args: &[Value]) -> Outcome {
    let checked =
        |result: rhythm_sequencer_clap::Result<Value>| result.map_err(|e| e.to_string()).into();
    match name {
        "rate" => Outcome::value(rhythm(str_arg(args, 0)).per_minute()),
        "moments" => Outcome::value(json!(rhythm(str_arg(args, 0)).moments())),
        "plan" => checked(planned(args)),
        "notes" => checked(notes(args)),
        "patch" => checked(Patch::from_json(str_arg(args, 0)).map(|p| p.to_json().into())),
        "read" => checked(read(str_arg(args, 0), str_arg(args, 1))),
        "unknown" => checked(
            Patch::from_json(str_arg(args, 0)).map(|p| json!(p.unknown().collect::<Vec<_>>())),
        ),
        _ => Outcome::unknown(name, args),
    }
}

#[test]
fn golden_vectors() {
    golden_vectors::check_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/vectors"), dispatch);
}
