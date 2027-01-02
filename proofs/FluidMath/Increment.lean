module
public import FluidMath.Transport
public import Mathlib.Algebra.BigOperators.Group.Finset.Basic
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.Increment
variable {K : Type*} [Field K]

theorem square (a b c d : K) : (b-a)+(d-b)-(d-c)-(c-a) = 0 := by ring

theorem path_sum (p : ℕ → K) (n : ℕ) :
    (∑ i ∈ Finset.range n, (p (i+1)-p i)) = p n - p 0 := by
  induction n with
  | zero => simp
  | succ n ih => rw [Finset.sum_range_succ, ih]; ring

theorem winding (p : ℕ → K) (n : ℕ) (loop : p n = p 0) :
    (∑ i ∈ Finset.range n, (p (i+1)-p i)) = 0 := by
  rw [path_sum, loop, sub_self]

theorem obstruction (d : ℕ → K) (n : ℕ) (h : (∑ i ∈ Finset.range n, d i) ≠ 0) :
    ¬ ∃ p : ℕ → K, p n = p 0 ∧ ∀ i, d i = p (i+1) - p i := by
  rintro ⟨p, loop, exactness⟩
  apply h
  rw [funext exactness]
  exact winding p n loop

theorem isolate {I : Type*} (t : I ≃ I) (p : I → K) (a b : I → I)
    (aligned : ∀ i, t (a i) = b (t i)) (i : I) (delta : K) :
    (Transport.pull t p (a i) - Transport.pull t p i + delta) -
      Transport.pull t (fun j => p (b j) - p j) i = delta := by
  rw [Transport.aligned t p a b aligned i]
  ring

theorem balance_shift (force grad shift : K) :
    (force+shift)-(grad+shift) = force-grad := by ring

theorem error_split (p q a b : K) :
    (p+a)-(q+b) = (p-q)+(a-b) := by ring
end FluidMath.Increment
