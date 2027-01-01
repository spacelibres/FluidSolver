module

public import Mathlib.Algebra.Group.Basic

@[expose] public section

namespace FluidMath

/-- 同一单位下，两个运动学压力值的有向差。 -/
def pressureDifference {α : Type*} [AddCommGroup α] (p q : α) : α := p - q

/-- 精确加法群中，共同平移保持压差。浮点舍入不在命题范围内。 -/
theorem pressureDifference_add_right {α : Type*} [AddCommGroup α] (p q c : α) :
    pressureDifference (p + c) (q + c) = pressureDifference p q := by
  unfold pressureDifference
  apply add_sub_add_right_eq_sub

end FluidMath
