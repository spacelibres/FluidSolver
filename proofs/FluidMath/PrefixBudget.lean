module
public import FluidMath.AdmissionTiming
import Mathlib.Tactic.Linarith

@[expose] public section
namespace FluidMath.PrefixBudget

/-- A common feasible prefix is bounded by each round's measured maximum. -/
theorem joint_bound {ι : Type} (ok : ι → ℕ → Prop) (last : ι → ℕ)
    (maximal : ∀ i k, ok i k → k ≤ last i) (k : ℕ)
    (common : ∀ i, ok i k) (i : ι) : k ≤ last i :=
  maximal i k (common i)

/-- The minimum of round maxima works if every shorter prefix works too. -/
theorem downward {ι : Type} (ok : ι → ℕ → Prop) (last : ι → ℕ)
    (atLast : ∀ i, ok i (last i))
    (closed : ∀ i a b, a ≤ b → ok i b → ok i a)
    (k : ℕ) (below : ∀ i, k ≤ last i) (i : ι) : ok i k :=
  closed i k (last i) (below i) (atLast i)

/-- Two measured sets {0,1} and {0,2} have positive maxima but share only zero. -/
theorem gap (a b : ℕ) (ha : 0 < a) (hab : a < b) :
    (∀ k : ℕ, (k = 0 ∨ k = a) → (k = 0 ∨ k = b) → k = 0) ∧
    0 < min a b := by
  constructor
  · intro k hk hl
    rcases hk with h | h
    · exact h
    rcases hl with t | t
    · exact t
    exact False.elim ((ne_of_lt hab) (h.symm.trans t))
  · rw [min_eq_left (le_of_lt hab)]
    exact ha

/-- Even the cap is below the first time at which steadiness may be judged. -/
theorem too_early (k : ℕ) (h : k ≤ 128) : (k : ℝ) / 128 < 2 := by
  have hk : (k : ℝ) ≤ 128 := by exact_mod_cast h
  linarith

end FluidMath.PrefixBudget
