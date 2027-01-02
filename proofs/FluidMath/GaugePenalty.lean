module
public import FluidMath.Evaluation
import Mathlib.Tactic.Ring
import Mathlib.Tactic.FieldSimp

@[expose] public section
namespace FluidMath.Evaluation
open Finset
variable {ι K : Type*} [Field K]

/-- A second independently centered field still leaves zero weighted defect. -/
theorem error_zero (s : Finset ι) (w p q : ι → K) (h : ∑ i ∈ s, w i ≠ 0) :
    ∑ i ∈ s, w i * (centered s w p i - centered s w q i) = 0 := by
  simp_rw [mul_sub]
  rw [sum_sub_distrib, zero_sum s w p h, zero_sum s w q h, sub_zero]

/-- A constant left in the final defect adds its square to the weighted MSE. -/
theorem gauge_penalty (s : Finset ι) (w p q : ι → K) (c : K)
    (h : ∑ i ∈ s, w i ≠ 0) :
    mean s w (fun i => (centered s w p i - centered s w q i + c)^2) =
    squared s w p q + c^2 := by
  let e := fun i => centered s w p i - centered s w q i
  have hz : ∑ i ∈ s, w i * e i = 0 := error_zero s w p q h
  have expand (i : ι) :
      w i * (e i + c)^2 = w i * (e i)^2 + w i * e i * (2*c) + w i * c^2 := by ring
  change (∑ i ∈ s, w i * (e i + c)^2) / (∑ i ∈ s, w i) =
    (∑ i ∈ s, w i * (e i)^2) / (∑ i ∈ s, w i) + c^2
  simp_rw [expand]
  rw [sum_add_distrib, sum_add_distrib, ← sum_mul, ← sum_mul, hz, zero_mul, add_zero]
  field_simp

end FluidMath.Evaluation
