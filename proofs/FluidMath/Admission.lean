module
public import FluidMath.Repair
import Mathlib.Tactic.Linarith

@[expose] public section
namespace FluidMath.Admission

/-- Screening splits a supremum into two parts. An unselected term still counts. -/
theorem all_parts (inside missing outside tol : ℝ) :
    max (max inside missing) outside ≤ tol ↔
    (inside ≤ tol ∧ missing ≤ tol) ∧ outside ≤ tol := by
  rw [max_le_iff, max_le_iff]

theorem deferred (inside missing tol : ℝ) (a : inside ≤ tol) (b : tol < missing) :
    inside < missing := lt_of_le_of_lt a b

theorem unselected (d adv : ℝ) : d*(0-0)+adv = adv := by simp

/-- A known bound on future convection can make an admission necessary.
The algorithm does not assume such a bound is known. -/
theorem necessary (d adv later u tol variation : ℝ)
    (change : |adv-later| ≤ variation)
    (large : tol + variation < |adv|)
    (fit : |d*u+later| ≤ tol) : u ≠ 0 := by
  intro h
  rw [h, mul_zero, zero_add] at fit
  have a := abs_add_le (adv-later) later
  rw [sub_add_cancel] at a
  linarith

theorem proposed (d adv later : ℝ) (h : d ≠ 0) :
    |d*(-adv/d)+later| = |later-adv| := by
  simpa [neg_div] using congrArg abs (Repair.remainder d 0 adv later h)

theorem transient (d adv : ℝ) (h : d ≠ 0) (ha : adv ≠ 0) :
    -adv/d ≠ 0 ∧ d*(0:ℝ)+0 = 0 := by
  exact ⟨div_ne_zero (neg_ne_zero.mpr ha) h, by simp⟩

end FluidMath.Admission
