module
public import FluidMath.ScaleWitness
import Mathlib.Tactic.FieldSimp
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.ScaleRecovery
variable {K : Type*} [Field K]

theorem next_bend (a b u v : K) :
    a^2*u+b^2*v = (a+b)*(a*u+b*v) - a*b*(u+v) := by ring

theorem invert (x y z s t w A B : K)
    (first : z=A*y-B*x) (second : w=A*t-B*s) (h : x*t-s*y ≠ 0) :
    (x*w-s*z)/(x*t-s*y) = A ∧ (y*w-t*z)/(x*t-s*y) = B := by
  rw [first, second]
  constructor <;> apply (div_eq_iff h).mpr <;> ring

/-- The same two shapes that refute one scale suffice to identify the sum and product. -/
theorem recover (u v s t a b : K) (h : u*t-v*s ≠ 0) (hab : a ≠ b) :
    let x := u+v
    let y := a*u+b*v
    let r := s+t
    let k := a*s+b*t
    let z := a^2*u+b^2*v
    let w := a^2*s+b^2*t
    (x*w-r*z)/(x*k-r*y) = a+b ∧ (y*w-k*z)/(x*k-r*y) = a*b := by
  dsimp only
  apply invert _ _ _ _ _ _ _ _ (next_bend a b u v) (next_bend a b s t)
  rw [ScaleWitness.overlap]
  exact mul_ne_zero (sub_ne_zero.mpr (Ne.symm hab)) h

theorem separate (u v a b : K) (h : b-a ≠ 0) :
    (b*(u+v)-(a*u+b*v))/(b-a) = u := by
  apply (div_eq_iff h).mpr
  ring

theorem third_mode (a b c w : K) (ha : c ≠ a) (hb : c ≠ b) (hw : w ≠ 0) :
    c^2*w-((a+b)*(c*w)-a*b*w) ≠ 0 := by
  have e : c^2*w-((a+b)*(c*w)-a*b*w) = (c-a)*(c-b)*w := by ring
  rw [e]
  exact mul_ne_zero (mul_ne_zero (sub_ne_zero.mpr ha) (sub_ne_zero.mpr hb)) hw

theorem own_once (p x y z : K) : (p-x)+(x-y)+(y-z) = p-z := by ring
end FluidMath.ScaleRecovery
