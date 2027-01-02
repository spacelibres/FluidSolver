module

public import FluidMath.Pressure
public import Mathlib.Algebra.BigOperators.Group.Finset.Basic
public import Mathlib.Algebra.BigOperators.Group.Finset.Sigma
public import Mathlib.Algebra.BigOperators.Group.Finset.Piecewise

@[expose] public section

namespace FluidMath

variable {α : Type*} [AddCommGroup α]

/-- 共享面用固定正方向，单条网格线的内面成对抵消。 -/
theorem flux_line (f : ℕ → α) (n : ℕ) :
    (∑ i ∈ Finset.range n, (f (i+1) - f i)) = f n - f 0 := by
  induction n with
  | zero => simp
  | succ n ih => rw [Finset.sum_range_succ, ih, add_comm, sub_add_sub_cancel]

/-- 一个方向上将细面体积流率按截面求和。内部共享面抵消，剩下两侧粗面之差。 -/
theorem bundled_flux {ι : Type*} (lines : Finset ι) (f : ι → ℕ → α) (n : ℕ) :
    (∑ i ∈ lines, ∑ j ∈ Finset.range n, (f i (j+1) - f i j)) =
      (∑ i ∈ lines, f i n) - ∑ i ∈ lines, f i 0 := by
  simp only [flux_line]
  rw [Finset.sum_sub_distrib]

/-- 各方向网格线可合并为同一有限指标集，边界净通量为零不要求每个单元满足连续性。 -/
theorem closed_flux {ι : Type*} (lines : Finset ι) (f : ι → ℕ → α) (n : ℕ)
    (closed : ∀ i ∈ lines, f i n = f i 0) :
    (∑ i ∈ lines, ∑ j ∈ Finset.range n, (f i (j+1) - f i j)) = 0 := by
  apply Finset.sum_eq_zero
  intro i hi
  rw [flux_line, closed i hi, sub_self]

/-- 两邻单元的散度修正相同时，去压力均值与修正均不改变面压差。 -/
theorem corrected_gradient (p q mean a b : α) (h : a = b) :
    pressureDifference (p - mean - a) (q - mean - b) = pressureDifference p q := by
  rw [h, sub_eq_add_neg, sub_eq_add_neg (q - mean), pressureDifference_add_right,
    sub_eq_add_neg, sub_eq_add_neg q, pressureDifference_add_right]

/-- 每个有向面在 owner 处计入，在内部 neighbour 处扣除。
    交换有限求和次序后，只剩没有邻居的面。无需笛卡尔编号或逐线排序。 -/
theorem owner_neighbour_flux {C F : Type*} [DecidableEq C] (cells : Finset C)
    (faces : Finset F) (owner : F → C) (neighbour : F → Option C) (q : F → α)
    (ho : ∀ f ∈ faces, owner f ∈ cells)
    (hn : ∀ f ∈ faces, ∀ c, neighbour f = some c → c ∈ cells) :
    (∑ c ∈ cells, ∑ f ∈ faces,
      ((if c = owner f then q f else 0) -
        (if neighbour f = some c then q f else 0))) =
    ∑ f ∈ faces, (if neighbour f = none then q f else 0) := by
  rw [Finset.sum_comm]
  apply Finset.sum_congr rfl
  intro f hf
  rw [Finset.sum_sub_distrib]
  cases h : neighbour f with
  | none => simp [Finset.sum_ite_eq', ho f hf]
  | some c => simp [Finset.sum_ite_eq', Finset.sum_ite_eq, ho f hf, hn f hf c h]

end FluidMath
