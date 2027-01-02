module

public import FluidMath.Enclosure
public import FluidMath.FaceFlux
public import FluidMath.Pressure
public import Mathlib.Algebra.Field.Basic

@[expose] public section

namespace FluidMath

/-- 若未舍入的两个距离值相差至多 h，则存值之差受 h 与端点误差控制。 -/
theorem stored_distance_jump {α : Type*} [CommRing α] [LinearOrder α]
    [IsStrictOrderedRing α] {x y a b r s h : α}
    (hx : |x - a| ≤ r) (hy : |y - b| ≤ s) (hab : |a - b| ≤ h) :
    |x - y| ≤ h + (r + s) := by
  calc
    |x - y| = |(a - b) + ((x - y) - (a - b))| := by rw [add_sub_cancel]
    _ ≤ |a - b| + |(x - y) - (a - b)| := abs_add_le _ _
    _ ≤ h + (r + s) := add_le_add hab (enclosure_sub hx hy)

/-- 单项动量诊断不能区分压力共同偏移，也不能区分同一 a/h 的不同尺度。 -/
theorem momentum_same_scale {α : Type*} [Field α]
    (c p q offset w v a a' h h' : α)
    (hh : h ≠ 0) (hh' : h' ≠ 0) (ratio : a * h' = a' * h) :
    c + w * pressureDifference (p + offset) (q + offset) - (a / h) * v =
    c + w * pressureDifference p q - (a' / h') * v := by
  rw [pressureDifference_add_right, (div_eq_div_iff hh hh').mpr ratio]

/-- 逐分量分解。均值条件写作离均差之和为零，不涉及除法或非空前提。 -/
theorem block_energy {α : Type*} [CommRing α] (l : List α) (m : α)
    (h : (l.map fun x => x - m).sum = 0) :
    (l.map fun x => x^2).sum = (l.map fun x => (x - m)^2).sum +
      (l.map fun _ => m^2).sum := by
  have aux (xs : List α) :
      (xs.map fun x => x^2).sum = (xs.map fun x => (x - m)^2).sum +
        (xs.map fun _ => m^2).sum + 2 * m * (xs.map fun x => x - m).sum := by
    induction xs with
    | nil => simp
    | cons x xs ih =>
      simp only [List.map_cons, List.sum_cons]
      rw [ih]
      grind
  rw [aux, h, mul_zero, add_zero]

/-- 从逐点能量差推出分区翻转判据。按布尔标签分组，重复样本按出现次数计。 -/
theorem gap_partition {α ι : Type*} [CommRing α] (near : ι → Bool)
    (gap : ι → α) (xs : List ι) :
    (xs.map gap).sum = ((xs.filter near).map gap).sum +
      ((xs.filter fun i => !(near i)).map gap).sum := by
  induction xs with
  | nil => simp
  | cons x xs ih =>
    cases h : near x <;> simp [h, ih, add_assoc, add_left_comm]

/-- 若补集支持 A，整体严格支持 B 当且仅当近区差额超过补集优势。 -/
theorem gap_reversal {α ι : Type*} [CommRing α] [LinearOrder α] [IsStrictOrderedRing α]
    (near : ι → Bool) (gap : ι → α) (xs : List ι) :
    0 < (xs.map gap).sum ↔
      -((xs.filter fun i => !(near i)).map gap).sum < ((xs.filter near).map gap).sum := by
  rw [gap_partition near gap xs, neg_lt_iff_pos_add]

/-- 一个中心的一个分量，T 已吸收低档黏性系数。 -/
def momentumEnergy {α : Type*} [CommRing α] (c g t k b : α) : α :=
  (c + b * g - k * t)^2

theorem momentum_gap_expand {α : Type*} [CommRing α] (c g t : α) :
    momentumEnergy c g t 2 1 - momentumEnergy c g t 1 0 =
      g^2 + 3*t^2 + 2*c*g - 2*c*t - 4*g*t := by
  unfold momentumEnergy
  grind

/-- 压力项的差额随黏性系数而变，不能把两种调整当成相互独立。 -/
theorem momentum_interaction {α : Type*} [CommRing α] (c g t : α) :
    (momentumEnergy c g t 2 1 - momentumEnergy c g t 2 0) -
    (momentumEnergy c g t 1 1 - momentumEnergy c g t 1 0) = -2*g*t := by
  unfold momentumEnergy
  grind

/-- 由已有分区定理推出扣项后转正的充要条件，未假设扣项能对应独立物理过程。 -/
theorem gap_remove_iff {α ι : Type*} [CommRing α] [LinearOrder α] [IsStrictOrderedRing α]
    (inner : ι → Bool) (gap : ι → α) (xs : List ι) (term : α) :
    0 < (xs.map gap).sum - term ↔
      -(((xs.filter fun i => !(inner i)).map gap).sum - term) <
        ((xs.filter inner).map gap).sum := by
  rw [gap_partition inner gap xs, add_sub_assoc, neg_lt_iff_pos_add]

/-- 共同权重下，压力差以 m 为中心。改用任意共同偏移 s 所产生的平方差增量。 -/
theorem gauge_energy_shift {α ι : Type*} [CommRing α] (xs : List ι)
    (w d : ι → α) (m s : α)
    (h : (xs.map fun i => w i * (d i - m)).sum = 0) :
    (xs.map fun i => w i * (d i - s)^2).sum =
      (xs.map fun i => w i * (d i - m)^2).sum + (xs.map w).sum * (m - s)^2 := by
  have aux (ys : List ι) :
      (ys.map fun i => w i * (d i - s)^2).sum =
        (ys.map fun i => w i * (d i - m)^2).sum + (ys.map w).sum * (m - s)^2 +
          2 * (m - s) * (ys.map fun i => w i * (d i - m)).sum := by
    induction ys with
    | nil => simp
    | cons i ys ih =>
      simp only [List.map_cons, List.sum_cons]
      rw [ih]
      grind
  rw [aux, h, mul_zero, add_zero]

/-- 两区各有局部均压。复用单区平移定理，保留两项均压偏移才还原共同基准下的总量。 -/
theorem pressure_partition {α ι : Type*} [CommRing α] (a b : List ι)
    (w p : ι → α) (u v m : α)
    (ha : (a.map fun i => w i * (p i - u)).sum = 0)
    (hb : (b.map fun i => w i * (p i - v)).sum = 0) :
    ((a ++ b).map fun i => w i * (p i - m)^2).sum =
      (a.map fun i => w i * (p i - u)^2).sum + (b.map fun i => w i * (p i - v)^2).sum +
      ((a.map w).sum * (u - m)^2 + (b.map w).sum * (v - m)^2) := by
  rw [List.map_append, List.sum_append, gauge_energy_shift a w p u m ha,
    gauge_energy_shift b w p v m hb]
  ac_rfl

/-- 同时排除同号相等和反号相等。两路共享输入，不需要误差独立。 -/
theorem profile_magnitude_ne {α : Type*} [CommRing α] [LinearOrder α]
    [IsStrictOrderedRing α] {d r a b s t : α}
    (hd : |d - a| ≤ s) (hr : |r - b| ≤ t)
    (minus : s + t < |a - b|) (plus : s + t < |a + b|) : |d| ≠ |r| := by
  have h₁ := enclosure_excludes_zero (enclosure_sub hd hr) minus
  have h₂ := enclosure_excludes_zero (enclosure_add hd hr) plus
  intro h
  rcases abs_eq_abs.mp h with h | h
  · exact h₁ (sub_eq_zero.mpr h)
  · exact h₂ (by rw [h, neg_add_cancel])

/-- 同一平面旋转保持速度差的平方范数，第三分量不变。 -/
theorem profile_rotate {α : Type*} [CommRing α] (u v w a b c : α) :
    (v-b)^2 + (-u - -a)^2 + (w-c)^2 = (u-a)^2 + (v-b)^2 + (w-c)^2 := by
  grind

/-- 评分时把参考压力加 c，压差及其中心一起减 c，中心化条件和加权平方和保持。 -/
theorem score_reference_shift {α ι : Type*} [CommRing α] (xs : List ι)
    (w d : ι → α) (m c : α) (h : (xs.map fun i => w i * (d i - m)).sum = 0) :
    (xs.map fun i => w i * ((d i - c) - (m - c))).sum = 0 ∧
    (xs.map fun i => w i * ((d i - c) - (m - c))^2).sum =
      (xs.map fun i => w i * (d i - m)^2).sum := by
  have point (i : ι) : (d i - c) - (m - c) = d i - m := by
    simpa only [pressureDifference, sub_eq_add_neg] using
      pressureDifference_add_right (d i) m (-c)
  simp only [point, h, and_self]

/-- 总权相等不保证能量相等。偏差由权重差与局部偏离共同决定。 -/
theorem weight_gap_centered {α ι : Type*} [CommRing α] (xs : List ι)
    (w v e : ι → α) (m : α) (h : (xs.map w).sum = (xs.map v).sum) :
    (xs.map fun i => w i * e i).sum - (xs.map fun i => v i * e i).sum =
      (xs.map fun i => (w i - v i) * (e i - m)).sum := by
  have aux (ys : List ι) :
      (ys.map fun i => w i * e i).sum - (ys.map fun i => v i * e i).sum =
        (ys.map fun i => (w i - v i) * (e i - m)).sum +
          ((ys.map w).sum - (ys.map v).sum) * m := by
    induction ys with
    | nil => simp
    | cons i ys ih =>
      simp only [List.map_cons, List.sum_cons]
      grind
  rw [aux, h, sub_self, zero_mul, add_zero]

/-- 复用同一残差的平方差分解，方便取消共同项后再作区间计算。 -/
theorem momentum_effect {α : Type*} [CommRing α] (c g t k b a d : α) :
    momentumEnergy c g t k b - momentumEnergy c g t a d =
      ((b-d)*g - (k-a)*t) * (2*c + (b+d)*g - (k+a)*t) := by
  unfold momentumEnergy
  grind

/-- 逐点交叉项汇总后仍为两档压力效应之差，无需假设各点独立。 -/
theorem momentum_interaction_sum {α ι : Type*} [CommRing α]
    (c g t : ι → α) (xs : List ι) :
    let energy := fun (k b : α) =>
      (xs.map fun i => momentumEnergy (c i) (g i) (t i) k b).sum
    (energy 2 1 - energy 2 0) - (energy 1 1 - energy 1 0) =
      (xs.map fun i => -2 * g i * t i).sum := by
  dsimp only
  induction xs with
  | nil => simp
  | cons i xs ih =>
    simp only [List.map_cons, List.sum_cons]
    have hi := momentum_interaction (c i) (g i) (t i)
    grind

/-- 偶数个单元由相邻面均值生成，则成对交错和只依赖两个端面。 -/
theorem cell_average_line {α : Type*} [CommRing α] (m y : ℕ → α) (n : ℕ)
    (h : ∀ i < 2*n, 2 * y i = m i + m (i+1)) :
    (∑ i ∈ Finset.range n, (2 * y (2*i) - 2 * y (2*i+1))) = m 0 - m (2*n) := by
  calc
    _ = ∑ i ∈ Finset.range n, (-m (2*(i+1)) - -m (2*i)) := by
      apply Finset.sum_congr rfl
      intro i hi
      have lt := Finset.mem_range.mp hi
      rw [h (2*i) (by omega), h (2*i+1) (by omega),
          show 2*(i+1) = 2*i+1+1 by omega]
      grind
    _ = _ := by
      rw [flux_line (fun i => -m (2*i)) n]
      simp [sub_eq_add_neg, add_comm]

/-- 从任意单元序列构造共享节点。起点取零，仅提供一个原像。 -/
def liftPairs {α : Type*} [CommRing α] (y : ℕ → α) : ℕ → α
  | 0 => 0
  | n+1 => 2 * y n - liftPairs y n

theorem liftPairs_sum {α : Type*} [CommRing α] (y : ℕ → α) (i : ℕ) :
    liftPairs y i + liftPairs y (i+1) = 2 * y i := by
  simp only [liftPairs]
  grind

/-- 内部索引从零重新编号。三轴依次提升，八角共用同一三维数组。
    内部单元只用内节点，不约束另外附加的容器外壁。 -/
theorem interior_cube_lift {α : Type*} [CommRing α] (y : ℕ → ℕ → ℕ → α) :
    ∃ p : ℕ → ℕ → ℕ → α, ∀ i j k,
      let edge := fun a b => p a b k + p a b (k+1)
      let face := fun a => edge a j + edge a (j+1)
      face i + face (i+1) = 8 * y i j k := by
  let u := fun i j k => liftPairs (fun a => y a j k) i
  let v := fun i j k => liftPairs (fun b => u i b k) j
  refine ⟨fun i j k => liftPairs (v i j) k, ?_⟩
  intro i j k
  dsimp only
  simp only [liftPairs_sum, ← mul_add, v, u]
  grind

/-- 由中段偶数列的交错和得到两侧内面必须满足的等式。 -/
theorem interior_face_gap {α : Type*} [CommRing α] (m y : ℕ → α) (n : ℕ)
    (h : ∀ i < 2*n, 2 * y i = m i + m (i+1)) :
    m 0 - (∑ i ∈ Finset.range n, (2 * y (2*i) - 2 * y (2*i+1))) - m (2*n) = 0 := by
  rw [cell_average_line m y n h, sub_sub_cancel, sub_self]

/-- 同一空间模板可分别缩放、平移。锚定后每个二阶行列式为零，
    即使存在零倍率或重复锚值也不需除法。 -/
theorem pressure_template_minor {α : Type*} [CommRing α]
    (x y z a b s t : α) :
    pressureDifference (a*x+s) (a*y+s) * pressureDifference (b*z+t) (b*y+t)
    - pressureDifference (b*x+t) (b*y+t) * pressureDifference (a*z+s) (a*y+s) = 0 := by
  simp only [pressureDifference_add_right]
  unfold pressureDifference
  grind

/-- 直积体距离的分支。两个方向均在外侧时，角部距离通过参数传入。 -/
def prismDistance {α : Type*} [LinearOrder α] [Zero α]
    (corner : α → α → α) (s b : α) : α :=
  if 0 < s ∧ 0 < b then corner s b else max s b

/-- 内层没有越过端盖，且距中心更近。把该层截断过的侧距当作侧距，
    不改变外层的距离公式。角部公式无需展开。 -/
theorem prismDistance_from_slice {α : Type*} [LinearOrder α] [Zero α]
    (corner : α → α → α) (s c b : α) (hc : c ≤ 0) (hb : c ≤ b) :
    prismDistance corner (prismDistance corner s c) b = prismDistance corner s b := by
  have inner : prismDistance corner s c = max s c := by
    simp [prismDistance, not_lt.mpr hc]
  rw [inner]
  rcases le_total c s with h | h
  · rw [max_eq_left h]
  · rw [max_eq_right h]
    have hs := h.trans hc
    simp [prismDistance, not_lt.mpr hc, not_lt.mpr hs, max_eq_right hb,
      max_eq_right (h.trans hb)]

/-- 复用中层代换。任意端盖层的 max 分支落在闭区间，
    等价于两个上界，加上未被端盖满足时的下界。 -/
theorem prism_inner_interval {α : Type*} [LinearOrder α] [Zero α]
    (corner : α → α → α) (s c b l u : α) (hc : c ≤ 0) (hb : c ≤ b)
    (hs : s ≤ 0) :
    let y := prismDistance corner (prismDistance corner s c) b
    (l ≤ y ∧ y ≤ u) ↔ b ≤ u ∧ s ≤ u ∧ (b < l → l ≤ s) := by
  dsimp only
  rw [prismDistance_from_slice corner s c b hc hb]
  have flat : prismDistance corner s b = max s b := by
    simp [prismDistance, not_lt.mpr hs]
  rw [flat, le_max_iff, max_le_iff]
  constructor
  · rintro ⟨h, hsu, hbu⟩
    exact ⟨hbu, hsu, fun hbl => h.resolve_right (not_le.mpr hbl)⟩
  · rintro ⟨hbu, hsu, h⟩
    exact ⟨(lt_or_ge b l).imp h id, hsu, hbu⟩

/-- 单位法向 (u,v) 和切向 (-v,u) 下，到直线上参数 (a,b) 的平方距离。
    不包含最近端点选择或方向余弦近似。 -/
theorem segment_projection_sq {α : Type*} [CommRing α] (x y u v a b : α)
    (unit : u*u + v*v = 1) :
    (x - (a*u - b*v))^2 + (y - (a*v + b*u))^2 =
    (x*u + y*v - a)^2 + (y*u - x*v - b)^2 := by
  grind

/-- 量化顶点后边长不再相等。在边内投影分支可直接使用叉积，
    不需要预先把边向量 (u,v) 归一化。 -/
theorem segment_cross_sq {α : Type*} [CommRing α] (x y u v : α) :
    (x^2 + y^2) * (u^2 + v^2) - (x*u + y*v)^2 = (x*v - y*u)^2 := by
  grind

/-- 低于某阈值便判为内部。只要两组极值可达，任意向下封闭的规则
    对全部样本判定正确，当且仅当它能分开两个极值。允许开或闭边界。 -/
theorem mask_interval_iff {ι α : Type*} [LinearOrder α]
    (t : ι → α) (zero : ι → Prop) (lo hi : ι)
    (zl : zero lo) (nh : ¬zero hi)
    (upper : ∀ i, zero i → t i ≤ t lo) (lower : ∀ i, ¬zero i → t hi ≤ t i)
    (inside : α → Prop) (down : ∀ x y, x ≤ y → inside y → inside x) :
    (∀ i, zero i ↔ inside (t i)) ↔ inside (t lo) ∧ ¬inside (t hi) := by
  classical
  constructor
  · intro h
    exact ⟨(h lo).mp zl, fun hy => nh ((h hi).mpr hy)⟩
  · rintro ⟨hl, hh⟩ i
    constructor
    · intro hz
      exact down _ _ (upper i hz) hl
    · intro h
      by_contra hn
      exact hh (down _ _ (lower i hn) h)

/-- 有向四边形在 yz 平面的两倍投影面积。循环边和与对角线叉积等价。 -/
theorem quad_area_x {α : Type*} [CommRing α] (a b c d z w v u : α) :
    (a*w - z*b) + (b*v - w*c) + (c*u - v*d) + (d*z - u*a) =
      (c-a)*(u-w) - (v-z)*(d-b) := by
  grind

/-- 顶盖四点 y 坐标相同时，x 方向的常速乘以两倍有向投影面积为零。 -/
theorem planar_lid_flux {α : Type*} [CommRing α] (h z w v u speed : α) :
    speed * ((h*w - z*h) + (h*v - w*h) + (h*u - v*h) + (h*z - u*h)) = 0 := by
  rw [quad_area_x]
  simp

/-- e 为参考减基线，d 为变体减基线。向量场将单元与分量合成同一索引。
    t=1 评价实际变化，任意 t 只诊断方向。 -/
def responseLoss {α ι : Type*} [CommRing α] (xs : List ι)
    (w e d : ι → α) (t : α) : α :=
  (xs.map fun i => w i * (e i - t * d i)^2).sum

theorem response_quadratic {α ι : Type*} [CommRing α] (xs : List ι)
    (w e d : ι → α) (t : α) :
    responseLoss xs w e d t =
      (xs.map fun i => w i * (e i)^2).sum +
      t^2 * (xs.map fun i => w i * (d i)^2).sum -
      2*t * (xs.map fun i => w i * e i * d i).sum := by
  unfold responseLoss
  induction xs with
  | nil => simp
  | cons i ys ih =>
    simp only [List.map_cons, List.sum_cons]
    rw [ih]
    grind

/-- 给定正规方程 s D = B，把任意系数相对 s 的额外平方损失写成平方项。 -/
theorem response_fit_excess {α ι : Type*} [CommRing α] (xs : List ι)
    (w e d : ι → α) (s t : α)
    (normal : s * (xs.map fun i => w i * (d i)^2).sum =
      (xs.map fun i => w i * e i * d i).sum) :
    responseLoss xs w e d t - responseLoss xs w e d s =
      (xs.map fun i => w i * (d i)^2).sum * (t-s)^2 := by
  rw [response_quadratic, response_quadratic, ← normal]
  grind

theorem response_fit_min {α ι : Type*} [Field α] [LinearOrder α] [IsStrictOrderedRing α]
    (xs : List ι) (w e d : ι → α) (t : α)
    (positive : 0 < (xs.map fun i => w i * (d i)^2).sum) :
    responseLoss xs w e d
      ((xs.map fun i => w i * e i * d i).sum / (xs.map fun i => w i * (d i)^2).sum)
      ≤ responseLoss xs w e d t := by
  rw [← sub_nonneg, response_fit_excess xs w e d _ t (div_mul_cancel₀ _ positive.ne')]
  exact mul_nonneg positive.le (sq_nonneg _)

/-- 两个同尺度参考距离 a,b 与相互距离 d。两条三角不等式控制距离之差。 -/
theorem paired_distance_contrast {α : Type*} [CommRing α] [LinearOrder α]
    [IsStrictOrderedRing α] {a b d : α}
    (ha : a ≤ d + b) (hb : b ≤ d + a) : |a - b| ≤ d := by
  rw [abs_le]
  constructor
  · rw [neg_le_sub_iff_le_add]
    grind
  · exact sub_le_iff_le_add.mpr ha

/-- 将方向差界传到各有舍入误差的表格读数。 -/
theorem stored_pair_contrast {α : Type*} [CommRing α] [LinearOrder α]
    [IsStrictOrderedRing α] {x y a b d r s : α}
    (hx : |x - a| ≤ r) (hy : |y - b| ≤ s)
    (ha : a ≤ d + b) (hb : b ≤ d + a) :
    |x - y| ≤ d + (r + s) :=
  stored_distance_jump hx hy (paired_distance_contrast ha hb)

/-- 标量反例。两个读数相同，离零参考的距离仍可超过任意给定上界。 -/
theorem paired_distance_no_cap {α : Type*} [CommRing α] [LinearOrder α]
    [IsStrictOrderedRing α] (cap : α) :
    ∃ x y : α, |x - y| = 0 ∧ cap < |x - 0| ∧ cap < |y - 0| := by
  have h : cap < |cap + 1 - 0| := by
    rw [sub_zero]
    exact lt_of_lt_of_le (lt_add_one cap) (le_abs_self _)
  exact ⟨cap + 1, cap + 1, by simp, h, h⟩

end FluidMath
