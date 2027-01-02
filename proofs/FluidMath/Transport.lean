module
public import FluidMath.ProbeOrder
import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.Transport
variable {I K : Type*} [Field K]

def pull (t : I ≃ I) (x : I → K) : I → K := fun i => x (t i)

omit [Field K] in
theorem inverse (t : I ≃ I) (x : I → K) : pull t.symm (pull t x) = x := by
  funext i
  simp [pull]

theorem aligned (t : I ≃ I) (x : I → K) (a b : I → I)
    (h : ∀ i, t (a i) = b (t i)) (i : I) :
    pull t x (a i) - pull t x i = pull t (fun j => x (b j) - x j) i := by
  simp [pull, h i]

theorem error (t : I ≃ I) (x y : I → K) (i : I) :
    pull t x i - pull t y i = pull t (fun j => x j - y j) i := rfl

omit [Field K] in
theorem observed (t : I ≃ I) (x y : I → K) (h : ∀ i, pull t x i = y i) :
    pull t.symm y = x := by
  rw [← funext h, inverse]

theorem alias_obstruction {A B : Type*} (predict : A → B) (x y : A) (p q : B)
    (same : x = y) (different : p ≠ q) : ¬ (predict x = p ∧ predict y = q) := by
  rintro ⟨hx,hy⟩
  exact different (hx.symm.trans ((congrArg predict same).trans hy))

theorem even_transport (t : I ≃ I) (p f : I → K) (h : (2:K) ≠ 0) (i : I) :
    (pull t (fun j => p j + f j) i + pull t (fun j => p j - f j) i)/2 = pull t p i :=
  ProbeOrder.even_only _ _ h
end FluidMath.Transport
