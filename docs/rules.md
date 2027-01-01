# The rules: what plays when

Everything a lane plays follows from the song position, the settings and the seed. This page says how. [`vectors/generate.py`](../vectors/generate.py) is a second program written from this page, and the tests compare the plugin with it, note by note.

The names in `code` are the parameters' names in preset files; [parameters.md](parameters.md) lists them all.

## 1. From the measured rate to the beat of the lane

1. The rate is that of the `rhythm`, or `rate` when the rhythm is `typed`, in beats a minute. A rhythm that happens once (the cell divisions) has one beat an hour, 1/60 a minute.
2. `time` decides the factor. `real`: 1. `speed`: the factor `speed`. `fold`: the power of two that brings the rate to at least the lower end of the range `octave`, and below twice that.
3. With `sync` = `free` this is the lane's rate. The lane counts in the song's seconds.
4. With `sync` = `lock` the lane counts in the song's beats (quarter notes). Let x be the rate divided by the tempo. If x is at least 1, the lane takes the fraction p/q closest to x whose q is at most `largest`; if x is below 1, it takes the inverse of the fraction closest to 1/x under the same condition. Of two equally close fractions it takes the one with the smaller denominator. The lane then has p beats for every q beats of the tempo.

The lock moves the rate by at most one part in 2 · `largest`: 50 % with 1 (whole multiples only), 12.5 % with numbers up to 4, 6.25 % up to 8, 3.1 % up to 16. Two theorems in [`proofs/`](../proofs/RhythmSequencerClap/Lock.lean) say so. If the tempo changes so much that another fraction is closer, the lane changes to that one.

## 2. Where the steps are

A beat has `split` equal steps. Step k, for every whole number k, has the place

> (s(k) + `shift`) × the length of a step,

counted from the start of the song. s(k) is k for even k; for odd k it is k − 1 + 2 · `swing`, so 50 % is straight and 66.7 % is a triplet. For a rhythm that happens once, s(0), s(1) … are its moments in hours after the first one, so s(0) = 0; a step is an hour, and `split`, `swing` and the pattern do not count. With a `shift` of 27.48 the cell divisions stand at their hours after fertilization.

A step sounds at the first sample at or after its place. (A place up to a thousandth of a sample after a sample still belongs to that sample. Hosts round their positions, and this takes the rounding out.)

A lane with more than 200 steps a second is silent, and says so.

## 3. Which steps sound

The pattern has `steps` steps and starts again after them; step 0 is the start of the song. Of these, `onsets` steps sound, spread as evenly as whole steps allow (a Euclidean rhythm): the steps ⌈j · `steps` / `onsets`⌉ for j = 0, 1, 2 … Then the pattern is turned to the left by `rotate` steps. 3 in 8 is `x..x..x.`, and turned by 1 it is `..x..x.x`.

`accents` of the pattern's notes get an accent, spread over its notes by the same rule.

Then chance: a step whose random number is not below `chance` stays silent.

## 4. Which note

- `pitch` = `one`: the key `key`.
- Otherwise the lane has `span` notes of the `scale` on `root`, from the lowest one that is not below `key`. The notes of the pattern are numbered through the whole song, with the ones that chance leaves out. `up` takes the notes in turn, `down` from the top, `updown` up and back without playing the two ends twice, `any` takes a random one. A note above key 127 comes down by octaves.
- `tuning` = `just` tunes the scale's notes in small ratios to the root, which stays at its key (A4 = 440 Hz).

Velocity lies between `velocity_low` and `velocity_high`, at a random place. An accent moves it `accent` of the way up to full.

The note lasts `gate` × the length of a step. On one key and channel only one note sounds: a new one ends the older one, and when two lanes start the same key at the same sample, the lane with the lower number plays it.

## 5. Random numbers

They come from SplitMix64, a generator that can jump to any place at once. The stream of lane l (from 0) starts at the first output of a generator with the state `seed` after skipping l numbers. Step k uses the numbers 4k, 4k + 1 and 4k + 2 of its stream: for chance, note and velocity, each divided down to a number from 0 to just below 1. With `repeat` = r above 0, k is taken modulo r rounds of the pattern, so the choices come back every r rounds.

## 6. When playing stops or jumps

- When the song stops, on bypass, when a lane is switched off or goes silent, and when a lane changes between free and locked, the notes in question end at that sample.
- When the song position is more than 10 ms from where it should be, that is a jump: all notes end, and every lane goes on from the new place. Nearer than that it counts as the same playing.
- A loop that the host announces is followed to the sample, also when a block runs over its end.
- When a lane is made faster, its old notes last no longer than a new one would.
- A host without any transport hears the plugin on its own clock, at 120 beats a minute.
- A plugin that the host removes cannot send anything any more. The host has to end its notes; a stop just before does it.
