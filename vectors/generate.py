# SPDX-License-Identifier: Apache-2.0
# SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
"""Write the golden vectors for rhythm-sequencer-clap from the reference implementation.

A second program for the whole sequencer, written from docs/rules.md. Times are exact
fractions, the nearest ratio is found by trying every denominator, Euclidean patterns come from
rounded-up multiples of n/k instead of the crate's remainder rule, and the measured rates are read
from claims.yaml. Nothing here calls the Rust code.

    python vectors/generate.py          write the files (needs PyYAML and mpmath)
    python vectors/generate.py --check  fail if a file would change
"""

import json
import math
import random
import re
import sys
from fractions import Fraction as F
from pathlib import Path

import yaml
from mpmath import mp

mp.dps = 50
HERE = Path(__file__).resolve().parent
LEDGER = {c["id"]: c for c in yaml.safe_load((HERE.parent / "claims.yaml").read_text(encoding="utf-8"))["claims"]}
MASK = (1 << 64) - 1
SAMPLE_RATE = 48_000
MAX_STEPS_PER_MINUTE = 12_000

# The rhythm's name in files, its claim, and which number of the claim it is.
RHYTHMS = [
    *((f"human-cardiac-{week}w", f"clap:HUMAN-CARDIAC-{week}W", "value") for week in range(6, 11)),
    ("human-calcium-fast", "clap:HUMAN-CALCIUM-SPIKES", "min"),
    ("human-calcium-slow", "clap:HUMAN-CALCIUM-SPIKES", "max"),
    ("mouse-calcium", "clap:MOUSE-CALCIUM-SPIKES", "value"),
    ("human-sperm", "clap:HUMAN-SPERM-BEAT", "value"),
    ("human-sperm-thick", "clap:HUMAN-SPERM-BEAT-THICK", "value"),
    ("human-cilia", "clap:HUMAN-CILIA-BEAT", "value"),
    ("mouse-cilia", "clap:MOUSE-CILIA-BEAT", "value"),
    ("uterus-late-follicular", "clap:UTERUS-LATE-FOLLICULAR", "value"),
    ("uterus-menstrual", "clap:UTERUS-MENSTRUAL", "value"),
    ("uterus-late-luteal", "clap:UTERUS-LATE-LUTEAL", "value"),
]
ONCE = "cell-divisions"

# Semitones above the root in equal temperament, and the just ratios.
JUST = {0: "1", 1: "16/15", 2: "9/8", 3: "6/5", 4: "5/4", 5: "4/3", 6: "45/32"}
JUST |= {7: "3/2", 8: "8/5", 9: "5/3", 10: "9/5", 11: "15/8"}
SCALES = {
    "major": [0, 2, 4, 5, 7, 9, 11],
    "minor": [0, 2, 3, 5, 7, 8, 10],
    "harmonic-minor": [0, 2, 3, 5, 7, 8, 11],
    "dorian": [0, 2, 3, 5, 7, 9, 10],
    "phrygian": [0, 1, 3, 5, 7, 8, 10],
    "lydian": [0, 2, 4, 6, 7, 9, 11],
    "mixolydian": [0, 2, 4, 5, 7, 9, 10],
    "major-pentatonic": [0, 2, 4, 7, 9],
    "minor-pentatonic": [0, 3, 5, 7, 10],
    "chromatic": list(range(12)),
}
ROOTS = ["c", "c#", "d", "d#", "e", "f", "f#", "g", "g#", "a", "a#", "b"]


def per_minute(name: str) -> F:
    """The rate of a rhythm a minute, from its claim."""
    if name == ONCE:
        return F(1, 60)
    _, claim, part = next(r for r in RHYTHMS if r[0] == name)
    number, unit = F(str(LEDGER[claim]["value"][part])), LEDGER[claim]["value"]["unit"]
    return {"bpm": number, "/min": number, "min": 1 / number, "Hz": 60 * number}[unit]


def moments() -> list[F]:
    """The hours of the cell divisions after fertilization, from the words of their claim."""
    return [F(n) for n in re.findall(r"\d+\.\d+", LEDGER["clap:HUMAN-CELL-DIVISIONS"]["statement"])]


def closest(x: F, largest: int) -> F:
    """The positive fraction closest to x with a denominator of at most `largest`."""
    tried = []
    for q in range(1, largest + 1):
        for p in {max(1, math.floor(x * q)), math.floor(x * q) + 1}:
            tried.append((abs(x - F(p, q)), q, p))
    return F(min(tried)[2], min(tried)[1])


def lock(rate: F, bpm: F, largest: int) -> F:
    # The quotient is rounded to a double, as the crate has it: 176 a minute at 96 is 11/6, exactly
    # half way between 5/3 and 2, and only the rounding says which one it is.
    x = float(rate) / float(bpm)
    return closest(F(x), largest) if x >= 1 else 1 / closest(F(1 / x), largest)


def plan(rate: F, time: list, largest: int | None, bpm: F) -> dict:
    octaves, factor = None, F(1)
    if time[0] == "factor":
        factor = F(time[1])
    elif time[0] == "octaves":
        low, octaves = F(time[1]), 0
        while rate * F(2) ** octaves < low:
            octaves += 1
        while rate * F(2) ** octaves >= 2 * low:
            octaves -= 1
        factor = F(2) ** octaves
    moved = rate * factor
    ratio = lock(moved, bpm, largest) if largest else None
    return {
        "factor": float(factor),
        "octaves": octaves,
        "per_minute": float(moved),
        "ratio": None if ratio is None else f"{ratio.numerator}/{ratio.denominator}",
        "error": None if ratio is None else float(ratio * bpm / moved - 1),
        "plays": float(moved if ratio is None else ratio * bpm),
        "exact": moved if ratio is None else ratio,
    }


class SplitMix64:
    def __init__(self, seed: int, skip: int = 0):
        self.state = (seed + skip * 0x9E3779B97F4A7C15) & MASK

    def next(self) -> int:
        self.state = (self.state + 0x9E3779B97F4A7C15) & MASK
        z = self.state
        z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & MASK
        z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & MASK
        return z ^ (z >> 31)

    def uniform(self) -> F:
        return F(self.next() >> 11, 1 << 53)


def even(k: int, n: int) -> set[int]:
    """The steps of k notes spread as evenly as whole steps allow over n steps."""
    return {-(-j * n // k) for j in range(k)} if k else set()


def lane_notes(lane: int, s: dict, whole: dict, bpm: F, beats: F, seconds: F, frames: int) -> list:
    """Every note of a lane that starts in `frames` samples from a song position."""
    once = s["rhythm"] == ONCE
    rate = F(2.0 ** s["rate"]) if s["rhythm"] == "typed" else per_minute(s["rhythm"])
    time = {"real": ["real"], "speed": ["factor", 2.0 ** s["speed"]], "fold": ["octaves", 2.0 ** s["octave"]]}
    p = plan(rate, time[s["time"]], s["largest"] if s["sync"] == "lock" else None, bpm)
    split = 1 if once else s["split"]
    if F(p["plays"]) * split > MAX_STEPS_PER_MINUTE:
        return []
    if s["sync"] == "lock":
        step, start, sample = 1 / (p["exact"] * split), beats, 60 * SAMPLE_RATE / bpm
    else:
        step, start, sample = 60 / (p["exact"] * split), seconds, F(SAMPLE_RATE)
    n = 7 if once else s["steps"]
    pattern = set(range(7)) if once else {(i - s["rotate"]) % n for i in even(min(s["onsets"], n), n)}
    order = sorted(pattern)
    accents = even(min(s["accents"], len(order)), len(order))
    shift, amount = F(s["shift"]), F(s["swing"]) / 100

    def place(k: int) -> F:
        if once:
            return (moments()[k] - moments()[0] + shift) * step
        return (F(k) if k % 2 == 0 else k - 1 + 2 * amount) * step + shift * step

    stream = SplitMix64(whole["seed"], lane).next()
    root, scale = ROOTS.index(whole["root"]), SCALES[whole["scale"]]

    def degree(d: int) -> int:
        return root + 12 * (d // len(scale)) + scale[d % len(scale)]

    lowest = next(d for d in range(-40, 200) if degree(d) >= s["key"])

    def key_of(d: int) -> tuple[int, float]:
        key = degree(d)
        while key > 127:
            key -= 12
        return key, detuning(scale[d % len(scale)])

    def detuning(above: int) -> float:
        return float(12 * mp.log(mp.mpf(F(JUST[above]).numerator) / F(JUST[above]).denominator, 2) - above)

    found = []
    if once:
        steps = range(7)
    else:
        first = math.floor(start / step - shift) - 4
        steps = range(first, first + math.ceil(F(frames) / sample / step) + 9)
    for k in steps:
        if k % n not in pattern:
            continue
        offset = math.ceil((place(k) - start) * sample - F(1, 1000))
        if not 0 <= offset < frames:
            continue
        draw = k % (n * s["repeat"]) if s["repeat"] else k
        random_numbers = SplitMix64(stream, 4 * draw)
        chance, pitch, loud = (random_numbers.uniform() for _ in range(3))
        if not chance < F(s["chance"]) / 100:
            continue
        onset = k // n * len(order) + order.index(k % n)
        span = s["span"]
        if s["pitch"] == "one":
            above = (s["key"] - root) % 12
            key, detune = s["key"], detuning(above) if above in scale else 0.0
        else:
            there = list(range(span)) + list(range(span - 2, 0, -1))
            up = {"up": onset % span, "down": span - 1 - onset % span, "updown": there[onset % len(there)]}
            key, detune = key_of(lowest + up.get(s["pitch"], math.floor(pitch * span)))
        low, high = sorted((F(s["velocity_low"]) / 100, F(s["velocity_high"]) / 100))
        velocity = low + (high - low) * loud
        if onset % len(order) in accents:
            velocity += (1 - velocity) * F(s["accent"]) / 100
        found.append(
            {
                "lane": lane,
                "step": k,
                "offset": offset,
                "at": float(place(k)),
                "until": float(place(k) + F(s["gate"]) / 100 * step),
                "key": key,
                "detune": detune if whole["tuning"] == "just" else 0.0,
                "velocity": float(velocity),
            }
        )
    return found


def random_lane(rng: random.Random) -> dict:
    """Settings of a lane, the numbers as the plugin holds them (rates and factors as base-2 logarithms)."""
    names = ["typed", ONCE, *(r[0] for r in RHYTHMS)]
    eighth = [i / 8 for i in range(8)]
    time = rng.choice(["real", "speed", "fold", "fold"])
    rhythm = rng.choice(names)
    if rhythm == ONCE:
        time = "speed"
    slow = {"human-calcium-fast", "human-calcium-slow", "mouse-calcium"} | {r[0] for r in RHYTHMS if "uterus" in r[0]}
    if rhythm in slow and time == "real":
        time = "speed"
    speed = rng.choice([8, 9, 10, 11]) if rhythm in slow | {ONCE} else rng.choice([-4, -3, -2, -1, 0, 1])
    steps = rng.randint(1, 32)
    return {
        "rhythm": rhythm,
        "rate": rng.choice([4, 5, 6, 7]) + rng.choice(eighth),
        "time": time,
        "speed": speed + rng.choice(eighth),
        "octave": rng.choice([4, 5, 6]) + rng.choice(eighth),
        "sync": rng.choice(["free", "lock"]),
        "largest": rng.randint(1, 16),
        "split": rng.choice([1, 1, 2, 3, 4, 6]),
        "steps": steps,
        "onsets": rng.randint(max(1, steps // 3), 32),
        "rotate": rng.randint(0, 31),
        "shift": rng.choice([0, 0, 0.5, -1.25, 7]),
        "swing": rng.choice([50, 50, 58, 66.5, 75]),
        "accents": rng.choice([0, 1, 2, 5]),
        "accent": rng.choice([0, 30, 50, 100]),
        "pitch": rng.choice(["one", "up", "down", "updown", "any"]),
        "key": rng.choice([0, 24, 36, 47, 60, 61, 72, 96, 120, 127]),
        "span": rng.randint(1, 22),
        "chance": rng.choice([100, 100, 75, 40]),
        "velocity_low": rng.randint(1, 100),
        "velocity_high": rng.randint(1, 100),
        "gate": rng.choice([1, 25, 80, 100, 233.5, 400]),
        "repeat": rng.choice([0, 0, 1, 2, 5]),
    }


def note_case(whole: dict, lanes: list[dict], bpm: F, beats: F, frames: int) -> dict:
    seconds = F(float(beats * 60 / bpm))
    notes = [n for i, s in enumerate(lanes) for n in lane_notes(i, s, whole, bpm, beats, seconds, frames)]
    notes.sort(key=lambda n: (n["offset"], n["lane"]))
    # Of two notes that start together on one key, the lower lane's sounds.
    struck = set()
    notes = [n for n in notes if (at := (n["offset"], n["key"])) not in struck and not struck.add(at)]
    powers = ("rate", "speed", "octave")
    params = whole | {
        f"lane{i + 1}.{k}": f"2^{v}" if k in powers else v for i, s in enumerate(lanes) for k, v in s.items()
    }
    params |= {f"lane{i + 1}.on": "on" for i in range(len(lanes))}
    args = [params, float(bpm), float(beats), float(seconds), frames]
    return {"claim": "clap:LANE-NOTES", "fn": "notes", "args": args, "expected": notes}


def note_cases() -> list[dict]:
    rng = random.Random(20261224)
    # First a case of its own: three against two on one key, so that both lanes start it together again and again.
    lane = random_lane(rng) | {"rhythm": "typed", "time": "real", "sync": "free", "pitch": "one", "key": 60}
    lane |= {"split": 1, "steps": 1, "onsets": 1, "shift": 0, "swing": 50, "chance": 100}
    whole = {"seed": 1, "root": "c", "scale": "major", "tuning": "equal"}
    pair = [lane | {"rate": math.log2(rate)} for rate in (128, 192)]
    cases = [note_case(whole, pair, F(120), F(0), 4 * SAMPLE_RATE)]
    while len(cases) < 100:
        bpm = F(rng.choice([40, 60, 83.5, 96, 120, 128, 174, 220]))
        beats = F(rng.choice([0, 0, 4, 16.5, 129, 1000, -8]))
        frames = SAMPLE_RATE * rng.choice([2, 4, 8, 16])
        whole = {
            "seed": rng.choice([0, 1, 2, 77, 9999]),
            "root": rng.choice(ROOTS),
            "scale": rng.choice(list(SCALES)),
            "tuning": rng.choice(["equal", "just"]),
        }
        lanes = [random_lane(rng) for _ in range(rng.randint(1, 3))]
        case = note_case(whole, lanes, bpm, beats, frames)
        # A few empty stretches are worth keeping, most are not; long lists only make the file big.
        many = len(case["expected"])
        if many <= 60 and (many >= 3 or rng.random() >= 0.9):
            cases.append(case)
    return cases


def plan_cases() -> list[dict]:
    rng = random.Random(7)
    cases = [
        {"claim": "clap:RATE-PLAN", "fn": "rate", "args": [name], "expected": float(per_minute(name))}
        for name in [*(r[0] for r in RHYTHMS), ONCE]
    ]
    cases.append(
        {"claim": "clap:RATE-PLAN", "fn": "moments", "args": [ONCE], "expected": [float(m) for m in moments()]}
    )
    for i in range(120):
        rate = rng.choice([0.05, 0.1, 1.61, 60.0, 73.0, 117.0, 146.0, 318.0, 1140.0, 2.0 ** rng.uniform(-6, 12)])
        time = rng.choice(
            [["real"], ["factor", rng.choice([600.0, 0.25, 3.7])], ["octaves", rng.choice([60.0, 8.0, 95.5])]]
        )
        bpm, largest = rng.choice([40.0, 90.0, 117.5, 120.0, 133.33, 220.0]), rng.choice([None, *range(1, 17)])
        expected = plan(F(rate), time, largest, F(bpm))
        expected.pop("exact")
        claim = "clap:RATE-PLAN" if largest is None or i % 2 else "clap:NEAREST-LOCK"
        cases.append({"claim": claim, "fn": "plan", "args": [rate, time, largest, bpm], "expected": expected})
    return cases


def error_cases() -> list[dict]:
    bad_plans = [
        ([0.0, ["real"], None, 120.0], "a rate of 0"),
        ([-117.0, ["real"], None, 120.0], "a rate below 0"),
        ([117.0, ["factor", 0.0], None, 120.0], "a factor of 0"),
        ([117.0, ["factor", -2.0], None, 120.0], "a factor below 0"),
        ([1e300, ["factor", 1e300], None, 120.0], "a result that is no number"),
        ([117.0, ["octaves", 0.0], None, 120.0], "an octave that starts at 0"),
        ([117.0, ["real"], 0, 120.0], "a ratio of numbers up to 0"),
        ([117.0, ["real"], 4, 0.0], "a tempo of 0"),
        ([117.0, ["real"], 4, -120.0], "a tempo below 0"),
        ([1e12, ["real"], 4, 120.0], "a rate too far from the tempo"),
    ]
    bad_patches = [
        ("", "no JSON"),
        ("[]", "no object"),
        ("{}", "no schema"),
        ('{"schema": "score@1"}', "another format"),
        ('{"schema": "rhythm-sequencer@0"}', "version 0"),
        ('{"schema": "rhythm-sequencer@1", "params": []}', "parameters that are no object"),
        ('{"schema": "rhythm-sequencer@1", "name": 5}', "a name that is no text"),
        ('{"schema": "rhythm-sequencer@1", "params": {"lane1.steps": 33}}', "a pattern that is too long"),
        ('{"schema": "rhythm-sequencer@1", "params": {"lane1.steps": 2.5}}', "half a step"),
        ('{"schema": "rhythm-sequencer@1", "params": {"lane1.gate": -1}}', "a note of negative length"),
        ('{"schema": "rhythm-sequencer@1", "params": {"lane1.gate": 1e999}}', "a number that is none"),
        ('{"schema": "rhythm-sequencer@1", "params": {"lane1.gate": null}}', "a value that is none"),
        ('{"schema": "rhythm-sequencer@1", "params": {"lane1.rhythm": 17}}', "a number beyond the list of rhythms"),
        ('{"schema": "rhythm-sequencer@1", "params": {"lane1.speed": "1,5"}}', "a text that is no number"),
        ('{"schema": "rhythm-sequencer@1", "params": {"lane1.speed": 0}}', "a factor of 0"),
        ('{"schema": "rhythm-sequencer@1", "tempo": 7}', "a tempo that is too slow"),
        ('{"schema": "rhythm-sequencer@1", "voice": 1}', "a sound that is no name"),
    ]
    bad_texts = [
        ("lane1.nothing", "1", "no parameter"),
        ("lane1.time", "folded", "an unknown choice"),
        ("lane1.rhythm", "unicorn", "an unknown rhythm"),
        ("lane1.speed", "1,5", "a comma"),
        ("lane1.speed", "1e3", "an exponent"),
        ("lane1.speed", "2^", "a power of nothing"),
        ("lane1.gate", "2^6", "a power where there is none"),
        ("lane1.speed", "1/0", "a fraction of nothing"),
        ("lane1.speed", "3 octaves", "octaves without a direction"),
        ("lane1.speed", "0.5 times faster", "faster by less than one"),
        ("lane1.shift", "0,5 later", "a comma"),
        ("lane1.shift", "-1 step later", "two directions"),
        ("lane1.gate", "1e2", "an exponent"),
        ("lane1.gate", "1/2", "a fraction of a per cent"),
        ("lane1.chance", "33,3 %", "a comma"),
        ("lane1.pan", "-30 % left", "two directions"),
        ("lane1.pan", "30 % up", "no direction of a pan"),
        ("lane1.key", "60th", "a word behind the key"),
        ("lane1.key", "C4 (sixty)", "a word for the number"),
        ("lane1.steps", "8 bars", "another unit"),
        ("lane1.largest", "up to four", "a word for a number"),
        ("lane1.rate", "every 117", "a period without a unit"),
        ("lane1.rate", "every 19 Hz", "a rate as a period"),
        ("lane1.rate", "1140 a minute (20 Hz)", "two rates"),
        ("lane1.octave", "60 to 130 a minute", "more than an octave"),
        ("lane1.octave", "300 to 600 a minute (20 Hz)", "two rates at the upper end"),
        ("lane1.octave", "60 to noon", "an end that is no rate"),
        ("lane1.octave", "1 to 2 s", "periods, of which the first is the faster end"),
        ("seed", "12 monkeys", "a word behind the seed"),
        ("level", "-6 percent", "another unit"),
        ("root", "h", "a German B"),
        ("root", "Bb2", "a key for a root"),
    ]
    return [
        {"claim": "clap:INPUT-VALIDATION", "fn": fn, "args": args, "error": True, "note": note}
        for fn, rows in (
            ("plan", bad_plans),
            ("patch", [([text], note) for text, note in bad_patches]),
            ("read", [([key, text], note) for key, text, note in bad_texts]),
        )
        for args, note in rows
    ]


def text_cases() -> list[dict]:
    """Texts that people write, and the plugin's own number for each: worked out by hand, not read."""

    def log2(x: F) -> float:
        return float(mp.log(mp.mpf(x.numerator) / x.denominator, 2))

    texts = [
        *(("lane1.rate", t, log2(F(117))) for t in ("117", "117 a minute", "117 bpm", "117 per minute", "117/min")),
        ("lane1.rate", "19 Hz", log2(F(1140))),
        ("lane1.rate", "1140 a minute (19 Hz)", log2(F(1140))),
        ("lane1.rate", "every 10 min", log2(F(1, 10))),
        ("lane1.rate", "Every 2 Hours", log2(F(1, 120))),
        ("lane1.rate", "30 s", 1.0),
        ("lane1.rate", "500 ms", log2(F(120))),
        ("lane1.speed", "600 times faster", log2(F(600))),
        ("lane1.speed", "8", 3.0),
        ("lane1.speed", "8x", 3.0),
        ("lane1.speed", "4 times slower", -2.0),
        ("lane1.speed", "1/4", -2.0),
        ("lane1.speed", "3 / 4", log2(F(3, 4))),
        ("lane1.speed", "0.25", -2.0),
        ("lane1.speed", "2 octaves slower", -2.0),
        ("lane1.speed", "1 octave faster", 1.0),
        ("lane1.speed", "unchanged", 0.0),
        ("lane1.speed", "2^-1.5", -1.5),
        ("lane1.speed", "as measured", 0.0),
        ("lane1.octave", "60 to 120 a minute", log2(F(60))),
        ("lane1.octave", "1 to 2 Hz", log2(F(60))),
        ("lane1.octave", "60", log2(F(60))),
        ("lane1.octave", "2 to 1 s", log2(F(30))),
        ("lane1.octave", "300 to 600 a minute (10 Hz)", log2(F(300))),
        ("lane1.octave", "240 a minute (4 Hz) to 480 a minute (8 Hz)", log2(F(240))),
        ("lane1.shift", "1/2", 0.5),
        ("lane1.shift", "1/2 step earlier", -0.5),
        ("lane1.shift", "-0.5", -0.5),
        ("lane1.shift", "7 steps later", 7.0),
        ("lane1.shift", "none", 0.0),
        ("lane1.pan", "30 % left", -30.0),
        ("lane1.pan", "30 right", 30.0),
        ("lane1.pan", "-30 %", -30.0),
        ("lane1.pan", "middle", 0.0),
        ("lane1.gate", "80 %", 80.0),
        ("lane1.key", "C4", 60.0),
        ("lane1.key", "f#3", 54.0),
        ("lane1.key", "Bb2", 46.0),
        ("lane1.key", "b2", 47.0),
        ("lane1.key", "Cb4", 59.0),
        ("lane1.key", "D4 (60)", 62.0),
        ("lane1.key", "60", 60.0),
        ("lane1.steps", "16 steps", 16.0),
        ("lane1.repeat", "never", 0.0),
        ("lane1.largest", "up to 4", 4.0),
        ("lane1.rhythm", "human-sperm", 9.0),
        ("lane1.time", "fold", 2.0),
        ("level", "-6 dB", -6.0),
        *(("root", t, 10.0) for t in ("a#", "Bb", "bb")),
        ("root", "Db", 1.0),
        ("root", "Cb", 11.0),
        ("root", "B", 11.0),
    ]
    # A name that this version does not know is no error in a file: it is named and kept.
    head = '{"schema": "rhythm-sequencer@1", '
    files = [
        (head + '"params": {"lane1.rhythm": "human-cardiac-12w", "lane1.on": "on"}}', ["lane1.rhythm"]),
        (head + '"params": {"lane2.octve": "60", "scale": "loud"}}', ["lane2.octve", "scale"]),
        (head + '"abuot": "?", "voice": "choir"}', ["abuot", "voice"]),
        (head + '"tempo": 72, "voice": "sine", "params": {"scale": "dorian"}}', []),
        ('{"schema": "rhythm-sequencer@2", "tempo": 7, "params": {"lane1.steps": 64}}', ["tempo", "lane1.steps"]),
    ]
    return [
        *({"claim": "clap:TEXTS", "fn": "read", "args": [key, text], "expected": x} for key, text, x in texts),
        *({"claim": "clap:INPUT-VALIDATION", "fn": "unknown", "args": [text], "expected": n} for text, n in files),
    ]


FILES = {
    "plans": ("What becomes of a measured rate: factor or octaves, then the lock to the tempo.", plan_cases),
    "notes": ("The notes of whole stretches of up to three lanes, from random settings.", note_cases),
    "texts": ("Texts of parameters and their values, and names in files that are not known.", text_cases),
    "errors": ("Input that is refused.", error_cases),
}


def main() -> int:
    stale = []
    for name, (description, cases) in FILES.items():
        head = {
            "schema": "golden-vectors@1",
            "description": description,
            "tolerance": {"rel": 1e-12, "abs": 1e-12},
        }
        # One case a line: short enough to read, small enough to keep.
        lines = ",\n".join("  " + json.dumps(c, ensure_ascii=False) for c in cases())
        text = json.dumps(head, indent=1)[:-2] + ',\n "cases": [\n' + lines + "\n ]\n}\n"
        path = HERE / f"{name}.json"
        if "--check" in sys.argv[1:]:
            if not path.is_file() or path.read_text(encoding="utf-8") != text:
                stale.append(path.name)
        else:
            path.write_text(text, encoding="utf-8", newline="\n")
    if stale:
        print("out of date, run python vectors/generate.py:", ", ".join(stale))
    return 1 if stale else 0


if __name__ == "__main__":
    sys.exit(main())
