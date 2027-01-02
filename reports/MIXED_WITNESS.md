# P4 混频发现 · 两位置反证

2027-01-02 · 0.0.91 · SIM-H15 · [事前约定](../benchmarks/MIXED_WITNESS.md) · [冻结摘要](../research/manifests/P4_SIM_03.json) · [108 个结果位置](../research/manifests/MIXED_DISCOVERY.csv)

## 结论

允许不同方向出现同一次数，拒绝需要多个换算因子的压力。guard 在 C1、C5 的四份网格输入通过 1% 联合检查，在 C2、C3、C4、C6 的八份输入拒绝单尺度换算。接受组的不一致度 δ 最大 1.48×10⁻¹²，拒绝组最小 0.162，预设阈值 10⁻⁸ 未调整。全部 12 份正反探测的速度和峰值为零。这是一次结构判据的修订，尚未修复混频输入。

| 条件 | 势压结构 | 旧版压力相对 L2，8³ / 16³ | pivot 压力相对 L2，8³ / 16³ | guard |
|---|---|---|---|---|
| C1 | 单轴一次 | 均 <10⁻¹⁰% | 均 <10⁻¹⁰% | 两份通过 |
| C2 | 同轴一、二次 | 3.681% / 0.896% | 4.205% / 1.107% | 两份拒绝 |
| C3 | 分轴一、二次 | 4.065% / 0.974% | 4.810% / 1.214% | 两份拒绝 |
| C4 | 斜向一、三次 | 9.484% / 2.161% | 13.049% / 3.686% | 两份拒绝 |
| C5 | 分轴均为二次 | 5.845% / 1.289% | 均 <10⁻¹⁰% | 两份通过 |
| C6 | 同轴一、二、三次 | 9.559% / 2.225% | 10.029% / 2.785% | 两份拒绝 |

[工况定义](../research/manifests/MIXED_DESIGN.csv)中的 C1、C2 为仅改变势的配对。C5 反驳了多方向必然妨碍单尺度换算的说法。C2、C3 的 16³ 旧版仍通过 1%，尽管其压力含两个不同尺度。拒绝不能算作交付或精度提升。旧版、pivot、guard 均有 4/12 份通过 1%，通过的子集并不相同。guard 的价值是能在看不到参照时指出单倍率解释失效。

## 证据与限制

[代数证明](../proofs/FluidMath/ScaleWitness.lean)从两项同倍率必有零行列式，推到两个独立形状以不同倍率叠加时不可能有统一倍率。数值上取最大 |X| 处确定候选倍率，再找剩余偏差最大的另一位置。表中的 base_index、other_index 是方向编号乘以 n³ 加原生线性索引。该检验对弱信号、退化采样和有限精度没有普遍保证。

两档 b1 各 12 份均达到时间推进稳态，各 8 份通过 10%、4 份通过 5%，无 1% 通过。b2 共 32 次未收敛，512 步两份通过 10%。b3 逐一拒绝结构，共 12 份。pivot 的 12 个预测中 8 份超出 1% 联合门槛，guard 拒绝这 8 份，在接受集与 pivot 相同。各组同属一个几何族，不能给出独立样本置信度或泛化结论。

## 复核入口

[预测进程](../crates/fluid-baseline/src/bin/mixed.rs)调用冻结的 0.0.90 探测进程对两个相反体力求响应，再用本地仿真取得静止压力。[评价程序](../crates/fluid-evaluation/examples/mixed_trials.rs)单独构造体力和解析场，记录未收敛、拒绝和实测场。每个求解进程只接收配置和输入数组。空目录与清除继承变量不能替代裁判环境的系统级隔离。

使用 [P4-SIM-02](../research/manifests/P4_SIM_02.json) 对应的两份冻结程序，分别放在构建目录 release 下的 probe90.exe 与仓库 tmp/controls90/fluid-baseline.exe。原构建目录为 target/evaluation。仓库根目录以冻结依赖执行以下命令。

```text
cargo build --frozen --release -j1 -p fluid-baseline --bin mixed
cargo build --frozen --release -j1 -p fluid-evaluation --example mixed_trials
```

[实验登记](../research/EXPERIMENTS.jsonl)中 P4-SIM-012 至 017 对应 C1 至 C6。使用原资源上限与 tmp/limit.exe 执行 examples/mixed_trials.exe C1 results/<new-id>，依次换用其他 C 编号。先建立空目录，标准输出保存为 trials.csv。原始仿真数据留在本地，公开合并表按编号加 run 列。输入、输出、日志和评价摘要按原件复核。不同构建须另记版本。D 组未生成输出。

下一轮需先登记如何从多个位置的静止响应恢复不同尺度，如何在支持不足时保留拒绝，并用未参加选择的 D 组检验。
