module

public import FluidMath.Lineage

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

end FluidMath.FirstScore
