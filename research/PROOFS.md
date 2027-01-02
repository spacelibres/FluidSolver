# 证明与实现核验

## P1-PRESSURE · 共同平移下的有向压差

[Lean 定义与证明](../proofs/FluidMath/Pressure.lean) · [Rust 实现](../crates/fluid-core/src/lib.rs) · [集成测试](../crates/fluid-core/tests/pressure.rs) · [工具链与重建](ENVIRONMENT.md)

**问题**　两个测点均用同一单位的运动学压力，分别为 p、q。以第二点为参考，定义有向压差 Δ(p,q)=p−q。对两个测点使用同一个偏移 c 时，精确压差是否改变？

**命题**　`FluidMath.pressureDifference_add_right`。对任意加法交换群 α 和任意 p、q、c∈α，都有 Δ(p+c,q+c)=Δ(p,q)。证明展开定义后使用 Mathlib 的 `add_sub_add_right_eq_sub`。取整数 p=3、q=1、c=7 可实例化，结果为 2。物理应用取实数并固定单位 m²/s²。数值本身不携带坐标或密度，物理输入的同量纲、同基准由调用者确认。

**证据**　2027-01-02 以 0.0.5 首次验收，M2 仅限上述恒等式。Lean 4.37.1 的 `#print axioms` 只列出 `propext`（命题外延性）。`#check` 的变量、群结构和左右两侧与上述命题一致。根模块公开导出定义和定理。在新的项目输出目录重新构建并核验整数实例。没有自设公理或遗留证明目标。

**有限精度核对**　Rust 的 `KinematicPressure` 接受有限的二进制 64 位浮点数。构造时拒绝 NaN 和正负无穷，减法发生非有限溢出时返回 `None`。下表是集成测试中的精确可复核输入，平移在构造数值前完成。

| 原始 p、q | 共同偏移 | 精确压差 | Rust 结果 |
|---|---:|---:|---:|
| 1、0 | 32 | 1 | 1 |
| 1、0 | 2⁵³ | 1 | 0 |

第二行中 2⁵³ 处相邻更大浮点数间距为 2。加 1 的结果在舍入到最近、平局取偶时变回 2⁵³，两个操作数在减法前已相同。该例反驳了把恒等式无条件推广到浮点运算的说法。有限值检查无法恢复已丢失的信息。

**边界**　命题仅涉及共同加常数下的压差。不证明固定压力边界允许平移，不提供未知基准，不证明绝对压力精度、带权零均值、流场解的存在性或 Rust 与实数运算等价。第 4.3 节的空间变化压力校准与 T1–T3 均须另验。

## P2-PRESSURE · 从一个参考点恢复全部压差关系

### D16 检验约定

沿用 [D16 的四个发现工况](D16_AUDIT.md)和原始单元顺序。取原始运动学压力与逐点减去本场体积加权平均值的 binary64 数组。分别以零起点下的第一行与最后一行为锚点。对每场报告以普通浮点减法得到的不等数、以存储位精确计算的不等数、最大绝对压差偏差的二进制指数。检查两个锚点下“全部精确一致”的真假相同，不预设偏差大小。逐点舍入可能破坏精确共同平移。不将该判据作为求解精度阈值。

### 从已有结论生成新命题

令 Δ(p,q)=p−q，p、q 为同一非空索引集上的两个场，a 为其中一点。精确对象可取任意加法交换群。应用时两组测点须逐一对应，压力单位和物理域一致。以下是由 P1-PRESSURE 继续推导并在 [Lean 源码](../proofs/FluidMath/PressureAnchor.lean)中复用的结论。

| 新定理 | 由何而来 | 数学回译 |
|---|---|---|
| pressureDifference_rebase | 共同偏移取 −r | Δ(Δ(x,r),Δ(y,r)) = Δ(x,y) |
| pressureDifference_all_iff_anchor | 对 p、q 分别应用上一条 | 全部有向点对的压差相等，当且仅当每一点到同一锚点 a 的压差相等 |
| pressureDifference_anchor_iff_shift | 构造常数 −q(a)+p(a)，逆向用共同偏移定理 | 锚点检查成立，当且仅当存在常数 c，使任意 i 都有 p(i)=q(i)+c |
| pressureDifference_all_iff_shift | 合成两条等价关系 | 全部点对的压差相等，当且仅当两场相差一个常数 |

有 n 个位置时，检验精确相等只需比较 n−1 个非锚点，无须枚举 n(n−1) 个有向非对角点对。单点自动满足，空场没有可选锚点。若压力在出口已有固定参考，该检验不能授权改变边界。点对误差在容差范围内的判据也不能直接沿用这个等价命题。

2027-01-02 使用锁定的 Lean 4 与 Mathlib4，通过 `proofs/` 下的 `lake --wfail build` 与 `lake env lean FluidMath/PressureAnchorChecks.lean`。四条定理的 `#print axioms` 都只列出 propext。[核验文件](../proofs/FluidMath/PressureAnchorChecks.lean)还验证了整数场的共同偏移实例和两点间不存在共同偏移的反例。等级 M2，仅覆盖精确恒等式与等价关系，不证明 Rust 代码正确，也不替代 T1–T3。

### 数值反例与独立检查

[Rust 离线诊断](../crates/fluid-data/src/pressure_anchor.rs)把有限 binary64 的存储值写成 2⁻¹⁰⁷⁴ 的整数倍。对原始指数 E 不为零的数，把含隐藏位的整数尾数左移 E−1 位，并保留符号。次正规数直接使用尾数。按位转换之后，只在任意精度整数中计算 p(i)−q(i) 是否与锚点偏移相同。它检测的是已经保存的值，无法还原先前舍入丢失的信息。

[测试](../crates/fluid-data/tests/pressure_anchor.rs)中，p=(2⁵⁵,1,0)，q=(2⁵⁵,0,0)。以首点作锚，普通浮点压差逐项相等，但后两点的压差分别为 1 和 0。精确存储值检查检出矛盾。另枚举三点、各点取 −2 至 2 的全部 15,625 对场，每对验证三个锚点，结论与独立小整数全点对枚举一致。另测正负零、最小次正规数、正规边界、差值溢出及非法输入。

### D16 实测

| Re | 普通减法不等数，首 / 尾 | 存储值精确不等数，首 / 尾 | 最大绝对差的二进制指数，首 / 尾 |
|---:|---:|---:|---:|
| 100 | 821 / 284 | 33,003 / 110,464 | −54 / −53 |
| 400 | 25,235 / 0 | 58,364 / 110,234 | −56 / −55 |
| 1000 | 59 / 42 | 439 / 110,195 | −55 / −54 |
| 2000 | 2,435 / 410 | 3,396 / 110,544 | −56 / −55 |

每例共 110,592 个位置，锚点自身不计作冲突。指数 k 表示最大偏差落在 [2ᵏ,2ᵏ⁺¹) m²/s²。八次最大偏差均小于 2⁻⁵² m²/s²。计数受锚点影响，精确检查中“全部一致”在每种选择下都为假。Re=400 末点示例直接推翻了“普通浮点减法全相等就等于精确平移”的假设，不能把这些末位差异解释为流场求解误差。

第二条路径将 D16 每个数乘以 2¹¹⁰，逐个检查无小数部分、绝对值小于 2¹²⁴ 及可逆性，再用 i128 分别求两场相对锚点的压差。所有不等数、首个矛盾位置和最大偏差指数均一致。此缩放方式仅适用于通过这些范围检查的数据。运行 `cargo run --locked --release -p fluid-data --example pressure_anchor` 复现表格，运行 `cargo test --locked --release -p fluid-data --lib pressure_anchor -- --ignored` 复核。见[运行记录](EXPERIMENTS.jsonl)。

## P2-FLUX · 由标量误差界构造通量排零判据

[原问题](FLUX_ROUNDING.md) · [Lean 定理](../proofs/FluidMath/Enclosure.lean) · [公理与实例](../proofs/FluidMath/EnclosureChecks.lean)

在具有相容严格序的线性有序交换环中，若真实值 x、y 与中心 a、b 的差的绝对值分别不超过 r、s，则加减结果相对中心和或差的误差不超过 r+s。乘积误差不超过 r(|b|+s)+|a|s。对任一满足界限的值 x，若半径严格小于中心的绝对值，则 x 不为零。这一条不需要序与乘法相容。链式应用前三条传播各个三重积与和的界，最后一条给出拒绝条件。半径等于中心绝对值时，零是允许值。

2027-01-02 用 `lake --wfail build` 和 `lake env lean FluidMath/EnclosureChecks.lean` 检查通过。加减乘三条列出 propext、Classical.choice、Quot.sound，排零仅列出 propext。整数实例包含严格排零与非严格边界反例。等级 M2，核验的是标量递推规则。未在 Lean 内证明 binary32 舍入单元、VTK 数据、几何离散、整个求和循环或 Rust 实现的正确性。

## P2-ORDER · 从单锚判据推出顺序无关性

[新定理](../proofs/FluidMath/PressureOrder.lean)复用 pressureDifference_all_iff_anchor。在加法交换群上，任一覆盖所有非锚点的顺序中，每项对锚点的压差都相等，当且仅当所有点对的压差相等。锚点本身由自减为零消去。定理允许重复。Rust 接口额外禁止重复以锁定最坏比较次数。[整数反例](../proofs/FluidMath/PressureOrderChecks.lean)只检查锚点，漏掉唯一非锚点，给出局部通过但全局不等的见证。

2027-01-02 执行 `lake --wfail build` 及 `lake env lean FluidMath/PressureOrderChecks.lean` 通过，依赖 propext、Classical.choice、Quot.sound。等级 M2。[Rust 合成对照](ISOLATION.md)另查有限例。未证明 Wasm 隔离、Rust 循环、压力容差或一般浮点舍入。

## P2-COVER · 从检查顺序到采样上界

从[单锚顺序证明](../proofs/FluidMath/PressureOrder.lean)抽出[覆盖引理](../proofs/FluidMath/Coverage.lean)。extendChecks 在已查部分满足性质的前提下，将全域检查化成核对未查部分。单锚检验中唯一可能漏掉的是锚点，性质由自减为零给出。sampledPeak_iff_unseen 用相同引理推出，某个采样极大点是全域极大点，当且仅当所有漏采点的值不超过它。allZeroBounds_iff_coverage 则说明，若要对任意自然数值场从采样零上界推出全域零上界，必须且只须完整覆盖。反向构造取已查处为零、遗漏处为一。

2027-01-02 执行 `lake --wfail build`、`lake env lean FluidMath/CoverageChecks.lean` 和 `lake env lean FluidMath/PressureOrderChecks.lean`。三条新命题和原顺序定理均列出 propext、Classical.choice、Quot.sound。[反例与公理检查](../proofs/FluidMath/CoverageChecks.lean)同次通过。等级 M2。证明的类型域由调用方指定，未形式化三角扇、顶点包围、VTK 读取、整数位拆分或 Rust 实现。[D01 实例](SECTION_PEAK.md)独立核对数值与集合条件。

## P2-PIPE · 三角面心与中点公式

[Lean 证明](../proofs/FluidMath/PipeMoment.lean)在交换环上先证去分母的三中点恒等式与三对顶点差平方和恒等式，再在有相容严格序的线性有序交换环中复用两式及平方非负性，验证偏差符号。2027-01-02 用 `lake --wfail build` 和 `lake env lean FluidMath/PipeMomentChecks.lean` 通过。[公理核查](../proofs/FluidMath/PipeMomentChecks.lean)三式均列出 propext、Classical.choice、Quot.sound。等级 M2。未形式化参考三角形积分、坐标变换、浮点计算或物理边界条件。[D15 校准](PIPE_GEOMETRY.md)另以 Rust 检查实际网格与求积。

## P2-PAIR · 从同配置比较到交叉比较

[配对次序证明](../proofs/FluidMath/PairOrder.lean)在带相容严格序的线性有序交换环上处理任意指标集。若每一配置 i 都满足 aᵢ − bᵢ > r，且所有 i、j 都有 bⱼ − bᵢ ≤ r，则任意交叉配对都有 aᵢ > bⱼ。只用一侧极差就足够。交换两组即可处理反向排序。第二条定理将差的下限提高为 r + (s + t)，复用第一条和 enclosure_sub。若另有两侧分别不超过 s、t 的逐项绝对误差界，则扰动后的交叉比较仍成立。

2027-01-02 经 `lake --wfail build` 与 `lake env lean FluidMath/PairOrderChecks.lean` 核查。[两条定理](../proofs/FluidMath/PairOrderChecks.lean)均只列出 propext、Classical.choice、Quot.sound。等级 M2。[D03 数据](POROUS_AUDIT.md)另由 Rust 直接检查浮点次序。尚无真实求积误差界，不套用第二条定理作物理结论。

## P2-SCALE · 距离误差、动量尺度与块内变化

[FieldScale](../proofs/FluidMath/FieldScale.lean)中，stored_distance_jump 复用 enclosure_sub 和绝对值三角不等式，把未舍入值的相邻跳差上限扩为步长上限加两个端点误差。距离是同一集合的精确距离且邻点实际相隔给定步长，属于应用层前提。momentum_same_scale 复用 pressureDifference_add_right，在域上证明压力共同平移和非零步长下保持 a/h 的缩放都不改变标量动量项。block_energy 对任意有限列表在交换环上归纳，若离均差之和为零，则平方和等于离均差平方和加上重复均值的平方和。分量相加即可用于块向量。

2027-01-02 通过 `lake --wfail build` 和 `lake env lean FluidMath/FieldScaleChecks.lean`。[三项检查](../proofs/FluidMath/FieldScaleChecks.lean)均只列出 propext、Classical.choice、Quot.sound。等级 M2。未形式化距离生成、浮点区间、读写和求解器。对[D02 的使用](FLOWBENCH_SCALE.md)另行核查前提、反例和数值分解误差。

## P2-SCORE · 核查顺序与冲突计数

[评分证明](../proofs/FluidMath/PressureScore.lean)在可判等的加法交换群上把评分定义为相对同一锚点的压差冲突项数。pressureScore_perm 对任意排列复用列表过滤的排列性质，得到计数不变。保留重数是充分条件。仅覆盖时，重复一个冲突点就可能改变计数。pressureScore_zero_iff_all 以列表所含位置的子类型为指标，复用 pressureDifference_order_iff_all，证明覆盖所有非锚点时零冲突当且仅当全体有向压差相等。

2027-01-02 执行 `lake --wfail build` 和 `lake env lean FluidMath/PressureScoreChecks.lean`。[公理核验](../proofs/FluidMath/PressureScoreChecks.lean)中，排列计数定理只列出 propext、Quot.sound，零冲突等价定理另列 Classical.choice。等级 M2。[受限进程试验](PROCESS_ISOLATION.md)用 64 个位置和小整数实现，两侧差均在 i32 表示范围内。未形式化 Rust 到 Lean 的精化、操作系统权限或实际流场评分。

## 分区与排序翻转

[FieldScale](../proofs/FluidMath/FieldScale.lean) 的 `gap_partition` 对任意列表、布尔分区和交换环值的逐点差额，证明总和等于两区之和。由此得到 `gap_reversal`，在线序严格有序交换环上，总差额为正当且仅当近区差额大于补集差额的相反数。补集支持 A 时，后者恰为 A 的优势。重复点按出现次数计，空列表亦成立。

2027-01-02 运行 `lake --wfail build` 和 `lake env lean FluidMath/FieldScaleChecks.lean`。[公理检查文件](../proofs/FluidMath/FieldScaleChecks.lean)显示第一条仅含 propext，第二条另含 Classical.choice、Quot.sound。等级 M2。[D02 分区](FLOWBENCH_NEIGHBORHOOD.md)取两种残差向量的平方范数差作逐点差额。精确恒等式未验证浮点累加、距离实现或所选物理模型。

## 动量残差平方和的交叉项

[FieldScale](../proofs/FluidMath/FieldScale.lean) 对交换环上的单分量定义 `momentumEnergy`。定理 `momentum_gap_expand` 展开两档联合差额，消去相同的对流平方项。`momentum_interaction` 证明固定黏性系数改变压力的两次效应之差等于 −2GT。两式按分量逐点适用。`gap_remove_iff` 复用 `gap_partition`，在线序严格有序交换环上给出扣除差集指定项后整体转正的充要条件。

2027-01-02 执行 `lake --wfail build` 与 `lake env lean FluidMath/FieldScaleChecks.lean`。三条新增定理的[公理检查](../proofs/FluidMath/FieldScaleChecks.lean)均只列 propext、Classical.choice、Quot.sound。等级 M2。适用边界见 [D02 交叉项实验](FLOWBENCH_BALANCE.md)，不保证浮点计算、观测误差模型或原始物理含义。

## 交错网格上的共享面与压力修正

[FaceFlux](../proofs/FluidMath/FaceFlux.lean) 的 `flux_line` 用归纳消去一条线上的共享内面。`closed_flux` 复用它，对有限条两端通量相同的线求和得到零。三维规则网格的三个方向可用带方向的线索引合并。命题只涉及加法交换群上的精确有向通量。`corrected_gradient` 复用 `pressureDifference_add_right`，证明两侧散度修正相同时，去共同均值及共同修正不改变面压差。

2027-01-02 运行 `lake --wfail build` 和 `lake env lean FluidMath/FaceFluxChecks.lean`。[公理核对](../proofs/FluidMath/FaceFluxChecks.lean)前两项仅列 propext、Classical.choice、Quot.sound，第三项仅列 propext。等级 M2。未证明浮点守恒或迭代稳定性。[校准检查](MAC_CAVITY.md)保留单个面速度扰动，全域抵消仍伴随非零局部散度。

## 面通量合并与带权压力零点

[FaceFlux](../proofs/FluidMath/FaceFlux.lean) 的 `bundled_flux` 对截面中任意有限条等长线复用 `flux_line`，把各线逐格有向体积流率差的总和化为两端流率和之差。取四条线、每条两格，按三个方向相加就是八格合并的守恒关系。细面面积是粗面的四分之一，粗格体积是细格的八倍，因此面速度取四个细面均值时，粗格散度为八个细格散度的均值。形式化部分止于体积流率求和，面积体积换算及下标映射由[单面扰动与实测](CAVITY_REFINEMENT.md)核对。

[FieldScale](../proofs/FluidMath/FieldScale.lean) 的 `gauge_energy_shift` 用加权中心化条件推广此前等权分解。若压力差减去 m 后的加权和为零，改用 s 会使加权平方差增加权重和乘 (m−s)²。实数、正总体积下，m 因此是唯一最小点。等式对精确交换环证明，最小性为实数上的推论。不能据此在单独区域各自重置压力基准。

2027-01-02 执行 `lake --wfail build` 与 `lake env lean FluidMath/FaceFluxChecks.lean`，两条新增定理的[公理核查](../proofs/FluidMath/FaceFluxChecks.lean)均只列 propext、Classical.choice、Quot.sound。等级 M2。

## 两区压力分解

[FieldScale](../proofs/FluidMath/FieldScale.lean) 的 `pressure_partition` 将 `gauge_energy_shift` 分别用于两列带权数据。给定各自的加权中心化条件和任意共同基准，两列合并后的平方和等于区内平方和加两个均压偏移项。未要求两区等权。定理不证明给定网格索引互斥完备，区域划分、浮点累加及权重正性另由[分区实测](CAVITY_EDGE.md)检查。

2027-01-02 通过 `lake --wfail build` 与 `lake env lean FluidMath/FaceFluxChecks.lean`。[公理核查](../proofs/FluidMath/FaceFluxChecks.lean)仅列 propext、Classical.choice、Quot.sound。等级 M2。

## 剖面旋转和绝对值不等

[FieldScale](../proofs/FluidMath/FieldScale.lean) 的 `profile_rotate` 在交换环上证明同时旋转两组速度不改变差向量的平方范数。`profile_magnitude_ne` 在有序环上复用 `enclosure_add`、`enclosure_sub` 与 `enclosure_excludes_zero`。若两值与名义值的偏差各有上界，且两半径之和分别小于名义和与名义差的绝对值，实际值就不可能同号相等或反号相等。

[逐点核对](CAVITY_SPECTRAL.md)在 Rust 里用区间和差之积的符号再区分谁大谁小。证明没有验证表格转录、牛顿插值程序或浮点区间实现。2027-01-02 通过 `lake --wfail build` 与 `lake env lean FluidMath/FaceFluxChecks.lean`。[公理核查](../proofs/FluidMath/FaceFluxChecks.lean)两条定理只列 propext、Classical.choice、Quot.sound。等级 M2。

## 评分中的参考平移与权重变化

[FieldScale](../proofs/FluidMath/FieldScale.lean) 的 `score_reference_shift` 复用 `pressureDifference_add_right`。对给定权重，若压差 d 减 m 后的加权和为零，则把参考压力加 c、中心改为 m−c，中心化条件与加权平方和保持。实数上总权为正时这个中心即新的加权平均。

`weight_gap_centered` 说明若两组权重总和相等，两组加权和之差等于逐点权重差乘以相对任意共同基准的局部偏离再求和。应用于[流场演练](FIELD_ISOLATION.md)时，先将各组权重分别归一，局部量取速度模平方。这一等式不保证更换权重无影响。精确证明不涵盖浮点舍入、网格读取、Windows 进程或参考场质量。

2027-01-02 通过 `lake --wfail build` 与 `lake env lean FluidMath/FaceFluxChecks.lean`。[公理检查](../proofs/FluidMath/FaceFluxChecks.lean)前者列 propext、Quot.sound，后者另列 Classical.choice。等级 M2。

## 动量效应的双路计算

[FieldScale](../proofs/FluidMath/FieldScale.lean) 的 `momentum_effect` 将两组系数的平方差化成残差差与残差和的乘积。给定 C、G、T，残差之差中 C 直接消去。`momentum_interaction_sum` 复用逐点 `momentum_interaction`，在有限列表上证明两个压力效应的差等于 −2GT 的总和。对所有分量和格点按列表展开即可。两个命题不要求未知量统计独立。

[步幅复核](FLOWBENCH_STRIDES.md)逐项检查两条数值路径，区间外扩和掩码仍由 Rust 测试。2027-01-02 通过 `lake --wfail build` 与 `lake env lean FluidMath/FieldScaleChecks.lean`。[公理核查](../proofs/FluidMath/FieldScaleChecks.lean)两条新命题仅列 propext、Classical.choice、Quot.sound。等级 M2。

## 偶数单元列的端面必要条件

[FieldScale](../proofs/FluidMath/FieldScale.lean) 的 `cell_average_line` 复用 [FaceFlux](../proofs/FluidMath/FaceFlux.lean) 的 `flux_line`。在交换环上，若 2n 个单元均满足 2yᵢ = mᵢ + mᵢ₊₁，将两项之差写成负偶数面均值的前向差，就得到 m₀ − m₂ₙ。适用于 n = 0。无需假设面均值单调、速度光滑或物理模型稳态。不能反推三维节点兼容性。

[端面核查](FLOWBENCH_RAYS.md)取 n = 64。首次构建未导入 ring 策略，改用现有 grind。2027-01-02 通过 `lake --wfail build`，`lake env lean FluidMath/FieldScaleChecks.lean` 仅列 propext、Classical.choice、Quot.sound。等级 M2。整数分桶、误差敏感性和实际采样语义均不在本命题内。

## 几何最近距离的剪枝

[Coverage](../proofs/FluidMath/Coverage.lean) 的 `nearest_of_pruned` 复用 `extendChecks`。对任意预序，已检查集合中存在最小代价候选。对每个未检查元素，如果最终候选不差于剪枝时的候选，后者不超过当时的下界，且下界不超过该元素的实际代价，则最终候选在全集仍取最小代价。允许并列，不能据此唯一识别最近三角形。

用于 [D01 外壁](ANEUMO_REGISTRATION.md)时，代价是向下取整的点到闭三角形距离平方。整数盒距离平方作下界，候选更新只取较小代价。该对应关系由实现、合成测试及抽点穷举检查。定理没有形式化三角形投影、树的构造或坐标误差。2027-01-02 通过 `lake --wfail build` 及 `lake env lean FluidMath/CoverageChecks.lean`，[公理核查](../proofs/FluidMath/CoverageChecks.lean)仅列 propext、Classical.choice、Quot.sound。等级 M2。

## 网距舍入下的平方判据

[Enclosure](../proofs/FluidMath/Enclosure.lean) 的 `square_margin` 在与 `enclosure_mul` 相同的有序交换环上，把 |x−a| ≤ r、|c−d| ≤ s 传入乘积与相减引理。若 a²−d ≥ r(|a|+r)+|a|r+s，则 c ≤ x²。余量不够时结论未定，需重新精算。

[核验文件](../proofs/FluidMath/EnclosureChecks.lean)取共同分母 300000，名义网距分子 5001，半径 1。配置步长给出 c=d=5400000。另以 `rounded_spacing_reversal` 单独证明[较大步长反例](literature/CAVITY_ATTACHMENTS.md)。2027-01-02 通过 `lake --wfail build` 与 `lake env lean FluidMath/EnclosureChecks.lean`。通用定理仅列 propext、Classical.choice、Quot.sound，反例不依赖公理。等级 M2，仅限精确标量命题。

## 内部单元的共享节点构造与两端约束

[FieldScale](../proofs/FluidMath/FieldScale.lean) 在交换环上以 `liftPairs_sum` 对三个坐标依次消去相邻和，得到 `interior_cube_lift`。命题为八角和等于八倍单元值，解释为平均时取实数。在 `interior_face_gap` 中复用 `cell_average_line`，取 n=62 并以原编号 2 为起点即得[两端差额](FLOWBENCH_OVERWRITE.md)。没有在 Lean 中形式化近壁单调区间、数据读取或整数实现。

2027-01-02 首次改写误把函数值作等式，改为展开递推定义。通过 `lake --wfail build` 与 `lake env lean FluidMath/FieldScaleChecks.lean`，[三项公理查询](../proofs/FluidMath/FieldScaleChecks.lean)仅列 propext、Classical.choice、Quot.sound。等级 M2。

## 节点支撑的存在性

[Coverage](../proofs/FluidMath/Coverage.lean) 中 `support_iff_safe_corner` 允许任意单元与节点邻接关系、部分单元未观测。对每个已观测单元要求其活跃当且仅当至少一个相邻节点活跃。存在全局一致的节点标记，等价于每个已观测活跃单元都至少有一个不接触已观测非活跃单元的节点。充分性直接用全体符合限制的节点构造。该命题没有距离、数值或求和假设。

2027-01-02 通过 `lake --wfail build` 与 `lake env lean FluidMath/CoverageChecks.lean`，[公理核查](../proofs/FluidMath/CoverageChecks.lean)显示本定理不依赖公理。等级 M2。应用于[压力布尔对照](FLOWBENCH_SUPPORT.md)时原点不参与约束。未形式化 Rust 索引与局部插值的距离前提。

## 跨工况压力的共同模板

[FieldScale](../proofs/FluidMath/FieldScale.lean) 的 `pressure_template_minor` 在交换环上复用 `pressureDifference_add_right`，消去两场各自的加法偏移，再证明同一组三个模板值分别乘任意因子后，两列锚定压差组成的二阶行列式为零。没有除法，不要求锚点分离。仅为必要条件，不能以未拒绝推断模板存在。[D02 应用](FLOWBENCH_FILL.md)的舍入和整数端点另由 Rust 核查。

2027-01-02 首次同时展开压差定义使平移引理未被使用，改为先用引理再展开。通过 `lake --wfail build` 与 `lake env lean FluidMath/FieldScaleChecks.lean`。[公理核查](../proofs/FluidMath/FieldScaleChecks.lean)仅列 propext、Classical.choice、Quot.sound。等级 M2。

## 拉伸体中间层的代换

[FieldScale](../proofs/FluidMath/FieldScale.lean) 的 `prismDistance_from_slice` 在带零的线性序上形式化如下代换。侧距为 s，中间层与待查层的端盖距离分别为 c、b。若 c ≤ 0 且 c ≤ b，则先以中间层距离替代 s 再求待查层距离不改变结果。两距离均正时允许使用任意角部函数，其余取较大值。未证明欧氏距离公式、近似截面值或采样位置。[首组实测](FLOWBENCH_LAYOUT.md)另验区间相容性。

2027-01-02 通过 `lake --wfail build` 与 `lake env lean FluidMath/FieldScaleChecks.lean`，[公理查询](../proofs/FluidMath/FieldScaleChecks.lean)仅列 propext。等级 M2。

## 拉伸体端盖约束的逆向检验

[FieldScale](../proofs/FluidMath/FieldScale.lean) 的 `prism_inner_interval` 复用 `prismDistance_from_slice`。在非正侧距分支、c≤0 且 c≤b 时，代换所得距离落在 [l,u]，当且仅当 b≤u、s≤u 且 b<l 时 s≥l。只对该分支给出闭区间判据，不涉及外部平方分支、浮点表示或实际几何。[整列复核](FLOWBENCH_COLUMNS.md)另在 Rust 检查交集与回代。

2027-01-02 通过 `lake --wfail build` 及 `lake env lean FluidMath/FieldScaleChecks.lean`，[公理查询](../proofs/FluidMath/FieldScaleChecks.lean)仅列 propext。等级 M2。

## 点到直线的投影坐标

[FieldScale](../proofs/FluidMath/FieldScale.lean) 的 `segment_projection_sq` 以 u²+v²=1 为前提，在交换环中证明将点投影到 (u,v) 与 (−v,u) 后，两坐标相对 (a,b) 的平方差之和与原坐标下的平方距离相同。该命题不含投影参数截断、最近边选择、方向余弦近似或实际数据。[正棱柱检验](FLOWBENCH_POLYGON.md)另用有限线段及区间。

2027-01-02 通过 `lake --wfail build` 与 `lake env lean FluidMath/FieldScaleChecks.lean`，[公理检查](../proofs/FluidMath/FieldScaleChecks.lean)仅列 propext、Classical.choice、Quot.sound。等级 M2。

## 量化边的叉积

[FieldScale](../proofs/FluidMath/FieldScale.lean) 的 `segment_cross_sq` 在交换环中证明 (x²+y²)(u²+v²)−(xu+yv)²=(xv−yu)²。与上一轮按单位向量投影的形式不同，此式无需先将量化顶点间的向量归一化。用于实数距离时，仍须确认边非退化、投影在线段内。端点、整数量化和全场结果由 [Rust 另验](FLOWBENCH_VERTICES.md)。

2027-01-02 首次编辑重复尝试修改已更新的版本号，导致检查文件先于定理写入而报未定义。补全定理后通过 `lake --wfail build` 与 `lake env lean FluidMath/FieldScaleChecks.lean`。[公理查询](../proofs/FluidMath/FieldScaleChecks.lean)仅列 propext、Classical.choice、Quot.sound。等级 M2。

## 0.0.51 · 阈值分类的极值判据

[FieldScale](../proofs/FluidMath/FieldScale.lean) 的 `mask_interval_iff` 对任意线序及向下封闭的判别条件，证明给定两类各自可达的上、下极值后，全体分类正确等价于接受前者并拒绝后者。取阈值 ≤ d 或 < d 即得两种边界规则。该证明不负责证明几何模型、极值见证或 Rust 扫描无误，见[逐例核查](FLOWBENCH_MASK.md)。

2027-01-02 通过 `lake --wfail build` 与 `lake env lean FluidMath/FieldScaleChecks.lean`。[公理查询](../proofs/FluidMath/FieldScaleChecks.lean)仅列 propext、Classical.choice、Quot.sound。等级 M2。

## 0.0.53 · 内部面的关联与相消

[FaceFlux](../proofs/FluidMath/FaceFlux.lean) 的 `owner_neighbour_flux` 将逐线求和推广到任意有限单元集合与面集合。每面有一个集合内的 owner，内部面另有集合内的 neighbour。每面按同一个量分别加、减，交换求和后仅保留无邻居面。等式在加法交换群成立，不推断逐点守恒、网格正确、物理闭合或浮点精确抵消。[Rust](CAVITY_NATIVE.md)另核邻接、顶点绕序和局部量，并以边界相消而面值非零的样本检验。

2027-01-02 初次构建缺少交换求和及条件求和的 Mathlib 导入，补充 Sigma 与 Piecewise 并指明化简引理后，`lake --wfail build` 与 `lake env lean FluidMath/FaceFluxChecks.lean` 通过。[公理检查](../proofs/FluidMath/FaceFluxChecks.lean)只列 propext、Classical.choice、Quot.sound。等级 M2。

## 0.0.54 · 顶盖的投影面积

[FieldScale](../proofs/FluidMath/FieldScale.lean) 的 `quad_area_x` 在交换环上证明，按边顺序的 yz 鞋带和等于两条对角线在该平面上的行列式。复用该式证明 `planar_lid_flux`，当四个 y 坐标相等，沿 x 的常速乘以两倍有向投影面积为零。实数中可除以二得到对应的零通量结论。不承诺外部求解器具体采用这一公式，不断言逆命题或浮点求值无误。见[顶盖点表配对](CAVITY_RESTART.md)。

2027-01-02 通过 `lake --wfail build` 和 `lake env lean FluidMath/FieldScaleChecks.lean`，[公理检查](../proofs/FluidMath/FieldScaleChecks.lean)只列 propext、Classical.choice、Quot.sound。等级 M2。

## 0.0.55 · 格式变化与最小平方差

[FieldScale](../proofs/FluidMath/FieldScale.lean) 的 `response_quadratic` 在交换环上展开有限加权和，得到 F(t)=E+t²D−2tB。复用该等式两次，在 sD=B 下证明 `response_fit_excess` 给出的 F(t)−F(s)=D(t−s)²。再在有序域和 D>0 下，令 s=B/D，推出 `response_fit_min`。将单元与分量合成同一索引可用于向量。实际对流变体取 t=1。最优系数只给一维方向的诊断下界，不能把缩放后的场当成求解器输出。零分母单列。见[方腔格式对照](CAVITY_CONVECTION.md)。

2027-01-02 通过 `lake --wfail build` 和 `lake env lean FluidMath/FieldScaleChecks.lean`。[公理检查](../proofs/FluidMath/FieldScaleChecks.lean)仅列 propext、Classical.choice、Quot.sound。等级 M2，未证明浮点实现及求解器正确性。

## 0.0.56 · 方向检验的推断边界

[FieldScale](../proofs/FluidMath/FieldScale.lean) 中 `paired_distance_contrast` 由 a≤d+b、b≤d+a 推出 |a−b|≤d。再调用已有 `stored_distance_jump` 得到 `stored_pair_contrast`，把两个参考距离各自的存储偏差界加到右侧。前提需要同尺度的三角不等式，未证明插值保距，也未给外部数表指定舍入界。`paired_distance_no_cap` 对任意给定上界 c 取两份相同的标量 c+1，方向距离为零，二者到零的距离都大于 c。对应[取向数表](literature/CAVITY_ORBIT.md)。

2027-01-02 通过 `lake --wfail build` 及 `lake env lean FluidMath/FieldScaleChecks.lean`。三个新命题的[公理检查](../proofs/FluidMath/FieldScaleChecks.lean)只列 propext、Classical.choice、Quot.sound。等级 M2。

## 0.0.58 · 时变解析校准的代数部分

[Ethier](../proofs/FluidMath/Ethier.lean) 在交换环上证明四个条件命题。依[解析输入](ETHIER_INPUTS.md)的符号，a、b、c 依次为 kA sin α、kB sin β、kC sin γ，d、e、f 为相应余弦项。代入已求导的速度梯度，`ethier_gradient` 给出散度为零及旋度等于速度。`ethier_energy` 将模平方展开成三对平方和与交叉项。实际得到二倍压力的相反数还需实数的三角恒等式。

`beltrami_balance` 由两个旋度分量、压力梯度、衰减和拉普拉斯的假设得到一个动量分量为零。`ethier_momentum` 复用梯度定理并循环调用三次该分量定理。没有证明三角函数的导数、连续解唯一性、求积误差或 Rust 实现。2027-01-02 通过 `lake --wfail build` 和 `lake env lean FluidMath/EthierChecks.lean`，[四项公理检查](../proofs/FluidMath/EthierChecks.lean)仅列 propext、Classical.choice、Quot.sound。等级 M2。

## 0.0.59 · 父实验的登记顺序与用途约束

[Lineage](../proofs/FluidMath/Lineage.lean) 采用 Mathlib 的 Relation.TransGen 描述非空依赖路径。由每条父边的行号严格递增，`lineage_before` 归纳得到整条路径的端点有序，再由 `lineage_acyclic` 排除回路。若每条边都传播某限制，`lineage_restriction` 推出沿任一非空路径都保持该限制。`lineage_no_promotion` 再结合资格与限制互斥，排除通过多父项获得相应资格。只覆盖登记的关系和上述前提，未证明清单完整、实际文件访问权限或 Rust 实现正确。

2027-01-02 完成 `lake --wfail build` 与 `lake env lean FluidMath/LineageChecks.lean`。[四个命题](../proofs/FluidMath/LineageChecks.lean)均无公理依赖。等级 M2。对应[实际证据核查](HL_LINEAGE.md)。

## 0.0.60 · 格子尺度与末位舍入

[LatticeScale](../proofs/FluidMath/LatticeScale.lean)定义包含两端点的半末位误差界。matchesPrint_iff 展开乘积，sandstone_intervals 对所有自然数分母判定唯一相容值 127，sandstone_not_nodes 排除 128，sandstone_viscosity 检查 1/6 的显示精度。前提和缩放见[三维稳态体场](literature/STEADY_VOLUMES.md)。不推断压差实测精度或格子到 SI 的映射。

2027-01-02 通过 `lake --wfail build` 与 `lake env lean FluidMath/LatticeScaleChecks.lean`。[公理检查](../proofs/FluidMath/LatticeScaleChecks.lean)首项仅 propext，其余三项为 propext、Classical.choice、Quot.sound。等级 M2。

## 0.0.62 · 三网格对照中的分区与外推

[GridStudy](../proofs/FluidMath/GridStudy.lean) 在 [FieldScale](../proofs/FluidMath/FieldScale.lean) 的基础上给出三个条件结论。restricted_energy 在每块离均差求和为零的前提下，复用 block_energy 累加各块分解。edge_masks_excess 用 gap_partition 将全域平方差为负而补集为正的条件转成边带抵消的严格不等式。opposed_refinement 用 response_quadratic 证明，当 B 的加权平方和为正且与 C 的加权内积非正时，任意 t>0 都会使 C−tB 的加权平方和严格增大。

2027-01-02 按告警即失败构建，首次发现多余的序条件及不可用的引理名，局部化条件并按加负数改写后通过 `lake --wfail build` 和 `lake env lean FluidMath/GridStudyChecks.lean`。[三个命题](../proofs/FluidMath/GridStudyChecks.lean) 公理均为 propext、Classical.choice、Quot.sound，等级 M2。未证明 Rust 实现、有限精度符号或实际下一档解的方向。[条件与观测量](CAVITY_GRID_STUDY.md)分列。

## 0.0.63 · 尺度与内积方向

[GridStudy](../proofs/FluidMath/GridStudy.lean) 复用 restricted_energy，证明 restricted_energy_le，说明每块均值计入原块的重复次数后，平方和不超过块内原值的平方和。用于等体积嵌套块时要求粗均值确由对应细均值平均得到。block_cross_decomposition 展开两个分量序列的内积，并利用两项离均和为零消去交叉项。块均值内积和块内相关项可以异号。不能据较粗平均的方向替代细层判定。

2027-01-02 通过 `lake --wfail build` 和 `lake env lean FluidMath/GridStudyChecks.lean`。[两个新增命题](../proofs/FluidMath/GridStudyChecks.lean)均只依赖 propext、Classical.choice 和 Quot.sound，等级 M2。结论限精确代数。[带宽复验](CAVITY_BANDS.md)另计数值差。

## 0.0.64 · 单一保管目录的首次尝试

[FirstScore](../proofs/FluidMath/FirstScore.lean) 把就绪、已占用、已启动和终态分开。复用 Lineage 的严格次序与无环定理，证明 no_reentry、no_retry、terminal_final。Trace 的计数只在进入运行态时增加，允许只读观察和不产生状态变化的拒绝。launch_count 按状态归纳，推出 at_most_once 及 accepted_once。单一目录未回退与排他占用是模型前提。模型不包含删除、复制、同权限篡改、操作系统或物理掉电语义。

首次构建发现含变量的判定与构造子命名冲突，修订后通过 `lake --wfail build` 和 `lake env lean FluidMath/FirstScoreChecks.lean`。[六项公理检查](../proofs/FluidMath/FirstScoreChecks.lean)前三项仅 propext，后三项还依赖 Classical.choice 与 Quot.sound，等级 M2。与[实际并发和中断模拟](FIRST_SCORE.md)分开验收。

## 0.0.65 · 单一受理点的充分条件与反例

[FirstScore](../proofs/FluidMath/FirstScore.lean) 的 one_designated_site 在所列地点都遵循 Trace、且非指定地点全部保持初始状态时，用有限和只保留指定项，复用 at_most_once 推出总启动数至多一次。该排他前提是一个充分条件。independent_slots 构造两条各自合法的成功历史，证明仅有各地本地状态机仍可能启动两次。地点集合是否完整和外部身份真实性不在证明范围内。

2027-01-02 通过 `lake --wfail build` 与 `lake env lean FluidMath/FirstScoreChecks.lean`。[检查](../proofs/FluidMath/FirstScoreChecks.lean)分别使用 propext、Classical.choice、Quot.sound 和 propext、Classical.choice，等级 M2。对照[独立生成演练](FIELD_ORIGIN.md)。

## 0.0.66 · 动态取得唯一受理资格

[shared_site](../proofs/FluidMath/FirstScore.lean)允许事前不知道哪个目录先取得资格。有限集合中每项均满足 Trace，且任意两项离开 available 就必须是同一项。若有活动项，复用 one_designated_site。若没有，逐项用 launch_count 得到零。两种情况的启动总数均至多一次。互斥、目录集合完整、文件系统行为与持续保管可靠性仍为外部前提。[两轮并发](SCORE_SITE.md)只核对这次实现的可观察行为。

2027-01-02 通过 `lake --wfail build` 与 `lake env lean FluidMath/FirstScoreChecks.lean`。[公理检查](../proofs/FluidMath/FirstScoreChecks.lean)列出 propext、Classical.choice、Quot.sound，等级 M2。

## 仅仿真任务 · SIM-P01 · 时间步与局部判据

2027-01-02 · 0.0.68 · M2 · [Lean 证明](../proofs/FluidMath/SimulationClock.lean) · [公理核查](../proofs/FluidMath/SimulationClockChecks.lean) · [交互结果](../reports/SIMULATION_CLOCK.md)

对任意线性有序域（包括实数）和正步长 h，scaled_cutoff 证明 d/h ≤ t 与 d ≤ th 等价。read_rate 令 d=rh，推得判据等价于 r ≤ t。same_rate 用它两次消去两个正步长。split_decision 对任意 0<h<k 和正阈值 c 取 r=c/h，构造小步原始变化刚好通过而大步失败的正变化率，并复用 same_rate 证明两次按变化率的判定对任意阈值一致。

no_tail_bound 复用 scaled_cutoff，给任意非负界 b 和非负阈值构造标量读数 0、0、b+1。前两次允许停机，后来变化超过 b。未假设该序列可以由固定驱动的离散流体产生。没有证明两个步长下实测变化率相等、物理稳态或浮点程序等价。

使用锁定的 Lean 4.37.1 与 Mathlib4 修订。仅把已安装的依赖编译目录和新输出目录加入 LEAN_PATH，在仓库根执行 `lean -DwarningAsError=true --root=proofs -o tmp/lean/FluidMath/SimulationClock.olean proofs/FluidMath/SimulationClock.lean`，再执行 `lean --root=proofs proofs/FluidMath/SimulationClockChecks.lean`。两步均通过，五条仅依赖 propext、Classical.choice 和 Quot.sound。未导入旧项目定理或重建旧模块。

## 仅仿真任务 · SIM-P02 · 时间与场量的两个尺度

2027-01-02 · 0.0.69 · M2 · [证明](../proofs/FluidMath/Similarity.lean) · [公理检查](../proofs/FluidMath/SimilarityChecks.lean) · [实验](../reports/SIMILARITY.md)

对任意线性有序域，取场量尺度 a、步长 h 和时间尺度 s 严格为正。rate_test 三次使用 SIM-P01 的 scaled_cutoff，将 (d/a)/(sh) ≤ t 等价地改写成 d/h ≤ t(sa)。component_rates 分别代入 a=s 与 a=s²，得到速度和压力原始变化率的阈值因子 s²、s³。取 s=4 可见两者不能都只按时间因子修正。

scale_gap 对任意 a>1、t>0 取 e=ta，证明归一化误差通过时原尺度仍可超标。sufficient 在 0<a≤b、t≥0 时从 e/a≤t/b 得 e≤t。此处 e 是已知误差，不是一步增量。没有得到由变化率推导未来偏差的充分条件。

沿用 SIM-P01 的独立编译路径，先保留新建的 SimulationClock.olean，再按相同命令将文件名替换为 Similarity 与 SimilarityChecks。四条声明均通过，只依赖 propext、Classical.choice、Quot.sound。

## SIM-P03 · 有条件的有限后续界及仿真反例

2027-01-02 · 0.0.70 · M2 · [定理](../proofs/FluidMath/TailBudget.lean) · [公理](../proofs/FluidMath/TailBudgetChecks.lean) · [轨迹](../reports/TAIL_BUDGET.md)

对任意非负整数因子、余量、当前块和有限后续块列表，Future 要求每个后续块满足 (b+1)y ≤ bx+余量。budget 对列表归纳消去中间块，得后续总和 ≤ b×当前块+剩余块数×余量。displacement 证明任意整数路径两端的双向差受各步界之和控制。certified 同时使用前两条，在覆盖关系与额度成立时得到双向限值。physical 对线性有序域复用 SIM-P02 的 sufficient 将归一化的充分界还原至原尺度。measured_rebound 复用 budget，证明第 9 例的前提不能延续至后 59 块。非负整数模型不直接证明浮点量化正确，也未证明未来满足条件。

按 SIM-P02 的独立编译路径，在 Similarity 模块之后编译 TailBudget 与 TailBudgetChecks。五条声明均通过，只依赖 propext、Classical.choice、Quot.sound。

## SIM-P04 · 二倍网格合并中的内部面

2027-01-02 · 0.0.71 · M2 · [定理](../proofs/FluidMath/SpatialAudit.lean) · [公理](../proofs/FluidMath/SpatialAuditChecks.lean) · [实测](../reports/SPATIAL_AUDIT.md)

在任意线性有序域上，每个轴取四列、每列两个细格。lo、mid、hi 分别是列的两端面和共享内面。取 n 为细格间距的倒数。cancel 证明沿一个轴八个细格差商的平均值等于两端各自四面均值之差乘 n/2。commute 对三轴分别复用 cancel，得散度与合并交换。hidden 对任意非零 a 构造四个交替取 a 与 −a 的信号，均值为零但首项非零。证明只涉及等体积、等面积、方向一致的局部代数结构，浮点实现和数组映射另验。沿用 SIM-P01 的独立编译方式，目标改为 SpatialAudit 和 SpatialAuditChecks，均通过且只依赖 propext、Classical.choice、Quot.sound。

## SIM-P05 · 格心对齐与取样盲区

[命题](../proofs/FluidMath/PressureSampling.lean)与[依赖检查](../proofs/FluidMath/PressureSamplingChecks.lean)对应 [SIM-H05](../reports/PRESSURE_SAMPLING.md)。coincident 以整数交叉相乘验证三倍加密格心重合。center 验证对称四点对单轴三次及以下多项式中点精确，quartic 在四次单项式给出 −9h⁴ 读数，h 为半个细格间距。shift_invariant 验证共同常量不改变两值之差的半幅。invisible 复用 SIM-P04 说明平均无法识别内部变化，triple 给出三点均值为零而中心非零的例子。六项仅依赖 propext、Classical.choice、Quot.sound。结论不覆盖浮点实现、真实压力的截断误差或全场收敛。

## SIM-P06 · 共同格心、盲区和时间读数替换界

[Lean 命题](../proofs/FluidMath/CommonCenters.lean)与[依赖检查](../proofs/FluidMath/CommonCentersChecks.lean)对应 [SIM-H06](../reports/COMMON_CENTERS.md)。location 将三倍加密的对齐推广到任意奇数倍。coverage 给出任意两点之差的上界，missed 复用它得到漏掉的振幅下界。取全场极值点及所在分区的中心即得 F−A≤R。

transport 将逐点扰动转移到有向差上。对换方向并取有限集最大值得到最大绝对差的变化上界。range_transport 复用该结论，代入新场最大最小值所在点，再交换两场，得到半极差的变化上界。若两档步长下各网格的八点扰动上界为 dₙ，成对差的扰动最多为两项之和。trend 合并相邻两对，再交换步长，得变化量的替换界 d₆+2d₁₀+d₁₄。六项至多依赖 propext、Classical.choice、Quot.sound。形式化范围为标量不等式和格心整数恒等式，有限数组的极值选取与浮点复算另检。该界不控制离散时间相对连续时间的误差。

## SIM-P07 · 原压力和受控体力的分开检验

[六条命题](../proofs/FluidMath/PressureProbe.lean)和[依赖检查](../proofs/FluidMath/PressureProbeChecks.lean)对应 [SIM-H07](../reports/PRESSURE_PROBE.md)。pair_balance 核对交叉导数的六项乘积与压力项抵消。discrete_pair 在代入半步三角关系后核对单对面上平衡，potential_factor 要求半步正弦非零。cancel 验证在同一面上相容的势力和压力改变量恰好抵消。hidden_bias 证明同一偏差会从两次读数之差消失。combined 复用 SIM-P06 的 transport，把原场和增量的单侧偏差相加，反向同理。六项至多依赖 propext、Classical.choice、Quot.sound。未将连续微分、三角展开、数组索引、周期分量求逆或浮点运算形式化。

## SIM-P08 · 压力干预的方向相容性与残余量

[Lean 命题](../proofs/FluidMath/PressureGeometry.lean)与[依赖核查](../proofs/FluidMath/PressureGeometryChecks.lean)对应 [SIM-H08](../reports/PRESSURE_GEOMETRY.md)。excess 复用 SIM-P07 的 cancel 分离公共部分。incompatible 对两个非零分量给出同时相消的必要条件。balance 给出加权均值的平衡式，equal_directions 说明相同比例会得到相同的共同值。spread 复用 balance 将加权残余平方和改写为成对差的平方和。五项至多依赖 propext、Classical.choice、Quot.sound。权重和须非零。由物理量到权重的对应、三角函数平方平均和浮点误差另行审查。

## SIM-P09 · 从单一势到叠加势

[三条代数命题](../proofs/FluidMath/PressureForecast.lean)及[依赖](../proofs/FluidMath/PressureForecastChecks.lean)对应[前瞻协议](PRESSURE_FORECAST.md)。cross_term 拆出交叉项。假设同频两项等强且归一化内积为 −1/2，overlap 给出合成系数。shared_spread 复用 SIM-P08 的 spread 与 overlap，将合成结果改写为成对差。依赖限 propext、Classical.choice、Quot.sound。三角函数的有限格点内积与物理响应仍需单独检验。

## SIM-P10 · 离散平衡和时间响应

[Lean 命题](../proofs/FluidMath/SteadyReference.lean)和[依赖核查](../proofs/FluidMath/SteadyReferenceChecks.lean)对应 [SIM-H10](../reports/STEADY_REFERENCE.md)。gauge 用三组三角平方关系将压力改写为交叉项。transport_pair 校验一个方向的抵消，另两轴按相同代数关系置换。invariant 给出非零空间频率下的幅度平衡。trajectory 对从零开始的一步标量递推作归纳。nonzero_bias 说明非单位缩放在非零点会留下偏差。五项至多依赖 propext、Classical.choice、Quot.sound。离散算子在该空间结构上是否闭合由物理推导和轨迹复算另检，未形式化微分、无限时间收敛或完整浮点程序。

## SIM-P11 · 成对交换和周期线求和

[命题](../proofs/FluidMath/SharedFlux.lean)及[依赖](../proofs/FluidMath/SharedFluxChecks.lean)对应[动量对照](../reports/SHARED_FLUX.md)。one_exchange 说明一对相反记账保持总和。telescope 给出有限差分和，periodic_balance 代入首尾相同得到零。unchanged 校验界面速度沿线不变时的等式，energy 说明局部动量交换与平方差的关系。cumulative 从逐步均值关系推到累计变化，still_biased 复用 SIM-P10 的非零偏差命题。七项至多依赖 propext、Classical.choice、Quot.sound。未形式化浮点舍入、三维具体存储映射和全局能量稳定性。

## P3-P01 · 独立压力定标与权重

[Lean 证明](../proofs/FluidMath/Evaluation.lean)与[公理检查](../proofs/FluidMath/EvaluationChecks.lean)支撑 [P3-SIM-01](../benchmarks/PROTOCOL.md)。在有限索引集且权重和非零时，mean_shift 说明常量平移移动自身均值，center_shift 复用它证明定标值不变，independent_gauges 再证明预测与参考分别加任意常数不改变定标后的均方误差。zero_sum 核对加权和归零。two_weights 给出两个误差和权重错配导致的平方误差变化。五项至多依赖 propext、Classical.choice、Quot.sound。实际评价仍须确保正权、有效坐标、浮点精度和数据权限。

## P3-P02 · 定标后残差的常量偏置

[GaugePenalty](../proofs/FluidMath/GaugePenalty.lean)复用 P3-P01 的 zero_sum，先得 error_zero，再以消去交叉项证明 gauge_penalty。权重和须非零。工程上另要求每个积分权有限且严格为正。[公理检查](../proofs/FluidMath/GaugePenaltyChecks.lean)只见 propext、Classical.choice、Quot.sound。[非均匀积分测试](../crates/fluid-evaluation/tests/weighted_grid.rs)在两种剖分验证平方偏置，并给出 f64 输入信息丢失的反例。适用界限与复现见[阶段复核](../reports/P3_SIMULATION_REVIEW.md)。

## P4-P01 · 由假设推导反例和探测量

[六项命题](../proofs/FluidMath/CrossedFlow.lean)与[依赖输出入口](../proofs/FluidMath/CrossedFlowChecks.lean)。cancellation 核对符号形式的交叉项相消。temporal_limit 推出 biased_limit，首步含有非单位乘性偏差且原量非零时，恢复时间极限仍有偏差。even_response 推出 recovered_pressure，非零因子、零特征域和正反对称的二次响应是必要前提。wrong_scale 在非零压力下检出两个不同标定因子。离线依赖与 P3-P02 相同。代数命题不证明所有流动满足前提。

## P4-P02 · 非零行列式作反证

[ScaleWitness](../proofs/FluidMath/ScaleWitness.lean)中的 consistent、incompatible 和 no_scalar 支撑两位置判断。overlap 把重叠信号的行列式分解为倍率差与形状行列式之积，mixed_refusal 据此拒绝共同倍率。仅为域上精确算术结论。[依赖检查](../proofs/FluidMath/ScaleWitnessChecks.lean)只见 propext、Classical.choice、Quot.sound。数值判据与适用域见[混频报告](../reports/MIXED_WITNESS.md)。

## P4-P03 · 两位置反证用于恢复

[ScaleRecovery](../proofs/FluidMath/ScaleRecovery.lean)的 next_bend 与 invert 给出递推和反求公式。recover 调用 ScaleWitness.overlap，在两个倍率不同且形状行列式非零时恢复和与积。separate 分离分量，third_mode 证明对给定两真倍率的非零第三项留下残差，own_once 给出剩余量相消恒等式。[依赖检查](../proofs/FluidMath/ScaleRecoveryChecks.lean)只见 propext、Classical.choice、Quot.sound。域上恒等式未覆盖浮点阈值、仿真器正确性或任意多频的可辨识性。见[核查报告](../reports/SCALE_RECOVERY.md)。

## P4-P04 · 可见分量的必要性

[ResponseSelection](../proofs/FluidMath/ResponseSelection.lean)中的 calibrated 给出幅值换算，read_one 与 missing 说明在其余信号读数为零且该项非零时，遗漏会阻止重建。silent 说明相消的不可辨识性，owned 复用 ScaleRecovery.own_once。[依赖检查](../proofs/FluidMath/ResponseSelectionChecks.lean)只见 propext、Classical.choice、Quot.sound。未证明仿真响应严格正交、噪声上界或浮点判定。见[干预核查](../reports/RESPONSE_SELECTION.md)。

## P4-P05 · 混合读数与继续探测的条件

[ProbeOrder](../proofs/FluidMath/ProbeOrder.lean)以 mix 表示在交叉项为零时的混合读数，ambiguity 给出等权中点，single_left 给出孤立项读数。keep_searching 由 ResponseSelection.missing 推出遗漏可见分量时残差非零。even_only 仅证明正反奇部相消。[依赖核对](../proofs/FluidMath/ProbeOrderChecks.lean)只见 propext、Classical.choice、Quot.sound。未证明投影的完整性、排序最优、浮点停止与弱场交付的充分性。见[次序核查](../reports/PROBE_ORDER.md)。

## P5-P01 · 变换与同观测反例

[Transport](../proofs/FluidMath/Transport.lean)中 inverse、aligned、error、observed 给出索引双射下的逆映射、邻接相容前提和误差搬移。even_transport 复用 ProbeOrder.even_only。alias_obstruction 不依赖公理，说明同一输入的确定性输出不能等于两个不同目标。[依赖核对](../proofs/FluidMath/TransportChecks.lean)其余只见 propext、Classical.choice、Quot.sound。未证明连续方程唯一性或离散读数完备性。见[容差球反例](../reports/TRANSPORT.md)。

## P5-P02 · 回路相容和对齐增量

[Increment](../proofs/FluidMath/Increment.lean)以 square、path_sum、winding、obstruction 给出闭合方环和跨周期绕行的必要性。isolate 复用 Transport.aligned，balance_shift 与 error_split 分别表明压力梯度和体力同增时平衡不变、总误差可拆分。[依赖检查](../proofs/FluidMath/IncrementChecks.lean)仅见 propext、Classical.choice、Quot.sound。没有证明离散恢复连续压力的充分性，见[增量报告](../reports/INCREMENT.md)。

## P5-P03 · 候选分歧与计数前提

[Consensus](../proofs/FluidMath/Consensus.lean)中 extra 与 equal_size_ambiguous 记录额外计数与总数对调恒等式，same_query、prediction_gap、cancellation 表明同一输入下候选差如何进入压力比较。winding_still_required 继承 Increment.obstruction。[依赖检查](../proofs/FluidMath/ConsensusChecks.lean)前两项不依赖公理，其余只见 propext、Classical.choice、Quot.sound。未证明计数最少最优或候选一致可保证真实精度。见[分歧报告](../reports/CONSENSUS.md)。

## P5-P04 · 周期平移极差与残差界

[Resolution](../proofs/FluidMath/Resolution.lean)中 retain 复用 Consensus.same_query，span 给出同区间两读数差界，translated 将两者合并。separated 用 Consensus.prediction_gap 推出超过两倍标量容差的互斥条件。[依赖检查](../proofs/FluidMath/ResolutionChecks.lean)只见 propext、Classical.choice、Quot.sound。未证明浮点实现或分歧门槛可靠，见[实验反例](../reports/RESOLUTION.md)。

## P5-P05 · 极值筛查的必要条件

[Routing](../proofs/FluidMath/Routing.lean)中 upper、lower 使用达到极值的见证点，excluded 排除任意置换下的严格匹配，bounded 复用 Resolution.retain 给出留有余量时的逐项界。[依赖检查](../proofs/FluidMath/RoutingChecks.lean)仅见 propext、Classical.choice、Quot.sound。不包含浮点实现或极值判断的充分性，见[分支实验](../reports/ROUTING.md)。

## P5-P06 · 逐轴读数、形状分离与闭合障碍

[Axis](../proofs/FluidMath/Axis.lean)中 edge、reverse、response 核对正弦势的格心差、方向反转与面心余弦读数的形状。separate 消去两项中另一项，exact_loop 复用 Increment.square，distorted 与 obstruction 导出非等次错误换算下的方环障碍。按[本地模块序列](manifests/AXIS_IMPORTS.csv)补编 14 个锁定依赖。[依赖核查](../proofs/FluidMath/AxisChecks.lean)仅见 propext、Classical.choice、Quot.sound。未证明 f64 舍入、任意叠加的数值稳定性或一般基流分解。见[逐轴实验](../reports/AXIS.md)。

## P5-P07 · 相位对齐与横向约束

[Phase](../proofs/FluidMath/Phase.lean)中 transverse、coefficient、unique 给出垂直分量和标量唯一性，obstruction 说明压力不能消去一般横向项，balance 给出条件平衡。center 与 quarter 核对相位关系，后者复用 Axis.response。[公理核查](../proofs/FluidMath/PhaseChecks.lean)仅见 propext、Classical.choice、Quot.sound。未证明有限精度或一般可解性，见[第十二轮](../reports/PHASE.md)。

## P5-P08 · 对流更新及条件误差界

[Repair](../proofs/FluidMath/Repair.lean)中 projected、hidden 复用 Phase 的无散度分解与唯一性，update、remainder 描述无截断单项的修正与新剩余。stable、measured 给出标量稳定条件下的误差界，bound_fails_without_gap 给出缺少间隔时的相消例。[公理核查](../proofs/FluidMath/RepairChecks.lean)仅见 propext、Classical.choice、Quot.sound。未给出整个速度场的收敛保证。见[实验限制](../reports/REPAIR.md)。

## P5-P09 · 允许位置和遗漏项

[Admission](../proofs/FluidMath/Admission.lean)中 all_parts、deferred 和 unselected 描述全部剩余与选择条件，necessary 证明在变化有界时必须引入非零项，proposed 用 Repair.remainder 给出单项剩余，transient 列出非零提议与零终值相容的标量情况。[公理核查](../proofs/FluidMath/AdmissionChecks.lean)仅见 propext、Classical.choice、Quot.sound。未证明实际未来界或任一触发规则最优，见[选择实验](../reports/ADMISSION.md)。

## P5-P10 · 极弱项与共同背景

[Weak](../proofs/FluidMath/Weak.lean)中 paired 和 background 推出相反权重的做差形式，input_bound 限制输入误差，erased 给出两次截断归零后的绝对误差，collision 约束同一观测对应不同目标的误差之和。[公理核查](../proofs/FluidMath/WeakChecks.lean)仅见 propext、Classical.choice、Quot.sound。没有证明浮点角度精确反相或阈值最优，见[适用范围](../reports/WEAK.md)。

## P5-P10 补充 · 误差归因

[Attribution](../proofs/FluidMath/Attribution.lean)中 corrected 在满足三角不等式的度量函数下给出精确消去直接项后的上界，floor 和 unavoidable 再要求取负不改变大小，推出旧路径变化过大时仅改新增项仍失败的条件。[公理核查](../proofs/FluidMath/AttributionChecks.lean)仅见 propext、Classical.choice、Quot.sound。未证明实际求解器能满足消项前提，见[分项重放](../reports/PRESSURE_PARTS.md)。

## P5-P11 · 平行力阈值与观测重合

[Longitudinal](../proofs/FluidMath/Longitudinal.lean)中 silent 给出归零条件，preserved 用 Attribution.floor 推导带噪保留的充分条件，overlap 证明小信号可能和误差相消，coexist 展示较大横向分量与正平行量可以同时出现。[公理核查](../proofs/FluidMath/LongitudinalChecks.lean)仅见 propext、Classical.choice、Quot.sound。未证明经验阈值或求解器误差界，见[实测限制](../reports/LONGITUDINAL.md)。

## P5-P11 补充 · 半周期相消与误删

[EvenChannel](../proofs/FluidMath/EvenChannel.lean)中 isolate、lost、perturbed 核验相反背景下平均的效果和误差项，transfer 核验还原黏性因子，gap 复用 Attribution.floor 推出有界噪声下的间隔条件。[公理核查](../proofs/FluidMath/EvenChannelChecks.lean)只见 propext、Classical.choice、Quot.sound。未证明任意流场具有该对称性或实际噪声符合条件，见[诊断](../reports/EVEN_CHANNEL.md)。

## P5-P12 · 单项识别和背景分箱

[Identification](../proofs/FluidMath/Identification.lean)以 EvenChannel.gap 及 Attribution.floor 推出 select、separated，给出受扰测量与竞争峰值间的条件。inside、hidden 分别说明留在同一分箱的条件和真实变化消失的风险。recover 由半周期相消还原速度项。[公理核查](../proofs/FluidMath/IdentificationChecks.lean)仅见 propext、Classical.choice、Quot.sound。没有证明实际输入满足间隔，见[实验](../reports/IDENTIFICATION.md)。

## P5-P12 补充 · 共轭与累加

[Assembly](../proofs/FluidMath/Assembly.lean)的 conjugate 给出共轭乘积实部关系，vanish、visible 推导单项被吞和合并后非零的充分条件，error 将估计误差和抽象舍入界联系起来。[公理核查](../proofs/FluidMath/AssemblyChecks.lean)仅见 propext、Classical.choice、Quot.sound。没有证明所有 f64 输入合并后精度必升，见[反例](../reports/ASSEMBLY.md)。

## P5-P13 · 速度与输运的可分性

[Multipeak](../proofs/FluidMath/Multipeak.lean)中 apparent 和 masked 分别说明额外峰值与相消，correct 和 envelope 给出标量修正误差与给定递推不等式下的误差包络。resolved 复用 EvenChannel.gap 说明间隔足够时可保留信号。[公理核查](../proofs/FluidMath/MultipeakChecks.lean)仅见 propext、Classical.choice、Quot.sound。未证明浮点误差上限或有限模型能覆盖遗漏位置，见[实验反例](../reports/MULTIPEAK.md)。

### P5-P13 补充 · 法向独立性与分箱

[Normal](../proofs/FluidMath/Normal.lean)中 planar_dot、normal_projection 核对平面内点积与法向投影的条件。difference_error 给出两次标量读数误差至多各半格时的差分误差界。lost_change 与 crossed_bin 分别描述变化被吞和跨格过冲。[公理核查](../proofs/FluidMath/NormalChecks.lean)仅见 propext、Classical.choice、Quot.sound。结论限于实数代数及给定误差条件，不覆盖浮点实现、复向量合成或整个速度场，见[法向分箱复核](../reports/NORMAL.md)。

## P5-P14 · 背景输运的可见性

[Sideband](../proofs/FluidMath/Sideband.lean)的 silent 导出无输运变化，驱动 T7、T18 的反例设计。isolate 用背景抵消分离扰动。remainder、no_extra、preserve 给出单个实坐标的预测残差界及不误收、保留真实项的充分条件。[公理核查](../proofs/FluidMath/SidebandChecks.lean)仅见 propext、Classical.choice、Quot.sound。未证明复模门槛、浮点误差上界或触发时的一致性。见[配对反例](../reports/SIDEBAND.md)。

### P5-P14 补充 · 双向输运

[Feedback](../proofs/FluidMath/Feedback.lean)的 initial、strong、update 推导两个标量观测下单向估计、强项修正与弱项更新的误差。decrease 给出严格收缩条件，indistinguishable 构造乘积等于一时的同读数族。[公理核查](../proofs/FluidMath/FeedbackChecks.lean)仅见 propext、Classical.choice、Quot.sound。未证明复向量、门槛切换或实际场的收敛，见[复核](../reports/FEEDBACK.md)。

## P5-P15 · 物性和空间换算

[PhysicalScale](../proofs/FluidMath/PhysicalScale.lean)的 viscosity、force 在给定坐标变换因子下核对黏性及各项配平。ratio、similarity 区分物理比值变化和等价缩放，response 给出横向速度幅度的变换。[公理核查](../proofs/FluidMath/PhysicalScaleChecks.lean)仅见 propext、Classical.choice、Quot.sound。未证明场的正则性、稳态分支、有限精度或候选收敛。见[应用边界](../reports/PHYSICAL.md)。

### P5-P15 补充 · 配对变化的表示误差

[Precision](../proofs/FluidMath/Precision.lean)中 lattice 核对两个整数倍之差，gap 给出相邻格点间的条件距离界。partition、interference、budget 分别核对分解、交叉项与三角不等式。[公理核查](../proofs/FluidMath/PrecisionChecks.lean)仅见 propext、Classical.choice、Quot.sound。未形式化 f64 运算、端点间距计算或连续参考的不确定度。见[精度复核](../reports/PRECISION.md)。

### P5-P15 补充 · 两步余量传播

[Remainder](../proofs/FluidMath/Remainder.lean)中 split 和 transport 分解加法与乘法的残差，difference 和 identical_high 说明相同高位无法记录低位变化，stages 将读出与重建误差分开。[公理核查](../proofs/FluidMath/RemainderChecks.lean)仅见 propext、Classical.choice、Quot.sound。仅为实数恒等式，未证明任意浮点输入的低位计算精度，见[消融](../reports/REMAINDER.md)。

## P5-P16 · 多峰误差判据

[WeakLimits](../proofs/FluidMath/WeakLimits.lean) 的 hidden 与 local_failure 给出正弱项的反例。在正交且强项无误差、强项平方大于弱项平方三倍时，弱项相对误差 2% 仍可使整体相对误差小于 1%。sum_bound 给出两项平方误差界相加的充分条件。quarter 表明非零幅度降至四分之一且绝对误差不变时，相对误差扩大四倍。[公理核查](../proofs/FluidMath/WeakLimitsChecks.lean)与[应用](../reports/WEAK_LIMITS.md)分别记录命题和开发观测。实数恒等式不能证明浮点执行中绝对误差恒定，也不保证任意非正交场的结论。

### P5-P16 补充 · 原尺度的表示条件

[PhysicalRounding](../proofs/FluidMath/PhysicalRounding.lean) 的 shift 分解两端合并低位和单位缩放的误差。lower 使用 Precision.gap，在目标被相邻格点夹住、输出差不落入开区间的条件下给出平方和下界。excluded 说明当下界达到目标能量的万分之一时严格 1% 门槛不可满足。[公理核查](../proofs/FluidMath/PhysicalRoundingChecks.lean)仅见 propext、Classical.choice、Quot.sound。[已见场应用](../reports/PHYSICAL_ROUNDING.md)依赖实测间距，未对浮点舍入作区间认证。

## P5-P17 · 由相消条件构造缺项

[Chain](../proofs/FluidMath/Chain.lean) 中 hidden 给出两个相邻谐波系数同时相消的代数条件，present 验证非零剪切和幅度时两项本身均非零，separated 给出小于半峰时无法入选的条件。[公理核查](../proofs/FluidMath/ChainChecks.lean)仅见 propext、Classical.choice、Quot.sound。与[轨迹](../reports/CHAIN.md)分开核验，未形式化三角展开或证明求解过程收敛。

## P5-P18 · 共享开销与严格时间门槛

[AdmissionTiming](../proofs/FluidMath/AdmissionTiming.lean) 的 strict 给出正时间上的严格 5% 比较，with_costs 分开考虑两端附加开销，shared_queries 给出相同查询开销下保持优势的必要充分条件。[公理核查](../proofs/FluidMath/AdmissionTimingChecks.lean)仅见 propext、Classical.choice、Quot.sound。没有假定实测进程有相同启动耗时，见[敏感性分析](../reports/ADMISSION_TIMING.md)。

## P5-P19 · 多轮交付与判稳时刻

[PrefixBudget](../proofs/FluidMath/PrefixBudget.lean) 的 joint_bound 给出共同步数上界，downward 证明向下封闭足以使用各轮最大值的最小值，gap 给出条件缺失的反例。too_early 核验 128 步以内的时间均小于 2。[公理核查](../proofs/FluidMath/PrefixBudgetChecks.lean)显示前两项无公理依赖，gap 使用 propext，too_early 仅见 propext、Classical.choice、Quot.sound。参见[测量](../reports/ADMISSION_PREFIX.md)，未将时间单调性当作已证前提。

## P5-P20 · 输运与交付尺度

[UnitTransfer](../proofs/FluidMath/UnitTransfer.lean) 的 transport 给出实数下输运比例的交叉乘积关系，gain 在全场和压力已达标时改写新增通过的条件，hidden_loss 给出整体平方误差下降而弱分量超差的构造。[公理核查](../proofs/FluidMath/UnitTransferChecks.lean)仅见 propext、Classical.choice、Quot.sound。没有证明浮点误差必然下降。实测见 [X 组](../reports/UNIT_TRANSFER.md)。
