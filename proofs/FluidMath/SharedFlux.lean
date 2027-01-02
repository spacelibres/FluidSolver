module
public import FluidMath.SteadyReference
public import Mathlib.Algebra.BigOperators.Group.Finset.Basic

@[expose] public section
namespace FluidMath.SharedFlux
variable {K : Type*} [Field K] [CharZero K]

omit [CharZero K] in
theorem one_exchange (left right transfer : K) :
    (left-transfer)+(right+transfer) = left+right := by ring

omit [CharZero K] in
theorem telescope (f : ℕ → K) (n : ℕ) :
    ∑ j ∈ Finset.range n, (f (j+1)-f j) = f n - f 0 := by
  induction n with
  | zero => simp
  | succ n ih => rw [Finset.sum_range_succ, ih]; ring

omit [CharZero K] in
theorem periodic_balance (f : ℕ → K) (n : ℕ) (h : f n = f 0) :
    ∑ j ∈ Finset.range n, (f (j+1)-f j) = 0 := by
  rw [telescope, h, sub_self]

/-- Transverse transport with an interface speed constant along the line. -/
theorem unchanged (x y z v r : K) :
    v*(z-y)*r/2 = v*(x+z)*r/2 - v*(y+x)*r/2 := by ring

/-- A matched pair transports its local energy difference with the same speed. -/
theorem energy (x y v : K) :
    (y-x)*(v*(x+y)/2) = v*(y^2-x^2)/2 := by ring

omit [CharZero K] in
theorem cumulative (u correction : ℕ → K) (dt : K) (n : ℕ)
    (h : ∀ j, u (j+1)-u j = -(dt*correction j)) :
    (u n-u 0) + (∑ j ∈ Finset.range n, dt*correction j) = 0 := by
  rw [← telescope u n]
  simp_rw [h]
  rw [Finset.sum_neg_distrib, neg_add_cancel]

omit [CharZero K] in
theorem still_biased (g u : K) (hu : u ≠ 0) (hg : g ≠ 1) (movement : K)
    (h : movement = 0) :
    g*u+movement ≠ u := by
  rw [h, add_zero]
  exact SteadyReference.nonzero_bias u g hu hg

end FluidMath.SharedFlux
