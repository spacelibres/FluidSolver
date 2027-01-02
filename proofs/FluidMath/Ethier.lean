module

public import Mathlib.Algebra.Order.Ring.Abs

@[expose] public section
namespace FluidMath

variable {α : Type*} [CommRing α]

/-- a,b,c 是含时间因子的三个正弦项，d,e,f 是对应余弦项。
    速度为 (a+f,b+d,c+e)。下式使用已求出的空间导数。 -/
theorem ethier_gradient (a b c d e f : α) :
    (a-c)+(b-a)+(c-b) = 0 ∧
    (f+e)-(e-a) = a+f ∧
    (d+f)-(f-b) = b+d ∧
    (e+d)-(d-c) = c+e := by
  grind

/-- 由两个旋度分量抵消一个方向的对流及压强项。 -/
theorem beltrami_balance (u v w ux uy uz vx wx px ut lap ν : α)
    (cy : uz-wx = v) (cz : vx-uy = w)
    (pressure : px = -(u*ux+v*vx+w*wx))
    (decay : ut = -ν*u) (diffusion : lap = -u) :
    ut+(u*ux+v*uy+w*uz)+px-ν*lap = 0 := by
  grind

/-- 两个独立的压力读数在二倍量上相等。 -/
theorem ethier_energy (a b c d e f : α) :
    (a+f)^2+(b+d)^2+(c+e)^2 =
    (a^2+d^2)+(b^2+e^2)+(c^2+f^2)+2*(c*e+f*a+b*d) := by
  grind

/-- 循环使用同一个分量定理，允许逐向检查拉普拉斯、时间导数与压力梯度。 -/
theorem ethier_momentum (a b c d e f ν px py pz tx ty tz lx ly lz : α)
    (hx : px = -((a+f)*(a-c)+(b+d)*(e+d)+(c+e)*(f-b)))
    (hy : py = -((b+d)*(b-a)+(c+e)*(f+e)+(a+f)*(d-c)))
    (hz : pz = -((c+e)*(c-b)+(a+f)*(d+f)+(b+d)*(e-a)))
    (dt : tx = -ν*(a+f) ∧ ty = -ν*(b+d) ∧ tz = -ν*(c+e))
    (lap : lx = -(a+f) ∧ ly = -(b+d) ∧ lz = -(c+e)) :
    tx+((a+f)*(a-c)+(b+d)*(d-c)+(c+e)*(d+f))+px-ν*lx = 0 ∧
    ty+((b+d)*(b-a)+(c+e)*(e-a)+(a+f)*(e+d))+py-ν*ly = 0 ∧
    tz+((c+e)*(c-b)+(a+f)*(f-b)+(b+d)*(f+e))+pz-ν*lz = 0 := by
  obtain ⟨_, cx, cy, cz⟩ := ethier_gradient a b c d e f
  exact ⟨beltrami_balance _ _ _ _ _ _ _ _ _ _ _ _ cy cz hx dt.1 lap.1,
         beltrami_balance _ _ _ _ _ _ _ _ _ _ _ _ cz cx hy dt.2.1 lap.2.1,
         beltrami_balance _ _ _ _ _ _ _ _ _ _ _ _ cx cy hz dt.2.2 lap.2.2⟩

end FluidMath
