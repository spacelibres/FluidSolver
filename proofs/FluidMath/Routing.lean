module
public import FluidMath.Resolution
import Mathlib.Tactic.Linarith

@[expose] public section
namespace FluidMath.Routing

variable {K : Type*} [Field K] [LinearOrder K] [IsStrictOrderedRing K]
variable {ι : Type*}

/-- An attained upper bound cannot exceed the other upper bound plus r.
Apply after the permutation of scalar observations. -/
theorem upper (f g : ι → K) (a b r : K)
    (hf : ∃ i, f i = a) (hg : ∀ i, g i ≤ b)
    (h : ∀ i, f i - g i < r) : a - b < r := by
  obtain ⟨i, hi⟩ := hf
  linarith [hg i, h i]

theorem lower (f g : ι → K) (a b r : K)
    (hf : ∃ i, f i = a) (hg : ∀ i, b ≤ g i)
    (h : ∀ i, g i - f i < r) : b - a < r := by
  obtain ⟨i, hi⟩ := hf
  linarith [hg i, h i]

/-- Exclusion independent of which bijection is proposed. -/
theorem excluded (f g : ι → K) (a b r : K)
    (hf : ∃ i, f i = a) (hg : ∀ i, g i ≤ b) (h : r ≤ a - b) :
    ¬ ∃ m : ι ≃ ι, ∀ i, f i - g (m i) < r := by
  rintro ⟨m, hm⟩
  exact (not_lt_of_ge h) (upper f (fun i => g (m i)) a b r hf (fun i => hg (m i)) hm)

/-- Previous residual bound survives a matched readout with known spread. -/
theorem bounded (x a b r w limit : K)
    (h : -r ≤ x-a ∧ x-a ≤ r) (hab : -w ≤ a-b ∧ a-b ≤ w)
    (room : r+w < limit) : -limit < x-b ∧ x-b < limit := by
  obtain ⟨lo, hi⟩ := Resolution.retain x a b r w h hab
  constructor <;> linarith

end FluidMath.Routing
