/-
SPDX-License-Identifier: Apache-2.0
SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
-/
import Mathlib.Algebra.Order.Archimedean.Real.Basic
import Mathlib.Algebra.Order.Floor.Ring
import Mathlib.Order.Interval.Set.LinearOrder
import Mathlib.Tactic.Linarith

/-!
# Events, samples and blocks

A host asks for sound in blocks of samples. Rust's `Sequencer` gives every event the first sample at
or after its exact place, `⌈t⌉`, and a block takes the events whose sample is inside it.
-/

namespace RhythmSequencerClap

/-- `clap:ONE-SAMPLE`: exactly one whole sample lies at or after a moment and less than one sample
later. -/
theorem one_sample (t : ℝ) : ∃! n : ℤ, t ≤ n ∧ (n : ℝ) < t + 1 := by
  refine ⟨⌈t⌉, ⟨Int.le_ceil t, Int.ceil_lt_add_one t⟩, fun n hn => ?_⟩
  refine le_antisymm ?_ (Int.ceil_le.2 hn.1)
  have h : (n : ℝ) < (⌈t⌉ : ℝ) + 1 := by linarith [Int.le_ceil t, hn.2]
  exact_mod_cast Int.lt_add_one_iff.1 (by exact_mod_cast h)

/-- `clap:BLOCKS-LOSE-NOTHING`: the events of two neighbouring blocks are together those of the
whole stretch, and none of them is in both. -/
theorem blocks_lose_nothing {ι : Type*} (t : ι → ℝ) {a b c : ℤ} (hab : a ≤ b) (hbc : b ≤ c) :
    {k | ⌈t k⌉ ∈ Set.Ico a b} ∪ {k | ⌈t k⌉ ∈ Set.Ico b c} = {k | ⌈t k⌉ ∈ Set.Ico a c} ∧
      Disjoint {k | ⌈t k⌉ ∈ Set.Ico a b} {k | ⌈t k⌉ ∈ Set.Ico b c} := by
  constructor
  · ext k
    simp only [Set.mem_union, Set.mem_ofPred_eq, ← Set.Ico_union_Ico_eq_Ico hab hbc]
  · rw [Set.disjoint_left]
    intro k h h'
    exact absurd h.2 (not_lt.2 h'.1)

end RhythmSequencerClap
