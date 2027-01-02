module
public import FluidMath.Assembly
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.Multipeak

/-- An unforced position can be visible before its transported contribution is removed. -/
theorem apparent (c x : ℝ) (hc : c ≠ 0) (hx : x ≠ 0) :
    c*x ≠ 0 ∧ c*x - c*x = 0 := ⟨mul_ne_zero hc hx, sub_self _⟩

/-- A real contribution can also be hidden by the transport term. -/
theorem masked (a b : ℝ) (h : a + b = 0) (hb : b ≠ 0) :
    a ≠ 0 ∧ (a + b) - b = a := by
  constructor
  · intro hz
    rw [hz, zero_add] at h
    exact hb h
  · ring

/-- One scalar part of a coupled correction with measurement error. -/
theorem correct (x y c guess noise : ℝ) :
    ((x + c*y + noise) - c*guess) - x = noise + c*(y-guess) := by ring

/-- Conditional error envelope for repeated simultaneous corrections. -/
theorem envelope (e : ℕ → ℝ) (q b : ℝ) (hq : 0 ≤ q)
    (step : ∀ n, e (n+1) ≤ b + q * e n) (cap : ℝ)
    (gap : b + q*cap ≤ cap) (n : ℕ) :
    e n - cap ≤ q^n * (e 0 - cap) := by
  induction n with
  | zero => simp
  | succ n ih =>
    rw [pow_succ', mul_assoc]
    have h := mul_le_mul_of_nonneg_left ih hq
    linarith [step n]

/-- An active peak survives a threshold despite bounded contamination. -/
theorem resolved (a residual t : ℝ) (ha : 2*t < |a|) (hr : |residual| ≤ t) :
    t < |a + residual| := EvenChannel.gap a t residual ha hr

end FluidMath.Multipeak
