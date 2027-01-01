module

public import FluidMath.PressureAnchor
public import FluidMath.Coverage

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
  · intro h
    have checked : ∀ i, (∃ k, order k = i) → pressureDifference (p i) (p a) =
        pressureDifference (q i) (q a) := by
      rintro i ⟨k, rfl⟩
      exact h k
    refine (extendChecks _ _ checked).mpr ?_
    · intro i missing
      have hi : i = a := by
        apply Classical.byContradiction
        intro ne
        exact missing (cover i ne)
      simp only [hi, pressureDifference, sub_self]
  · exact fun h k => h (order k)

end FluidMath
