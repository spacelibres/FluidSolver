module
public import FluidMath.Attribution
import Mathlib.Tactic.Linarith

@[expose] public section
namespace FluidMath.Longitudinal

/-- The threshold is strict on the measured parallel component. -/
noncomputable def selected (t x : ℝ) : ℝ := if t < |x| then x else 0

theorem silent (t x : ℝ) (h : |x| ≤ t) : selected t x = 0 := by
  simp [selected, not_lt.mpr h]

/-- A single threshold can separate signal from bounded error given a gap. -/
theorem preserved (signal noise t : ℝ) (h : t + |noise| < |signal|) :
    selected t (signal + noise) = signal + noise := by
  have hb := Attribution.floor (fun x : ℝ => |x|) abs_add_le abs_neg signal noise
  exact ite_eq_left (by linarith)

/-- Opposite input errors can make a small signal indistinguishable from zero. -/
theorem overlap (s t : ℝ) (h : |s| ≤ t) :
    ∃ e : ℝ, |e| ≤ t ∧ s + e = 0 :=
  ⟨-s, by simpa using h, add_neg_cancel s⟩

/-- Even exact transverse data need not exclude a nonzero parallel component. -/
theorem coexist (along across : ℝ) (ha : 0 < along) (hb : along ≤ across) :
    0 < along ∧ across > max along across / 100 := by
  rw [max_eq_right hb]
  constructor
  · exact ha
  · linarith

end FluidMath.Longitudinal
