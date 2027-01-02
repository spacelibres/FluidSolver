module
public import FluidMath.Feedback
import Mathlib.Tactic.FieldSimp

@[expose] public section
namespace FluidMath.PhysicalScale

/-- E is the solver's reference viscosity and V is the velocity unit. -/
theorem viscosity (L V E : ℝ) (hL : L ≠ 0) (hV : V ≠ 0) :
    (E*L*V)/(L*V) = E := by field_simp

/-- Componentwise balance given the coordinate chain factors. -/
theorem force (L V E advection pressure diffusion : ℝ)
    (hL : L ≠ 0) (hV : V ≠ 0) :
    (V*(V/L)*advection + (V^2/L)*pressure -
      (E*L*V)*(V/L^2)*diffusion) * L/V^2 =
      advection + pressure - E*diffusion := by field_simp

theorem ratio (L V E A : ℝ) (hL : L ≠ 0) (hV : V ≠ 0) (hE : E ≠ 0) :
    A*L/(E*L*V) = (A/V)/E := by field_simp

theorem similarity (L V E A : ℝ) (hL : L ≠ 0) (hV : V ≠ 0) (hE : E ≠ 0) :
    (A*V)*L/(E*L*V) = A/E := by field_simp

theorem response (L V E k H : ℝ)
    (hL : L ≠ 0) (hV : V ≠ 0) (hE : E ≠ 0) (hk : k ≠ 0) :
    (H / ((E*L*V)*(k/L))) / V = (H / V^2) / (E*k) := by field_simp

end FluidMath.PhysicalScale
