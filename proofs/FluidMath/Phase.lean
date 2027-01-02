module
public import FluidMath.Axis
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.Phase
variable {K : Type*} [Field K]

/-- Real and imaginary channels both satisfy the same scalar identity. -/
theorem transverse (a b c x y z t : K)
    (h : (a*a+b*b+c*c)*t = a*x+b*y+c*z) :
    a*(x-a*t)+b*(y-b*t)+c*(z-c*t) = 0 := by
  calc
    _ = (a*x+b*y+c*z) - (a*a+b*b+c*c)*t := by ring
    _ = 0 := by rw [h, sub_self]

theorem coefficient (a b c x y z : K) (h : a*a+b*b+c*c ≠ 0) :
    let t := (a*x+b*y+c*z) / (a*a+b*b+c*c)
    a*(x-a*t)+b*(y-b*t)+c*(z-c*t) = 0 := by
  apply transverse
  rw [mul_comm, div_mul_cancel₀ _ h]

theorem unique (k f s t : K) (hk : k ≠ 0) (hs : k*s=f) (ht : k*t=f) :
    s=t := mul_left_cancel₀ hk (hs.trans ht.symm)

/-- A pure pressure response cannot remove a nonzero transverse component. -/
theorem obstruction (a b x y : K) (h : a*y-b*x ≠ 0) :
    ¬ ∃ t : K, x=a*t ∧ y=b*t := by
  rintro ⟨t,hx,hy⟩
  apply h
  rw [hx,hy]
  ring

theorem balance (visc u f grad adv d : K)
    (h : visc*u + grad = f) (hd : adv+d = 0) :
    visc*u + adv + (grad+d) = f := by
  calc
    _ = (visc*u + grad) + (adv+d) := by ring
    _ = f := by rw [h, hd, add_zero]

/-- Face derivative measured at angle a, then shifted to the central angle. -/
theorem center (a q h : ℝ) :
    h*Real.cos a*Real.cos q + h*Real.sin a*Real.sin q =
      h*Real.cos (a-q) := by
  rw [Real.cos_sub]
  ring

theorem quarter (a d : ℝ) :
    2*Real.cos a - Real.cos (a+d) - Real.cos (a-d) =
    (2-2*Real.cos d)*Real.cos a := by
  simpa using Axis.response a d 1

end FluidMath.Phase
