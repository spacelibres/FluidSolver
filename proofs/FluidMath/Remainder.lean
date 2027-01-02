module
public import FluidMath.Precision
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.Remainder

/-- The two residuals recover the part not in the chosen high coordinate. -/
theorem split (a b s t : ℝ) :
    s + ((a - (s-t)) + (b-t)) = a+b := by ring

/-- Low-order terms must also be scaled. -/
theorem transport (h l k p : ℝ) :
    p + ((h*k - p) + l*k) = (h+l)*k := by ring

/-- Subtraction before and after retaining low parts differs by their change. -/
theorem difference (a b x y : ℝ) :
    (b+y)-(a+x)-(b-a) = y-x := by ring

/-- Distinct read and assembly errors can cancel. -/
theorem stages (a b wa wb r s k : ℝ) :
    ((b+wb)*k+s)-((a+wa)*k+r)-(b-a)*k = (wb-wa)*k+(s-r) := by ring

theorem identical_high (a x y : ℝ) (hne : y ≠ x) :
    (a+y)-(a+x) ≠ a-a := by
  rw [show a+y-(a+x) = y-x by ring, sub_self]
  exact sub_ne_zero.mpr hne

end FluidMath.Remainder
