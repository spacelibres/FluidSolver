module
public import FluidMath.CommonCenters
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.FieldSimp

@[expose] public section
namespace FluidMath.PressureProbe
variable {K : Type*} [Field K]

/-- Three unordered pairs of cross derivatives in a zero-diagonal velocity field. -/
theorem pair_balance (a b c d e f x y z k : K) :
    (a*k*y)*(c*k*x) + (b*k*z)*(e*k*x) +
    (c*k*x)*(a*k*y) + (d*k*z)*(f*k*y) +
    (e*k*x)*(b*k*z) + (f*k*y)*(d*k*z)
    - 2*k^2*(a*c*x*y + b*e*x*z + d*f*y*z) = 0 := by ring

/-- s and c denote the sine and cosine at the half-step.  The first
    product uses the four-face average and the central velocity derivative.
    The second is the pressure difference across that face. -/
theorem discrete_pair (a b u v c s n w : K) :
    -(a * u * c) * (b * v * (2*s*c) * n)
    - n * (a*b*c^2*v*((w-u*s)-(w+u*s))) = 0 := by ring

theorem potential_factor (a q s n : K) (hs : s ≠ 0) :
    (q/s)*(2*n*s*a) = 2*n*q*a := by field_simp

/-- When the force and pressure change by compatible differences, the
    corrected acceleration on the face is invariant. -/
theorem cancel (r n x y a b : K) :
    r+n*(b-a)-n*((y+b)-(x+a)) = r-n*(y-x) := by ring

/-- A pressure error that is unchanged by the perturbation can be arbitrarily large. -/
theorem hidden_bias (p delta err : K) :
    (p+delta+err)-(p+err) = delta := by ring

variable [LinearOrder K] [IsStrictOrderedRing K]

/-- Combining a full-field base check with an increment check controls the
    perturbed reading. Use with both signs, then take pointwise maxima. -/
theorem combined {p r x y d e f : K}
    (hb : p-x ≤ e) (hi : (r-p)-y ≤ f) (h : e+f ≤ d) :
    r-(x+y) ≤ d := by
  have aux := FluidMath.CommonCenters.transport hi (show (r-x)-(r-p) ≤ e by linarith) (show y-y ≤ 0 by linarith)
  linarith only [aux, h]
end FluidMath.PressureProbe
