# D26 三维方腔来源核验

2027-01-02 · P2.1c-2c-4s · 0.0.41 · [D16 已见三维方腔](D16_AUDIT.md)

## 下载前约定

[Zenodo 25578162](https://doi.org/10.5281/zenodo.25578162) 与[固定代码版本](https://github.com/halabi95/xpinn-3d-reconstruction/tree/0a818325be87fb20b3fbe571f171fb964b8b34a4)说明提供 64³、Re=1000 参考场。[方腔驱动说明](https://github.com/halabi95/xpinn-3d-reconstruction/blob/0a818325be87fb20b3fbe571f171fb964b8b34a4/cases/cavity_re1000/sphinx_3d_cavity.py#L12-L32)给出单位立方体、y=1 顶盖沿正 x 轴以 1 运动、其余五壁静止以及压力去均值。[读取路径](https://github.com/halabi95/xpinn-3d-reconstruction/blob/0a818325be87fb20b3fbe571f171fb964b8b34a4/cases/cavity_re1000/sphinx_3d_cavity.py#L350-L366)使用坐标与四场。驱动的目标边界和训练方法不能当成生成参考场的直接证据。

1. 在取文件前指定为 D26，组号 cavity-xpinn，沿用 D16 的 cube-cavity 族。该工况已在 D16、谱方法表及多个对照中接触。只用于校准和来源核查，不训练，不作盲测，不增加独立几何数。存整包便于核查发布摘要，但只检查方腔参考及来源资料，其他工况不准入。
2. 取得 MIT 版整包，核对发布方字节数及 MD5，另算 SHA-256。核对嵌套 NPZ 与版本库字节，不执行下载脚本，不启用对象反序列化。只读清单和必要的文本、数值数组。若发现不支持的数据类型，隔离该成员并明确未读。保留本地文件、版本、摘要和读取界限。
3. 先核验参考的直角网格、字段形状、精度、有限性、坐标与编号排列，判别边界点或单元中心。仅对有实际壁面坐标的情形检查边界值。查生成求解器、稳态定义、原生通量、网格和收敛依据。核查与 D16 公开版本、文件及解码字段有无重复。任何一致都不能当成第二份独立证据，数值不同也不能单独证明独立生成。
4. 复查清单和角色，禁止打开预留标签。读取前保留原文件。每次核验单线程，限 90 秒、2 GiB 私有提交、20 MiB 输出，重复输出逐字节比较。未明确采样算子及规范前不评价候选，不移用神经网络训练误差。

## 结果

**已取得一份与 D16 工况重合、采样位置不同的三维场。** D26 三轴坐标序列完全相同，每轴有 64 个严格递增的不同值，最小和最大值的 Float32 短表示为 0.0035921347 与 0.99640787。三个方向均没有一个位置与按 Float32 表示的 (i+½)/64 或 i/63 同址，不能按这两种等距模板读入。每组坐标组合恰好出现一次。对按坐标升序、从零计的索引，原文件行号为 iₓ + 64iᵧ + 4096i_z。完整性和行号公式均由[全场回归](../crates/fluid-data/tests/xpinn.rs)逐点核对。

| 量 | 数组形状 | 最小值 | 最大值 |
|---|---:|---:|---:|
| 坐标 | 262144 × 3 | 0.0035921347 | 0.99640787 |
| u | 262144 | −0.26489803 | 0.94328964 |
| v | 262144 | −0.662581 | 0.24128167 |
| w | 262144 | −0.1336898 | 0.13368978 |
| p | 262144 | −0.3159512 | 0.9574694 |

- 六个外壁的实际采样点均为零。程序同时报告零次边界偏差，分母为零，结论为**未检验**。采样在域内可以与非均匀网格的单元中心相容，不能仅凭这一点确认单元、面或体积权重。
- 以同一 Re=1000 的 D16 原始 48³ 个单元中心为查询点，三个分量都转 Float32 后，与 D26 坐标三元组相同的点数为零。无同址四分量可比。两个文件的网格大小、数据组织与精度不同，仍可能共享上游求解、插值或物理建模误差。禁止按行直接做差或把这两份场当作同一算法的系统网格加密。
- 原始 p 的算术均值约为 −0.00999652，仅说明该存值向量未经等权精确去均值。不能推出压力单位、求解器定标方式或体积加权平均值。[作者读取与评分逻辑](https://github.com/halabi95/xpinn-3d-reconstruction/blob/0a818325be87fb20b3fbe571f171fb964b8b34a4/cases/cavity_re1000/sphinx_3d_cavity.py#L463-L480)说明评价时可消去常数。后续比较必须在相同位置和相同权重下先规定压力规范。
- [README](https://github.com/halabi95/xpinn-3d-reconstruction/blob/0a818325be87fb20b3fbe571f171fb964b8b34a4/README.md#L20-L29)中 OpenFOAM 标记对应球体。对方腔，只核到 64³ 参考、训练驱动、启动脚本与结果整理记录。未找到可绑定该场的建网字典、原始求解日志、面通量、收敛阈值或多网格参考误差。不能拿 177 次网络训练当作流体求解历史。保持 [HL-009](HEURISTICS.jsonl) 对 D16 的限制。D26 只用于校准，不能回流发现规则。

## 取得与双路核查

引用 El Halabi 与 Takahashi 的 *When does domain decomposition help? Physics-informed reconstruction of three-dimensional separated flows from sparse samples*，[归档 v1.0.0](https://doi.org/10.5281/zenodo.25578162)，发布于 2026-12-23，按作者 CITATION.cff 与 LICENSE 标注 MIT。仅记录软件附件与关联研究，未确认另有同行评议版本。[补查目录](literature/CAVITY_REGISTRIES.md)记录命中范围与未收录原因。

- [P2-META-004](EXPERIMENTS.jsonl)取得 8,056,890 字节，发布 MD5 为 `a833cc8ccad77dcbdd1a81cbc124cc07`，本地 SHA-256 见[清单](manifests/PHASE2_DATA.csv)。外 ZIP 共 71 个目录项，未运行归档中的代码，未解码球体或其他参考场。只读取方腔和核验所需的来源文本、目录与许可。
- 内层 NPZ 长 7,341,144 字节，SHA-256 为 `192516186906d98aece4eb38a5d38215e00141a306ba5386aadc7080990cbe44`。本地计算的 Git blob `4b867bff2e0569c9d12594e6cbf33abb5c1fbfe6` 与[标签对应的树](https://api.github.com/repos/halabi95/xpinn-3d-reconstruction/git/trees/0a818325be87fb20b3fbe571f171fb964b8b34a4?recursive=1)完全匹配。两个发布入口只算一份材料。
- [Rust 读取器](../crates/fluid-data/src/xpinn.rs)限制整包长度与摘要，按登记偏移验证局部头、路径和方法。对 Deflate 负载限制解压长度，核对消费字节、CRC32 和内层摘要。五个 NPY 均为 1.0 版、小端 Float32、C 顺序，拒绝其他形状、对象、非有限数和重复坐标。使用 .NET ZipArchive 独立读出各 NPY，跳过 128 字节头后的五项 SHA-256 都与 [Rust 输出](manifests/D26_FIELDS.csv)一致。首次数组复核调用了不存在的三参数 HashData 重载，改用 ComputeHash 后逐项完成。
- 从仓库根目录运行 `cargo run --frozen --release -p fluid-data --example xpinn_cavity`。P2-D26-001、002 的 CSV 和网格日志分别逐字节相同，见[实验记录](EXPERIMENTS.jsonl)。后续先固定同址插值算子、顶盖边缘的单独报告范围和全域压力规范，再做跨来源比较。

0.0.42 [同址校准与中线对照](CAVITY_CROSS_GRID.md)已完成，保留两种插值和顶盖边缘带的敏感性。原始采样、压力尺度和独立求解证据仍待查。
