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

#print axioms square_margin

-- 公分母 300000。61 个节点对应 5000，五位小数舍入后对应 5001。
-- 名义步长 0.001。在网距偏移一单位内仍通过扩散项检查。
example : 300 * (2 * 3 * 3000) ≤ (5000 : ℤ) * 5000 :=
  square_margin (a := 5001) (r := 1) (d := 5400000) (s := 0)
    (by decide) (by decide) (by decide)

-- 步长上限 0.00463。舍入网距通过，精确网距失败。
theorem rounded_spacing_reversal :
    1389 * (2 * 3 * 3000) ≤ (5001 : ℤ) * 5001 ∧
    (5000 : ℤ) * 5000 < 1389 * (2 * 3 * 3000) := by decide

#print axioms rounded_spacing_reversal
