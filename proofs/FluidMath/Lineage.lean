module

public import Mathlib.Logic.Relation

@[expose] public section
namespace FluidMath

variable {ι : Type*} {edge : ι → ι → Prop} {a b : ι}

/-- edge p c 表示 c 直接使用 p。沿非空父链，登记序号严格递增。 -/
theorem lineage_before (index : ι → Nat)
    (ordered : ∀ p c, edge p c → index p < index c)
    (path : Relation.TransGen edge a b) : index a < index b := by
  induction path with
  | single h => exact ordered _ _ h
  | tail _ h ih => exact Nat.lt_trans ih (ordered _ _ h)

/-- 无须假定所有运行通过，只要求审核的每条边严格有序。 -/
theorem lineage_acyclic (index : ι → Nat)
    (ordered : ∀ p c, edge p c → index p < index c) :
    ¬Relation.TransGen edge a a :=
  fun path => Nat.lt_irrefl _ (lineage_before index ordered path)

/-- 用途限制沿任意长度的已登记依赖传播。 -/
theorem lineage_restriction (restricted : ι → Prop)
    (step : ∀ p c, edge p c → restricted p → restricted c)
    (path : Relation.TransGen edge a b) (ha : restricted a) : restricted b := by
  induction path with
  | single h => exact step _ _ h ha
  | tail _ h ih => exact step _ _ h ih

/-- 只要一条上游路径受限，且候选资格排斥该限制，就不能由其他分支解除。 -/
theorem lineage_no_promotion (restricted eligible : ι → Prop)
    (step : ∀ p c, edge p c → restricted p → restricted c)
    (exclude : ∀ x, eligible x → ¬restricted x)
    (path : Relation.TransGen edge a b) (ha : restricted a) : ¬eligible b :=
  fun hb => exclude b hb (lineage_restriction restricted step path ha)

end FluidMath
