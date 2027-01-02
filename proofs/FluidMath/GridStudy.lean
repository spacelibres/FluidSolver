module

public import FluidMath.FieldScale

@[expose] public section
namespace FluidMath

variable {α ι : Type*} [CommRing α]

/-- Sums over disjoint coarse blocks. Blocks can have different sizes. -/
theorem restricted_energy (xs : List ι) (v : ι → List α) (m : ι → α)
    (mean : ∀ i, ((v i).map fun x => x - m i).sum = 0) :
    (xs.map fun i => ((v i).map fun x => x^2).sum).sum =
      (xs.map fun i => ((v i).map fun x => (x - m i)^2).sum).sum +
      (xs.map fun i => ((v i).map fun _ => (m i)^2).sum).sum := by
  induction xs with
  | nil => simp
  | cons i rest ih =>
    simp only [List.map_cons, List.sum_cons]
    rw [block_energy (v i) (m i) (mean i), ih]
    ac_rfl

variable [LinearOrder α] [IsStrictOrderedRing α]

/-- If the full squared gap is negative but positive outside the edge,
    the reduction at the edge strictly exceeds the outside excess. -/
theorem edge_masks_excess (xs : List ι) (edge : ι → Bool) (gap : ι → α)
    (total : (xs.map gap).sum < 0)
    (outside : 0 < ((xs.filter fun i => !(edge i)).map gap).sum) :
    0 < ((xs.filter fun i => !(edge i)).map gap).sum ∧
    ((xs.filter fun i => !(edge i)).map gap).sum < -((xs.filter edge).map gap).sum := by
  rw [gap_partition edge gap xs, add_comm] at total
  exact ⟨outside, lt_neg_iff_add_neg.mpr total⟩

/-- A correction along the latest refinement step cannot reduce a discrepancy
    whose weighted inner product with that step is nonpositive. -/
theorem opposed_refinement (xs : List ι) (w c b : ι → α) (t : α)
    (ht : 0 < t) (hb : 0 < (xs.map fun i => w i * (b i)^2).sum)
    (hbc : (xs.map fun i => w i * c i * b i).sum ≤ 0) :
    responseLoss xs w c b 0 < responseLoss xs w c b t := by
  rw [response_quadratic, response_quadratic]
  simp only [zero_pow (by decide : 2 ≠ 0), zero_mul, mul_zero, add_zero, sub_zero]
  rw [sub_eq_add_neg]
  exact lt_of_lt_of_le (lt_add_of_pos_right _ (mul_pos (pow_pos ht 2) hb))
    (le_add_of_nonneg_right (neg_nonneg.mpr (mul_nonpos_of_nonneg_of_nonpos
      (mul_pos zero_lt_two ht).le hbc)))

/-- Averaging a list of fine values in each block cannot increase squared energy.
    For nested grids, the fine values can themselves be equal-volume block means. -/
theorem restricted_energy_le (xs : List ι) (v : ι → List α) (m : ι → α)
    (mean : ∀ i, ((v i).map fun x => x - m i).sum = 0) :
    (xs.map fun i => ((v i).map fun _ => (m i)^2).sum).sum ≤
      (xs.map fun i => ((v i).map fun x => x^2).sum).sum := by
  have squares (l : List α) (b : α) : 0 ≤ (l.map fun x => (x - b)^2).sum := by
    induction l with
    | nil => simp
    | cons x l ih =>
      simp only [List.map_cons, List.sum_cons]
      exact add_nonneg (sq_nonneg _) ih
  rw [restricted_energy xs v m mean]
  apply le_add_of_nonneg_left
  induction xs with
  | nil => simp
  | cons i xs ih =>
    simp only [List.map_cons, List.sum_cons]
    exact add_nonneg (squares _ _) ih

/-- A positive dot product of block means can coexist with a negative original
    dot product because of the within-block term. -/
theorem block_cross_decomposition {β : Type*} [CommRing β]
    (xs : List ι) (b c : ι → β) (u v : β)
    (hb : (xs.map fun i => b i - u).sum = 0)
    (hc : (xs.map fun i => c i - v).sum = 0) :
    (xs.map fun i => b i * c i).sum =
      (xs.map fun _ => u * v).sum +
      (xs.map fun i => (b i - u) * (c i - v)).sum := by
  have expand (ys : List ι) :
      (ys.map fun i => b i * c i).sum =
        (ys.map fun _ => u * v).sum +
        (ys.map fun i => (b i - u) * (c i - v)).sum +
        v * (ys.map fun i => b i - u).sum +
        u * (ys.map fun i => c i - v).sum := by
    induction ys with
    | nil => simp
    | cons i ys ih =>
      simp only [List.map_cons, List.sum_cons]
      rw [ih]
      grind
  rw [expand, hb, hc, mul_zero, mul_zero, add_zero, add_zero]

end FluidMath
