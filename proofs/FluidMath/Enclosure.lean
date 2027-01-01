module

public import Mathlib.Algebra.Order.Ring.Abs

@[expose] public section

namespace FluidMath

variable {α : Type*} [CommRing α] [LinearOrder α] [IsStrictOrderedRing α]
  {x y a b r s : α}

/-- 不要求误差独立。两个半径由前提自动保证非负。 -/
theorem enclosure_add (hx : |x - a| ≤ r) (hy : |y - b| ≤ s) :
    |(x + y) - (a + b)| ≤ r + s := by
  rw [add_sub_add_comm]
  exact (abs_add_le _ _).trans (add_le_add hx hy)

theorem enclosure_sub (hx : |x - a| ≤ r) (hy : |y - b| ≤ s) :
    |(x - y) - (a - b)| ≤ r + s := by
  rw [sub_sub_sub_comm, sub_eq_add_neg (x - a)]
  exact (abs_add_le _ _).trans (add_le_add hx (by rw [abs_neg]; exact hy))

/-- 对乘积使用保守半径 r (|b| + s) + |a| s。 -/
theorem enclosure_mul (hx : |x - a| ≤ r) (hy : |y - b| ≤ s) :
    |x * y - a * b| ≤ r * (|b| + s) + |a| * s := by
  have by' : |y| ≤ |b| + s := by
    calc
      |y| = |y - b + b| := by rw [sub_add_cancel]
      _ ≤ |y - b| + |b| := abs_add_le _ _
      _ ≤ |b| + s := by rw [add_comm]; exact add_le_add le_rfl hy
  calc
    |x * y - a * b| = |(x - a) * y + a * (y - b)| := by
      rw [sub_mul, mul_sub, sub_add_sub_cancel]
    _ ≤ |(x - a) * y| + |a * (y - b)| := abs_add_le _ _
    _ ≤ r * (|b| + s) + |a| * s := by
      rw [abs_mul, abs_mul]
      exact add_le_add (mul_le_mul hx by' (abs_nonneg y) ((abs_nonneg _).trans hx))
        (mul_le_mul_of_nonneg_left hy (abs_nonneg a))

omit [IsStrictOrderedRing α] in
theorem enclosure_excludes_zero (hx : |x - a| ≤ r) (h : r < |a|) : x ≠ 0 := by
  intro ex
  rw [ex, zero_sub, abs_neg] at hx
  exact (not_lt_of_ge hx) h

/-- 将网距和判据左端的误差同时计入。只证明标量不等式，不保证时间推进稳定。 -/
theorem square_margin {c d : α} (hx : |x - a| ≤ r) (hc : |c - d| ≤ s)
    (gap : r * (|a| + r) + |a| * r + s ≤ a * a - d) :
    c ≤ x * x := by
  have h := enclosure_sub (enclosure_mul hx hx) hc
  have lo := (abs_le.mp (h.trans gap)).1
  exact sub_nonneg.mp (by
    have t := sub_le_iff_le_add.mp (by
      rw [zero_sub]
      exact lo : 0 - (a * a - d) ≤ x * x - c - (a * a - d))
    simpa using t)

end FluidMath
