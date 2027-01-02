module
public import FluidMath.Identification
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.Assembly

/-- Two conjugate products contribute equal real parts. -/
theorem conjugate (a b c s : ℝ) :
    (a*c - b*s) + (a*c - (-b)*(-s)) = 2*(a*c - b*s) := by ring

/-- Separate additions that each leave the background unchanged lose the pair. -/
theorem vanish (r : ℝ → ℝ) (x h : ℝ) (lost : r (x + h) = x) :
    r (r (x + h) + h) - x = 0 := by rw [lost, lost, sub_self]

/-- A combined addition retains a nonzero increment if its rounding error is small enough. -/
theorem visible (r : ℝ → ℝ) (x h : ℝ)
    (hsmall : |r (x + 2*h) - (x + 2*h)| < |2*h|) :
    r (x + 2*h) - x ≠ 0 := by
  intro he
  rw [sub_eq_zero.mp he, show x - (x + 2*h) = -(2*h) by ring, abs_neg] at hsmall
  exact (lt_irrefl _ hsmall)

/-- A bound on the total error must also account for the coefficient estimate. -/
theorem error (r : ℝ → ℝ) (x estimate target : ℝ) :
    |r (x + estimate) - x - target| ≤
      |r (x + estimate) - (x + estimate)| + |estimate - target| := by
  rw [show r (x + estimate) - x - target =
    (r (x + estimate) - (x + estimate)) + (estimate - target) by ring]
  exact abs_add_le _ _

end FluidMath.Assembly
