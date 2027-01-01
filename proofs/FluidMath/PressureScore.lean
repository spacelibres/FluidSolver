module

public import FluidMath.PressureOrder

@[expose] public section

namespace FluidMath

variable {α ι : Type*} [AddCommGroup α] [DecidableEq α]

/-- 只数给定列表上相对同一锚点的精确压差冲突，重复出现会重复计数。 -/
def pressureScore (p q : ι → α) (a : ι) (order : List ι) : ℕ :=
  (order.filter fun i =>
    decide (pressureDifference (p i) (p a) ≠ pressureDifference (q i) (q a))).length

theorem pressureScore_perm (p q : ι → α) (a : ι) {xs ys : List ι}
    (perm : xs.Perm ys) : pressureScore p q a xs = pressureScore p q a ys := by
  unfold pressureScore
  exact (perm.filter _).length_eq

theorem pressureScore_zero_iff_all (p q : ι → α) (a : ι) (order : List ι)
    (cover : ∀ i, i ≠ a → i ∈ order) :
    pressureScore p q a order = 0 ↔
    ∀ i j, pressureDifference (p i) (p j) = pressureDifference (q i) (q j) := by
  let read : {i // i ∈ order} → ι := Subtype.val
  have covers : ∀ i, i ≠ a → ∃ k, read k = i :=
    fun i h => ⟨⟨i, cover i h⟩, rfl⟩
  rw [← pressureDifference_order_iff_all p q a read covers]
  simp [pressureScore, List.filter_eq_nil_iff, read]

end FluidMath
