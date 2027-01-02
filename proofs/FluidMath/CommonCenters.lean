module
public import FluidMath.PressureSampling
import Mathlib.Tactic.Linarith

@[expose] public section
namespace FluidMath.CommonCenters
variable {K : Type*} [Field K] [LinearOrder K] [IsStrictOrderedRing K]

/-- Grid size 2(2m+1), coordinate (2i+1)/4, index i(2m+1)+m. -/
theorem location (m i : ℕ) :
    2*(2*(i*(2*m+1)+m)+1) = (2*m+1)*(2*i+1)*2 := by ring

/-- x and y are arbitrary field values. a and b are their local readings. -/
theorem coverage {x y a b A R : K}
    (hx : x-a ≤ R) (hy : b-y ≤ R) (hab : a-b ≤ 2*A) :
    x-y ≤ 2*(A+R) := by linarith

/-- A large range with almost equal readings forces a large missed deviation. -/
theorem missed {x y a b A R : K}
    (hx : x-a ≤ R) (hy : b-y ≤ R) (hab : a-b ≤ 2*A) :
    (x-y)/2-A ≤ R := by
  have h := coverage hx hy hab
  linarith

/-- A pointwise perturbation transports a one-sided bound on a difference. -/
theorem transport {x y u v d e M : K}
    (h : x-y ≤ M) (hx : u-x ≤ d) (hy : y-v ≤ e) :
    u-v ≤ M+(d+e) := by linarith

/-- Use transport in each direction; for the half-range apply it at both ends. -/
theorem range_transport {x y a b M D : K}
    (h : x-y ≤ 2*M) (hx : a-x ≤ D) (hy : y-b ≤ D) :
    (a-b)/2 ≤ M+D := by
  have ht := transport h hx hy
  linarith

/-- Apply twice, swapping the two step sizes for the reverse inequality. -/
theorem trend {x y u v d e f : K}
    (h : u-x ≤ e+f) (k : y-v ≤ d+e) :
    (u-v)-(x-y) ≤ d+2*e+f := by linarith

end FluidMath.CommonCenters
