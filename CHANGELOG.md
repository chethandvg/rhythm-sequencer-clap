# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-24

### Added

- The CLAP plugin "Rhythm Sequencer": a note output (CLAP and MIDI notes), a stereo output for a built-in sine or plucked sound, 224 parameters with names, units and words, 33 pages of remote controls, saved states.
- Eight lanes, each with one of 16 measured rhythms (embryonic cardiac activity at 6 to 10 weeks, calcium spikes, sperm tails, cilia, uterine contractions, cell divisions) or a typed rate; time factors and octaves; free, or locked to the tempo by the nearest small ratio; Euclidean patterns, rotation, swing, accents, shift; scales in equal and just tuning; chance, velocity, note length and a seed.
- Notes that are a function of the song position, placed to the sample through tempo changes, automation, seeks and loops inside a block.
- 18 presets as files, each with the tempo or the built-in sound it is made for, built in and shown to hosts by CLAP's preset discovery, and a folder for the user's own.
- Saved states of later versions open, play what is known, and keep what is not.
- A list of all parameters with their ranges and words, in `docs/parameters.md`.
- The example `play`, which writes a preset as a sound file and a MIDI file without a host, and the example `bundle`, which builds and installs the plugin.
- The sequencer as a Rust crate (Rust 1.88 or later), without CLAP when the default features are off, with `score` for the project's score format.
- Lean 4 proofs of four P-level claims; a second implementation in Python as the source of the golden vectors; a test host that loads the built plugin.
