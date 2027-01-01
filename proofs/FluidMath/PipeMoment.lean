module

public import Mathlib.Algebra.Order.Ring.Abs

@[expose] public section

namespace FluidMath

/-- 三边中点的坐标平方均值与三角形二阶矩公式之差，消去分母 12。 -/
theorem pipe_midpoint_identity {α : Type*} [CommRing α] (a b c : α) :
    (a + b)^2 + (b + c)^2 + (c + a)^2 =
    a^2 + b^2 + c^2 + (a + b + c)^2 := by
  grind

/-- 三角形二阶矩与面心坐标平方的差，消去分母 36。 -/
theorem pipe_centroid_identity {α : Type*} [CommRing α] (a b c : α) :
    3 * (a^2 + b^2 + c^2 + (a + b + c)^2) - 4 * (a + b + c)^2 =
    (a - b)^2 + (b - c)^2 + (c - a)^2 := by
  grind

theorem pipe_centroid_nonneg {α : Type*} [CommRing α] [LinearOrder α]
    [IsStrictOrderedRing α] (a b c : α) :
    0 ≤ 3 * ((a + b)^2 + (b + c)^2 + (c + a)^2) - 4 * (a + b + c)^2 := by
  rw [pipe_midpoint_identity, pipe_centroid_identity]
  exact add_nonneg (add_nonneg (sq_nonneg _) (sq_nonneg _)) (sq_nonneg _)

end FluidMath
