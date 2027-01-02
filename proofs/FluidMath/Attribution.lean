module
public import FluidMath.Weak
import Mathlib.Tactic.Linarith

@[expose] public section
namespace FluidMath.Attribution

variable {E : Type*} [AddCommGroup E] (size : E → ℝ)
    (tri : ∀ a b, size (a + b) ≤ size a + size b)
    (symm : ∀ a, size (-a) = size a)

include tri in
/-- An exact correction to the direct term leaves three contributions. -/
theorem corrected (d c r w : E) :
    size (d + c + r + w - d) ≤ size c + size r + size w := by
  rw [add_assoc d c r, add_assoc d (c + r) w, add_comm d, add_sub_cancel_right]
  exact le_trans (tri _ _) (by linarith [tri c r])

include tri symm in
/-- A bound on the new error cannot compensate arbitrary drift in the old path. -/
theorem floor (old added : E) :
    size old - size added ≤ size (old + added) := by
  have h := tri (old + added) (-added)
  rw [add_neg_cancel_right, symm] at h
  exact sub_le_iff_le_add.mpr h

include tri symm in
theorem unavoidable (old added : E) (tol : ℝ)
    (h : tol + size added ≤ size old) : tol ≤ size (old + added) :=
  le_trans (le_sub_iff_add_le.mpr h) (floor size tri symm old added)

end FluidMath.Attribution
