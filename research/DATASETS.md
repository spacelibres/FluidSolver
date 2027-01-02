# 流场数据与基准筛查

[知识库索引](LITERATURE.md) · [工作计划第 4 节](../docs/WORK_PLAN.md#4-数据与参考解)

2027-01-01 初筛 14 项来源或基准。2027-01-02 分两批取得 D01、D02、D03、D05 和 D15–D25 的文件或片段。随后补取 [D26 方腔](XPINN_CAVITY.md)。D27–D29 仅取得目录或文献资料。29 个编号中 16 个有本地实验样本或网格，范围从单个算例到完整源档不等。另查得 [D04 三维统计表](literature/NYU_BENCHMARK.md)，仅属文献资料，未计入 16 个样本来源。D06–D14 仍为文献候选。**没有来源通过独立盲测准入。** [整组划分与限制](DATA_SPLITS.md)及[机器清单](manifests/SPLITS.jsonl)覆盖所有已登记原件和区段。 见[首批验收单](STARTER_DATA.md)、[首批清单](manifests/STARTER_DATA.csv)、[第二批证据卡](PHASE2_DATA.md)与[第二批清单](manifests/PHASE2_DATA.csv)。

## 第二批与后续补采

| 来源 | 已取得 | 准入决定 |
|---|---|---|
| D16 [Li，OpenFOAM 方腔与热流体](https://zenodo.org/records/23178513) | 五个文件，核查三维顶盖方腔与自然对流共九个工况。[Rust 已复核方腔稳态组](D16_AUDIT.md) | 顶盖方腔四个稳态工况用于发现，时间平均场与热流体分组 |
| D17 [Hinder，LUMA 与 Code_Saturne](https://zenodo.org/records/7232085) | Re=400 二维方腔的三维薄层实现 | [公开配置复核](RESERVED_REVIEW.md)，仅预留二维耦合专项 |
| D18 [Hasler 与 Obrist，Tomo-PIV](https://zenodo.org/records/1163562) | 小型主动脉根部模型的实验速度与几何 | 非定常、含缺测、无压力，仅供观测专项 |
| D19 [Azam 等，粗糙通道 Stokes 流](https://zenodo.org/records/24707624) | 数值补充包 | 低惯性阻力与各向异性校准候选 |
| D20 [Pavlov，Poiseuille 对照矩阵](https://zenodo.org/records/20009661) | 72 条汇总记录及配套文件 | 格子 Boltzmann 壁面与分辨率对照，区别于 D15 圆管 |
| D21 [Bartholomew 等，ASiMoV-CCS](https://zenodo.org/records/14357034) | [二维方腔配置](CAVITY_REFERENCE.md)、中心线、探针与 Taylor–Green 涡资料 | 剖面与时变校准，不充作三维稳态全场 |
| D22 [Cenzato 等，Ground-Wing](https://huggingface.co/datasets/andreacenzato/Ground-Wing) | 单个近地机翼工况的几何、表面与体网格文件 | 不可压 RANS，限大网格与外流专项 |
| D23 [Immordino，ONERA M6](https://zenodo.org/records/17104981) | M6 表面包与说明 | 跨声速表面分析，不能计算体场误差 |
| D24 [Ceci，超声速零压梯度边界层](https://zenodo.org/records/12810196) | M2 包 | 统计剖面，不能替代激波工况 |
| D25 [Volpiani 等，激波与边界层相互作用](https://zenodo.org/records/8307822) | 两种壁温条件的输入、入口剖面与统计文件 | 已核成员完整性，统计量定义与二进制布局待核 |
| D26 [El Halabi 与 Takahashi，XPINN 附件](https://doi.org/10.5281/zenodo.25578162) | [Re=1000 三维单盖方腔](XPINN_CAVITY.md)，64³ 内点、三分量速度与压力，MIT | D16 同族校准。未证参考求解器、残差与网格误差 |

## 三维稳态候选

[核查记录与限制](literature/STEADY_VOLUMES.md) · 2027-01-02 · 均未下载标签。

| 来源 | 公开依据 | 准入决定 |
|---|---|---|
| D27 [Emeliana 等，数字砂岩](https://grid.unpad.ac.id/~mlporeflow/en/index.html) | 9 组砂岩，698 个可见子体目录，Kirby 70 组文件名配对 | 待核 1,163 个子体的版本映射、许可、来源重合和停机记录 |
| D28 [Wang 等，三维异形通道](https://doi.org/10.57760/sciencedb.38455) | CC BY 4.0，声明三分量速度、压力与温度 | 先查流热耦合、干净参考解、压力基准与保管路径 |
| D29 [Kanavas 等，岩石溶蚀](https://doi.org/10.5061/dryad.dr7sqvb81) | CC0，26 组速度模长与反应速率 | 无法恢复方向和压力，排除矢量场基准 |

## 优先核对

| 编号与来源 | 依据 | 剩余风险与使用边界 |
|---|---|---|
| D01 [AneumoBench，2026 修订版](https://arxiv.org/abs/2505.14717v2) | 摘要列出 401 个母几何、9,693 个派生记录，8 个入口条件下合计 80,752 个稳态速度与压力案例，另有瞬态序列 | 先查许可与可访问性、体网格、单位、物性模型、出口条件及源几何映射。只考虑物理假设一致的稳态子集，同一母几何整族隔离。[较早的 Aneumo 论文](https://arxiv.org/abs/2501.09980)不另算独立来源 |
| D02 [FlowBench 论文](https://arxiv.org/abs/2409.18032) · [数据卡](https://huggingface.co/datasets/BGLab/FlowBench) | 三维顶盖驱动方腔子集标明 128³ 网格及四类障碍物，数据卡标注 CC BY-NC 4.0 | 核对三维子集是否提供独立稳态、完整速度分量及压力、掩码、雷诺数和边界。先确认用途符合非商业许可。规则网格不代表所有单元都在流体域 |
| D03 [三维周期多孔介质 Stokes 数据](https://zenodo.org/records/14979637) | 已核查各三个分辨率。MLBM 提供密度和速度散度，MACM 提供压力。两套点云数量不同 | 用于低惯性极限与跨算法检查。核对压力定义、驱动力及周期规范，不能直接把密度当压力。两种计算方法共享问题来源 |
| D04 [不可压缩 NS 层流基准集合](https://arxiv.org/abs/2112.05309) | 涵盖二维和三维几何、边界、解析与制造解及多种离散选择 | 优先选择三维解析题交叉核对。只有几何和边界、需自行生成解的部分计入校准，不计为外部已知体场 |
| D15 [圆管 Poiseuille 校准网格](https://zenodo.org/records/14503385) | 已提取两组各三级网格和截面定义，CC BY 4.0 | D04 的论文和作者页尚未定位到可核验许可的原始三维体场包。D15 补充网格加密检查，解析参考解须独立生成 |

## 仅适合部分目标或后续阶段

| 编号与来源 | 可用方向 | 首轮限制 |
|---|---|---|
| D05 [二维多保真障碍物流，2026](https://arxiv.org/abs/2611.18763v1) | 4,500 个二维稳态层流案例、五种离散配置，可对照粗解校正 | 不证明三维泛化 |
| D06 [AeroZoo，2026 修订版](https://arxiv.org/abs/2611.17152v3) | 分离几何、外域与边界输入，借鉴分组协议 | URANS 时间平均值不能替代稳态层流解 |
| D07 [AhmedML](https://arxiv.org/abs/2407.20801) | 钝体分离与汽车几何变形 | 尺度解析模拟，核对平均与瞬时场差异 |
| D08 [DrivAerML](https://arxiv.org/abs/2408.11969) | 车辆尾流与新几何挑战 | 核对与 D07 的共同工作流及来源关联，不能仅按名称判为独立 |
| D09 [PDEBench](https://arxiv.org/abs/2210.07182) | 多方程与时序基准，测试数据接口和误差统计 | 必须按具体子任务核对维度、压缩性和时间依赖 |
| D10 [The Well](https://arxiv.org/abs/2412.00568) | 跨物理问题和长期演化评价 | 整个合集不构成单一稳态任务 |
| D11 [三维多孔介质两相流，Scientific Data](https://www.nature.com/articles/s41597-026-07009-5) | 介质、黏度比与接触角变化下的速度和压力时序 | 两相、含界面，留待多物理阶段 |
| D12 [自然多孔介质惯性流](https://zenodo.org/records/17161579) | 记录说明含二维几何、OpenFOAM 设置及多雷诺数稳态速度场 | 二维且压力可用性待确认 |
| D13 [单血管壁面数据](https://huggingface.co/datasets/angioinsight/single-vessel-flow/blob/main/README.md) | 数据卡描述几何条件与壁面场预测 | 不得把壁面数据当作体积解 |
| D14 [LagrangeBench](https://papers.neurips.cc/paper_files/paper/2023/hash/ccac3b120c7dc86d45f56830732b62be-Abstract-Datasets_and_Benchmarks.html) | 研究粒子表示及轨迹漂移的对照 | 粒子轨迹与稳态欧拉体场的输入输出不同 |

## P2 取舍与数据卡

1. 优先采用 D16 的稳态组。D01 [三个表面](ANEUMO_SURFACES.md)发现精确几何重用，维持合组并继续追溯母几何，[D02 首十例](FLOWBENCH_GROUP.md)的字段解释与分组已核查，继续核对坐标与压力尺度。D03 检查低惯性极限，D04 与 D15 准备解析校准。D05 已补齐[同一算例五种配置](https://huggingface.co/datasets/asaydam/ms-cofd-2dsl-raw)，只比较二维离散差异。
2. 先查授权、来源相互关系和公开元数据，生成划分清单。仅对发现集读取代表性样本。记录原始版本及摘要、下载方式、文件大小、实际数组形状、网格与权重、变量范围、无效值、边界、工况、求解器、收敛与可视化检查。
3. 每个来源逐项给出“允许使用、限专项、拒绝、待核”决定与理由。若找不到足够的独立可比来源，保留缺项，追加定向检索。不能用不同方程的三个公开集合拼凑跨来源精度结论。
