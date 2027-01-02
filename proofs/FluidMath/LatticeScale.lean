module

public import Mathlib.Algebra.Order.Ring.Abs

@[expose] public section
namespace FluidMath

/-- The ratio n/m lies within half a printed unit of k. Both endpoints count. -/
def matchesPrint (n m k : Nat) : Prop :=
  0 < m ∧ 2 * n ≤ (2 * k + 1) * m ∧ (2 * k) * m ≤ 2 * n + m

theorem matchesPrint_iff (n m k : Nat) :
    matchesPrint n m k ↔
      0 < m ∧ 2 * n ≤ 2 * (k * m) + m ∧ 2 * (k * m) ≤ 2 * n + m := by
  simp only [matchesPrint, Nat.add_mul, Nat.one_mul, Nat.mul_assoc]

/-- Pressure drop and gradient expressed in units of 10⁻¹¹. -/
theorem sandstone_intervals (m : Nat) : matchesPrint 50000000 m 393701 ↔ m = 127 := by
  unfold matchesPrint
  omega

theorem sandstone_not_nodes : ¬ matchesPrint 50000000 128 393701 := by
  rw [sandstone_intervals]
  decide

theorem sandstone_viscosity : matchesPrint 1000000 6 166667 := by
  unfold matchesPrint
  omega

end FluidMath
