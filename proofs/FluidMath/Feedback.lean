module
public import FluidMath.Sideband
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.Feedback

/-- Scalar reduction. h and g are the unobserved strong and weak parts. -/
theorem initial (h g b c : ℝ) : (g+c*h)-c*(h+b*g)-g = -(c*b)*g := by ring

theorem strong (h g b estimate : ℝ) :
    (h+b*g)-b*estimate-h = b*(g-estimate) := by ring

theorem update (h g b c estimate : ℝ) :
    (g+c*h)-c*(h+b*g)+c*b*estimate-g = c*b*(estimate-g) := by ring

theorem decrease (b c e : ℝ) (hg : |c*b| < 1) (hne : e ≠ 0) :
    |c*b*e| < |e| := by
  rw [abs_mul]
  simpa using mul_lt_mul_of_pos_right hg (abs_pos.mpr hne)

theorem indistinguishable (b c h g d : ℝ) (hs : c*b = 1) :
    (h-b*d)+b*(g+d) = h+b*g ∧ (g+d)+c*(h-b*d) = g+c*h := by
  constructor
  · ring
  · calc
      _ = g+c*h + (1-c*b)*d := by ring
      _ = _ := by rw [hs]; ring

end FluidMath.Feedback
