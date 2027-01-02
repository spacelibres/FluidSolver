module
public import Mathlib.Algebra.Order.Field.Basic
public import Mathlib.Tactic.Ring

@[expose] public section
namespace FluidMath.SimulationClock
variable {K : Type*} [Field K] [LinearOrder K] [IsStrictOrderedRing K]

/-- The rate test for an observed increment d can also be implemented
    with a threshold proportional to the duration of the step. -/
theorem scaled_cutoff (d h t : K) (pos : 0 < h) :
    d / h ≤ t ↔ d ≤ t * h :=
  div_le_iff₀ pos

/-- If increments scale exactly with the step, both tests of the rate
    make the same decision, including a tie at the threshold. -/
theorem read_rate (r h t : K) (pos : 0 < h) :
    (r * h) / h ≤ t ↔ r ≤ t := by
  rw [scaled_cutoff _ _ _ pos, mul_le_mul_iff_left₀ pos]

theorem same_rate (r h k t : K) (ph : 0 < h) (pk : 0 < k) :
    (r * h) / h ≤ t ↔ (r * k) / k ≤ t := by
  rw [read_rate r h t ph, read_rate r k t pk]

/-- Given any two positive steps and positive cutoff c, an interval
    of rates permits a raw increment to pass at only the smaller step. -/
theorem split_decision (c h k : K) (pc : 0 < c) (ph : 0 < h) (lt : h < k) :
    ∃ r : K, 0 < r ∧ r*h ≤ c ∧ c < r*k ∧
      (∀ t : K, (r*h)/h ≤ t ↔ (r*k)/k ≤ t) := by
  let r := c / h
  have pr : 0 < r := div_pos pc ph
  have he : r*h = c := div_mul_cancel₀ c (ne_of_gt ph)
  refine ⟨r, pr, le_of_eq he, ?_, fun t => same_rate r h k t ph (lt_trans ph lt)⟩
  exact he ▸ mul_lt_mul_of_pos_left lt pr

/-- Even a zero local change is compatible with a later excursion if
    nothing else is known about the dynamics. This is a scalar trace,
    not a claim that the simulator necessarily produces such a trace. -/
theorem no_tail_bound (h t b : K) (ph : 0 < h) (ht : 0 ≤ t) (hb : 0 ≤ b) :
    ∃ a x y : K, a = x ∧ (x-a)/h ≤ t ∧ b < y-x ∧ x ≤ y := by
  refine ⟨0, 0, b+1, rfl, ?_, ?_, ?_⟩
  · rw [sub_self, scaled_cutoff _ _ _ ph]
    exact mul_nonneg ht (le_of_lt ph)
  · rw [sub_zero]
    exact lt_add_of_pos_right _ zero_lt_one
  · exact add_nonneg hb zero_le_one

end FluidMath.SimulationClock
