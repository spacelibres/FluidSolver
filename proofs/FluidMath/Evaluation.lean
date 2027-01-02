module
public import Mathlib.Algebra.BigOperators.Group.Finset.Basic
public import Mathlib.Algebra.BigOperators.Ring.Finset
public import Mathlib.Algebra.Field.Basic
import Mathlib.Tactic.Ring
import Mathlib.Tactic.FieldSimp

@[expose] public section
namespace FluidMath.Evaluation
open Finset
variable {ι K : Type*} [Field K]

def mean (s : Finset ι) (w x : ι → K) : K :=
  (∑ i ∈ s, w i * x i) / (∑ i ∈ s, w i)

def centered (s : Finset ι) (w x : ι → K) (i : ι) : K :=
  x i - mean s w x

def squared (s : Finset ι) (w p q : ι → K) : K :=
  mean s w (fun i => (centered s w p i - centered s w q i)^2)

theorem mean_shift (s : Finset ι) (w x : ι → K) (c : K)
    (h : ∑ i ∈ s, w i ≠ 0) :
    mean s w (fun i => x i + c) = mean s w x + c := by
  unfold mean
  simp_rw [mul_add]
  rw [sum_add_distrib, ← sum_mul]
  field_simp

theorem center_shift (s : Finset ι) (w x : ι → K) (c : K)
    (h : ∑ i ∈ s, w i ≠ 0) :
    centered s w (fun i => x i+c) = centered s w x := by
  funext i
  unfold centered
  rw [mean_shift s w x c h]
  ring

theorem independent_gauges (s : Finset ι) (w x y : ι → K) (c d : K)
    (h : ∑ i ∈ s, w i ≠ 0) :
    squared s w (fun i => x i+c) (fun i => y i+d) = squared s w x y := by
  unfold squared
  rw [center_shift s w x c h, center_shift s w y d h]

theorem zero_sum (s : Finset ι) (w x : ι → K) (h : ∑ i ∈ s, w i ≠ 0) :
    ∑ i ∈ s, w i * centered s w x i = 0 := by
  unfold centered
  simp_rw [mul_sub]
  rw [sum_sub_distrib, ← sum_mul]
  unfold mean
  field_simp
  ring

theorem two_weights (a b x y : K) (h : a+b ≠ 0) :
    (a*x^2+b*y^2)/(a+b) - (b*x^2+a*y^2)/(a+b) =
    (a-b)*(x^2-y^2)/(a+b) := by
  field_simp
  ring

end FluidMath.Evaluation
