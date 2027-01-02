# P3 仅仿真阶段复核

2027-01-02 · 0.0.87 · [计划与范围](../docs/WORK_PLAN.md#当前执行范围) · [主协议](../benchmarks/PROTOCOL.md) · [同预算补充](../benchmarks/EQUAL_BUDGET.md)

## 阶段结论

当前周期单位盒任务的 P3.1、P3.2 已通过开发核查。可以进入 P4 假设登记。在得到独立于选取过程的新仿真结果前，不把任何路线记作已验证。无正式成绩、候选加速比或通用求解能力结论。

| 要求 | 已核对证据 | 能说明什么 |
|---|---|---|
| 先定标准 | [0.0.82 冻结清单](../research/manifests/P3_SIM_01.json)、[输入清单](../research/manifests/STEADY_INPUTS.csv) | 先锁定开发条件和阈值，随后才有 0.0.83 评价、0.0.84 采集、0.0.85 计时。0.0.86 的预算取自已选对照，未重选 |
| 解析与故障 | [六场校准](EVALUATION_CALIBRATION.md)、[实场故障回归](../crates/fluid-evaluation/tests/calibration.rs) | 同场与平移检查通过，检出错面、周期连接错误、错权、压力反号、非有限值与索引缺陷 |
| 手算与非均匀网格 | [网格校准](../crates/fluid-evaluation/tests/weighted_grid.rs) | 逐轴切分得到体积，验证积分、共同重排和错误交换，另以均匀细分复算 |
| 不确定度 | [分项数据](../research/manifests/EVALUATION_UNCERTAINTY.csv)、[窗口](../research/manifests/BASELINE_WINDOWS.csv) | 解析参照、离散平衡和仿真终点分开。当前 16³ 推进终点约有 1.30% 场误差 |
| 证明与实现前提 | [定标与权重](../proofs/FluidMath/Evaluation.lean)、[残余偏置](../proofs/FluidMath/GaugePenalty.lean)、[证明登记](../research/PROOFS.md) | 七项命题离线重建，另用 Rust 检验有限精度反例 |
| 可追溯基线 | [场与失败](BASELINE_FIELDS.md)、[计时](BASELINE_TIMING.md)、[同预算](EQUAL_BUDGET.md) | 逐项保留稳态资格、错误、未交付和测时波动。B3 仅作单频开发对照 |

### 手算与几何

- 单位盒仅在 x=1/4 处分割，体积为 1/4 和 3/4。取参考 (2,2)，预测 (4,2)，无定标。加权 MAE 为 1/2，均方根为 1，相对 L2 为 1/2。共同重排不变，仅换权得到 √3/2。
- 再把 y、z 各平分。八格体积按 x 优先交替为 1/16 和 3/16。分别令两片上的压力为 (1,5) 与 (0,2)。各自均值为 4 和 3/2，定标后差为 (−3/2,1/2)。加权 MAE 和均方误差都等于 3/4，相对 L2 为 1。固定误差再只换体积时，均方误差变为 7/4，差为 −1。
- 三组独立平移 (0,0)、(0.1,−0.3)、(16,−8) 的加权误差均值绝对值最多 1.111×10⁻¹⁶。均方误差偏离 3/4 的绝对值及与 4³ 同几何等体积细分的 RMSE 差均小于 3.331×10⁻¹⁶。拒绝坐标缺端、零宽、倒序、非有限、非正权及溢出权重和。本项只校准非均匀体积的积分与指标，求解及完整动量评价仍限协议内均匀周期网格。

### 从证明得到的新检查

由两个场各自定标后的加权和为零，可得残差 e 的加权和为零。展开 (e+c)²，交叉项加权后消失，故在**定标之后**残余常量 c 会让均方误差增加 c²。在**定标之前**分别平移两个场，则精确算术的定标结果不变。两种情况不可混淆。Rust 对 c 取 1/8、0.1、2、−3 验算，绝对偏差都不超过 10⁻¹²。

当两场都先加 2⁵⁶，f64 无法保留此处 1 与 5 的差，参考场的 0 与 2 也无法区分。实测压力均方误差由 3/4 变成零，参考尺度下限被触发。该项必须退出普通相对精度判断。只证明精确算术不变性无法排除输入在序列化前已丢失信息。这是数学测试，不是流动学习经验。

### 复核方式

本机用 Lean 4.37.1，逐项核对 [Lake 锁定清单](../proofs/lake-manifest.json)中的九个依赖提交。Mathlib4 为 `58f6e1abecd1dd1ec62c854c5c1d0aa266502bcf`。在新的本地输出目录建立 FluidMath 子目录，令 LEAN_PATH 指向该输出目录及已安装的各包构建库，依次单线程编译 Evaluation、EvaluationChecks、GaugePenalty、GaugePenaltyChecks。示例在仓库根目录使用已具备上述条件的环境。

```text
lean -j1 -R proofs -o tmp/verified87/FluidMath/Evaluation.olean proofs/FluidMath/Evaluation.lean
lean -j1 -R proofs proofs/FluidMath/EvaluationChecks.lean
lean -j1 -R proofs -o tmp/verified87/FluidMath/GaugePenalty.olean proofs/FluidMath/GaugePenalty.lean
lean -j1 -R proofs proofs/FluidMath/GaugePenaltyChecks.lean
cargo test --frozen --release -j1 -p fluid-evaluation -p fluid-baseline --all-targets -- --include-ignored --test-threads=1
```

[原命题](../proofs/FluidMath/EvaluationChecks.lean)与[新增命题](../proofs/FluidMath/GaugePenaltyChecks.lean)的依赖只见 propext、Classical.choice、Quot.sound。两个 Rust 包 28 项测试通过，包括本地开发输入测试。重核[运行账本](../research/EXPERIMENTS.jsonl)中 P3-SIM-001 至 066，编号连续，本地回执和文件摘要匹配。主输出加采集阶段独立评价输出合计 24,494,660 字节，含预检和复跑。进程树累计墙钟 207.9228223 秒，CPU 172.015625 秒，峰值 9,277,440 字节，未重复加计其内部子进程。构建与核验成本另见[预算](../research/BUDGET.md)。

### 对后续工作的约束

当前只有一个几何族、两组驱动。强旋转区和大梯度区各覆盖 7/64、52/512、410/4096 个格子，允许重叠。无壁面和指定物体，壁面力、热流、入口压降无定义。无新几何实测、独立观测或跨来源证据。禁止引用外部算法作比较，先前规划中的相关条目保持未覆盖。候选筛选前必须在当前适用域内登记假设、竞争解释和将推翻它的新交互。变更域时先另立协议。正式测试仍须独立裁判保管任务并实现访问隔离。

当前两类推进对照设边长分格数 n、步数 m、查询数 Q。三轴分别对 n² 条长 n 的线做 n 个各需 n 项的压力投影，每步为 O(n⁴)，局部通量为 O(n³)。合计 O((m+1)n⁴+Q) 时间。B3 结构检查和全场构造为 O(n³+Q)。工作场和输出缓存量级为 O(n³+Q)，另加推进保存的窗口数。无训练参数、模式库或拟合摊销。数据库档案只由离线评价读取。尚无候选可用于计算收支平衡调用次数，不能把它记成零。
