# 下一步与恢复入口

## 仅仿真任务 · 0.0.96

先从 G5、G6 的弱项反例检验是否能通过历史配对的体力差隔离微弱变化。固定旧版、直接求解和拒绝条件，用新组比较场误差和新增项误差。G7 的带外问题需另立观测条件，禁止用参考场补全。另须不同环境、独立复现和正式测试。

## 0.0.95 时的安排

P5 首先冻结变换复用协议。只以已测物理输入及预测构库，隔离参考场和评价标签，比较逐点核对与部分匹配。加入相消边界和新压力扰动，对照直接求解。当前仍需至少五轮实质迭代、不同环境、独立复现和正式裁判。

## 0.0.94 时的安排

逐项核对 P4 路线证据、复杂度、反例与未覆盖条件，优先检验相消判据的失效边界及 R4 的精确复用和假匹配风险。F 组只作回归，另设新环境，保留固定次序、全量干预与按形状选法的成本对照。

## 0.0.93 时的安排

把选择探测次序的方法也纳入学习。先用已见自主仿真读数形成次序，给出何时可停止以及弱项遗漏的可证伪条件。与固定次序、全量干预在相同新输入上比较。单列相消导致的拒绝，不得将保留项计作探测成本。

## 0.0.92 时的安排

先以 C6、D5 的失败残差推导增加尺度的必要条件，比较固定上限与从新仿真交互决定尺度数的学习规则。登记新工况、弱分量与退化反例、消融、资源和拒绝条件，冻结后再打开核查组。A 至 D 不再作为未见验证。

## 0.0.91 时的安排

先冻结从静止响应恢复两种尺度的推导、可拒绝条件和对照。C 组完成回归后再打开 D 组。单倍率判断和 1% 精度分别核查。

## 0.0.90 时的安排

P4 在新仿真交互前登记混频反证，先区分何时应拒绝单尺度假设，再检验可修复的条件。冻结 r3-split 和竞争规则，另留一批未参与设计的开发输入。A、B 均不得用作新版本的独立验证。

## 0.0.89 时的安排

先冻结 R3 的静压单独估频版本和拆除方向选择的对照，再在 B 组同输入比较。不得利用 B 组结果选择新版本后再用同组验证。

## 0.0.88 时的安排

只在 A 组实现并核查 R1–R3 与六种固定对照。按[冻结清单](manifests/P4_SIM_01.json)检查输入与门槛。B 组继续保留。

## 0.0.87 时的安排

P4 先按[计划第 3.2 节](../docs/WORK_PLAN.md)从本轮隔离物理交互登记至少五条机制不同的假设、证据来源、反例、独立检验与资源上限。新的物理输入在观察评价结果之前冻结，和所有已用开发场分开。仅仿真，保留独立裁判边界。

[P3 逐项核对](../reports/P3_SIMULATION_REVIEW.md)已完成，非均匀网格证据仅覆盖积分指标。

[同预算实测](../reports/EQUAL_BUDGET.md)已覆盖当前六份输入。今后比较候选时仍需同轮重测。

[协议第 5.2 节](../benchmarks/PROTOCOL.md)的开发对照计时已完成。18 次 B2 未收敛，保留失败，不纳入合格加速比分母。

[六种配置](manifests/BASELINE_FIELDS.csv)已在开发区完成场与窗口检查。待补操作系统级隔离证据。候选筛选和正式测试仍未开始。

[P3 评价校准](../reports/EVALUATION_CALIBRATION.md)已通过同机复核。两次复跑没有增加物理工况数。

已按[首题与输入边界](../reports/P2_SIMULATION_REVIEW.md)冻结评价协议。不开展候选筛选或正式测试。

已完成第 4 节当前范围复核。独立裁判和外部来源仍未覆盖。

已核查[周期共享通量](../reports/SHARED_FLUX.md)及原失败项。

已[分离长期平衡与空间偏差](../reports/STEADY_REFERENCE.md)。未通过前不开展候选筛选。

已完成[24 项前瞻开发检验](../reports/PRESSURE_OBSERVATIONS.md)。

已[登记干预残余预测](PRESSURE_FORECAST.md)，不得将同一批数据上的解释当作事前预测。

已检查[长宽高不等的周期域](../reports/PRESSURE_GEOMETRY.md)。P2 保持开放。

已完成[周期单步全场压力与速度干预](../reports/PRESSURE_PROBE.md)。当前未开放候选筛选。

已按现行隔离要求核对 [P2 分组与使用边界](../reports/SIMULATION_INVENTORY.md)。

已完成[公共格心与空间盲区检查](../reports/COMMON_CENTERS.md)。

已完成[压力取样复查](../reports/PRESSURE_SAMPLING.md)，仅以本地新交互为依据。

已完成[剩余变化复查](../reports/TAIL_BUDGET.md)。相同持续驱动下的初态历史和时间步已按三档网格方案检查。

从[当前计划](../docs/WORK_PLAN.md#当前执行范围)、[运行前约定](SIMULATION_ONLY.md)与[步长对照报告](../reports/SIMULATION_CLOCK.md)恢复。后续只读取本轮管理信息和本地仿真产生的轨迹。先检查版本、余量与实验号。禁止打开下方旧研究材料。当前开发用工作树独立于先前的未提交分支。

[驱动暂歇与物理尺度对照](../reports/SIMILARITY.md)已完成。已找到压力反弹的反例。把未见工况、空间加密和不同初值分开检查。独立裁判尚未就位，留出正式任务。

## 历史任务（已隔离）


1. 中断后先查 [CHANGELOG](../CHANGELOG.md)、[当前状态](STATUS.md)、Git 状态及[资源余量](BUDGET.md)。按[环境记录](ENVIRONMENT.md)复核 Rust 和 Lean 的锁定版本、测试与公理。
2. 先用 [HL 回放](HEURISTIC_LEARNING.md)查当前来源的有效规则、竞争解释与待查项。增加引用前按[父项核验](HL_LINEAGE.md)审核原件与依赖，校准混合证据只能用于诊断。[顺序学习](EVOLUTION.md)未通过通用采用标准，继续完整核查。P2.1c-2c-4 的 [D01 两档异常](FLUX_ROUNDING.md)维持发现用途，获得原始面通量、母几何或迭代记录后再审。[三份表面](ANEUMO_SURFACES.md)按 HL-029 维持合组，[外壁与 STL 交叉复核](ANEUMO_REGISTRATION.md)已完成，HL-030 限定到同编号原轴比较。下一步优先取得官方映射、切口及坐标变换记录，未有新增证据前不继续从单向距离推断谱系。[D02 首十例](FLOWBENCH_GROUP.md)归同组，后续查坐标偏移、压力规范及逐例稳态依据。沿用[第一批验收单](STARTER_DATA.md)的用途限制，未知项不猜填。
3. 按[方腔证据](D16_AUDIT.md)限制用途，依 [HL-018 与外部对照](CAVITY_REFERENCE.md)补查同采样算子下的独立多网格稳态与参考误差。[五档方腔与同分辨率对照](CAVITY_REFINEMENT.md)已核查停机、细面合并和重建散度。[边缘分区及 HL-026](CAVITY_EDGE.md)已分开核查各场波动与差异。[补查三处目录](literature/CAVITY_REGISTRIES.md)取得 [D26](XPINN_CAVITY.md)。D16 与 D26 的 [Re=1000 同址校准](CAVITY_CROSS_GRID.md)已完成，保留来源与带宽限制。[NSLW 与 Lean 附件](literature/CAVITY_ATTACHMENTS.md)已排除作为独立稳态全场。[同族原生通量](CAVITY_NATIVE.md)已完成六档，HL-039 替代 HL-009。[48³ 配对续算](CAVITY_RESTART.md)已分离漂移与顶盖坐标问题，HL-040 接续 HL-039。[对流格式敏感性](CAVITY_CONVECTION.md)两种变体均未同时减半，HL-041 保留全域及边带核验。[取向与移动壁资料](literature/CAVITY_ORBIT.md)已核实两个二维算例，D16 配套公开分支未找到早期字典。后续查其他机构的三维边界交线处理和同工况独立多网格资料，保留 Pavlov v2 附件限流记录。[发布记录与切面附件](literature/CAVITY_RECORDS.md)已完成版本去重与配图核查，未取得原生空腔场。[OpenAIRE 复查](literature/OPENAIRE_CAVITY.md)已找回 Zhou 等配图包，尚未确认无障碍参考库另发原件。后续恢复 Harvard Dataverse、Mendeley 文件目录并核查 PI-BSR、虚拟传感与 Palabos 的附件，从其他机构库追查 Re=100 匀速顶盖的速度、压力、原生网格与稳态记录，核验实际步长和网距后再引用稳定性条件。D21 已排除三维方腔用途。P2.2a 已完成，运行 `cargo run --locked -p fluid-cli --bin split-audit -- --check` 复核[划分](DATA_SPLITS.md)。P2.2b-1 已完成[合成提案隔离](ISOLATION.md)，P2.2b-2a 已通过[受限身份与独立评分演练](PROCESS_ISOLATION.md)。P2.2b-2c 已在[已见三维场](FIELD_ISOLATION.md)上验证权限、重算和独立评分。P2.2b-2 仍须建立本机开发者无法取得的标签保管、正式候选与评分协议冻结及独立首评记录。[四场移除与差商分析](CAVITY_SPAN.md)已完成，保留 HL-016、017 对后续校准的约束。[切片与剖面](SECTIONS.md)已覆盖 D01 与 D02 当前发现组。[HL-021 与覆盖定理](SECTION_PEAK.md)限定峰值结论。新几何需重验。[D15 几何和求积检查](PIPE_GEOMETRY.md)已完成，保留侧壁几何误差。[D03 三档点云](POROUS_AUDIT.md)保留壁面非零反例，取得边界标记、宏观速度重构和停机历史后再查。[D02 首组尺度与残差](FLOWBENCH_SCALE.md)保留 HL-022、023 的限制。[双分区检查](FLOWBENCH_NEIGHBORHOOD.md)已完成。[单项与交叉项](FLOWBENCH_BALANCE.md)已按 HL-024 复算。[三档步幅复验](FLOWBENCH_STRIDES.md)已完成。保留 HL-027 的中间步幅。[整列交错和](FLOWBENCH_RAYS.md)已排除联合假设，[外层覆写复核](FLOWBENCH_OVERWRITE.md)分清了自由覆写与近壁增量约束，HL-031 替代 HL-028。[障碍内压力支撑](FLOWBENCH_SUPPORT.md)已排除局部取值与无抵消的角点覆盖假设，HL-032 替代 HL-006。[压力值与基准变换](FLOWBENCH_FILL.md)按十工况压力序列分组，排除共同模板，HL-033 替代 HL-032。[压力排列与距离场](FLOWBENCH_LAYOUT.md)确认重复类均为轴向线段，HL-034 替代 HL-033。[整列截面](FLOWBENCH_COLUMNS.md)复核通过，已排除解析同心圆柱，HL-035 替代 HL-031。[六种正棱柱](FLOWBENCH_POLYGON.md)均有反例。HL-036 替代 HL-035。[顶点量化](FLOWBENCH_VERTICES.md)逐位复算首例 X0，HL-037 替代 HL-036。[速度掩码](FLOWBENCH_MASK.md)已排除单元中心直接判零，保留相容区间，HL-038 替代 HL-037。继续查同版后处理、压力单位与逐例停机证据。[预留组公开复核](RESERVED_REVIEW.md)已排除 D17 与 D05 的三维参考用途。已按[方腔目录](literature/CAVITY_SEARCH.md)复查资料。[Palabos 附件](literature/PALABOS_CAVITY.md)已完成核验。[PICT 转录表对照](CAVITY_SPECTRAL.md)已找出两处反例。后续追查 Albensoeder 与 Kuhlmann 的 Re=1000 立方体原表及误差、Palabos 原始输出、D16 原生记录及其他机构库。优先补充与 D16 物理条件相同、可独立保管的三维参考，先核对输入配置和质量证据，再决定是否收录。禁止将已看过的场转为盲测。正式独立保管尚未建立，预留数据不解包、不读取场值。未完成 P2 不进入算法筛选。

4. [D04 公开统计](literature/NYU_BENCHMARK.md)已核查。[三维解析校准输入](ETHIER_INPUTS.md)已分别核对压力、梯度、散度和动量。待 P2 通过后再用独立离散算子检查误差，不作稳态盲测或算法排名。

5. [D27–D29](literature/STEADY_VOLUMES.md)已完成目录初筛。优先从 D28 论文和公开配置核查流热耦合、原始 CFD 参考与含噪标签的对应，先解决保管再取档。D27 待补 1,163 个子体至公开目录的映射、许可、裁切坐标和停机记录。D29 不作矢量基准。继续追查 D16 同工况来源。

6. [已知样本回查](literature/SOURCE_RECHECK.md)发现 OpenAlex 的三维窄检索会漏掉 D16。继续按作者与工况查 D28。对 27 条仅以 DOI 为题名的记录，先查母论文和附件描述，避免按标题漏筛。

7. [HL-042 两组三网格](CAVITY_GRID_STUDY.md)已发现全域与边带补集的不同判定。[HL-043 带宽复核](CAVITY_BANDS.md)已覆盖 48³ 原尺度平方和与 29 个分区。后续转向独立工况和原始证据，不再将同批场重复切分计为验证来源。对照其他来源时继续要求原生通量、残差历史与独立收敛证据。

8. [单目录首评演练](FIRST_SCORE.md)已完成。[重算生成核对](FIELD_ORIGIN.md)已用已见工况复现历史字节，并拒绝用未绑定的旧声明替代。[单一受理点](SCORE_SITE.md)已核对不同工作目录共用一次机会。后续核查独立保管方的唯一任务登记、抗回滚与见证来源，正式评分还须解决独立保管、参考质量和协议冻结。不得以本机两个演练目录代替两个独立来源。
