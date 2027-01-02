module
public import FluidMath.PhysicalScale
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.Precision

/-- Any difference of two multiples of the same spacing remains a multiple. -/
theorem lattice (x y h : ℝ) (i j : ℤ) (hx : x = i*h) (hy : y = j*h) :
    y - x = ((j-i : ℤ) : ℝ)*h := by
  rw [hx, hy, Int.cast_sub]
  ring

/-- A representable difference falls outside the open gap between neighbors. -/
theorem gap (x t lo hi : ℝ) (h : x ≤ lo ∨ hi ≤ x) :
    min (t-lo) (hi-t) ≤ |x-t| := by
  rcases h with h | h
  · exact (min_le_left _ _).trans (by linarith [neg_le_abs (x-t)])
  · exact (min_le_right _ _).trans (by linarith [le_abs_self (x-t)])

theorem partition (saved roundtrip output wanted : ℝ) :
    output-wanted = (saved-wanted)+(roundtrip-saved)+(output-roundtrip) := by ring

theorem interference (a b c : ℝ) :
    (a+b+c)^2 = a^2+b^2+c^2 + 2*(a*b+b*c+c*a) := by ring

theorem budget (a b c : ℝ) :
    |a+b+c| ≤ |a|+|b|+|c| :=
  (abs_add_le _ _).trans (add_le_add (abs_add_le a b) (le_refl _))

end FluidMath.Precision
