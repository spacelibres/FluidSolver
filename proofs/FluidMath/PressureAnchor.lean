module

public import FluidMath.Pressure

@[expose] public section

namespace FluidMath

variable {α : Type*} [AddCommGroup α] {ι : Type*}

/-- 先对同一参考值取差，再求两点差，等于原始两点差。 -/
theorem pressureDifference_rebase (p q ref : α) :
    pressureDifference (pressureDifference p ref) (pressureDifference q ref) =
      pressureDifference p q := by
  simpa only [pressureDifference, sub_eq_add_neg] using
    pressureDifference_add_right p q (-ref)

/-- 两场在同一索引上选锚点。锚点处的压力值可以不同。 -/
theorem pressureDifference_all_iff_anchor (p q : ι → α) (a : ι) :
    (∀ i j, pressureDifference (p i) (p j) = pressureDifference (q i) (q j)) ↔
    (∀ i, pressureDifference (p i) (p a) = pressureDifference (q i) (q a)) := by
  constructor
  · exact fun h i => h i a
  · intro h i j
    rw [← pressureDifference_rebase (p i) (p j) (p a), h i, h j,
      pressureDifference_rebase]

/-- 锚点检验通过当且仅当两场相差同一个加法常数。 -/
theorem pressureDifference_anchor_iff_shift (p q : ι → α) (a : ι) :
    (∀ i, pressureDifference (p i) (p a) = pressureDifference (q i) (q a)) ↔
    ∃ c, ∀ i, p i = q i + c := by
  constructor
  · intro h
    refine ⟨-q a + p a, ?_⟩
    intro i
    calc
      p i = (p i - p a) + p a := (sub_add_cancel _ _).symm
      _ = (q i - q a) + p a := congrArg (fun x => x + p a) (h i)
      _ = q i + (-q a + p a) := by rw [sub_eq_add_neg, add_assoc]
  · rintro ⟨c, h⟩ i
    rw [h i, h a, pressureDifference_add_right]

/-- 从一个锚点推得全部点对与统一偏移等价。 -/
theorem pressureDifference_all_iff_shift (p q : ι → α) (a : ι) :
    (∀ i j, pressureDifference (p i) (p j) = pressureDifference (q i) (q j)) ↔
    ∃ c, ∀ i, p i = q i + c :=
  (pressureDifference_all_iff_anchor p q a).trans
    (pressureDifference_anchor_iff_shift p q a)

end FluidMath
