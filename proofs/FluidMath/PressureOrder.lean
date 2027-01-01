module

public import FluidMath.PressureAnchor

@[expose] public section

namespace FluidMath

/-- 覆盖所有非锚点即足够。顺序、重复次数和生成顺序的方式均不影响精确判定。 -/
theorem pressureDifference_order_iff_all {α ι κ : Type*} [AddCommGroup α]
    (p q : ι → α) (a : ι) (order : κ → ι)
    (cover : ∀ i, i ≠ a → ∃ k, order k = i) :
    (∀ k, pressureDifference (p (order k)) (p a) =
      pressureDifference (q (order k)) (q a)) ↔
    ∀ i j, pressureDifference (p i) (p j) = pressureDifference (q i) (q j) := by
  rw [pressureDifference_all_iff_anchor p q a]
  constructor
  · intro h i
    by_cases hi : i = a
    · simp only [hi, pressureDifference, sub_self]
    · obtain ⟨k, rfl⟩ := cover i hi
      exact h k
  · exact fun h k => h (order k)

end FluidMath
