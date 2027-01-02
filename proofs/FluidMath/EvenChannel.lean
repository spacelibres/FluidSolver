module
public import FluidMath.Longitudinal
import Mathlib.Tactic.Ring
import Mathlib.Tactic.Linarith

@[expose] public section
namespace FluidMath.EvenChannel

/-- Opposite background and advection cancel, an invariant signal remains. -/
theorem isolate (b adv signal : ℝ) :
    ((b + adv + signal) + (-b - adv + signal)) / 2 = signal := by ring

/-- Half-period filtering erases a sought component if its parity matches the background. -/
theorem lost (b signal : ℝ) :
    ((b + signal) + (-b - signal)) / 2 = 0 := by ring

/-- The mean carries both input errors. -/
theorem perturbed (b adv signal e f : ℝ) :
    ((b + adv + signal + e) + (-b - adv + signal + f)) / 2 - signal =
      (e + f) / 2 := by ring

/-- Inverting a known positive viscous factor preserves relative error as a scalar ratio. -/
theorem transfer (mu u e : ℝ) (h : 0 < mu) :
    mu * ((mu * u + e) / mu - u) = e := by
  rw [mul_sub, mul_div_cancel₀ _ (ne_of_gt h)]
  ring

/-- Signal plus noise and noise alone have a strict separation given a two-sided gap. -/
theorem gap (signal bound noise : ℝ) (h : 2 * bound < |signal|)
    (hn : |noise| ≤ bound) : bound < |signal + noise| := by
  have hh := Attribution.floor (fun x : ℝ => |x|) abs_add_le abs_neg signal noise
  linarith

end FluidMath.EvenChannel
