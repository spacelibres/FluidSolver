module
public import FluidMath.WeakLimits
import Mathlib.Algebra.Order.BigOperators.Group.Finset
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.PhysicalRounding

/-- Pre- and post-scaling rounding errors can reinforce or cancel one another. -/
theorem shift (x y v ax ay bx dy : ℝ) :
    ((y+ay)*v+dy) - ((x+ax)*v+bx) - (y-x)*v =
      (ay-ax)*v + (dy-bx) := by ring

/-- Given adjacent admissible differences bracketing each target, the
    sum of squared nearest distances is a lower bound on squared loss. -/
theorem lower {ι : Type} (s : Finset ι) (a b d t : ι → ℝ)
    (bracket : ∀ i ∈ s, a i ≤ t i ∧ t i ≤ b i)
    (outside : ∀ i ∈ s, d i ≤ a i ∨ b i ≤ d i) :
    (∑ i ∈ s, (min (t i - a i) (b i - t i))^2) ≤ ∑ i ∈ s, (d i - t i)^2 := by
  apply Finset.sum_le_sum
  intro i hi
  obtain ⟨left, right⟩ := bracket i hi
  have h := Precision.gap _ (t i) _ _ (outside i hi)
  have nonneg := le_min (sub_nonneg.mpr left) (sub_nonneg.mpr right)
  simpa only [sq_abs] using pow_le_pow_left₀ nonneg h 2

/-- Relative squared loss must be strictly below one ten-thousandth. -/
theorem excluded (floor loss energy : ℝ) (h : floor ≤ loss)
    (limit : energy ≤ 10000 * floor) : ¬ (10000 * loss < energy) := by
  linarith

end FluidMath.PhysicalRounding
