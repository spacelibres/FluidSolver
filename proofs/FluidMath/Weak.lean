module
public import FluidMath.Admission
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.Weak

/-- One real coordinate of two opposite rotation weights. -/
theorem paired (a b w v : ℝ) (h : v = -w) :
    a * w + b * v = (a - b) * w := by
  rw [h]
  ring

/-- A common background is removed before the weighted sum. -/
theorem background (c a b w : ℝ) :
    (c + a) * w + (c + b) * (-w) = (a - b) * w := by
  rw [paired _ _ _ _ rfl]
  ring

/-- Exact difference of stored values still contains the two input errors. -/
theorem input_bound (a b e f : ℝ) :
    |((a + e) - (b + f)) - (a - b)| ≤ |e| + |f| := by
  rw [show ((a + e) - (b + f)) - (a - b) = e - f by ring]
  exact abs_sub _ _

/-- Two discarded values cannot carry any nonzero increment. -/
theorem erased (a b t d : ℝ) (ha : a ≤ t) (hb : b ≤ t) :
    |((if a ≤ t then 0 else a) - (if b ≤ t then 0 else b)) - d| = |d| := by
  simp [ha, hb]

/-- Two distinct targets in one input equivalence class give an error floor. -/
theorem collision (a b value : ℝ) :
    |a - b| ≤ |a - value| + |b - value| := by
  have h := abs_sub (a - value) (b - value)
  rw [show a - value - (b - value) = a - b by ring] at h
  exact h

end FluidMath.Weak
