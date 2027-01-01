# 三维方腔参考资料与版本核查

2027-01-02 · 0.0.29 · P2.1c-2c-4h · [检索档案](SEARCH_LOG.md) · [D16 读取记录](../D16_AUDIT.md)

## 需要回答的问题

目标是边长 1、单面恒速、其余五壁静止的三维不可压牛顿流体方腔，先查 Re=100。要比较整个速度和压力场，需取得定义明确的网格与采样、压力规范、原生面通量、逐步收敛记录和独立网格误差证据。论文所用仿真、同团队导出的 HDF5 和转引其结果的论文不能各算一次独立验证。只查公开资料与已有发现组。没有打开预留标签。

## 方法与可重查范围

[来源快照清单](CAVITY_SOURCES_2027-01-02.csv)记录 14 项成功响应的 URL、原始字节数和 SHA-256。内容保存在本机 `tmp/p2/registry/`，论文只保留供本地核查的 HTML，未发布全文。公开[题录标识](CAVITY_IDS_2027-01-02.csv)以 OpenAlex Work ID 为键，保留 DOI 与三列 0/1 命中标记。去重仅限记录 ID。不同版本、机构和来源之间仍可能同源。

| 标记 | OpenAlex 检索条件，均限定 type:dataset | 命中 | 保存文件 |
|---|---|---:|---|
| title_cavity | [题名 cavity](https://api.openalex.org/works?filter=title.search:cavity,type:dataset&per_page=200&select=id,doi,title) | 932 | oa2.raw，p2.raw 至 p5.raw |
| phrase_search | [检索短语 lid-driven cavity](https://api.openalex.org/works?filter=type:dataset&search=%22lid-driven%20cavity%22&per_page=200&select=id,doi,title) | 56 | oa3.raw 与加摘要索引的 detail.raw |
| title_ldc | [题名 lid-driven cavity](https://api.openalex.org/works?filter=title.search:lid-driven%20cavity,type:dataset&per_page=100&select=id,doi,title) | 8 | oa.json |

前两组交集 11 条，第三组均在交集中。并集 977 条，其中 50 条 DOI 空缺。两份短语结果 ID 相同，54 条带摘要索引。重读每一页响应，比对每组的 ID、DOI 和接口总数，全部相符。宽检索含大量非流体领域的 cavity，按题名查 driven、cubic、lid、OpenFOAM、TransportBench 等线索，再结合短语结果看摘要。仅对下列重点条目做用途判断，**977 是目录记录数，不能当作实际下载的流场数或逐篇全文评审数**。

Crossref 题名查询返回总计 2,187 条，抽查前 100 条，含大量词项拆分误命中，未并入 OpenAlex 集合。DataCite 接口超时，Zenodo 接口域名解析失败，Hugging Face 目录连接超时。此轮没有取得这三个接口的新清单，不能将访问失败计作零命中，也没有据此修改已固定的数据版本。

## 八条题名记录的去向

| DOI 或入口 | 依据与决定 |
|---|---|
| [Li，OpenFOAM](https://doi.org/10.5281/zenodo.23085680) | 已有 D16 的系列 DOI。版本与求解器见下文，不能重复入组。 |
| [LUMA 与 Code_Saturne](https://doi.org/10.5281/zenodo.7232084) | 已有 D17 的系列 DOI。摘要出现 cube，但[作者具体配置](../RESERVED_REVIEW.md)给出二维薄层，保持封存。 |
| [FreeFEM MSR](https://doi.org/10.17632/c588cs6vps) | 题名明确为二维。 |
| [液态金属磁流体](https://doi.org/10.5281/zenodo.19857523) | 二维且带磁场。 |
| [三维微极流体](https://doi.org/10.17632/fkc4pn5zjs) | 具有额外微旋转自由度，未核实目标物理极限的参考场。 |
| [二维微极流体](https://doi.org/10.17632/fv4rdcfh2z) | 二维非稳态微极模型。 |
| [稀薄气体基准](https://doi.org/10.5281/zenodo.25310431) | 硬球 Boltzmann 问题，未核实不可压牛顿流体极限。 |
| [三角腔混合对流](https://doi.org/10.6084/m9.figshare.1554665) | 几何与驱动不符。 |

## 版本差异如何影响 D16

1. Li 的预印本 [v1](https://arxiv.org/html/2607.20321v1#S4.SS6) 和 [v2](https://arxiv.org/html/2607.20321v2#S4.SS6) 在第 4.6 节统述瞬态求解器。不能用其对每例 500 步的描述解释已下载文件的终止迭代。
2. [v3 第 4.14 节](https://arxiv.org/html/2607.20321v3#S4.SS14) 和[数据可用性声明](https://arxiv.org/html/2607.20321v3#S4.SS14.SSSx1)明确了稳态方腔使用 simpleFoam，并给出系列 DOI。[版本历史](https://arxiv.org/abs/2607.20321)中 v3 日期为 2026-10-26，晚于本地[版本 23178513](https://zenodo.org/records/23178513)的 2026-10-06 发布日期。两者以本地 record.json 的 conceptdoi 关联，未假定系列 DOI 永远指向同一文件。
3. 按[原清单](../manifests/PHASE2_DATA.csv)复查 LDC 文件 SHA-256，再用 HDF5 2.3.1 的 `h5dump -A` 两次读取。Re=100、400、1000、2000 的 solver 均指向 simpleFoam，openfoam_time 依次为 804、633、689、1729。Re=3200 为 pimpleFoam 在 50–150 s 的时间平均，符合 [v3 第 2.2 节](https://arxiv.org/html/2607.20321v3#S2.SS2)说明，继续排除。两次属性输出逐字节相同，Windows PowerShell 7 以项目相对路径执行并经 Set-Content 保存，摘要为 `01f99c57b2b6f9ac20aae23e468136562bf36ff6b8b24be0caf6b688e9cbd177`。
4. v3 的神经网络残差损失停止下降描述训练过程。文中圆柱尾流的 PIMPLE 控制目标也不能移作方腔 SIMPLE 的收敛记录。维持 HL-009 待查，四场只供发现。该核查没有补齐原生通量、逐步日志、压力参考字典或参考解误差。

## 可利用的新线索

- [Latt 等，Palabos 第 3.2 节](https://arxiv.org/html/2506.09242v1#S3.SS2)与[数据记录](https://data.mendeley.com/datasets/cx7j83pr69/1)给出另一条三维数值路线。图 6 的稳态比较为 Re=1000、Ma=0.1，另两档为非稳态。可追查 Re=1000 中心线原始表、边界和多网格历史。需将文中 z 顶盖法向与项目 y 方向对齐，保留跨向符号约定。尚未确认存在 Re=100 的全场参考。[附件核验](PALABOS_CAVITY.md)已取得程序包，确认壁缘规则、平均动能判据与时间采样差异，未找到匹配的图 6 原始表。
- [Zhou 等的预印本](https://arxiv.org/html/2611.19741v1)把顶盖交界处和物体附近的压力预测误差分开考察。[配图材料](https://doi.org/10.5281/zenodo.24618167)的摘要限定为压力平面与统计，不能补齐三维场。该线索在 [HL-024 复算](../FLOWBENCH_NEIGHBORHOOD.md)之后取得。后续在保留原中心的前提下分别登记顶盖边缘和近障分组。该文的预测压力误差与本项目的离散动量差额是不同量，不能移用占比或把此次检索追记为先验假设。
- [TransportBench 方腔](https://doi.org/10.57760/sciencedb.44208)的索引摘要指向二维稀薄气体。另保留[对称性审查](https://doi.org/10.5281/zenodo.21436909)和[移动壁离散误差](https://zenodo.org/records/20518358)的方法线索。仅凭摘要尚未确认几何、Re、全场压力及迭代史同时匹配。

本轮对资料来源的核对没有增加可准入的独立场。后续优先查原生求解目录和独立的多网格三维记录。即使取得已公开中心线，也须按既有接触历史限定用途。
