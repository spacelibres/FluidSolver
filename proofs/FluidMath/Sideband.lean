module
public import FluidMath.Normal
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.Sideband

/-- Flow (a sin x cos y, -a cos x sin y) cannot transport c sin x sin y. -/
theorem silent (a c w sx sy cx cy : ℝ) :
    (a*sx*cy)*(c*w*cx*sy) + (-a*cx*sy)*(c*w*sx*cy) = 0 := by ring

/-- Only the perturbation contributes when the background cancels. -/
theorem isolate (u v x y dx dy : ℝ) (h : u*x + v*y = 0) :
    u*(x+dx) + v*(y+dy) = u*dx + v*dy := by linarith

/-- One scalar coordinate of an observed coefficient after removing transport. -/
theorem remainder (g t noise est a b : ℝ)
    (hn : |noise| ≤ a) (ht : |est - t| ≤ b) :
    |(g+t+noise-est) - g| ≤ a+b := by
  rw [show g+t+noise-est-g = noise - (est-t) by ring]
  exact (abs_sub _ _).trans (add_le_add hn ht)

theorem no_extra (t noise est a b cutoff : ℝ)
    (hn : |noise| ≤ a) (ht : |est-t| ≤ b) (hc : a+b ≤ cutoff) :
    |t+noise-est| ≤ cutoff := by
  simpa using (remainder 0 t noise est a b hn ht).trans hc

theorem preserve (g t noise est a b cutoff : ℝ)
    (hn : |noise| ≤ a) (ht : |est-t| ≤ b) (hg : cutoff + (a+b) < |g|) :
    cutoff < |g+t+noise-est| := by
  have h := remainder g t noise est a b hn ht
  have h' := abs_sub (g+t+noise-est) (g+t+noise-est-g)
  rw [show g+t+noise-est-(g+t+noise-est-g) = g by ring] at h'
  linarith

end FluidMath.Sideband
