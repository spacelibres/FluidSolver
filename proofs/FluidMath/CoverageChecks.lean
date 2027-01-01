module
import FluidMath

open FluidMath
#print axioms FluidMath.extendChecks
#print axioms FluidMath.support_iff_safe_corner
#print axioms FluidMath.nearest_of_pruned
#print axioms FluidMath.sampledPeak_iff_unseen
#print axioms FluidMath.allZeroBounds_iff_coverage
#print axioms FluidMath.pressureDifference_order_iff_all

-- 两个不同采样集合都只能看到 1，漏掉位置 2 的峰值 5。
private def speed (i : Nat) := if i = 2 then 5 else 1

example : (∀ i, i = 0 → speed i ≤ 1) ∧
    (∀ i, i ≤ 1 → speed i ≤ 1) ∧ ¬ (∀ i, speed i ≤ 1) := by
  refine ⟨fun i h => by simp [speed, h], ?_, ?_⟩
  · intro i h
    have hn : i ≠ 2 := by omega
    simp [speed, hn]
  · exact fun h => (by decide : ¬ speed 2 ≤ 1) (h 2)
