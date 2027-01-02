module
public import FluidMath.PrefixBudget
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.UnitTransfer

/-- Compare transport by cross products, avoiding division by a small viscosity. -/
theorem transport (a v l ν g : ℝ) (hv : ν = (1/20 : ℝ) * l * v) :
    (a * g * v) * l = (20 * a * g) * ν := by
  rw [hv]
  ring

/-- If both field checks and pressure already pass, a gain needs one old failure. -/
theorem gain (oldU oldW newU newW t : ℝ) :
    (¬ (oldU < t ∧ oldW < t)) ∧ (newU < t ∧ newW < t) ↔
    (t ≤ oldU ∨ t ≤ oldW) ∧ newU < t ∧ newW < t := by
  rw [not_and_or, not_lt, not_lt]

/-- Smaller total squared error can lose a weak component at fixed threshold.
    The second component has one tenth the reference amplitude of the first. -/
theorem hidden_loss (t : ℝ) (ht : 0 < t) :
    ∃ a b c d : ℝ, c^2 + d^2 < a^2 + b^2 ∧
      |a| < t ∧ 10 * |b| < t ∧ |c| < t ∧ t < 10 * |d| := by
  refine ⟨t / 2, 0, 0, t / 5, ?_, ?_, ?_, ?_, ?_⟩
  · nlinarith [sq_pos_of_pos ht]
  · rw [abs_of_pos (by linarith : 0 < t / 2)]
    linarith
  · rw [abs_zero]
    linarith
  · rwa [abs_zero]
  · rw [abs_of_pos (by linarith : 0 < t / 5)]
    linarith

end FluidMath.UnitTransfer
