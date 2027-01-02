module
public import FluidMath.EvenChannel
import Mathlib.Tactic.Linarith

@[expose] public section
namespace FluidMath.Identification

/-- A dominant scalar projection survives a bounded perturbation and separated rivals. -/
theorem select (s e b rival : ℝ) (h : 2 * b < |s|) (he : |e| ≤ b)
    (hr : |rival| ≤ b) : |rival| < |s + e| :=
  lt_of_le_of_lt hr (EvenChannel.gap s b e h he)

/-- A stronger margin suffices for the 35% runner-up rule. -/
theorem separated (s e b rival : ℝ) (h : 27 * b ≤ 7 * |s|)
    (he : |e| ≤ b) (hr : |rival| ≤ b) :
    20 * |rival| ≤ 7 * |s + e| := by
  have h1 := Attribution.floor (fun x : ℝ => |x|) abs_add_le abs_neg s e
  linarith

/-- Staying in one bin requires a margin to both edges. -/
theorem inside (x e center radius : ℝ)
    (h : |x - center| + |e| < radius) : |x + e - center| < radius := by
  rw [show x + e - center = x - center + e by ring]
  exact lt_of_le_of_lt (abs_add_le _ _) h

/-- The same bin also hides a true change in the strong term. -/
theorem hidden (x y center : ℝ) :
    |(center - center) - (y - x)| = |y - x| := by rw [sub_self, zero_sub, abs_neg]

/-- Anti-invariant transport and background do not bias an invariant viscous signal. -/
theorem recover (b a mu u : ℝ) (hm : 0 < mu) :
    ((b + a + mu*u) + (-b - a + mu*u)) / 2 / mu = u := by
  rw [EvenChannel.isolate, mul_div_cancel_left₀ _ (ne_of_gt hm)]

end FluidMath.Identification
