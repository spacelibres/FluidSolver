module
public import FluidMath.SimulationClock

@[expose] public section
namespace FluidMath.Similarity
open SimulationClock
variable {K : Type*} [Field K] [LinearOrder K] [IsStrictOrderedRing K]

/-- Normalize the observed increment by the physical field scale
    and the measured time by the clock factor s. -/
theorem rate_test (d a h s t : K) (ha : 0 < a) (hh : 0 < h) (hs : 0 < s) :
    (d / a) / (s * h) ≤ t ↔ d / h ≤ t * (s * a) := by
  rw [scaled_cutoff _ _ _ (mul_pos hs hh), scaled_cutoff _ _ _ hh, scaled_cutoff _ _ _ ha]
  rw [show t * (s * h) * a = t * (s * a) * h by ring]

theorem component_rates (v p h s t : K) (hh : 0 < h) (hs : 0 < s) :
    ((v / s) / (s * h) ≤ t ↔ v / h ≤ t * (s * s)) ∧
    ((p / (s*s)) / (s * h) ≤ t ↔ p / h ≤ t * (s * (s*s))) :=
  ⟨rate_test _ _ _ _ _ hs hh hs, rate_test _ _ _ _ _ (mul_pos hs hs) hh hs⟩

/-- A positive scale above unity permits a normalized pass
    even though the original absolute error exceeds the same tolerance. -/
theorem scale_gap (a t : K) (ha : 1 < a) (ht : 0 < t) :
    ∃ e, t < e ∧ e / a ≤ t := by
  refine ⟨t*a, ?_, ?_⟩
  · simpa using mul_lt_mul_of_pos_left ha ht
  · exact (scaled_cutoff _ _ _ (lt_trans zero_lt_one ha)).mpr le_rfl

/-- With a known upper envelope b on the field scale, a stricter
    normalized *error* limit suffices. This is not a rate-to-error bound. -/
theorem sufficient (e a b t : K) (ha : 0 < a) (hab : a ≤ b)
    (ht : 0 ≤ t) (h : e / a ≤ t / b) : e ≤ t := by
  have hb := lt_of_lt_of_le ha hab
  calc
    e ≤ t / b * a := (scaled_cutoff _ _ _ ha).mp h
    _ ≤ t / b * b := mul_le_mul_of_nonneg_left hab (div_nonneg ht hb.le)
    _ = t := div_mul_cancel₀ t (ne_of_gt hb)

end FluidMath.Similarity
