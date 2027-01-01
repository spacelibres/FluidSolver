module

public import Mathlib.Order.Defs.PartialOrder

@[expose] public section

namespace FluidMath

/-- 已检查部分的结论能否扩展，恰取决于遗漏部分。 -/
theorem extendChecks {ι : Type*} (seen good : ι → Prop)
    (checked : ∀ i, seen i → good i) :
    (∀ i, good i) ↔ ∀ i, ¬ seen i → good i := by
  constructor
  · exact fun h i _ => h i
  · intro h i
    by_cases hi : seen i
    · exact checked i hi
    · exact h i hi

/-- ι 取候选单元的类型。须已找到采样极大点 m，目标可以并列。 -/
theorem sampledPeak_iff_unseen {ι α : Type*} [Preorder α]
    (seen : ι → Prop) (v : ι → α) (m : ι)
    (sample : seen m ∧ ∀ i, seen i → v i ≤ v m) :
    (seen m ∧ ∀ i, v i ≤ v m) ↔ ∀ i, ¬ seen i → v i ≤ v m := by
  rw [and_iff_right sample.1]
  exact extendChecks seen (fun i => v i ≤ v m) sample.2

/-- 若对任意非负整数场均能传递零上界，则不能漏掉任何候选单元。 -/
theorem allZeroBounds_iff_coverage {ι : Type*} (seen : ι → Prop) :
    (∀ v : ι → Nat, (∀ i, seen i → v i ≤ 0) → ∀ i, v i ≤ 0) ↔ ∀ i, seen i := by
  classical
  constructor
  · intro h i
    apply Classical.byContradiction
    intro hi
    have bound := h (fun j => if seen j then 0 else 1)
      (fun j hj => by simp [hj]) i
    simp [hi] at bound
  · exact fun h _ checked i => checked i (h i)

/-- 允许分支检查过程中候选不断改进。被剪去的每个元素都有剪枝时的
候选值和包围盒下界，最终候选不比当时的候选差。距离也可取向下取整后的值。 -/
theorem nearest_of_pruned {ι α : Type*} [Preorder α]
    (seen : ι → Prop) (cost : ι → α) (best : ι)
    (sample : seen best ∧ ∀ i, seen i → cost best ≤ cost i)
    (pruned : ∀ i, ¬ seen i → ∃ old lower : α,
      cost best ≤ old ∧ old ≤ lower ∧ lower ≤ cost i) :
    seen best ∧ ∀ i, cost best ≤ cost i := by
  refine ⟨sample.1, (extendChecks seen (fun i => cost best ≤ cost i) sample.2).mpr ?_⟩
  intro i hi
  obtain ⟨_, _, h₁, h₂, h₃⟩ := pruned i hi
  exact le_trans (le_trans h₁ h₂) h₃

end FluidMath
