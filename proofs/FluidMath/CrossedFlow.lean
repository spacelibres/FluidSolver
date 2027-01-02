module
public import Mathlib.Algebra.Field.Basic
public import Mathlib.Algebra.CharZero.Defs
import Mathlib.Tactic.FieldSimp
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.CrossedFlow
variable {K : Type*} [Field K]

/-- The advective and pressure contributions cancel pointwise in each component.
    x, y are sine values, a, b the corresponding cosines. -/
theorem cancellation (A B C k x y a b : K) :
    (B*a)*(-k*A*y) + k*A*B*a*y = 0 ∧
    (A*b)*(-k*B*x) + k*A*B*x*b = 0 ∧
    (A*b)*(-k*C*B*a) + (B*a)*(k*C*A*b) = 0 := by
  constructor
  · ring
  constructor <;> ring

/-- The constant and linear terms of a response can be eliminated by sign reversal. -/
theorem even_response [CharZero K] (p l q : K) :
    ((p+l+q)+(p-l+q))/2-p = q := by ring

/-- Three early velocity states matching this model do not control its spatial bias. -/
theorem temporal_limit (u g r : K) (h : 1-r ≠ 0) :
    ((1-r)*g*u)/(1-r) = g*u := by field_simp

theorem biased_limit (u g r : K) (h : 1-r ≠ 0) (hu : u ≠ 0) (hg : g ≠ 1) :
    ((1-r)*g*u)/(1-r) ≠ u := by
  rw [temporal_limit u g r h]
  intro he
  exact hg (mul_right_cancel₀ hu (he.trans (one_mul u).symm))

theorem recovered_pressure [CharZero K] (p l q b : K) (hb : b ≠ 0) :
    (((p+l+b^2*q)+(p-l+b^2*q))/2-p)/b^2 = q := by
  rw [even_response]
  field_simp

/-- A calibration factor shared across two modes leaves an explicit defect. -/
theorem wrong_scale (p a b : K) (hp : p ≠ 0) (hb : b ≠ 0) (hne : a ≠ b) :
    (a*p)/b ≠ p := by
  intro h
  have he := (div_eq_iff hb).mp h
  exact hne (mul_right_cancel₀ hp (he.trans (mul_comm p b)))

end FluidMath.CrossedFlow
