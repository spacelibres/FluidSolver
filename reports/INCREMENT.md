# 第七轮 · 体力差、闭合回路与弱压力变化

2027-01-02 · 0.0.97 · SIM-H20 · P5 开发实验

在 H1、H2、H3、H4、H9 五种单尺度扰动的十份输入中，increment 有八份同时通过 1% 整场与新增压力检查，两份因匹配并列而拒绝。**预设的全称假设失败。** 只看整场精度还会掩盖新增项遗漏。H1 幅值为 3 × 10⁻¹⁵，select 的整场通过，新增压力相对误差却约为 100%。

## 复核与隔离

依据[预设协议](../benchmarks/INCREMENT.md)与[锁定清单](../research/manifests/P5_SIM_02.json)，先回归 G4、G5、G6。原 72 个位置的输入、场、状态和门槛全部复现。新方法在 G5、G6 四份输入上因匹配并列拒绝。保留首版规则后于本地 15:52:19 打开[新工况](../research/manifests/INCREMENT_DESIGN.csv)。H 组 11 个条件各两档，共 330 个位置，含回归共 [420 条](../research/manifests/INCREMENT.csv)。H0 至 H7 共用同一基流，H8 至 H10 共用另一基流，不作独立来源计数。

[增量程序](../crates/fluid-baseline/src/bin/reuse/increment.rs)用历史仿真测得的形状读数筛选配对体力差。在单一次数、方向相容、回路闭合时，分别沿两个轴序积分，再将离散势压换算为格心连续势压。该轮使用了 R5 的回路必要条件，仍依赖 R4 已测速度，没有实现从任意动量余量构造速度的完整 R5。

## 整场与新增项分别计分

| 配置 | H 全组整场通过 / 22 | 五种单尺度扰动整场通过 / 10 | 同时通过 / 10 |
|---|---:|---:|---:|
| increment | 12 | 8 | 8 |
| raw-step 不换算 | 12 | 8 | 2 |
| ignore 忽略变化 | 10 | 4 | 0 |
| select | 16 | 6 | 4 |
| fixed | 16 | 6 | 4 |
| r3-split | 20 | 10 | 8 |

均用 1% 门槛，拒绝计入分母。r3-split 和 increment 同时通过数相同，失效位置不同。r3-split 在 H9 新增项上误差约 24.25% 和 5.34%。increment 在 H9 通过，在 H3 无交付。H1 的 increment 增量误差分别为 0.0130% 和 0.00792%。H4 不换算时误差为 11.07% 和 2.62%。单看完整场无法辨别这种差异。

- H5 的剪切变化和 H6 的混频在两档网格都提前被并列规则拒绝。因此预期的方环拒绝和混频拒绝均未被本批物理实验证实。单元测试另行验证单边破坏、恒定非零绕行和双路径恢复。
- H7 的微小非零差被弱信号规则拒绝。H10 与 H8 的采样相同，带外新增项完全漏掉，重现[第六轮的不可辨识性](TRANSPORT.md)。
- [离线复核](../crates/fluid-evaluation/examples/increment_audit.rs)用解析扰动和同一方法的两份预测计算新增项误差。对齐对照场后，另枚举同一对照的变换，记录峰值差不高于实际配对的变换数。G5、G6、H3、H5、H6 各为 8 或 16 个，除原位外均存在微小体力差，最大仅 2.78 × 10⁻¹⁷。H3 粗格中，改变的分量数从 512 到 890 不等。H8、H9 有多个完全相同的变换，不构成数值冲突。详见[分项核查](../research/manifests/INCREMENT_AUDIT.csv)。这些观察与平移对称性被舍入扰动相符，未独立定位误差来源。

下一轮检验并列时先比较改变分量的数量，仍须核查回路与形状。保持本版作为对照，不能把 H 再当作未见验证。

## 复现与边界

沿用[第六轮记忆库和运行方法](TRANSPORT.md)。以本版本构建 mixed、reuse、mixed_trials。按[台账](../research/EXPERIMENTS.jsonl) P5-SIM-011 至 024 执行每况，结果目录必须为空，重跑另记编号。该版本对 G4 至 G6 也增加三项配置。具有原批次的本地场、日志、回执和合并表时，从根目录执行以下核查。

```text
cargo run --frozen --release -j1 -p fluid-evaluation --example stage_review -- increment
cargo run --frozen --release -j1 -p fluid-evaluation --example increment_audit
```

[代数证明](../proofs/FluidMath/Increment.lean)覆盖方环、周期绕行、对齐和误差拆分，没有给出弱信号舍入保证。实验限于两档周期盒和现有记忆库。Windows x64、Core Ultra X7 358H、单线程 f64，14 批共 31.9598413 秒、16.390625 CPU 秒，峰值 10,579,968 字节。未作速度排序。
