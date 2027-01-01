# FluidSolver

FluidSolver 研究如何从几何、边界条件和工况直接计算三维流场，并检验哪些数学结构可以降低求解成本。

以[启发式学习（HL）](research/HEURISTIC_LEARNING.md)贯穿研究。用历史观察选择新检验，以已证定理构造新证明，并对选择和学习的方法本身进行版本管理、反证和对照。查看[方法演化](research/EVOLUTION.md)或运行 `cargo run --locked -p fluid-cli --bin hl-review -- --check` 核对档案。

已完成环境与复现阶段，进入数据审查。当前可读取三维方腔数据、重建中面与剖面、运行运动学压力测试并核验压差恒等式。已用 Rust 实现 [Re=100 方腔五档交错网格校准与 48³ 对照](research/CAVITY_REFINEMENT.md)，记录原生面速度与局部残差，并单独复核[顶盖边缘的压力与速度差](research/CAVITY_EDGE.md)。已用[外部转录表](research/CAVITY_SPECTRAL.md)核查 Re=1000 的两条中心线。已在 Windows 受限进程中[重新生成并独立评分已见三维场](research/FIELD_ISOLATION.md)。候选求解器和性能验证仍待完成。首轮将研究三维稳态不可压缩层流。Rust 负责数值计算和实验，Lean 4 与 Mathlib4 负责数学建模、推导与证明核验。

| 阅读入口 | 内容 |
|---|---|
| [工作计划](docs/WORK_PLAN.md) | 研究范围、阶段任务、候选路线与验收标准 |
| [HL 方法对照](reports/ORDER_LEARNING.md) | 用预热和后续批次比较五种诊断顺序，保留失效条件 |
| [当前进度](research/STATUS.md) · [下一步](research/NEXT.md) | 已验收成果、剩余条件与恢复入口 |
| [本机环境](research/ENVIRONMENT.md) · [首轮预算](research/BUDGET.md) | 设备、工具链、资源上限与停机步骤 |
| [Rust 核心](crates/fluid-core/src/lib.rs) · [证明记录](research/PROOFS.md) | 有向压差、单锚判定与共同平移的等价证明及浮点反例 |
| [科研知识库](research/LITERATURE.md) | 公开题录、专题证据、近期预印本与适用边界 |
| [工作计划审查](docs/PLAN_REVIEW.md) | 从文献证据到实验取舍，列出仍待验证的分歧 |
| [分组与接触限制](research/DATA_SPLITS.md) · [划分清单](research/manifests/SPLITS.jsonl) | 资料分组、同源风险、候选可用输入和校验方法 |
| [启动数据验收单](research/STARTER_DATA.md) · [下载清单](research/manifests/STARTER_DATA.csv) | 本地样本、许可、字节范围、校验与适用边界 |
| [D01、D02 来源核查](research/SOURCE_INDEX.md) · [目录补采清单](research/manifests/SOURCE_INDEX.csv) | 核对归档版本、嵌套成员和数组长度，记录尚缺的几何与通道证据 |
| [Aneumo 三维网格与通量](research/D01_AUDIT.md) · [舍入误差界](research/FLUX_ROUNDING.md) | 混合单元与边界的核查、失败记录及复现命令 |
| [FlowBench 首八例](research/D02_AUDIT.md) · [首组补全](research/FLOWBENCH_GROUP.md) | 十例掩码、壁面、轴向与通道对照，提供论文依据与复算步骤 |
| [第二批数据验收单](research/PHASE2_DATA.md) · [下载与划分清单](research/manifests/PHASE2_DATA.csv) | 三维方腔、网格加密、实验测量、预留数据与专项对照 |
| [数据与基准台账](research/DATASETS.md) | 区分三维稳态候选、校准问题和后续专项 |
| [D16 读取与复核](research/D16_AUDIT.md) · [运行档案](research/EXPERIMENTS.jsonl) | 用 Rust 读取四组三维方腔数据并核查 24 个字段摘要 |
| [方腔低维性与梯度检查](research/CAVITY_SPAN.md) | 分开核对样本内变化、逐工况仿射表示能力和梯度差异 |
| [方腔诊断报告与复现命令](reports/D16_CAVITY.md) · [对照图](reports/figures/d16-cavity.svg) | 对比四个雷诺数下的压力、近壁速度、镜像、重建通量及插值差异 |
| [独立评价协议](docs/WORK_PLAN.md#7-独立评价协议) | 误差定义、成本核算与盲测要求 |
| [仓库规范](AGENTS.md) | 文件归类、命名、版本管理及提交检查 |
| [变更日志](CHANGELOG.md) | 各版本的交付范围、验证与限制 |
