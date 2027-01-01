# Rhythm sequencer (CLAP)

**A free plugin for music programs that plays rhythms of early life as notes: the pulse of an embryo, calcium spikes in an egg, sperm tails, cilia, the first cell divisions.** Up to eight of them run side by side, tied to your tempo or at their own speed, and play the instruments you already have.

[![CI](https://github.com/chethandvg/rhythm-sequencer-clap/actions/workflows/ci.yml/badge.svg)](https://github.com/chethandvg/rhythm-sequencer-clap/actions/workflows/ci.yml)
[![Proofs](https://github.com/chethandvg/rhythm-sequencer-clap/actions/workflows/proofs.yml/badge.svg)](https://github.com/chethandvg/rhythm-sequencer-clap/actions/workflows/proofs.yml)
[![Licence](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)
[![crates.io](https://img.shields.io/crates/v/rhythm-sequencer-clap)](https://crates.io/crates/rhythm-sequencer-clap)

> **Not released yet** (January 2027). There is no plugin to download so far, and two libraries it needs (biological-harmony and sonification-core 0.2.0) are not on crates.io, so a clone alone does not build yet.

Some of these rhythms are far too slow to hear as a rhythm, others far too fast. The plugin speeds them up or slows them down, and every lane says what was done to the measured number: "every 10 min, 600 times faster". Two lanes against each other make a polyrhythm; patterns, swing, scales and chance turn it into music.

It is made for programs that load [CLAP](https://cleveraudio.org/) plugins, such as Bitwig Studio and REAPER, on Windows, macOS and Linux. It has not been tried in any of them yet: see [Limits](#limits).

Part of **[Frequencies of Life](https://chethandvg.github.io/frequencies-of-life/)**, open code for the rhythms of life in which every claim says how it is known: proved, verified, tested, referenced or assumed.

## Hear it without a music program

You need [Rust](https://rustup.rs/) 1.88 or later and this repository:

```bash
git clone https://github.com/chethandvg/rhythm-sequencer-clap
cd rhythm-sequencer-clap
cargo run --release --example play
```

That plays the preset "Three weeks" into a sound file and a MIDI file, and shows the first eight beats of each lane:

```text
Three weeks, 120 beats a minute, sound: Pluck
  1 |x...........x...........x.......x...........x...........x.......| 45 notes
    120.0000 a minute: 117 a minute, as measured, then 2.564 % faster to the tempo
  2 |x................x.....x.........x......x......x.....x.........x| 57 notes
    72.0000 a minute: 146 a minute, 1 octave (2 times) slower, then 1.37 % slower to 3/5 of the tempo
  3 |x...............x..........x...............x.........x..........| 36 notes
    90.0000 a minute: 174 a minute, 1 octave (2 times) slower, then 3.448 % faster to 3/4 of the tempo
target/play/three-weeks.wav: 31.5 s
target/play/three-weeks.mid: 138 notes, each within 0.00 ms of its place
```

Other presets and settings:

```bash
cargo run --release --example play -- --list
cargo run --release --example play -- --params
cargo run --release --example play -- tresillo --bpm 100 --seconds 20 --set lane1.key=C2
```

Each preset plays at the tempo and with the built-in sound that it is made for, unless you say otherwise.

## Install the plugin

**Download.** Each [release](https://github.com/chethandvg/rhythm-sequencer-clap/releases) has a zip file for Windows (64-bit Intel and AMD), one for macOS (both kinds of Mac) and one for Linux (64-bit Intel and AMD). Unpack it and put `Rhythm Sequencer.clap` into one of these folders, then let your music program scan for plugins:

| System | Folder for you alone | Folder for everybody |
|---|---|---|
| Windows | `%LOCALAPPDATA%\Programs\Common\CLAP` | `%COMMONPROGRAMFILES%\CLAP` |
| macOS | `~/Library/Audio/Plug-Ins/CLAP` | `/Library/Audio/Plug-Ins/CLAP` |
| Linux | `~/.clap` | `/usr/lib/clap` |

**Or build it.** With Rust installed, this builds the plugin and copies it into the folder for you alone:

```bash
cargo run --example bundle -- --install
```

**The plugin is not signed,** because the certificates cost money every year. What that means:

- **macOS** refuses a downloaded copy at first and says that it cannot check it. Open System Settings, Privacy & Security, scroll down and click **Open Anyway**, then scan again ([Apple's page about it](https://support.apple.com/en-us/102445)). A copy that you built yourself is not stopped.
- **Windows** may warn about the zip file, because few people have downloaded it. If Smart App Control is on, Windows 11 can block programs and plugins that are not signed ([Microsoft's page about it](https://learn.microsoft.com/en-us/windows/apps/develop/smart-app-control/overview)). Please do not switch it off for this plugin.
- **Linux** shows nothing. The file needs glibc 2.35 or later (Ubuntu 22.04, Debian 12, Fedora 36).

## First steps in a music program

1. Put "Rhythm Sequencer" on a track, set **Built-in sound** to **Pluck** and press play. You hear lane 1. For long notes, take **Sine**.
2. For your own instruments, set the built-in sound to **Off** and put an instrument behind the plugin, or let another track take its notes.
3. Pick a preset, if your program shows CLAP presets in its browser. Its description says which tempo and which built-in sound it is made for.
4. Switch on **Lane 2**, give it another **Rhythm**, and read **Plays** in both lanes.

Every lane starts in an octave of its own. If you move two lanes onto the same key and channel, they share one note there, because an instrument can sound a key only once: a new note ends the older one, and of two that start together only the lower lane's is played. Give one of them another key, or another **Channel**.

The plugin has no window of its own. Your program shows its parameters in its own view, with names, units and words for every value, grouped in pages by lane.

## The rhythms

| Rhythm | Measured | Source |
|---|---|---|
| Cardiac activity, human embryo, 6, 7, 8, 9 and 10 weeks of gestation | 117, 146, 174, 176 and 174 a minute | [Ouyang et al. 2020](https://doi.org/10.1186/s12884-020-03186-2) |
| Calcium spikes, human egg, shortest and longest interval | every 10 and every 35 min | [Taylor et al. 1993](https://doi.org/10.1093/oxfordjournals.humrep.a137999) |
| Calcium spikes, mouse egg | every 3.4 min | [Kline & Kline 1992](https://doi.org/10.1016/0012-1606%2892%2990265-i) |
| Sperm tail beat, human, in thin and in thick fluid | 19 and 10 Hz | [Gallagher et al. 2019](https://doi.org/10.1093/humrep/dez056) |
| Cilia, human fallopian tube | 5.3 Hz | [Lyons et al. 2002](https://doi.org/10.1093/humrep/17.3.584) |
| Cilia, mouse fallopian tube | 23.3 Hz | [Bylander et al. 2010](https://doi.org/10.1186/1477-7827-8-48) |
| Uterine contractions, late follicular, menstrual and late luteal phase | 1.61, 1.31 and 1.35 a minute | [Rees et al. 2023](https://doi.org/10.1016/j.rbmo.2022.08.104) |
| Cell divisions, human embryo, 2 to 8 cells (once) | 27.48, 37.78, 40.40, 51.04, 54.25, 57.57 and 61.51 h after fertilization | [Lorenzo Rodríguez et al. 2026](https://doi.org/10.5935/1518-0557.20260005) |

Weeks of gestation are counted from the last period, as doctors do it; the embryo itself is about two weeks younger.

The **cell divisions** play once. The first one stands at the start of the song, the others follow with one hour to a beat of the lane, and then the lane is silent. **Shift in time** moves them; 27.48 steps later also gives you the wait before the first one.

Or play a rate of your own: set **Rhythm** to **Typed rate**, and then type "117", "19 Hz" or "every 10 min" into **Typed rate**. [`claims.yaml`](claims.yaml) says how each number was measured.

These numbers are averages, or the ends of a range, and the plugin plays them as perfectly even pulses. Nothing here is a recording. At 6 weeks the heart of an embryo is still forming; "cardiac activity" is what an ultrasound picture shows. No effect on health is claimed for any of it.

## What a lane does

- **Time:** the real rate; or faster or slower by the **Speed factor**, from 64 times slower to about a million times faster; or moved by whole octaves (doubling and halving) into the **Range for octaves**, such as 60 to 120 a minute. The factor and the range count only when **Time** is set to them.
- **Sync:** free, at exactly that rate whatever the tempo is; or locked to the tempo by the nearest small ratio, such as 3/5. **Plays** then says by how many per cent the lock changes the rate. With numbers up to 4 that is at most 12.5 %, up to 8 at most 6.25 %. With 1, whole multiples only, it can be up to 50 %: several presets do that on purpose, so that they follow your tempo.
- **Pattern:** steps in a beat, a Euclidean pattern of up to 32 steps with rotation, swing, accents, a shift in time.
- **Notes:** one key, or up, down, up and down or at random through a scale; chance, a range of velocities, note length, channel. The scales come in equal temperament or in just intonation, which reaches your instrument when it takes CLAP notes.
- **Seed:** the same seed gives the same random choices. They can also repeat every few rounds.

At a steady tempo the same place in the song always gives the same notes: a loop sounds the same each time, and so does an export. Notes are placed to the sample, and there is no latency. [docs/rules.md](docs/rules.md) has the exact rules.

Your program can automate every setting, and modulate all of them but bypass and the kind of notes.

## Presets

| Preset | What it is | Made for |
|---|---|---|
| [Three weeks](presets/three-weeks.json) | Cardiac activity at 6, 7 and 8 weeks of gestation side by side: a bass, a melody and a bell, each on its own pulse. At 120 beats a minute the three pulses meet every five bars, and everything comes round again. | 120 beats a minute, Pluck |
| [Six weeks, real rate](presets/six-weeks-real-rate.json) | 117 a minute, exactly as measured at 6 weeks of gestation and whatever your tempo is: a low figure, a melody that comes back every four rounds, and a high note on every fourth beat. | 117 beats a minute, Pluck |
| [Ten minutes in a second](presets/calcium-600-times-faster.json) | Calcium spikes of human eggs, 600 times faster: the shortest interval, 10 minutes, becomes one second, and the longest, 35 minutes, three and a half. A light phrase fills the long one. | Pluck |
| [Seven against two](presets/seven-against-two.json) | The shortest and the longest interval between calcium spikes, 10 and 35 minutes, stand as 7 to 2: a slow polyrhythm that closes every seven notes of the faster one, with a lighter figure between the two. | Pluck |
| [Two fluids](presets/two-fluids.json) | Sperm tails beat 19 times a second in thin fluid and 10 times in thick fluid. Two octaves and one octave slower they are almost equally fast: two players have one rhythm, an octave apart, and one drifts past the other, a whole round of it every 32 seconds. | Pluck |
| [Cilia shimmer](presets/cilia-shimmer.json) | Cilia of the human fallopian tube at their real speed, 5.3 beats a second, and those of the mouse two octaves slower, as a high, quiet shimmer over long low notes. | Pluck |
| [Slow muscle, fast bass](presets/slow-bass.json) | Contractions of the womb in three phases of the cycle, six octaves faster and tied to the tempo: a bass line and two answers. | 104 beats a minute, Pluck |
| [From two cells to eight](presets/first-divisions.json) | The first seven cell divisions of human embryos, once: an hour lasts one second, and the song begins with the first division, 27.48 hours after fertilization. Each division is one note higher, with a quiet echo. The notes are long: use Sine, or an instrument that holds them. | Sine |
| [Divisions over a pulse](presets/divisions-over-a-pulse.json) | The same seven divisions as long notes, an hour to a beat at 120 a minute, over a steady groove with seven notes in a bar. | 120 beats a minute, Pluck |
| [Four, five, six](presets/four-five-six.json) | Cardiac activity at 6, 7 and 8 weeks of gestation at its real speed: 117, 146 and 174 a minute lie close to 4 : 5 : 6. From about 113 to 122 beats a minute the lanes lock to just that, as a rhythm and as a chord in just tuning, under a bass and a melody. A coincidence, and a good chord. | 118 beats a minute, Pluck |
| [Tresillo](presets/tresillo.json) | One measured pulse, 117 a minute, tied to the tempo and split into sixteenths, with three Euclidean patterns on it: 3 in 8, 5 in 8 and 7 in 16. | 117 beats a minute, Pluck |
| [Slow tide](presets/slow-tide.json) | Contractions of the womb in three phases of the cycle, three octaves faster: about ten to thirteen a minute, as long soft notes. The three start together only every twelve and a half minutes. Use Sine, or an instrument that holds its notes. | Sine |
| [Drum kit and a stray voice](presets/minimal-techno.json) | For a drum kit on channel 10 (keys 36, 39 and 42) and any instrument on channel 1: four on the floor from the pulse at 6 weeks of gestation, and a line from human cilia that goes its own way, five beats to two at a tempo of 120. | 120 beats a minute, Pluck |
| [Swing at seven weeks](presets/lo-fi-swing.json) | The pulse at 7 weeks of gestation, an octave slower, tied to a tempo of about 60 to 90 and swung: bass, broken chords that repeat every four rounds, and a light tick. | 72 beats a minute, Pluck |
| [Two species](presets/two-species.json) | Human on the left and mouse on the right, each with the interval of its calcium spikes, 600 times faster, and the beat of its cilia, one and three octaves slower. | Pluck |
| [Glass rain](presets/glass-rain.json) | Four fast beats, of cilia and of sperm tails, brought to about five a second. Chance leaves most drops out. | Pluck |
| [Five weeks at once](presets/five-weeks.json) | Cardiac activity from 6 to 10 weeks of gestation at its real speed: each week beats its own note of one chord, under a slow line. The pulse grows faster to the ninth week and then slows a little. Weeks 8 and 10 have the same rate, and week 9 passes them every half minute. | Pluck |
| [Everything at its own speed](presets/own-speeds.json) | Six rhythms from six papers, none tied to the tempo or to each other. All six beats fall together at the start, and then not again for more than eight days. | Pluck |

They are built in; the files are in [`presets/`](presets), each with the source of its numbers. For your own, make a folder `Rhythm Sequencer Presets` beside `Rhythm Sequencer.clap` and put files like this into it:

```json
{
  "schema": "rhythm-sequencer@1",
  "name": "Calcium and cilia",
  "params": {
    "scale": "dorian",
    "lane1.on": "on", "lane1.rhythm": "human-calcium-fast", "lane1.time": "speed", "lane1.speed": "600",
    "lane2.on": "on", "lane2.rhythm": "human-cilia", "lane2.octave": "60 to 120 a minute", "lane2.key": "C5"
  }
}
```

[docs/parameters.md](docs/parameters.md) lists every parameter with its range and its words. `"tempo": 90` and `"voice": "sine"` beside the name say how a preset is meant to be heard.

The example `play` takes such a file too: `cargo run --release --example play -- my-preset.json`. It tells you about a name that it does not know, and about a setting that does nothing because another one is missing. In a music program such names stand in the preset's description and in the program's log. Loading a preset leaves the built-in sound, its level, bypass and the kind of notes as they are.

## In your own Rust code

The sequencer works without a host, and without the CLAP part when you leave out the default features:

```toml
[dependencies]
rhythm-sequencer-clap = { version = "0.1.0", default-features = false }
```

```rust
use rhythm_sequencer_clap::{Patch, Player, Transport};

let mut values = Patch::preset("tresillo")?.values;
values.write("sound", "pluck")?; // a preset leaves the built-in sound off; without audio, pass None below

let mut player = Player::new(48_000.0)?;
player.set_all(&values);
player.transport(&Transport { playing: true, tempo: 120.0, beats: Some(0.0), ..Transport::default() });

let (mut left, mut right) = (vec![0.0; 48_000], vec![0.0; 48_000]);
let mut keys = Vec::new();
player.run(0, 48_000, Some((&mut left, &mut right)), &mut |note| {
    if note.on {
        keys.push(note.key);
    }
});
assert_eq!(keys.len(), 11); // three patterns over two beats: 3 + 5 + 3 notes
assert!(left.iter().any(|x| x.abs() > 0.1));
# Ok::<(), rhythm_sequencer_clap::SequencerError>(())
```

`score` turns the notes into `score@1`, the project's JSON format for composed music, with the claim behind every note.

## Limits

- It has not been tried in any music program yet, only in its own test host and with clap-validator. If something is odd in yours, please [report it](https://github.com/chethandvg/rhythm-sequencer-clap/issues/new/choose); [docs/try-in-a-daw.md](docs/try-in-a-daw.md) says what to look at.
- CLAP only; there is no VST3 version.
- It sends notes and takes none.
- MIDI notes know no just intonation: they go out as plain keys. CLAP notes and the built-in sound have it.
- When a program removes the plugin in the middle of a song, it has to end the plugin's notes itself. A plugin cannot send anything then.
- While a rate or the tempo is being changed, notes fall where the new rate puts them. Some can come close together or be left out until it stands still.

## Claims and evidence

<!-- claims-table:start -->
| Claim | Level | Statement | Evidence |
|---|---|---|---|
| `clap:LOCK-ERROR-FAST` | P | Let x ≥ 1 be a rate divided by the tempo and r the fraction with a denominator of at most N that is closest to x. Then the locked rate r differs from x by at most 1/(2N) of x. | [`RhythmSequencerClap.lock_error_fast`](proofs/RhythmSequencerClap/Lock.lean) |
| `clap:LOCK-ERROR-SLOW` | P | Let 0 < x ≤ 1 be a rate divided by the tempo and r the fraction with a denominator of at most N that is closest to 1/x. Then the locked rate 1/r differs from x by at most 1/(2N) of x. | [`RhythmSequencerClap.lock_error_slow`](proofs/RhythmSequencerClap/Lock.lean) |
| `clap:ONE-SAMPLE` | P | For every moment t, counted in samples, there is exactly one whole sample n with t ≤ n < t + 1: the first sample at or after the moment, less than one sample late. | [`RhythmSequencerClap.one_sample`](proofs/RhythmSequencerClap/Blocks.lean) |
| `clap:BLOCKS-LOSE-NOTHING` | P | Give each event the first sample at or after it, and cut the samples from a to c into two blocks at any b between them. The events of the two blocks together are exactly the events from a to c, and no event is in both. | [`RhythmSequencerClap.blocks_lose_nothing`](proofs/RhythmSequencerClap/Blocks.lean) |
| `clap:NEAREST-LOCK` | T | nearest_lock(rate, bpm, N) gives the fraction closest to rate/bpm with a denominator of at most N when the rate is at least the tempo, and the inverse of the fraction closest to bpm/rate otherwise, as a search through all of them finds, for N from 1 to 16. | [`vectors/plans.json`](vectors/plans.json), [`src/plan.rs`](src/plan.rs) |
| `clap:RATE-PLAN` | T | Each built-in rhythm has the rate of its R claim in this ledger, and plan multiplies a rate by the factor asked for or moves it by whole octaves into the range [low, 2·low), then locks it, within 1e-12 relative of exact arithmetic. | [`vectors/plans.json`](vectors/plans.json), [`vectors/generate.py`](vectors/generate.py) |
| `clap:LANE-NOTES` | T | In 100 cases (99 of them with random settings of one to three lanes at steady tempos from 40 to 220, one made by hand), the notes of a stretch of up to 16 s (their steps, places, lengths, keys, detunings and velocities within 1e-12 relative, and their samples exactly) are those of a second program written from docs/rules.md in another language. | [`vectors/notes.json`](vectors/notes.json), [`vectors/generate.py`](vectors/generate.py), [`tests/vectors.rs`](tests/vectors.rs) |
| `clap:SAME-POSITION-SAME-NOTES` | T | At a steady tempo the notes are a function of the song position: in 60 random settings, playing a stretch once more, starting in its middle, cutting it into other blocks (1 to 4096 samples) and running it as the host's loop give the same notes, each start within one sample of the same place. | [`tests/behaviour.rs`](tests/behaviour.rs), [`tests/host.rs`](tests/host.rs) |
| `clap:NO-HANGING-NOTE` | T | In 300 random sessions of 400 blocks each with starts, stops, seeks, loops, bypasses, tempo changes and changes of any parameter, every note that started has exactly one end, not before one sample after its start; no two notes sound on one key and channel at once; and after a stop or a bypass nothing sounds. A host that never calls the plugin again, because it was removed, has to end the notes itself: a plugin cannot send anything then. | [`tests/behaviour.rs`](tests/behaviour.rs), [`tests/host.rs`](tests/host.rs) |
| `clap:EVENT-TIMES` | T | The built plugin library, loaded by a test host, sends every note start less than one sample after its exact place in the song (within the 0.001 sample that covers the host's rounded positions), and follows automation, transport changes, a rising tempo and loops inside a block at their own sample, in free and in locked lanes. As MIDI it sends the same notes, as plain keys. | [`tests/host.rs`](tests/host.rs) |
| `clap:NO-ALLOCATION` | T | While a host plays all eight lanes with the built-in sound, automation of every parameter, bypass among them, seeks, loops and a new state, the process function never takes or gives back memory, as an allocator that counts sees it in 3,000 blocks. | [`tests/realtime.rs`](tests/realtime.rs) |
| `clap:NO-CLICKS` | T | No sample of the built-in sound passes 0.99 of full scale. The sharpest bend of a tone from sample to sample stays below 1.5 times that of the same tone held steady, through starts, ends, bypass, switching off and a jump of its level, for the 21 keys 0, 6, 12 … 120 (the two lowest with seven note lengths each), sine and pluck, at 48 kHz. | [`src/voice.rs`](src/voice.rs) |
| `clap:STATE` | T | A saved state restores every parameter bit for bit. Fields, parameters, choices and numbers out of range that a newer version wrote stay in the file when it is loaded and saved here, until the user sets that parameter; only for the sound, its level, the bypass and the kind of notes in a preset the session's own values are saved instead. The saved file loads here again with every other lane as it was. A broken state changes nothing. | [`tests/patches.rs`](tests/patches.rs), [`tests/host.rs`](tests/host.rs) |
| `clap:PRESETS` | T | Every file in presets/ is built in, reads without an unknown name, names the DOI of each measured rhythm it uses, sets nothing that has no effect, and plays on every lane that it switches on, at 60, 90, 120 and 180 beats a minute. At 72 and 120 no lane loses a note to another one. | [`tests/patches.rs`](tests/patches.rs), [`tests/behaviour.rs`](tests/behaviour.rs) |
| `clap:TEXTS` | T | Every value of every parameter has a text with its unit, and reading that text gives a value with the same text. What people type besides, such as 1/4, Bb2 or every 10 min, has the value worked out by hand in 58 cases. The text of a lane's Plays says what was measured or typed, by which factor or octaves it was moved, and by how many per cent the lock changes it. | [`vectors/texts.json`](vectors/texts.json), [`src/params.rs`](src/params.rs), [`src/plan.rs`](src/plan.rs), [`tests/host.rs`](tests/host.rs) |
| `clap:INPUT-VALIDATION` | T | NaN, infinity, values out of range, texts with a word or a sign that the parameter does not know, broken or oversized files, and an unknown parameter, choice or preset asked for by name give an error that names what is wrong, or leave the last good value standing where a host sends them during playing. An unknown name inside a file is no error: it is kept, does nothing, and is listed by unknown() and in the host's log. None of them panics. | [`vectors/errors.json`](vectors/errors.json), [`vectors/texts.json`](vectors/texts.json), [`src/params.rs`](src/params.rs), [`src/plan.rs`](src/plan.rs), [`tests/patches.rs`](tests/patches.rs), [`tests/behaviour.rs`](tests/behaviour.rs), [`tests/host.rs`](tests/host.rs) |
| `clap:STEADY-PULSE` | M | A lane plays the one number that was reported as a perfectly even pulse. | assumption: Real rhythms vary from beat to beat, from cell to cell and from person to person. The plugin leaves that out: a median, a mean or one end of a range stands for all of it. Swing, chance and patterns are musical settings and stand for nothing that was measured. |
| `clap:HUMAN-CARDIAC-6W` | R | Median rate of cardiac activity in human embryos at 6 weeks of gestation: 117 a minute (n = 20,272 pregnancies measured in this week). | Ouyang et al. 2020, BMC Pregnancy and Childbirth 20:533 ([doi:10.1186/s12884-020-03186-2](https://doi.org/10.1186/s12884-020-03186-2), [PMID 32928137](https://pubmed.ncbi.nlm.nih.gov/32928137/)) |
| `clap:HUMAN-CARDIAC-7W` | R | Median rate of cardiac activity in human embryos at 7 weeks of gestation: 146 a minute (n = 2,969 pregnancies measured in this week). | Ouyang et al. 2020, BMC Pregnancy and Childbirth 20:533 ([doi:10.1186/s12884-020-03186-2](https://doi.org/10.1186/s12884-020-03186-2), [PMID 32928137](https://pubmed.ncbi.nlm.nih.gov/32928137/)) |
| `clap:HUMAN-CARDIAC-8W` | R | Median rate of cardiac activity in human embryos at 8 weeks of gestation: 174 a minute (n = 4,109 pregnancies measured in this week). | Ouyang et al. 2020, BMC Pregnancy and Childbirth 20:533 ([doi:10.1186/s12884-020-03186-2](https://doi.org/10.1186/s12884-020-03186-2), [PMID 32928137](https://pubmed.ncbi.nlm.nih.gov/32928137/)) |
| `clap:HUMAN-CARDIAC-9W` | R | Median rate of cardiac activity in human embryos at 9 weeks of gestation: 176 a minute (n = 2,267 pregnancies measured in this week). | Ouyang et al. 2020, BMC Pregnancy and Childbirth 20:533 ([doi:10.1186/s12884-020-03186-2](https://doi.org/10.1186/s12884-020-03186-2), [PMID 32928137](https://pubmed.ncbi.nlm.nih.gov/32928137/)) |
| `clap:HUMAN-CARDIAC-10W` | R | Median rate of cardiac activity in human embryos at 10 weeks of gestation: 174 a minute (n = 799 pregnancies measured in this week). | Ouyang et al. 2020, BMC Pregnancy and Childbirth 20:533 ([doi:10.1186/s12884-020-03186-2](https://doi.org/10.1186/s12884-020-03186-2), [PMID 32928137](https://pubmed.ncbi.nlm.nih.gov/32928137/)) |
| `clap:HUMAN-CALCIUM-SPIKES` | R | Interval between calcium spikes in human eggs after contact with sperm: 10 to 35 minutes (seen in 10 of 26 eggs). The plugin offers both ends. | Taylor et al. 1993, Human Reproduction 8(12):2174-2179 ([doi:10.1093/oxfordjournals.humrep.a137999](https://doi.org/10.1093/oxfordjournals.humrep.a137999), [PMID 8150920](https://pubmed.ncbi.nlm.nih.gov/8150920/)) |
| `clap:MOUSE-CALCIUM-SPIKES` | R | Mean interval between calcium spikes in fertilised mouse eggs: 3.4 minutes. | Kline & Kline 1992, Developmental Biology 149(1):80-89 ([doi:10.1016/0012-1606(92)90265-i](https://doi.org/10.1016/0012-1606%2892%2990265-i), [PMID 1728596](https://pubmed.ncbi.nlm.nih.gov/1728596/)) |
| `clap:HUMAN-SPERM-BEAT` | R | Median beat frequency of the tails of human sperm swimming in diluted semen: 19 Hz (n = 205 cells). | Gallagher et al. 2019, Human Reproduction 34(7):1173-1185 ([doi:10.1093/humrep/dez056](https://doi.org/10.1093/humrep/dez056), [PMID 31170729](https://pubmed.ncbi.nlm.nih.gov/31170729/)) |
| `clap:HUMAN-SPERM-BEAT-THICK` | R | Median beat frequency of the tails of human sperm swimming in a high-viscosity medium: 10 Hz (n = 119 cells). | Gallagher et al. 2019, Human Reproduction 34(7):1173-1185 ([doi:10.1093/humrep/dez056](https://doi.org/10.1093/humrep/dez056), [PMID 31170729](https://pubmed.ncbi.nlm.nih.gov/31170729/)) |
| `clap:HUMAN-CILIA-BEAT` | R | Mean beat frequency of the cilia of the human fallopian tube: 5.3 Hz (26 women). | Lyons et al. 2002, Human Reproduction 17(3):584-588 ([doi:10.1093/humrep/17.3.584](https://doi.org/10.1093/humrep/17.3.584), [PMID 11870107](https://pubmed.ncbi.nlm.nih.gov/11870107/)) |
| `clap:MOUSE-CILIA-BEAT` | R | Baseline beat frequency of the cilia of the mouse fallopian tube: 23.3 Hz. | Bylander et al. 2010, Reproductive Biology and Endocrinology 8:48 ([doi:10.1186/1477-7827-8-48](https://doi.org/10.1186/1477-7827-8-48), [PMID 20470431](https://pubmed.ncbi.nlm.nih.gov/20470431/)) |
| `clap:UTERUS-LATE-FOLLICULAR` | R | Frequency of contractions of the human uterus in the late follicular phase of the menstrual cycle: 1.61 a minute. | Rees et al. 2023, Reproductive BioMedicine Online 46(1):115-122 ([doi:10.1016/j.rbmo.2022.08.104](https://doi.org/10.1016/j.rbmo.2022.08.104), [PMID 36244894](https://pubmed.ncbi.nlm.nih.gov/36244894/)) |
| `clap:UTERUS-MENSTRUAL` | R | Frequency of contractions of the human uterus in the menstrual phase of the menstrual cycle: 1.31 a minute. | Rees et al. 2023, Reproductive BioMedicine Online 46(1):115-122 ([doi:10.1016/j.rbmo.2022.08.104](https://doi.org/10.1016/j.rbmo.2022.08.104), [PMID 36244894](https://pubmed.ncbi.nlm.nih.gov/36244894/)) |
| `clap:UTERUS-LATE-LUTEAL` | R | Frequency of contractions of the human uterus in the late luteal phase of the menstrual cycle: 1.35 a minute. | Rees et al. 2023, Reproductive BioMedicine Online 46(1):115-122 ([doi:10.1016/j.rbmo.2022.08.104](https://doi.org/10.1016/j.rbmo.2022.08.104), [PMID 36244894](https://pubmed.ncbi.nlm.nih.gov/36244894/)) |
| `clap:HUMAN-CELL-DIVISIONS` | R | Mean times from fertilization, as the paper defines it, at which human embryos have 2, 3, 4, 5, 6, 7 and 8 cells: 27.48, 37.78, 40.40, 51.04, 54.25, 57.57 and 61.51 hours (2,523 eggs in the group with fresh sperm). | Lorenzo Rodríguez et al. 2026, JBRA Assisted Reproduction 30(2):258-267 ([doi:10.5935/1518-0557.20260005](https://doi.org/10.5935/1518-0557.20260005), [PMID 41842690](https://pubmed.ncbi.nlm.nih.gov/41842690/)) |
<!-- claims-table:end -->

Levels: **P** machine-checked proof (Lean 4) · **V** verified numerics · **T** tested · **R** referenced (DOI or PMID) · **M** model assumption.

## How it is verified

- **A second program.** [`vectors/generate.py`](vectors/generate.py) is another implementation of the whole sequencer in another language, written from [docs/rules.md](docs/rules.md) with exact fractions. The plugin has to give the same notes, at the same samples, in 100 cases, nearly all with random settings.
- **A test host.** [`tests/host.rs`](tests/host.rs) loads the built plugin file, sends transport, automation, loops, rising tempos and broken states, and compares every event, as CLAP and as MIDI notes. [`tests/behaviour.rs`](tests/behaviour.rs) plays 300 random sessions and looks for a note without an end. CI runs both on Linux and Windows.
- **Real time.** [`tests/realtime.rs`](tests/realtime.rs) counts every call to the allocator while the plugin plays. There are none.
- **[clap-validator](https://github.com/free-audio/clap-validator),** the CLAP project's own test suite, checks the plugin file in CI on Windows, macOS and Linux.
- **Proofs.** The Lean 4 files in [`proofs/`](proofs) prove the P-level claims: how far the lock can move a rate, and that cutting a song into blocks neither loses nor doubles an event. CI rebuilds them with Mathlib, rejects `sorry`, and allows only the standard axioms (`propext`, `Classical.choice`, `Quot.sound`). They are about exact numbers; the rounding of the program is checked by the tests.
- No test can say whether the music is good. That is for your ears.

## Cite

If you use this work, please cite it. GitHub's **Cite this repository** button gives APA and BibTeX from [CITATION.cff](CITATION.cff).

## Licence

Code and presets: Apache-2.0 ([LICENSE](LICENSE)). Copyright notices are in [NOTICE](NOTICE). The music you make with it is yours.
