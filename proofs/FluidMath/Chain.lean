module
public import FluidMath.PhysicalRounding
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.Ring
import Mathlib.Tactic.NormNum

@[expose] public section
namespace FluidMath.Chain

/-- Two intermediate harmonics disappear from the applied force. -/
theorem hidden (s c e d : ℝ) (he : (2+s^2/20)*e = -s*c)
    (hd : d = s*e/10) :
    2*e + s*(c+d/2) = 0 ∧ 5*d - s*e/2 = 0 := by
  subst d
  constructor
  · linarith
  · ring

theorem present (s c e d : ℝ) (he : (2+s^2/20)*e = -s*c)
    (hd : d = s*e/10) (hs : s ≠ 0) (hc : c ≠ 0) :
    e ≠ 0 ∧ d ≠ 0 := by
  have nz : e ≠ 0 := by
    intro h
    rw [h, mul_zero] at he
    exact mul_ne_zero (neg_ne_zero.mpr hs) hc he.symm
  exact ⟨nz, hd.symm ▸ div_ne_zero (mul_ne_zero hs nz) (by norm_num)⟩

/-- The half-peak rule cannot select a small missing term in the first batch. -/
theorem separated (s d peak : ℝ) (h : 2 * d * s < peak) :
    ¬ (peak / 2 ≤ d * s) := by linarith

end FluidMath.Chain
