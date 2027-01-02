module
public import Mathlib.Algebra.Field.Basic
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.ScaleWitness
variable {K : Type*} [Field K]

/-- For a directional second difference T, take x = T p and y = T² p. -/
theorem consistent (x z a : K) :
    x * (a*z) - z * (a*x) = 0 := by ring

theorem incompatible (x z a b : K) (hx : x ≠ 0) (hz : z ≠ 0) (hab : a ≠ b) :
    x * (b*z) - z * (a*x) ≠ 0 := by
  have e : x * (b*z) - z * (a*x) = (b-a)*x*z := by ring
  rw [e]
  exact mul_ne_zero (mul_ne_zero (sub_ne_zero.mpr (Ne.symm hab)) hx) hz

/-- A witness at any two positions rules out a shared scalar. -/
theorem no_scalar (x y z t : K) (h : x*t-z*y ≠ 0) :
    ¬ ∃ a : K, y = a*x ∧ t = a*z := by
  rintro ⟨a, rfl, rfl⟩
  exact h (consistent x z a)

/-- Even when two signals overlap, independent spatial shapes leave a defect. -/
theorem overlap (u v s t a b : K) :
    (u+v)*(a*s+b*t)-(s+t)*(a*u+b*v) = (b-a)*(u*t-v*s) := by ring

theorem mixed_refusal (u v s t a b : K) (h : u*t-v*s ≠ 0) (hab : a ≠ b) :
    ¬ ∃ c : K, a*u+b*v = c*(u+v) ∧ a*s+b*t = c*(s+t) := by
  apply no_scalar
  rw [overlap]
  exact mul_ne_zero (sub_ne_zero.mpr (Ne.symm hab)) h
end FluidMath.ScaleWitness
