# 研究证据卡

[知识库索引](../LITERATURE.md) · [检索范围](SEARCH_LOG.md) · [2026 年前沿跟踪](FRONTIER.md)

每行是一项可核对的研究依据。链接指向出版方、DOI、机构或作者原文。表中结论限于原工作的研究对象，最后一列是 FluidSolver 的研究设计。常规条目按摘要或来源说明核对，查过正文的具体位置另列。未在本地重复论文实验或复建证明。

## 数值方法与降阶

| 编号与来源 | 可借鉴的内容 | 限制与决定 |
|---|---|---|
| N01 [Veroy 与 Patera，2005，稳态不可压缩 NS 认证降阶基](https://doi.org/10.1002/fld.867) | 参数化问题利用离线与在线分解，并在条件满足时估计误差 | 新几何可能破坏仿射结构或稳定性。给出稳定常数来源，不能把残差直接叫误差界 |
| N02 [Ballarin 等，POD–Galerkin 的 supremizer 稳定化](https://doi.org/10.1002/nme.4772) | 低雷诺数稳态问题中，速度空间增广用于改善降阶速度和压力的配对 | 速度模态保能率不能保证压力。比较增广前后的压力、自由度、条件数及成本 |
| N03 [Chaturantabut 与 Sorensen，2010，DEIM](https://doi.org/10.1137/090766498) | 非线性项也需要降维，可以只采部分分量 | 采样点的依赖域及插值放大必须测量。减少模态数不等于消除全场访问 |
| N04 [Reiss 等，2018，移动坐标系中的 POD](https://doi.org/10.1137/17M1140571) | 多个随结构移动的参考系可分离输运现象 | 位移若从目标解提取，属于重构上限。必须另测由已知输入预测位移的损失 |
| N05 [John 等，2017，混合有限元的散度约束](https://doi.org/10.1137/15M1047696) | 不同散度约束影响速度误差对压力的敏感性 | 增加纯梯度体力变换，分别检查速度不变性与压力变化。限定相容边界 |
| N06 [Arnold、Falk 与 Winther，2006，有限元外微分](https://doi.org/10.1017/S0962492906210018) | 离散复形、上同调与稳定性提供不同层次的约束 | 在带孔域另审查调和分量与边界。复合为零不意味着所有无散场都能表示成旋度 |
| N07 [Tornberg 等，2008，三维 Stokes 快速多极子](https://doi.org/10.1016/j.jcp.2007.06.029) | 多体核求和已有快速数值方法 | 以快速求和及直接求和同精度比较，另计未知密度求解。不能把求和加速外推到有限惯性 NS |
| N08 [Farrell 等，三维稳态不可压缩 NS 增广拉格朗日预条件](https://doi.org/10.1137/18M1219370) | 预条件和多重网格构成值得比较的强求解器 | [正文第 10 页附近](https://arxiv.org/pdf/1810.03315#page=10)涉及网格间转移。适用性受离散和网格限制，需在本问题上测量 |
| N09 [多障碍低雷诺数流动的模块化叠加](https://www.sciencedirect.com/science/article/pii/S0045793026003282) | 通过单障碍响应与相邻修正组合多障碍解 | 二维、学习算子、存在迭代。用三维显式核验证间距减小后的失效，记录迭代成本 |
| N10 [《空气动力学学报》，2025，高速翼型流场降阶](https://doi.org/10.7638/kqdlxxb-2024.0050) | 关注高速翼型工况下的预测和泛化 | 只为可压缩扩展提供比较思路，不作三维稳态层流速度证据 |

## 科学发现与外部对照

| 编号与来源 | 原工作提供的线索 | 如何检验迁移 |
|---|---|---|
| S01 [Rudy 等，2017，PDE-FIND](https://doi.org/10.1126/sciadv.1602614) | 利用稀疏回归从时空数据辨识方程项 | 候选库、导数噪声与可辨识性分别检验。稳态快照缺少时间导数，不能据此唯一恢复演化律 |
| S02 [数据驱动的无量纲数发现](https://www.nature.com/articles/s41467-022-35084-w) | 将无量纲组合纳入规律搜索 | 量纲合法仅是必要条件。额外执行单位变换和相似工况对照 |
| S03 [JFM，特定与可泛化湍流闭合](https://www.cambridge.org/core/journals/journal-of-fluid-mechanics/article/abs/dataenabled-discovery-of-specific-and-generalisable-turbulence-closures/4077B2AAC80E5386F5A941ED13FBB451) | 区分数据集特有行为和可迁移结构 | 仅作后续闭合路线参考。按流动类别留出，不能把层流拟合当作湍流闭合 |
| S04 [FunSearch，Nature](https://www.nature.com/articles/s41586-023-06924-6) | 用可执行评价器搜索程序 | 数学与组合任务的评价机制可借鉴。CFD 须另设各场、守恒、成本和失败率判据 |
| S05 [ReEvo 原文](https://arxiv.org/abs/2402.01145) · [作者仓库](https://github.com/ai4co/reevo) | 从候选差异和历史反馈形成启发式修订 | 等预算比较随机搜索、无反思和保留反思三组，控制试验次数与总成本 |
| S06 [AlphaEvolve 技术报告](https://arxiv.org/abs/2506.13131) · [OpenEvolve 实现](https://github.com/algorithmicsuperintelligence/openevolve) | 演化程序、选择与可计算评价 | 两个来源分开归档。禁止修改评价器或靠无效样本获得分数，保留完整谱系 |
| S07 [Learning Beyond Gradients](https://github.com/Trinkle23897/learning-beyond-gradients) · [Beating Neural Nets with Code](https://github.com/Trinkle23897/beating-neural-nets) | 项目文章与实验材料提供显式启发式学习思路 | 仅为方法起点。没有提供本项目三维流场的外部验证 |
| S08 [Fluid Heuristic Learning](https://github.com/DonsetPG/fluid-heuristic-learning) | 仓库 README 描述共享观测、动作、回报与固定种子的控制任务 | 控制策略与速度压力求解的目标不同。转用相同预算和实验台账，见 F14 |
| S09 [GINO，几何信息神经算子](https://openreview.net/pdf?id=86dXbqT5Ua) | 复杂几何的神经算子提供数据驱动对照 | 对齐体积与表面任务、训练规模和网格输入，不能用表面压力代替体场 |
| S10 [Xia 等，ICML 2026，几何遗忘假设](https://proceedings.mlr.press/v306/xia26a.html) | 检查算子处理过程中是否保留几何信息 | 在相同全局参数下构造不同局部几何，比较壁面误差。该机制不能直接套到显式模型 |

## 验证、统计与可信计算

| 编号与来源 | 可支持的做法 | 不能据此宣称 |
|---|---|---|
| V01 [ASME V&V 20 标准范围说明](https://www.asme.org/codes-standards/find-codes-standards/standard-for-verification-and-validation-in-computational-fluid-dynamics-and-heat-transfer) | 按指定量和验证点，区分计算、实验及比较不确定度 | 仅核对公开范围，没有执行整套标准或取得认证 |
| V02 [Salari 与 Knupp，Sandia 制造解报告](https://www.osti.gov/biblio/759450) | 通过指定精确解反推源项，测试实现与收敛阶 | 制造解不能代替真实流体观测 |
| V03 [Eça 与 Hoekstra，2014，网格加密不确定度](https://www.sciencedirect.com/science/article/pii/S0021999114000278) · [NASA 误差分类](https://www.grc.nasa.gov/WWW/wind/valid/tutorial/errors.html) | 检查多网格变化、收敛形态和不同误差源 | 振荡或未进入渐近区时不得机械套用单一收敛阶 |
| V04 [McGreivy 与 Hakim，2024，弱基线与报告偏差](https://www.nature.com/articles/s42256-024-00897-5) | [正文第 3 页](https://arxiv.org/pdf/2407.07218#page=3)列举比较口径错误。预先固定最强可用对照、报告所有比较 | 不能据此断言新方法都无效，也不能只挑最慢基线 |
| V05 [Mathlib4 正交投影](https://leanprover-community.github.io/mathlib4_docs/Mathlib/Analysis/InnerProductSpace/Projection/Basic.html) · [矩阵运算](https://leanprover-community.github.io/mathlib4_docs/Mathlib/Data/Matrix/Mul.html) | 为 T1、T3 提供基础对象与运算 | 库文档没有替本项目证明加权空间或网格相容性 |
| V06 [Lean 浮点类型与语义](https://lean-lang.org/doc/reference/latest/Basic-Types/Floating-Point-Numbers/) | 区分可推理操作、平台差异与未展开的函数 | Lean 实数定理不能自动推出 Rust 编译产物的正确性 |
