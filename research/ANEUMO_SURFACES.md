# D01 三份表面与母几何核查

2027-01-02 · P2.1c-2c-4q · 0.0.39 · [已有三个发现编号](D01_AUDIT.md) · [来源索引](SOURCE_INDEX.md)

## 取数前约定

已知顶层 1.zip 的 1、2、3 均有同名 STL，目录登记长度相近，VTK 体网格规模不同。目标是取得可与后续作者清单比对的表面摘要，并检验“不同编号可直接当作独立来源”这一划分假设。只读固定版的这三个 STL，不读取医学影像、其他编号、预留标签或私下分享材料。

1. 用已登记的 ZIP64 中央目录定位三个成员。逐个请求 HTTP Range，核查 206、Content-Range、文件总长、局部头、路径、压缩方法、长度及 CRC。先按无扩展字段估算，局部头声明扩展字段时按实际长度调整，禁止越入下一成员。用两种解压实现比对解压后摘要。任一不符先停。保留本地压缩段，受原许可限制，不在仓库发布几何。
2. 仅在可识别的 ASCII STL 上逐面核对格式、有限性和非退化性。按相同数值的三维坐标精确去重，统一 ±0，不按距离合并，不平移、旋转、缩放或配准。比较三个编号两两共有的顶点，以及忽略顶点次序后完全相同的三角形。记录各自总数、共有数与并集比。另按文件次序构造顶点首次出现编号，比较三角形连接的序列，区分连接复用与坐标一致。
3. 若有完全重合三角形，记录直接的几何复用风险，维持合组。仅连接序列一致可能来自模板，完全不重合也不能证明母几何不同。没有旧版到新版的权威逐例映射，不以相似度或连续编号给母几何赋值，不改变发现用途。每次计算限单线程、30 秒、512 MiB 私有提交和 2 MiB 日志，复验输出字节。

## 结果

**三个旧编号存在大量完全重合的表面片。** [固定版](https://huggingface.co/datasets/SAIS-Life-Science/Aneumo/tree/f801adee816c18d3e18b23e6fcb147fe4c264209)每份表面 2,670 个不同顶点、5,148 个不同三角形。三份文件首次遇到顶点时依次赋号，得到的有序三角形编号序列完全一致。相比之下，[三个体网格](D01_AUDIT.md)的节点和单元数量均有差别。不同体网格不足以隔离几何复用。下表 J 为交集个数除以并集个数。最后一列分母为单份的 5,148，均未按面积加权。

| 编号 | 共有顶点 | 顶点 J | 共有三角形 | 三角形 J | 共有面数占单份 |
|---|---:|---:|---:|---:|---:|
| 1、2 | 1811 | 0.513177 | 3334 | 0.478885 | 64.76% |
| 1、3 | 1744 | 0.484983 | 3193 | 0.449528 | 62.02% |
| 2、3 | 1825 | 0.519203 | 3356 | 0.483573 | 65.19% |

这是表面文件之间的比较。尚未验证其与 CFD 边界的配准、长度单位或逐面对应。共享模板、局部变形或上游复用都可能产生重叠。不能由这些数字确认具体的母几何、病例身份或不同流况间的独立性。三个编号的八档结果以及派生量仍在同一[发现组](DATA_SPLITS.md)。

## 来源复查

- 2027-01-02 查询 [Hugging Face 元数据](https://huggingface.co/api/datasets/SAIS-Life-Science/Aneumo)，仍是 f801ade 开头的提交和 370 项。站内数据集搜索 Aneumo 只返回这一份。[作者主页](https://github.com/YichiZhang98/YichiZhang98.github.io/blob/a2360dd4ded926d473ac60556cbf117c53b01274/index.html#L205)所列的旧项目路径 Xigui-Li/Aneumo 的 README 请求返回 404，不能判断其余版本的公开性。
- 用 AneumoBench 查询 [DataCite](https://api.datacite.org/dois?query=AneumoBench)、[Figshare](https://api.figshare.com/v2/articles/search)、[Zenodo](https://zenodo.org/api/records?q=AneumoBench) 和 [OpenAlex](https://api.openalex.org/works?search=AneumoBench)。DataCite 首次超时，重试只得[论文 DOI](https://doi.org/10.48550/arxiv.2505.14717)，Figshare 与 Zenodo 的检索均为零。OpenAlex 两条为该预印本及[另一项血管增强研究](https://arxiv.org/abs/2612.11233)。这些检索不等价于穷尽全球资料。未访问私下分享的审稿包。
- GitHub 仓库检索 Aneumo CFD 发现[第三方演示记录](https://github.com/IsaacLin247/aneumo-flow-demo/blob/2c0e736e15896194a6fb50da7139bc343c2285b3/provenance.json)。它为训练例 4698 标注 parent 258 及若干摘要。只核查 README 与来源说明，未取演示场。对象与编号 1、2、3 不匹配，不能移用该映射或从编号间距推算谱系。

## 复现与可追溯性

[补采清单](manifests/SOURCE_INDEX.csv)列出字节闭区间及压缩段摘要。P2-META-002 首次连接超时，未收到内容。P2-META-003 按相同提交与范围重试，三次均为 HTTP 206，总计 789,459 字节。对照目录已验原件总长 6,878,451,054 字节，ZIP 头无额外字段。以 DeflateStream 独立解压，与 Rust 的 DeflateDecoder 比较原文摘要，后者另查实际消费字节、声明长度和 CRC32。

| 成员 | 解压字节 | CRC32 | 解压 SHA-256 |
|---|---:|---|---|
| 1/Stl/1.stl | 1176710 | 5CEAE08E | `1b05c0a0eb80ab4b94df4e5cc644cc2d6a708b8997f6dd35783a60de8ab396d3` |
| 2/Stl/2.stl | 1176613 | EA8408A3 | `ded70394f0003f6282ef32f1e9170153705d93c3e5b4603622c15f01c48df8c0` |
| 3/Stl/3.stl | 1176596 | 9A7F6B27 | `5151d94e0a0ff082b553bce880d286449483253e007d50739d1672122b12513f` |

[表面核验程序](../crates/fluid-data/src/aneumo/surface.rs)仅接受登记的三份 WRAP 文本和十位小数。以 10⁻¹⁰ 为单位转为有符号整数，范围内用 i128 交叉乘积判退化，保留法向量的格式检查，不用其判断朝向。遇到重复三角形、尾项或坏结构即停。没有执行表面修补、数值近似匹配或封闭性证明。合成测试包含完全相同连接而不同坐标的反例。

从根目录执行 `cargo run --frozen --release -p fluid-data --example aneumo_surface`。[P2-D01-016、017](EXPERIMENTS.jsonl)两次输出 SHA-256 均为 `58620e908f9ad4f98df136880da3c9fc756e11c23c319af90469d5f34c2d0538`。[回归测试](../crates/fluid-data/tests/aneumo_surface.rs)逐对锁定交集与连接序列。只发布摘要、统计和方法，原表面按 CC BY-NC-ND 4.0 限本地非商业研究。
