module
public import FluidMath.Multipeak
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.Normal

theorem planar_dot (a b x y u v : ℝ) :
    a*x + b*y + 0*u = a*x + b*y + 0*v := by ring

theorem normal_projection (u c : ℝ) : u - 0*c = u := by ring

theorem difference_error (u v p q h : ℝ)
    (hu : |p - u| ≤ h/2) (hv : |q - v| ≤ h/2) :
    |(q - p) - (v - u)| ≤ h := by
  rw [show q - p - (v - u) = (q - v) - (p - u) by ring]
  exact (abs_sub _ _).trans (by linarith)

theorem lost_change (d : ℝ) (hd : 0 < d) : |0 - d| = d := by
  rw [zero_sub, abs_neg, abs_of_pos hd]

theorem crossed_bin (h d : ℝ) (hd : 0 < d) (hs : 11*d < h) :
    10*d < |h - d| := by
  rw [abs_of_pos (by linarith : 0 < h - d)]
  linarith

end FluidMath.Normal
