# 方腔旋转检验能否判断场的准确性

2027-01-02 · 0.0.56 · P2.1c-2c-4ah · [前轮线索](CAVITY_SEARCH.md) · [本轮取数](CAVITY_ORBIT_2027-01-02.csv)

## 资料与复核约定

[Liu 的 Zenodo 21436910](https://zenodo.org/records/21436910) 为 CC BY 4.0。已看过表头、首行和方形网格摘要，以下为回顾性核对。使用 `results/cavity_rotation/orientation_pairs.csv` 原始 14,702 字节，SHA-256 为 `6f881d709154da56377308518eae7ce8edc8242f9be3c029e0ababe0dba68b78`。禁止用表中数字选择或训练求解器。资料限方法审查。

`src/cf_screening/cavity2d.py` 是二维方腔的涡量与流函数离散，壁面采用 Thom 公式，角点平均相邻两壁的涡量估计。另一个 `spectral3d.py` 使用三维周期域。后者不提供三维固壁方腔参考。根据 `experiments/cavity_rotation_validation.py` 和同目录结果摘要，旋转对齐后比较两份流函数与 97×97 数值参考，去掉最外一层，使用内部离散二范数。终止时间 4，无稳态外推。

令 a、b 为两个方向相对同一参考的距离，d 为方向之间的距离。三项均除以参考范数加正的极小量。取 `rotation_defect_ref_normalized`，另一个 `rotation_defect` 使用两场范数平均值作尺度，不能直接代入。检查 |a−b|≤d≤a+b、最大最小值、绝对差及下界余量。用解析为双精度后的原值，不把字段中的 true 当成解析真值。要求逐行复算的派生列数值一致，两边三角不等式直接判定。32 行按 Re=100、400 各四个方形及六对转置矩形核对，限定原表、拒绝重复和非有限数。保留全部行，不把转置计为独立证据。两次读取应逐字节一致。每次限 10 秒、256 MiB。

## 结果

两次[复核](../EXPERIMENTS.jsonl)输出逐字节相同，32 行都满足两边的界，四个派生列均与表内读数精确相等。以下范围仅概括原表。最后一列合并两个方向的参考距离。

| 网格 | 行数 | 同尺度方向距离 d | 到数值参考的相对距离 |
|---|---:|---:|---:|
| 方形 | 8 | 2.238e-16 至 4.379e-16 | 0.004332 至 0.249817 |
| 矩形 | 24 | 0.006767 至 0.088454 | 0.005483 至 0.209549 |

Re=100、25×25 的方向距离为 3.698e-16，两份结果偏离细网格参考都约 4.38%。到 Re=400、25×25，方向距离为 3.248e-16，两份结果偏离参考都约 24.98%。因而在此表上，取向一致仍可能伴随相同大小的参考偏差。[Lean 反例](../PROOFS.md)说明，即使方向距离严格为零，也不能单靠它给出任一绝对偏差的有限上界。该推断没有把细网格当作精确解。

### 如何复核

1. 从 [Liu 原包](https://zenodo.org/records/21436910/files/symmetry_orbit_defects_reproducibility_package.zip?download=1)取数，核对 73,931,560 字节、发布方 MD5 `b619980dd9662d0b504271d148e7c3ed` 以及[本地 SHA-256](CAVITY_ORBIT_2027-01-02.csv)。289 个唯一条目合计 81,627,786 个未压缩字节。按 `release/manifest_sha256.txt` 流式校验其余 288 个文件，全部相符。未执行外部程序。
2. 保留上述 CSV 原字节到 `tmp/p2/cavity-sources/orientation_pairs.csv`。仓库根执行 `cargo test --frozen --release -p fluid-data --example cavity_orbit -- --include-ignored` 及 `cargo build --frozen --release -p fluid-data --example cavity_orbit`。从根运行 `target/release/examples/cavity_orbit.exe`，见[Rust 表格检查](../../crates/fluid-data/examples/cavity_orbit.rs)。测试覆盖漏行、重复、错用归一化尺度、端点、溢出与非有限量。未从二维流函数重新求解或独立构造三维场。

### 其他来源与缺口

- [Pavlov v1](https://zenodo.org/records/20518358) 的[方腔源文件](https://zenodo.org/records/20518358/files/cavity_p3.cpp?download=1)实取 7,537 字节，MD5 `22ec86de89145fad238bac0c3bec353f` 与发布方一致。D2Q9 正方形，三个静止壁，比较两种顶盖处理。除异常与步数上限外，提前结束检查以平均能量变化为依据，至少经过 20 个程序定义的穿越时间。输出包含竖直中心线速度。该量无法替代三维压力及全场漂移。[v2 目录](https://zenodo.org/records/20670760/preview/paper3_zenodo_v2.zip?include_deleted=0)列有同名源文件，下载和重试均受 HTTP 429 限制，版本一致性未确认。取数表中 HTTP 非 200 的摘要仅对应错误响应，exit 为 curl 进程退出码。
- 对 [D16 作者仓库](https://github.com/Litianyu141/Gen-FVGN-3D-unsteady/tree/8424adb244b84167642dc1da071a35466c21844c)做公开历史复查。`git ls-remote` 仅见 main，无标签。按 `--bare --filter=blob:none --single-branch --no-tags` 取提交与树，确认非浅克隆。从该提交能到达的提交只有 1 个，根树 `26fd7fd9aaaef5cf03ec54f5819f9966f34d863c`。94 个文件中 90 个为 Python 文件，其余是说明、授权、依赖和忽略清单。没有早期提交可供恢复该方腔的原生字典与日志。未对非公开记录作推断。
- 两份方腔资料均不满足三维独立参考要求。保留现有分组与盲测限制，后续优先寻找同一几何、工况、原生压力和分辨率研究共同可查的资料。
