module
public import FluidMath.Phase
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.Repair
variable {K : Type*} [Field K]

/-- Applying the same viscosity factor to all three components preserves zero divergence. -/
theorem projected (a b c x y z t d : K)
    (h : (a*a+b*b+c*c)*t = a*x+b*y+c*z) :
    a*((x-a*t)*d)+b*((y-b*t)*d)+c*((z-c*t)*d) = 0 := by
  calc
    _ = (a*(x-a*t)+b*(y-b*t)+c*(z-c*t))*d := by ring
    _ = 0 := by rw [Phase.transverse a b c x y z t h, zero_mul]

/-- A new prediction exactly balances the previous transverse forcing. -/
theorem update (d base adv : K) (hd : d ≠ 0) :
    d*((base-adv/d)-base)+adv = 0 := by
  calc
    _ = adv - (adv/d)*d := by ring
    _ = 0 := by rw [div_mul_cancel₀ _ hd, sub_self]

theorem remainder (d base adv next : K) (hd : d ≠ 0) :
    d*((base-adv/d)-base)+next = next-adv := by
  calc
    _ = (d*((base-adv/d)-base)+adv)+(next-adv) := by ring
    _ = next-adv := by rw [update d base adv hd, zero_add]

theorem hidden (d u adv : K) (hd : d ≠ 0) (ha : adv ≠ 0)
    (h : d*u+adv = 0) : u ≠ 0 ∧ u = -adv/d := by
  constructor
  · intro hu
    rw [hu, mul_zero, zero_add] at h
    exact ha h
  · apply Phase.unique d (-adv) u (-adv/d) hd
    · exact eq_neg_of_add_eq_zero_left h
    · rw [mul_comm, div_mul_cancel₀ _ hd]

/-- A conditional error estimate. No such stability constant is inferred from a trace. -/
theorem stable (d g err res : ℝ) (gap : g < d)
    (h : d*err ≤ res+g*err) : err ≤ res/(d-g) := by
  apply (le_div_iff₀ (sub_pos.mpr gap)).2
  linarith

theorem measured (d g u v a b : ℝ) (hd : 0 < d) (gap : g < d)
    (lip : |a-b| ≤ g*|u-v|) :
    |u-v| ≤ |d*(u-v)+(a-b)|/(d-g) := by
  apply stable d g _ _ gap
  have h := abs_add_le (d*(u-v)+(a-b)) (-(a-b))
  rw [add_neg_cancel_right, abs_neg, abs_mul, abs_of_pos hd] at h
  exact le_trans h (add_le_add_right lip _)

theorem bound_fails_without_gap (d x : ℝ) (hx : 0 < x) :
    d*x + (-d*x) = 0 ∧ 0 < |x-0| := by
  constructor
  · ring
  · rw [sub_zero, abs_of_pos hx]
    exact hx
end FluidMath.Repair
