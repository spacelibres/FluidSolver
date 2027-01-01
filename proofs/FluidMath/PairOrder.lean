module

public import FluidMath.Enclosure

@[expose] public section

namespace FluidMath

variable {ι α : Type*} [CommRing α] [LinearOrder α] [IsStrictOrderedRing α]
  {a b : ι → α} {r s t : α}

/-- 已配对的差超过一侧变化幅度时，改变配对仍保序。 -/
theorem paired_order (span : ∀ i j, b j - b i ≤ r)
    (gap : ∀ i, r < a i - b i) (i j : ι) : b j < a i :=
  (sub_lt_sub_iff_right (b i)).mp ((span i j).trans_lt (gap i))

/-- 若另有逐点误差界，先为误差留出余量，再复用配对结论。 -/
theorem paired_order_enclosed {x y : ι → α}
    (span : ∀ i j, b j - b i ≤ r)
    (gap : ∀ i, r + (s + t) < a i - b i)
    (hx : ∀ i, |x i - a i| ≤ s) (hy : ∀ j, |y j - b j| ≤ t)
    (i j : ι) : y j < x i := by
  have shifted : ∀ k, r < (a k - (s + t)) - b k := by
    intro k
    rw [sub_right_comm]
    exact lt_sub_iff_add_lt.mpr (gap k)
  have h := paired_order (a := fun k => a k - (s + t)) span shifted i j
  have lower := (abs_le.mp (enclosure_sub (hx i) (hy j))).1
  grind

end FluidMath
