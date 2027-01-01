import FluidMath.Enclosure

open FluidMath

#print axioms enclosure_add
#print axioms enclosure_sub
#print axioms enclosure_mul
#print axioms enclosure_excludes_zero

example : |(4 : ℤ) * 6 - 3 * 5| ≤ 1 * (|5| + 1) + |3| * 1 :=
  enclosure_mul (by decide) (by decide)

example : (4 : ℤ) ≠ 0 := enclosure_excludes_zero (a := 3) (r := 1) (by decide) (by decide)

-- 非严格比较不够。半径恰好覆盖零。
example : |(0 : ℤ) - 3| ≤ 3 ∧ 3 = |(3 : ℤ)| := by decide
