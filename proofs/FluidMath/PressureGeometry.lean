module
public import FluidMath.PressureProbe
import Mathlib.Tactic.FieldSimp

@[expose] public section
namespace FluidMath.PressureGeometry
variable {K : Type*} [Field K]

/-- Compatible parts cancel exactly. Retain the directional excess. -/
theorem excess (r n x y a b g G : K) :
    r + g*n*(b-a) - n*((y+G*b)-(x+G*a)) =
    r - n*(y-x) + (g-G)*n*(b-a) := by
  calc
    _ = (r + (g-G)*n*(b-a)) + n*(G*b-G*a) - n*((y+G*b)-(x+G*a)) := by ring
    _ = _ := by rw [PressureProbe.cancel]; ring

/-- When two active directions have different factors a single multiplier
    cannot absorb them both. -/
theorem incompatible {a b g h : K} (ha : a ≠ 0) (hb : b ≠ 0) (hne : g ≠ h) :
    ¬ ∃ t : K, (g-t)*a=0 ∧ (h-t)*b=0 := by
  rintro ⟨t, hx, hy⟩
  have x := sub_eq_zero.mp ((mul_eq_zero.mp hx).resolve_right ha)
  have y := sub_eq_zero.mp ((mul_eq_zero.mp hy).resolve_right hb)
  exact hne (x.trans y.symm)

def mix (a b c x y z : K) : K := (a*x+b*y+c*z)/(a+b+c)

theorem balance (a b c x y z : K) (h : a+b+c ≠ 0) :
    a*(x-mix a b c x y z)+b*(y-mix a b c x y z)+c*(z-mix a b c x y z) = 0 := by
  unfold mix
  field_simp
  ring

theorem equal_directions (a b c x : K) (h : a+b+c ≠ 0) :
    mix a b c x x x = x := by
  unfold mix
  apply (div_eq_iff h).2
  ring

/-- The energy left after removing the shared component can be predicted
    using pairwise differences alone. -/
theorem spread (a b c x y z : K) (h : a+b+c ≠ 0) :
    (a+b+c)*(a*(x-mix a b c x y z)^2 + b*(y-mix a b c x y z)^2 +
    c*(z-mix a b c x y z)^2) =
    a*b*(x-y)^2 + a*c*(x-z)^2 + b*c*(y-z)^2 := by
  let t := mix a b c x y z
  have hb : a*(x-t)+b*(y-t)+c*(z-t)=0 := balance a b c x y z h
  calc
    _ = a*b*(x-y)^2 + a*c*(x-z)^2 + b*c*(y-z)^2 +
        (a*(x-t)+b*(y-t)+c*(z-t))^2 := by unfold t; ring
    _ = _ := by rw [hb]; ring
end FluidMath.PressureGeometry
