module
import FluidMath
import Mathlib.Algebra.Group.Int.Defs

open FluidMath
#print axioms FluidMath.pressureDifference_rebase
#print axioms FluidMath.pressureDifference_all_iff_anchor
#print axioms FluidMath.pressureDifference_anchor_iff_shift
#print axioms FluidMath.pressureDifference_all_iff_shift
#check FluidMath.pressureDifference_all_iff_shift
example (q : Bool → ℤ) :
    ∀ i j, pressureDifference (q i + 7) (q j + 7) = pressureDifference (q i) (q j) :=
  (pressureDifference_all_iff_shift (fun i => q i + 7) q false).mpr ⟨7, fun _ => rfl⟩

example : ¬ (∃ c : ℤ, ∀ i : Bool, (if i then (1 : ℤ) else 0) = 0 + c) := by
  intro h
  have eq := (pressureDifference_all_iff_shift (fun i : Bool => if i then (1 : ℤ) else 0)
    (fun _ => 0) false).mpr h true false
  have neq : pressureDifference (1 : ℤ) 0 ≠ pressureDifference 0 0 := by decide
  exact neq eq
