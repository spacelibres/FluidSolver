module

public import FluidMath.Lineage
public import Mathlib.Algebra.BigOperators.Group.Finset.Basic

@[expose] public section
namespace FluidMath.FirstScore

/-- One persistent, independently controlled slot. Terminal states include
    failure and interruption. A read-only verification makes no transition. -/
inductive Phase where
  | available
  | claimed
  | running
  | terminal (success : Bool)

inductive Step : Phase → Phase → Prop where
  | reserve : Step .available .claimed
  | launch : Step .claimed .running
  | reject : Step .claimed (.terminal false)
  | finish (success : Bool) : Step .running (.terminal success)

def rank : Phase → Nat
  | .available => 0
  | .claimed => 1
  | .running => 2
  | .terminal _ => 3

theorem ordered (s t : Phase) (h : Step s t) : rank s < rank t := by
  cases h <;> simp [rank]

theorem no_reentry (s : Phase) : ¬ Relation.TransGen Step s s :=
  lineage_acyclic rank ordered

theorem no_retry (s : Phase) : ¬ Relation.TransGen Step s .available := by
  intro path
  exact Nat.not_lt_zero _ (lineage_before rank ordered path)

theorem terminal_final (success : Bool) (s : Phase) :
    ¬ Relation.TransGen Step (.terminal success) s := by
  intro path
  have h := lineage_before rank ordered path
  cases s <;> simp [rank] at h

/-- n counts launches, not claims. Rejected calls and verification are stutters. -/
inductive Trace : Phase → Nat → Prop where
  | init : Trace .available 0
  | append {s t : Phase} {n : Nat} : Trace s n → Step s t →
      Trace t (n + match t with | .running => 1 | _ => 0)
  | observe {s : Phase} {n : Nat} : Trace s n → Trace s n

def valid : Phase → Nat → Prop
  | .available, n | .claimed, n => n = 0
  | .running, n | .terminal true, n => n = 1
  | .terminal false, n => n ≤ 1

theorem launch_count {s : Phase} {n : Nat} (t : Trace s n) : valid s n := by
  induction t with
  | init => rfl
  | observe _ ih => exact ih
  | append _ h ih =>
    cases h with
    | reserve => exact ih
    | launch => simp [valid] at ih ⊢; exact ih
    | reject => simp [valid] at ih ⊢; omega
    | finish success => cases success <;> simp [valid] at ih ⊢ <;> omega

theorem at_most_once {s : Phase} {n : Nat} (t : Trace s n) : n ≤ 1 := by
  have h := launch_count t
  cases s with
  | terminal b => cases b <;> simp [valid] at h <;> omega
  | _ => simp [valid] at h; omega

theorem accepted_once {n : Nat} (t : Trace (.terminal true) n) : n = 1 :=
  launch_count t

/-- All non-designated directories must remain unused, even if their inputs
    and their predictions would be identical to those at the designated site. -/
theorem one_designated_site {ι : Type*} (sites : Finset ι) (designated : ι)
    (state : ι → Phase) (starts : ι → Nat)
    (recorded : ∀ i ∈ sites, Trace (state i) (starts i))
    (chosen : designated ∈ sites)
    (exclusive : ∀ i ∈ sites, i ≠ designated → state i = .available) :
    (∑ i ∈ sites, starts i) ≤ 1 := by
  rw [Finset.sum_eq_single_of_mem designated chosen]
  · exact at_most_once (recorded _ chosen)
  · intro i hi ne
    have h := launch_count (recorded i hi)
    rw [exclusive i hi ne] at h
    exact h

/-- A single shared grant can be awarded dynamically. Its owner need not
    be known before the race, and an interruption may leave no launch. -/
theorem shared_site {ι : Type*} (sites : Finset ι)
    (state : ι → Phase) (starts : ι → Nat)
    (recorded : ∀ i ∈ sites, Trace (state i) (starts i))
    (exclusive : ∀ i ∈ sites, ∀ j ∈ sites,
      state i ≠ .available → state j ≠ .available → i = j) :
    (∑ i ∈ sites, starts i) ≤ 1 := by
  classical
  by_cases h : ∃ i ∈ sites, state i ≠ .available
  · obtain ⟨i, hi, active⟩ := h
    apply one_designated_site sites i state starts recorded hi
    intro j hj ne
    by_contra other
    exact ne (exclusive j hj i hi other active)
  · have zero : ∀ i ∈ sites, starts i = 0 := by
      intro i hi
      have ha : state i = .available := by
        by_contra ne
        exact h ⟨i, hi, ne⟩
      have v := launch_count (recorded i hi)
      rw [ha] at v
      exact v
    rw [Finset.sum_eq_zero zero]
    decide

/-- Separate local histories permit two successes on the same input. -/
theorem independent_slots :
    ∃ n m, Trace (.terminal true) n ∧ Trace (.terminal true) m ∧ 1 < n + m := by
  have run : Trace (.terminal true) 1 :=
    .append (.append (.append .init .reserve) .launch) (.finish true)
  exact ⟨1, 1, run, run, by decide⟩

end FluidMath.FirstScore
