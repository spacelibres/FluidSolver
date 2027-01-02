module
public import FluidMath.Similarity

@[expose] public section
namespace FluidMath.TailBudget

/-- A relation on the unobserved suffix, strictly stronger than a
    finite number of comparisons on a prefix. -/
inductive Future (b slack : ℕ) : ℕ → List ℕ → Prop where
  | done (x) : Future b slack x []
  | step {x y ys} : (b + 1) * y ≤ b * x + slack →
      Future b slack y ys → Future b slack x (y :: ys)

theorem budget {b slack x : ℕ} {ys : List ℕ} (h : Future b slack x ys) :
    ys.sum ≤ b * x + ys.length * slack := by
  induction h with
  | done => simp
  | @step x y ys dec _ ih =>
    rw [List.sum_cons, List.length_cons, Nat.add_mul, Nat.one_mul]
    rw [Nat.add_mul, Nat.one_mul] at dec
    omega

/-- One coordinate of two endpoints differs by at most the sum of
    intervening nonnegative bounds, in integer measurement units. -/
inductive Path : ℤ → List ℕ → ℤ → Prop where
  | stay (x) : Path x [] x
  | move {x y z : ℤ} {r : ℕ} {rs} : x - y ≤ r → y - x ≤ r →
      Path y rs z → Path x (r :: rs) z

theorem displacement {x z : ℤ} {rs : List ℕ} (h : Path x rs z) :
    x - z ≤ (rs.sum : ℤ) ∧ z - x ≤ (rs.sum : ℤ) := by
  induction h with
  | stay => simp
  | move _ _ _ ih =>
    rw [List.sum_cons, Nat.cast_add]
    omega

/-- The start may be inside a future block if the listed bounds
    still cover the increments from that point to the endpoint. -/
theorem certified {b slack current cap : ℕ} {blocks steps : List ℕ} {x z : ℤ}
    (h : Future b slack current blocks)
    (within : b * current + blocks.length * slack ≤ cap)
    (cover : steps.sum ≤ blocks.sum) (p : Path x steps z) :
    x - z ≤ (cap : ℤ) ∧ z - x ≤ (cap : ℤ) := by
  have a := budget h
  have d := displacement p
  omega

/-- If observed variation has already been normalized, use the
    earlier scaling lemma to translate a sufficient budget back. -/
theorem physical {K : Type*} [Field K] [LinearOrder K] [IsStrictOrderedRing K]
    {e a w t : K} {b slack current : ℕ} {blocks : List ℕ}
    (h : Future b slack current blocks) (ha : 0 < a) (hw : a ≤ w)
    (ht : 0 ≤ t) (bound : e / a ≤ (blocks.sum : K))
    (cap : ((b * current + blocks.length * slack : ℕ) : K) ≤ t / w) :
    e ≤ t := by
  apply Similarity.sufficient e a w t ha hw ht
  exact bound.trans ((Nat.cast_le.mpr (budget h)).trans cap)

end FluidMath.TailBudget

namespace FluidMath.TailBudget

/-- SIM-009, case 9. The two next blocks alone exceed the allowance
    for the whole 59-block suffix. The numerical inputs are observations. -/
theorem measured_rebound :
    Future 1 4096 104346538 [38753342, 11613774, 1842382] ∧
    1 * 1842382 + 59 * 4096 ≤ 100000000 ∧
    (∀ rest : List ℕ, rest.length = 57 →
      ¬ Future 1 4096 1842382 (1097137 :: 1387032 :: rest) ∧
      1 * 1842382 + 59 * 4096 < (1097137 :: 1387032 :: rest).sum) := by
  refine ⟨.step (by decide) (.step (by decide) (.step (by decide) (.done _))),
    by decide, ?_⟩
  intro rest hr
  have bad : 1 * 1842382 + 59 * 4096 < (1097137 :: 1387032 :: rest).sum := by
    rw [List.sum_cons, List.sum_cons]
    omega
  refine ⟨?_, bad⟩
  intro h
  have ok := budget h
  rw [List.length_cons, List.length_cons, hr] at ok
  exact (Nat.not_lt_of_ge ok) bad

end FluidMath.TailBudget
