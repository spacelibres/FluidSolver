module
public import FluidMath.Remainder
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.WeakLimits

/-- Orthogonal contributions, with an exact dominant part and 2% secondary error. -/
theorem hidden (main weak : ℝ) (h : 3*weak^2 < main^2) :
    (weak/50)^2 < (main^2+weak^2)/10000 := by linarith

theorem local_failure (weak : ℝ) (hw : 0 < weak) :
    weak / 100 < weak / 50 := by linarith

theorem sum_bound (a b x y : ℝ) (hx : x^2 ≤ a^2/10000)
    (hy : y^2 ≤ b^2/10000) :
    x^2 + y^2 ≤ (a^2+b^2)/10000 := by linarith

/-- A fixed absolute loss takes four times the relative budget at quarter amplitude. -/
theorem quarter (d e : ℝ) : e / (d/4) = 4 * (e/d) := by rw [div_div_eq_mul_div]; ring

end FluidMath.WeakLimits
