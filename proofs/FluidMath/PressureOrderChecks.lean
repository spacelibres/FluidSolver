module
import FluidMath
import Mathlib.Algebra.Group.Int.Defs

open FluidMath
#print axioms FluidMath.pressureDifference_order_iff_all

-- 遗漏 true 时，单查 false 的检验可以通过，实际点对压差仍有错误。
example : (∀ _ : Unit, pressureDifference (0 : ℤ) 0 = pressureDifference 0 0) ∧
    ¬ (∀ i j : Bool, pressureDifference (if i then (1 : ℤ) else 0)
      (if j then (1 : ℤ) else 0) = pressureDifference 0 0) := by
  refine ⟨fun _ => rfl, fun h => ?_⟩
  have neq : pressureDifference (1 : ℤ) 0 ≠ pressureDifference 0 0 := by decide
  exact neq (h true false)
