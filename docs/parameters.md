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

| Name in files | Name in the plugin | What it takes | In a new plugin | Counts only when |
|---|---|---|---|---|
| `bypass` | Bypass | `off`, `on` | `off` |  |
| `root` | Root | `c`, `c#`, `d`, `d#`, `e`, `f`, `f#`, `g`, `g#`, `a`, `a#`, `b` | `c` |  |
| `scale` | Scale | `major`, `minor`, `harmonic-minor`, `dorian`, `phrygian`, `lydian`, `mixolydian`, `major-pentatonic`, `minor-pentatonic`, `chromatic` | `minor-pentatonic` |  |
| `tuning` | Tuning | `equal`, `just` | `equal` |  |
| `seed` | Seed of the random choices | from 0 up to 9999 | 1 |  |
| `notes_as` | Notes sent as | `auto`, `clap`, `midi` | `auto` |  |
| `sound` | Built-in sound | `off`, `sine`, `pluck` | `off` |  |
| `level` | Built-in sound level | from -60 dB up to 0 dB | -6 dB |  |

## Each lane

Put the lane in front: `lane1.rhythm`, `lane8.pan`.

| Name in files | Name in the plugin | What it takes | In a new plugin | Counts only when |
|---|---|---|---|---|
| `on` | On | `off`, `on` | `on` in lane 1, `off` in the others |  |
| `rhythm` | Rhythm | `typed`, or a name from the list below | `human-cardiac-7w` |  |
| `rate` | Typed rate (needs Rhythm: Typed rate) | from every 128 min up to 8192 a minute (136.5 Hz) | 120 a minute | `rhythm is typed` |
| `time` | Time | `real`, `speed`, `fold` | `fold` |  |
| `speed` | Speed factor (needs Time: Factor) | from 64 times slower up to 1048576 times faster | unchanged | `time is speed` |
| `octave` | Range for octaves (needs Time: Octaves) | from 8 to 16 a minute up to 512 to 1024 a minute | 60 to 120 a minute | `time is fold` |
| `sync` | Sync | `free`, `lock` | `lock` |  |
| `largest` | Smaller number of the ratio (needs Sync: Locked) | from 1 up to 16 | up to 4 | `sync is lock` |
| `split` | Steps in a beat of the rhythm | from 1 step up to 16 steps | 1 step | `rhythm is not cell-divisions` |
| `steps` | Pattern length | from 1 step up to 32 steps | 1 step | `rhythm is not cell-divisions` |
| `onsets` | Pattern notes | from none up to 32 notes | 1 note | `rhythm is not cell-divisions` |
| `rotate` | Pattern rotation | from none up to 31 steps | none | `rhythm is not cell-divisions` |
| `shift` | Shift in time | from 64 steps earlier up to 64 steps later | none |  |
| `swing` | Swing | from 50 % up to 75 % | 50 % | `rhythm is not cell-divisions` |
| `accents` | Accents in the pattern | from none up to 32 accents | none |  |
| `accent` | Accent strength | from 0 % up to 100 % | 50 % | `accents is above 0` |
| `pitch` | Pitch | `one`, `up`, `down`, `updown`, `any` | `up` |  |
| `key` | Lowest note | from C-1 (0) up to G9 (127) | lanes 1 to 8: C4 (60), C3 (48), C5 (72), C2 (36), C6 (84), C1 (24), C7 (96), C8 (108) |  |
| `span` | Notes of the scale in use | from 1 note up to 22 notes | 5 notes | `pitch is not one` |
| `chance` | Chance | from 0 % up to 100 % | 100 % |  |
| `velocity_low` | Velocity from | from 1 % up to 100 % | 60 % |  |
| `velocity_high` | Velocity to | from 1 % up to 100 % | 80 % |  |
| `gate` | Note length in steps | from 1 % up to 400 % | 80 % |  |
| `repeat` | Random choices repeat after | from never up to 32 rounds | never |  |
| `channel` | Channel | from 1 up to 16 | 1 |  |
| `pan` | Pan of the built-in sound | from 100 % left up to 100 % right | middle |  |
| `plays` | Plays | nothing: the plugin sets it |  |  |

## The rhythms

| Name in files | Rhythm | Measured |
|---|---|---|
| `human-cardiac-6w` | Cardiac activity, human embryo, 6 weeks of gestation | 117 a minute |
| `human-cardiac-7w` | Cardiac activity, human embryo, 7 weeks of gestation | 146 a minute |
| `human-cardiac-8w` | Cardiac activity, human embryo, 8 weeks of gestation | 174 a minute |
| `human-cardiac-9w` | Cardiac activity, human embryo, 9 weeks of gestation | 176 a minute |
| `human-cardiac-10w` | Cardiac activity, human embryo, 10 weeks of gestation | 174 a minute |
| `human-calcium-fast` | Calcium spikes, human egg, shortest interval | every 10 min |
| `human-calcium-slow` | Calcium spikes, human egg, longest interval | every 35 min |
| `mouse-calcium` | Calcium spikes, mouse egg | every 3.4 min |
| `human-sperm` | Sperm tail beat, human | 19 Hz |
| `human-sperm-thick` | Sperm tail beat, human, in thick fluid | 10 Hz |
| `human-cilia` | Cilia, human fallopian tube | 5.3 Hz |
| `mouse-cilia` | Cilia, mouse fallopian tube | 23.3 Hz |
| `uterus-late-follicular` | Uterine contractions, late follicular phase | 1.61 a minute |
| `uterus-menstrual` | Uterine contractions, menstrual phase | 1.31 a minute |
| `uterus-late-luteal` | Uterine contractions, late luteal phase | 1.35 a minute |
| `cell-divisions` | Cell divisions, human embryo, 2 to 8 cells | once, 27.48 to 61.51 h |

Weeks are weeks of gestation, counted from the last period; the embryo is about two weeks younger. [`claims.yaml`](../claims.yaml) has the method and the source of each number.
