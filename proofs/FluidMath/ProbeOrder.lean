module
public import FluidMath.ResponseSelection
import Mathlib.Tactic.FieldSimp
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.ProbeOrder
variable {K : Type*} [Field K]

/-- With zero cross terms, the observed ratio is a mixture of isolated readings. -/
theorem mix (a b x y u v : K) (h : u = a*x) (k : v = b*y) :
    (u+v)/(x+y) = (a*x+b*y)/(x+y) := by rw [h,k]

/-- A mixed reading may coincide with the fingerprint of a third component. -/
theorem ambiguity (a b x : K) (h : x+x ≠ 0) :
    (a*x + b*x)/(x+x)*(1+1) = a+b := by
  rw [div_mul_eq_mul_div]
  apply (div_eq_iff h).mpr
  ring

/-- A missed visible component forces a nonzero residual. -/
theorem keep_searching {V : Type*} [AddCommGroup V] [Module K V]
    (r : V →ₗ[K] K) (v w u : V) (a : K) (h : r w = 0) (hv : r v ≠ 0)
    (hu : r u = 0) (ha : a ≠ 0) : a • v + w - u ≠ 0 := by
  exact sub_ne_zero.mpr (ResponseSelection.missing r v w u a h hv hu ha)

theorem single_left (a x : K) (h : x ≠ 0) : a*x/x = a := mul_div_cancel_right₀ _ h

theorem even_only (p f : K) (h : (2:K) ≠ 0) :
    ((p+f)+(p-f))/2 = p := by
  apply (div_eq_iff h).mpr
  ring

end FluidMath.ProbeOrder
