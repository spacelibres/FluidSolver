# D16 方腔读取与字段交叉核验

2027-01-02 · 0.0.6 · [第二批证据卡](PHASE2_DATA.md) · [字段摘要](manifests/D16_FIELDS.csv) · [运行记录](EXPERIMENTS.jsonl)

## 问题和验收条件

从 [Li 发布的 OpenFOAM 数据](https://doi.org/10.5281/zenodo.23178513)中，只读取三维顶盖驱动方腔的四组稳态候选。要验证的问题是 Rust 能否完整还原发布文件中的数值及排列。对各工况、各字段逐一核对形状和元素数，再以原顺序、小端、无头字节计算 SHA-256。要求 24 项全部吻合，不设近似容差。任一项失败即停止，不凭取值范围相似接受数据。

| 数据集 | 形状 | 元素编码 | 用法 |
|---|---|---|---|
| U | 110592 × 3 | f64 | 单元中心三分量速度，m/s |
| p | 110592 | f64 | 单元中心运动学压力，m²/s²，保留原值 |
| mesh/cell_centers | 110592 × 3 | f64 | 单元中心坐标，m |
| mesh/cell_volumes | 110592 | f64 | 正的单元体积，m³ |
| mesh/points | 117649 × 3 | f64 | 网格顶点，m |
| mesh/hex_cells | 110592 × 8 | i32 | 从 0 起的顶点索引，按源文件排列 |

清单按 Re=100、400、1000、2000 依次排列，每组按上表排序。元素数按标量计数。只比较字段字节摘要，CSV 自身的换行符不属于 HDF5 数值。相同网格的重复摘要不增加独立样本数。

## 运行与恢复

从仓库根目录执行。首次联网取依赖用 `cargo fetch --locked`。缺少数据时，按[清单的 D16 discovery 行](manifests/PHASE2_DATA.csv)将原件放到 `datasets/openfoam/23178513/LDC_3D_lid_driven_cavity.h5`。用 [Rust 读取器](../crates/fluid-data/src/lib.rs)处理同一份经长度和 SHA-256 核对的内存字节。限定在已审核的原始版本，避免任意文件、拼接片段或修改过的工况进入解析。

```powershell
cargo run --locked -p fluid-data --bin d16-audit -- 100
cargo run --release --locked -p fluid-data --bin d16-audit
cargo test --locked -p fluid-data --test d16 -- --include-ignored --test-threads=1
```

- [命令行](../crates/fluid-data/src/bin/d16-audit.rs)不带工况时输出四组摘要。指定一个工况时只输出该组六行。Re=3200 是瞬态均值，连同未知工况及多余参数在打开文件之前拒绝。
- [真实文件测试](../crates/fluid-data/tests/d16.rs)默认跳过，验收必须显式执行。另从暂存区导出无数据的新目录，以已缓存的依赖执行默认测试，14 项通过，1 项真实数据测试按设计跳过。此时直接运行命令行返回 NotFound，标准输出为空。合成测试另查尺寸、摘要、同元素数不同形状、非有限值、非正权重和索引越界。
- 使用 HDF5 2.3.1 的 h5dump 独立恢复对照。举例在本地临时目录存在时运行 `h5dump -b LE -o tmp/p2/Re100-U.bin -d /Re100/U datasets/openfoam/23178513/LDC_3D_lid_driven_cavity.h5`，再用 `Get-FileHash tmp/p2/Re100-U.bin -Algorithm SHA256`。替换上表字段与四组编号，核查导出头、矩阵形状和每个二进制文件的摘要。禁止用被测 Rust 读取器更新预期值。

## 结果与科学边界

- P2-D16-001 以 h5dump 独立导出，与 0.0.3 对本来源的本机检查记录逐项相符。P2-D16-002 是开发版预检。命令行参数处理更新后，P2-D16-003 以 0.0.6 发布模式复核，24 项相符。两种编译模式下的集成测试都覆盖真实文件。单次墙钟含进程启动与输出，不得作为求解性能比较。
- 本次查询 [Zenodo 最新记录](https://zenodo.org/api/records/23178513/versions/latest)仍指向 23178513。文件为 7,935,823 字节，MD5 与原清单相同。[论文第三版](https://arxiv.org/html/2607.20321v3)第 2.2 节和图 3 说明 Re=3200 的时间平均处理，图 4 给出穿过立方体中心的 u(y)、v(x)、w(z) 三条剖面，后续按此坐标约定核对。
- 论文式 (13) 涉及模型训练的体积平均压力约束，不能据此认定源文件采用相同零点。[配套代码快照](https://github.com/Litianyu141/Gen-FVGN-3D-unsteady/tree/8424adb244b84167642dc1da071a35466c21844c)的公开文件树未见 fvSolution 或 fvSchemes。尚未确认源算例的固定参考单元及压力值。绝对压力比较继续保留限制。
- [既有几何复核](PHASE2_DATA.md)仍须在 Rust 中重建。索引未越界不保证拓扑或单元方向正确。网格为偶数分辨率，中心平面应按实际坐标插值并列出误差。当前未核实离散守恒、参考误差和独立稳态，不能将相同文件的两种解码结果当作独立物理参照。
