# 2026 年前沿跟踪

[知识库索引](../LITERATURE.md) · [基础与正式出版来源](EVIDENCE.md) · [数据源筛查](../DATASETS.md)

本表选取 2026 年首次提交或修订的 22 项研究，固定核对时的 arXiv 版本和首位作者。均按预印本证据使用，不据收录推断已通过同行评议。核读范围为摘要及标明的正文段落，未核验作者的全部推导、性能或代码。日期以原版页面为准，F22 首次提交于 2025 年，2026 年有修订。

| 编号 | 原文、首位作者与版本 | 研究线索、适用域及本项目的判别方法 |
|---|---|---|
| F01 | [FOCO: Test-Time Refinement for PDE Surrogates via Flow Corrector](https://arxiv.org/abs/2612.30221v1) · Yaozhong Shi · 2612.30221v1 | 冻结代理后迭代修正。按修正步数画误差与耗时曲线，不能将修正后结果计为单次显式求值。 |
| F02 | [Evidence-Driven Active Diagnosis and Trustworthy Causal Experience Reuse for Failure Recovery in CFD Agents](https://arxiv.org/abs/2612.16358v2) · Yutong Li · 2612.16358v2 | 相似故障可能来自不同原因。先在受控扰动上比较诊断，再决定是否复用修复策略。 |
| F03 | [STP: A Parameter-level Sharing CFD Surrogate Model for Steady and Transient Tasks](https://arxiv.org/abs/2612.11738v1) · Zhongqi Hu · 2612.11738v1 | 多任务模型共享稳态与瞬态表示。仅在扩展阶段比较共享与分离表示，不能混合两类标签。 |
| F04 | [Bridging Geometry and Parameters: Asymmetric Prior Distillation for Aerodynamic Operator Learning](https://arxiv.org/abs/2612.09491v1) · Han Xiao · 2612.09491v1 | 区分几何形状与设计参数。做仅几何、仅已知参数、联合输入三组消融，检查是否依赖逆推参数。 |
| F05 | [Formalizing Leray-Hopf Nonuniqueness for the Unforced Navier-Stokes Equations](https://arxiv.org/abs/2612.04720v1) · Robert Joseph George · 2612.04720v1 | 作者报告在 Lean 中核验特定无外力三维弱解非唯一性构造。可借鉴证书组织方式，不能直接推论本项目稳态边值问题非唯一。 |
| F06 | [AeroZoo: A Benchmark of Well-Posed Flow Problems for Foundation Models of Aerodynamics](https://arxiv.org/abs/2611.17152v3) · Peter Sharpe · 2611.17152v3 | 把边界类型和值显式输入，分别测试新外形和新外域。其目标是 URANS 时间平均，不能充当层流稳态真值。 |
| F07 | [Multi-agent System for Automatic Discovery of Pareto-optimal Meta-solvers for PDEs](https://arxiv.org/abs/2611.31611v1) · Youngkyu Lee · 2611.31611v1 | 对线性求解配置作多目标搜索。单列配置搜索耗时，区分求解器选择与新算法发现。 |
| F08 | [Measuring and Improving Transfer of Neural Surrogates for Vehicle Aerodynamics](https://arxiv.org/abs/2611.24843v1) · Favour Nerrise · 2611.24843v1 | 考察不同车型间迁移。将直接迁移与接触新类别样本后适配分开统计。 |
| F09 | [A multi-fidelity dataset of two-dimensional steady laminar channel flow around obstacles](https://arxiv.org/abs/2611.18763v1) · Alper Saydam · 2611.18763v1 | 同一二维层流工况有多种数值配置。可检验粗解校正和参考误差，不能作为三维验证。 |
| F10 | [SimpFlow: Transferable Pretraining for Fluid Dynamics via Simplified Physics](https://arxiv.org/abs/2611.12275v1) · Ruijie Li · 2611.12275v1 | 使用简化势流给多几何提供预训练监督。将简化物理单独设为基线，检查其近壁失效。 |
| F11 | [Cross-Domain Pretraining for Steady-State Neural CFD Surrogates](https://arxiv.org/abs/2610.10398v1) · Anthony Zhou · 2610.10398v1 | 稳态跨应用预训练。统计外部样本依赖，隔离目标域信息及后续微调费用。 |
| F12 | [Non intrusive parametric Reduced Order Models based on physics for incompressible flow](https://arxiv.org/abs/2610.13425v1) · Cyrille Allery · 2610.13425v1 | 结构化算子推断面向参数化瞬态不可压缩问题。可借鉴结构约束，稳态与瞬态需各自验证。 |
| F13 | [Navier-Stokes lost in translation: Why Lean verification of AI autoformalisation does not guarantee correct natural language proofs](https://arxiv.org/abs/2610.08144v1) · Alexander Bastounis · 2610.08144v1 | 自然语言到 Lean 的翻译可能改变命题。将量词、空间、边界、常数依赖回译，对照原问题签核。 |
| F14 | [Heuristic Learning for Active Flow Control Using Coding Agents](https://arxiv.org/abs/2607.11565v1) · Paul Garnier · 2607.11565v1 | 以显式启发式策略执行主动流动控制。控制回报不能证明速度和压力预测正确。 |
| F15 | [Formalization of the Galerkin Construction for the Two-Dimensional Navier--Stokes Equations in Lean](https://arxiv.org/abs/2609.33033v1) · Weinan Wang · 2609.33033v1 | 作者报告二维有界域、无滑移条件下的 Galerkin 弱解构造。只跟踪可复用引理，不主张已有三维求解器。 |
| F16 | [A Comparative Study of Finite-Volume-based Coupled and Segregated Reduced-Order Models for Incompressible Flows in Parametrized Domains](https://arxiv.org/abs/2609.07472v1) · Andrea Buffolini · 2609.07472v1 | 二维稳态变几何案例比较耦合和分离式降阶求解。检验压力回代误差，不能将二维速度比外推至三维。 |
| F17 | [Surrogate-Newton coupling enables fast and reliable steady CFD for out-of-distribution geometries](https://arxiv.org/abs/2608.04400v2) · Mingcheng Lei · 2608.04400v2 | 学习全场初始化，再作残差控制的 Newton–Krylov 校正。[正文第 1 页](https://arxiv.org/pdf/2608.04400#page=1)为跨声速案例。以显式初值替代学习初值是本项目新假设，尚未验证。 |
| F18 | [Solver Exactness, Learned Flexibility: Equivariant Boundary-Correction Operators for Stokes Flow](https://arxiv.org/abs/2606.25075v3) · Denis Gueyffier · 2606.25075v3 | 把精确结构与边界校正分开。[正文第 2 页](https://arxiv.org/pdf/2606.25075#page=2)限定核心试验为二维内部 Stokes 问题。三维惯性残差必须独立测量。 |
| F19 | [Formalizing Numerical Analysis: An Agent Pipeline and Quality Audit Beyond Kernel Acceptance](https://arxiv.org/abs/2606.14000v1) · Theodore Meek · 2606.14000v1 | 数值分析形式化质量审查。借鉴结论强度和前提检查，原任务是常微分方程教材。 |
| F20 | [AI CFD Scientist: Toward Open-Ended Computational Fluid Dynamics Discovery with Physics-Aware AI Agents](https://arxiv.org/abs/2605.06607v3) · Nithin Somasekharan · 2605.06607v3 | 用物理检查和场图诊断辅助 CFD 研究。需要固定独立评价，程序完成和科学有效分开判定。 |
| F21 | [Certified Reduced-Order Surrogates and Stability Margins in Viscous Incompressible Flow and Fluid--Structure Interaction](https://arxiv.org/abs/2602.15059v1) · Chandrasekhar Gokavarapu · 2602.15059v1 | 有前提的能量界与残差证书。检查能量不等式和常数是否可算，不能把有界性当作点态精度。 |
| F22 | [Corrected Trapezoidal Rules for Near-Singular Surface Integrals Applied to 3D Ellipsoids in Stokes Flow](https://arxiv.org/abs/2504.01144v2) · Monika Nitsche · 2504.01144v2 | 三维椭球 Stokes 近奇异积分修正。按查询距离与局部面元尺寸之比检验近表面精度，不能假定任意几何都有效。 |

## 需要同时保留的相反解释

- F01、F17 的收益可能来自额外计算预算。固定总时间，把同样预算给经典求解器或增量校正，比较精度与失败率。
- F04、F06 提示输入描述会改变排名。若外域和边界没有给全，先判定任务是否可辨识，再比较网络、显式公式和数值解法。
- F05、F15 显示形式化工作可以深入到分析与证书，F13、F19 提醒检查形式命题本身。数学对象、证明核与实现对应各有独立验收条件。
- F10、F18 可启发物理主项加校正的组合。若采样点依赖目标解，或校正需要先遍历全域，应降为离线诊断或混合全场路线。
