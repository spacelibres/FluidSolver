module
public import FluidMath.PressureProbe
import Mathlib.Tactic.FieldSimp
import Mathlib.Tactic.LinearCombination

@[expose] public section
namespace FluidMath.SteadyReference
variable {K : Type*} [Field K] [CharZero K]

theorem gauge (x y z a b c : K)
    (hx : x^2+a^2=1) (hy : y^2+b^2=1) (hz : z^2+c^2=1) :
    (3-((z+b)^2+(x+c)^2+(y+a)^2))/2 = -(z*b+x*c+y*a) := by
  linear_combination -hx/2 - hy/2 - hz/2

omit [CharZero K] in
/-- One coordinate; cycle the indices for the other two. -/
theorem transport_pair (x y a c : K) :
    (x+c)*(-y)+(y+a)*c + (x*y-a*c) = 0 := by ring

omit [CharZero K] in
theorem invariant (nu k w u f : K) (h : k ≠ 0)
    (hf : f = nu*w^2*u) :
    f - nu*k^2*((w/k)^2*u) = 0 := by
  rw [hf]
  field_simp
  ring

omit [CharZero K] in
theorem trajectory (b : ℕ → K) (g d : K) (h : b 0=0)
    (step : ∀ j, b (j+1)=b j+d*(g-b j)) (j : ℕ) :
    b j = g*(1-(1-d)^j) := by
  induction j with
  | zero => simp [h]
  | succ j ih => rw [step, ih, pow_succ]; ring

omit [CharZero K] in
theorem nonzero_bias (u g : K) (hu : u ≠ 0) (hg : g ≠ 1) :
    g*u ≠ u := by
  intro heq
  exact hg (mul_right_cancel₀ hu (heq.trans (one_mul u).symm))

end FluidMath.SteadyReference
