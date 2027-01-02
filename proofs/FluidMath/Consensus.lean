module
public import FluidMath.Increment
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.Consensus

/-- A hypothesis that changes all previously changed coordinates plus another cannot
win a minimum-support comparison. Counts refer to scalar force observations. -/
theorem extra (old additional : ℕ) (h : 0 < additional) :
    old < old + additional := Nat.lt_add_of_pos_right h

theorem equal_size_ambiguous (a b : ℕ) : a + b = b + a := Nat.add_comm a b

variable {K : Type*} [Field K]

theorem same_query (f a b : K) : (f-a)-(f-b) = b-a := by ring

theorem prediction_gap (p q a b : K) :
    (p+a)-(q+b) = (p-q)+(a-b) :=
  Increment.error_split p q a b

theorem cancellation (p q a b : K) :
    p+a=q+b ↔ p-q=b-a := by
  rw [← sub_eq_zero, prediction_gap]
  constructor
  · intro h
    calc
      p-q = (p-q+(a-b)) + (b-a) := by ring
      _ = b-a := by rw [h,zero_add]
  · intro h
    rw [h]
    ring

theorem winding_still_required (d : ℕ → K) (n : ℕ)
    (h : (∑ i ∈ Finset.range n, d i) ≠ 0) :
    ¬ ∃ p : ℕ → K, p n = p 0 ∧ ∀ i, d i = p (i+1) - p i :=
  Increment.obstruction d n h

end FluidMath.Consensus
