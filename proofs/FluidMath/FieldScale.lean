module

public import FluidMath.Enclosure
public import FluidMath.Pressure
public import Mathlib.Algebra.Field.Basic

@[expose] public section

namespace FluidMath

/-- 若未舍入的两个距离值相差至多 h，则存值之差受 h 与端点误差控制。 -/
theorem stored_distance_jump {α : Type*} [CommRing α] [LinearOrder α]
    [IsStrictOrderedRing α] {x y a b r s h : α}
    (hx : |x - a| ≤ r) (hy : |y - b| ≤ s) (hab : |a - b| ≤ h) :
    |x - y| ≤ h + (r + s) := by
  calc
    |x - y| = |(a - b) + ((x - y) - (a - b))| := by rw [add_sub_cancel]
    _ ≤ |a - b| + |(x - y) - (a - b)| := abs_add_le _ _
    _ ≤ h + (r + s) := add_le_add hab (enclosure_sub hx hy)

/-- 单项动量诊断不能区分压力共同偏移，也不能区分同一 a/h 的不同尺度。 -/
theorem momentum_same_scale {α : Type*} [Field α]
    (c p q offset w v a a' h h' : α)
    (hh : h ≠ 0) (hh' : h' ≠ 0) (ratio : a * h' = a' * h) :
    c + w * pressureDifference (p + offset) (q + offset) - (a / h) * v =
    c + w * pressureDifference p q - (a' / h') * v := by
  rw [pressureDifference_add_right, (div_eq_div_iff hh hh').mpr ratio]

/-- 逐分量分解。均值条件写作离均差之和为零，不涉及除法或非空前提。 -/
theorem block_energy {α : Type*} [CommRing α] (l : List α) (m : α)
    (h : (l.map fun x => x - m).sum = 0) :
    (l.map fun x => x^2).sum = (l.map fun x => (x - m)^2).sum +
      (l.map fun _ => m^2).sum := by
  have aux (xs : List α) :
      (xs.map fun x => x^2).sum = (xs.map fun x => (x - m)^2).sum +
        (xs.map fun _ => m^2).sum + 2 * m * (xs.map fun x => x - m).sum := by
    induction xs with
    | nil => simp
    | cons x xs ih =>
      simp only [List.map_cons, List.sum_cons]
      rw [ih]
      grind
  rw [aux, h, mul_zero, add_zero]

end FluidMath
