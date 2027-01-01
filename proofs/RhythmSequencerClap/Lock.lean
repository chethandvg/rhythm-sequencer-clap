/-
SPDX-License-Identifier: Apache-2.0
SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
-/
import Mathlib.Algebra.Order.Archimedean.Real.Basic
import Mathlib.Algebra.Order.Round
import Mathlib.Data.Rat.Lemmas
import Mathlib.Tactic.FieldSimp
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.Positivity

/-!
# How far the lock to the tempo moves a rate

Rust's `nearest_lock` replaces a rate, divided by the tempo, by the closest fraction with a small
denominator; of a rate slower than the tempo it takes the inverse first. Either way the rate changes
by at most one part in `2N`, where `N` is the largest number allowed.
-/

namespace RhythmSequencerClap

/-- Some fraction with a denominator of at most `N` lies within `1/(2N)` of `x`: the nearest
multiple of `1/N`. -/
theorem near_multiple (x : ℝ) {N : ℕ} (hN : 0 < N) :
    ∃ s : ℚ, s.den ≤ N ∧ |x - s| ≤ 1 / (2 * N) := by
  have hN' : (0 : ℝ) < N := by exact_mod_cast hN
  refine ⟨(round (x * N) : ℚ) / (N : ℤ), ?_, ?_⟩
  · have h := Rat.den_dvd (round (x * N)) N
    exact_mod_cast Int.le_of_dvd (by exact_mod_cast hN) h
  · have h := abs_sub_round (x * N)
    have e : x - (((round (x * N) : ℚ) / (N : ℤ) : ℚ) : ℝ) = (x * N - round (x * N)) / N := by
      push_cast
      field_simp
    rw [e, abs_div, abs_of_pos hN', div_le_iff₀ hN']
    calc |x * N - round (x * N)| ≤ 1 / 2 := h
      _ = 1 / (2 * N) * N := by field_simp

/-- `clap:LOCK-ERROR-FAST`: a rate at least as fast as the tempo, locked to the closest fraction
with a denominator of at most `N`, changes by at most `1/(2N)` of itself. -/
theorem lock_error_fast {x : ℝ} (hx : 1 ≤ x) {N : ℕ} (hN : 0 < N) {r : ℚ}
    (hr : ∀ s : ℚ, s.den ≤ N → |x - r| ≤ |x - s|) : |r - x| ≤ 1 / (2 * N) * x := by
  obtain ⟨s, hs, hd⟩ := near_multiple x hN
  have hN' : (0 : ℝ) < N := by exact_mod_cast hN
  have h : |x - r| ≤ 1 / (2 * N) := (hr s hs).trans hd
  rw [abs_sub_comm]
  exact h.trans (le_mul_of_one_le_right (by positivity) hx)

/-- `clap:LOCK-ERROR-SLOW`: a rate at most as fast as the tempo, locked to the inverse of the
fraction closest to its own inverse, changes by at most `1/(2N)` of itself. -/
theorem lock_error_slow {x : ℝ} (hx : 0 < x) (hx1 : x ≤ 1) {N : ℕ} (hN : 0 < N) {r : ℚ}
    (hr : ∀ s : ℚ, s.den ≤ N → |1 / x - r| ≤ |1 / x - s|) :
    |1 / (r : ℝ) - x| ≤ 1 / (2 * N) * x := by
  have hy : 1 ≤ 1 / x := by rw [le_div_iff₀ hx]; linarith
  obtain ⟨s, hs, hd⟩ := near_multiple (1 / x) hN
  have h : |1 / x - r| ≤ 1 / (2 * N) := (hr s hs).trans hd
  -- The closest fraction is not below 1, because 1 itself would be closer.
  have hr1 : (1 : ℝ) ≤ r := by
    by_contra hlt
    push Not at hlt
    have h1 := hr 1 (by simpa using Nat.succ_le_of_lt hN)
    push_cast at h1
    rw [abs_of_nonneg (by linarith), abs_of_nonneg (by linarith)] at h1
    linarith
  have hr0 : (0 : ℝ) < r := by linarith
  have e : 1 / (r : ℝ) - x = (1 / x - r) / r * x := by field_simp
  rw [e, abs_mul, abs_div, abs_of_pos hr0, abs_of_pos hx]
  refine mul_le_mul_of_nonneg_right ?_ hx.le
  exact (div_le_self (abs_nonneg _) hr1).trans h

end RhythmSequencerClap
