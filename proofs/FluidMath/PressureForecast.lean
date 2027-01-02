module
public import FluidMath.PressureGeometry

@[expose] public section
namespace FluidMath.PressureForecast
variable {K : Type*} [Field K] [CharZero K]

omit [CharZero K] in
theorem cross_term (a b x y : K) :
    (a*x+b*y)^2 = a^2*x^2 + b^2*y^2 + 2*a*b*(x*y) := by ring

/-- Shared frequency and a phase difference with cosine -1/2. -/
theorem overlap (a b u : K) :
    a^2*u+b^2*u+2*a*b*(-u/2) = (a^2+b^2-a*b)*u := by ring

/-- Predict the scaled energy directly from pair differences. -/
theorem shared_spread (a b c x y z p q : K) (h : a+b+c ≠ 0) :
    let g := PressureGeometry.mix a b c x y z
    let u := (a+b+c)*(a*(x-g)^2 + b*(y-g)^2 + c*(z-g)^2)
    p^2*u+q^2*u+2*p*q*(-u/2) =
    (p^2+q^2-p*q)*(a*b*(x-y)^2+a*c*(x-z)^2+b*c*(y-z)^2) := by
  dsimp only
  rw [overlap, PressureGeometry.spread a b c x y z h]
end FluidMath.PressureForecast
