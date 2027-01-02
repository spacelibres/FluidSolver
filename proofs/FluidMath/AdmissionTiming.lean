module
public import FluidMath.Chain
import Mathlib.Tactic.Linarith

@[expose] public section
namespace FluidMath.AdmissionTiming

/-- A strict five-percent test on two positive durations needs no rounded ratios. -/
theorem strict (a b : ℝ) (ha : 0 < a) :
    21 / 20 < b / a ↔ 21*a < 20*b := by
  rw [lt_div_iff₀ ha]
  constructor <;> intro h <;> linarith

/-- Allow for different costs outside the solve region in both processes. -/
theorem with_costs (a b u v : ℝ) (ha : 0 < a+u) :
    21 / 20 < (b+v)/(a+u) ↔ 21*u-20*v < 20*b-21*a := by
  rw [strict _ _ ha]
  constructor <;> intro h <;> linarith

/-- Even identical query code can dilute a strict advantage in preparation. -/
theorem shared_queries (a b k q : ℝ) (ha : 0 < a+k*q) :
    21 / 20 < (b+k*q)/(a+k*q) ↔ k*q < 20*b-21*a := by
  rw [with_costs _ _ _ _ ha]
  constructor <;> intro h <;> linarith

end FluidMath.AdmissionTiming
