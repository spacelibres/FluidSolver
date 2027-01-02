module
public import FluidMath.SpatialAudit

@[expose] public section
namespace FluidMath.PressureSampling
variable {K : Type*} [Field K] [LinearOrder K] [IsStrictOrderedRing K]

/-- Exact equality of physical locations, not an assertion about
    equality of two discrete pressure solutions. -/
theorem coincident (i : ℕ) :
    (2 * (3*i + 1) + 1) * 4 = (2*i + 1) * 12 := by omega

def estimate (p : K → K) (h : K) :=
  (-p (-3*h) + 9 * p (-h) + 9 * p h - p (3*h)) / 16

theorem center (a b c d h : K) :
    estimate (fun t => a + b*t + c*t^2 + d*t^3) h = a := by
  unfold estimate
  ring

theorem quartic (h : K) :
    estimate (fun t => t^4) h = -9*h^4 := by
  unfold estimate
  ring

theorem shift_invariant (hi lo s : K) :
    ((hi+s) - (lo+s))/2 = (hi-lo)/2 := by ring

/-- A center can be nonzero even if the group average vanishes. -/
theorem invisible (a : K) (ha : a ≠ 0) :
    ∃ p : Fin 4 → K, SpatialAudit.four p / 4 = 0 ∧ p 0 ≠ SpatialAudit.four p / 4 := by
  obtain ⟨p,avg,h⟩ := SpatialAudit.hidden a ha
  exact ⟨p,avg,by rw [avg]; exact h⟩

/-- The centered triplet has a different observation from its mean. -/
theorem triple (a : K) (ha : a ≠ 0) :
    (-a + 2*a - a) / 3 = 0 ∧ 2*a ≠ 0 := by
  exact ⟨by ring, mul_ne_zero two_ne_zero ha⟩
end FluidMath.PressureSampling
