module
public import FluidMath.Increment
public import Mathlib.Analysis.Complex.Trigonometric
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.Axis

/-- q is half the signed phase step. The edge spans phases a-q to a+q. -/
theorem edge (h a q : ℝ) (hq : q ≠ 0) :
    h * Real.sin (a+q) - h * Real.sin (a-q) =
    (2*q*h*Real.cos a) * (Real.sin q / q) := by
  rw [Real.sin_add, Real.sin_sub]
  calc
    _ = (2*h*Real.cos a) * (Real.sin q / q * q) := by
      rw [div_mul_cancel₀ _ hq]
      ring
    _ = _ := by ring

theorem reverse (q : ℝ) :
    Real.sin (-q) / (-q) = Real.sin q / q := by
  rw [Real.sin_neg, neg_div_neg_eq]

/-- Response of a face signal under the centered shape measurement. -/
theorem response (a d h : ℝ) :
    2*(h*Real.cos a) - h*Real.cos (a+d) - h*Real.cos (a-d) =
      (2-2*Real.cos d)*(h*Real.cos a) := by
  rw [Real.cos_add, Real.cos_sub]
  ring

variable {K : Type*} [Field K]

theorem separate (x y r s : K) (h : r ≠ s) :
    ((r*x+s*y) - s*(x+y))/(r-s) = x := by
  apply (div_eq_iff (sub_ne_zero.mpr h)).2
  ring

theorem exact_loop (a b c d u v w z : K)
    (hu : u = b-a) (hv : v = d-b) (hw : w = d-c) (hz : z = c-a) :
    u+v-w-z = 0 := by
  rw [hu, hv, hw, hz]
  exact Increment.square a b c d

/-- Unequal directional multipliers need not preserve circulation. -/
theorem distorted (a b c d r s : K) :
    r*(b-a)+s*(d-b)-r*(d-c)-s*(c-a) = (s-r)*(a+d-b-c) := by ring

theorem obstruction (a b c d r s : K) (h : s ≠ r) (k : a+d-b-c ≠ 0) :
    r*(b-a)+s*(d-b)-r*(d-c)-s*(c-a) ≠ 0 := by
  rw [distorted]
  exact mul_ne_zero (sub_ne_zero.mpr h) k

end FluidMath.Axis
