# Golden vectors

Each `*.json` file here is a list of inputs and expected results that the Rust crate must reproduce ([`tests/vectors.rs`](../tests/vectors.rs)). The format is `golden-vectors@1` from [evidence-kernel](https://github.com/chethandvg/evidence-kernel).

[`generate.py`](generate.py) writes them. It is a second program for the whole sequencer, written from [`docs/rules.md`](../docs/rules.md), and never calls the Rust code: places in the song are exact fractions, the nearest ratio is found by trying every denominator, Euclidean patterns come from rounded-up multiples instead of the crate's remainder rule, just intervals have 50 digits, and the measured rates are read from [`claims.yaml`](../claims.yaml). It needs PyYAML and mpmath:

```bash
python vectors/generate.py
python vectors/generate.py --check   # fails if a file would change
```

| File | What it checks |
|---|---|
| [`plans.json`](plans.json) | the rate of every built-in rhythm; what a factor, octaves and the lock make of a rate |
| [`notes.json`](notes.json) | every note of 100 stretches of 2 to 16 seconds with one to three lanes, 99 of them in random settings and one with two lanes on one key: lane, step, sample, place, length, key, detuning and velocity |
| [`texts.json`](texts.json) | what people type ("1/4", "Bb2", "every 10 min") and the value it stands for; the names in a file that are not known |
| [`errors.json`](errors.json) | input that is refused |

Numbers may differ by 1e-12 of their size (or 1e-12 near 0), whole numbers such as samples and keys not at all. Every case names the claim that it tests.
