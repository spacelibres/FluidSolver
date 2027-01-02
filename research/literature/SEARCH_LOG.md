# 检索记录与更新方法

[返回知识库](../LITERATURE.md) · [原始候选题录 CSV](SEARCH_2027-01-01.csv)

## 2027-01-01 首次范围检索

**问题**　三维稳态不可压缩层流的速度、压力和查询成本，是否能由可解释的降阶、积分、结构保持或混合方法同时改善？哪些近邻问题能提供反例、验证工具或替代方案？

**覆盖**　本轮为范围综述，未执行系统综述的双人独立筛选或效应量合并。开放检索不限制作者所属国家。批量题名主要为英文，补充中文检索和中文期刊原页。检索日期按本地时间记录。不能据此断言全球覆盖、研究首创性或出版物总量。

| 来源 | 可复查请求条件 | 记录数 |
|---|---|---:|
| [Crossref Works](https://api.crossref.org/works) | C01–C12 分别传入 query.title，以 type 为 journal-article、until-pub-date 为 2027-01-01 过滤，按接口默认相关性取前 30 | 360 |
| [arXiv API](https://export.arxiv.org/api/query) | Q01–Q08 分别传入 search_query，按 submittedDate 降序各取至多 75。仅取首批，版本通过记录链接追溯 | 498 |
| 合计 | 只按同源标识符合并，保留全部命中组号 | 858 次命中，851 条唯一标识记录 |

Crossref 产生 356 条唯一 DOI，arXiv 产生 495 条唯一基础编号。共 313 条题录的接口日期落在 2026 年。arXiv 日期为首次提交日期，Crossref 为登记出版日期，精度可为年、月或日，不能将两者当作统一的最新修订日期。索引和相关性排序会更新，复查历史结论优先使用本次快照。

### 查询清单

| 组号 | 命中 | 实际查询文本 |
|---|---:|---|
| C01 | 30 | `incompressible Navier Stokes reduced basis a posteriori error estimation` |
| C02 | 30 | `incompressible flow pressure robust finite element divergence free discretization` |
| C03 | 30 | `computational fluid dynamics verification validation discretization uncertainty estimation` |
| C04 | 30 | `computational fluid dynamics symbolic regression turbulence closure discovery` |
| C05 | 30 | `three dimensional Stokes flow boundary integral fast multipole quadrature` |
| C06 | 30 | `steady fluid flow surrogate geometry neural operators generalization` |
| C07 | 30 | `steady Navier Stokes solvers acceleration preconditioning multigrid` |
| C08 | 30 | `proper orthogonal decomposition shifted transport dominated flow model reduction` |
| C09 | 30 | `三维 流场 降阶模型 流场预测 计算流体力学` |
| C10 | 30 | `scientific discovery evolutionary algorithm design large language models` |
| C11 | 30 | `finite element exterior calculus structure preserving incompressible flow` |
| C12 | 30 | `CFD uncertainty quantification surrogate model multifidelity aerodynamic flows` |
| Q01 | 75 | `(ti:"navier-stokes" OR ti:"stokes flow" OR ti:"incompressible flow") AND (abs:"reduced basis" OR abs:"model reduction" OR abs:"reduced order" OR abs:"hyper-reduction")` |
| Q02 | 75 | `(ti:"flow" OR ti:"fluids" OR ti:"fluid" OR ti:"CFD" OR ti:"aerodynamic" OR ti:"Navier-Stokes") AND (ti:"operator" OR ti:"surrogate" OR ti:"dataset" OR ti:"benchmark") AND (abs:"3D" OR abs:"three-dimensional" OR abs:"geometry")` |
| Q03 | 75 | `(ti:"stokes" OR ti:"incompressible" OR ti:"fluids") AND (ti:"divergence-free" OR ti:"structure-preserving" OR ti:"conservative" OR ti:"compatible discretization" OR ti:"pressure-robust")` |
| Q04 | 47 | `(ti:"Stokes flow" OR ti:"Stokes equations" OR ti:"Stokes flows") AND (ti:"integral" OR ti:"fundamental solutions" OR ti:"multipole" OR ti:"boundary element")` |
| Q05 | 59 | `(ti:"computational fluid dynamics" OR ti:"turbulence" OR ti:"fluid dynamics" OR ti:"PDE" OR ti:"Navier-Stokes") AND (ti:"discovery" OR ti:"symbolic regression" OR ti:"algorithm design" OR ti:"equation learning" OR ti:"equation identification")` |
| Q06 | 58 | `(ti:"Lean" OR ti:"formalization" OR ti:"formalizing") AND (ti:"Stokes" OR ti:"partial differential" OR ti:"numerical analysis" OR ti:"PDE" OR ti:"finite element" OR ti:"floating-point" OR ti:"Galerkin" OR ti:"Euler equations")` |
| Q07 | 34 | `(ti:"reduced" OR ti:"reduction") AND (ti:"transport-dominated" OR ti:"advection-dominated" OR ti:"registration" OR ti:"shifted POD" OR ti:"transport dominated")` |
| Q08 | 75 | `(ti:"neural operator" OR ti:"physics-informed" OR ti:"PDE solvers" OR ti:"CFD") AND (ti:"failure" OR ti:"benchmarking" OR ti:"generalization" OR ti:"out-of-distribution" OR ti:"speedup" OR ti:"pitfalls")` |

### 数据清理与证据升级

- CSV 是待筛选题录，包含来源、标识符、日期、首位作者标记、题名、载体、命中组和链接。Crossref 的首位作者标记为姓氏，未提供时留空。arXiv 为署名字符串。已规范化空白和部分排版标签，不保存受版权保护的全文。
- DOI 按小写比较，arXiv 忽略版本后缀比较，保留所取版本。多个 DOI、预印本与期刊版、同一数据家族仍可能重复，故 851 不代表独立研究数。公式和跨语言题名禁止仅按字符串相似度自动合并。
- 保留误命中以审计检索偏差。例如 Q02 的 flow 可指生成模型，Q06 的 formal 可指形式级数，C09 的流场可指电磁涡流。此类记录不能支撑研究主张。
- 入选证据卡时回到出版页、作者原文、论文摘要、标准说明页或原始数据卡，确认研究对象、可用输入、比较方法和适用域。按正文或摘要实际可见范围记录。资料不充分时仅登记线索，未复现实验的文献结果一律归属于原作者。
- 对准备采纳的做法再核对全文、勘误、撤稿、最终出版版本及代码版本。把预印本版本和期刊 DOI 关联到同一研究，实验上游重叠时不得重复计票。若冲突，保留双方并设计可判别的对照。

### 定向补查与未覆盖范围

另用网页检索核对 SIAM、Wiley、Cambridge、Nature、ASME、OSTI、PMLR、《空气动力学学报》、GitHub、Zenodo、Hugging Face 和 arXiv。定向查找包括“流场预测 降阶 2026”“3D steady laminar velocity pressure”“steady CFD out-of-distribution Newton”“pressure robust divergence”“Lean formalization Navier Stokes”“weak baselines PDE solvers”及原计划五个项目。补查条目保留在主题卡或数据卡中，不与批量命中数相加。

未完整覆盖订阅数据库、非中英文文献、尚未索引论文、企业内部数据和无法访问的全文。仅凭摘要不能核实统计显著性、实现细节或代码许可。下次优先补查非英语机构库、区域期刊与本次关键论文的前后向引用，补齐稳态内流、压力恢复和三维近壁求积的全文证据。

**更新时机**　P2 数据选择、P3 评价冻结、P5 候选冻结、P7 报告定稿前及出现直接反例时复查。按检索日期保留新快照，记录新增、撤回、重复与结论变化。任何影响评价协议的修订须在再次比较前登记，不得根据盲测得分选择论文。

## 2027-01-02 方腔资料增补

[三维方腔检索](CAVITY_SEARCH.md)收录[检索请求和摘要](CAVITY_SOURCES_2027-01-02.csv)及[目录 ID](CAVITY_IDS_2027-01-02.csv)，按来源和命中列核对。该轮按数据集索引 ID 计数，与 1 月 1 日的文献题录分列。对照 Li 三版方法说明与已读 HDF5 属性，补充 Palabos 中心线及 Zhou 等区域误差研究的适用限制。

## 2027-01-02 公开程序与数值表区分

按[方腔检索](CAVITY_SEARCH.md)的线索下载并核对 [Palabos 附件](PALABOS_CAVITY.md)。另列[六项摘要](PALABOS_2027-01-02.csv)，分别对应两个接口响应、两层压缩包和两个成员。核查 GPU 方腔目录、普通示例回归量和原论文图 6 的参考来源。软件材料不计入独立流场或新的发现实验。

## 2027-01-02 从谱方法论文追查转录表

按论文标题、Albensoeder、Kuhlmann、3D、Re=1000、centerline 和 benchmark 交叉检索。[PICT 验证页](https://tum-pbs.github.io/PICT-web/background/validation/)指向同一谱方法论文。查阅主仓库与文档库目录，表值嵌于测试文件。以固定提交重取原始文件，对照 Git blob 和大小，保留[本地文件清单](PICT_2027-01-02.csv)。目录请求当次使用 HEAD，清单链接改为当次响应给出的树标识。资料位于 `tmp/p2/spectral/`，软件仓库的 [Apache 2.0 许可](https://github.com/tum-pbs/PICT/blob/a0f183814f40b5093dfce037698738863e7854e4/LICENSE)不用于推断原论文许可。没有复制第三方代码到项目或执行 Python。表 5、6 的立方体非周期列用于[外部逐点核查](../CAVITY_SPECTRAL.md)。原始期刊表与逐点参考误差仍需直接核对。

2027-01-02 · 0.0.41 · [方腔目录补查](CAVITY_REGISTRIES.md)重试上一轮失败的三个接口。合并 DataCite 与 Zenodo 的 155 个 DOI，另核 Hugging Face 两个查询和五份元数据。软件附件发现 [D26](../XPINN_CAVITY.md)，只按同族校准登记。

## 2027-01-02 无障碍三维方腔的跨版本核对

[方腔发布记录](CAVITY_RECORDS.md)承接前两次目录补查。用 cubic cavity、driven cube、lid driven cubic 与联合条件扩充检索，核对 D16 旧版实际文件和 D02 三个发布节点。对同团队配图包保留作者给定的体域压力规范，逐项复查归档和数表。详见[直接请求记录](CAVITY_RECORDS_2027-01-02.csv)。失败的机构接口仍待查。

## 2027-01-02 方腔取向与壁面方法资料

沿[方腔线索](CAVITY_SEARCH.md)核查 Liu 与 Pavlov 的版本、维度和实际输出，同时复查 D16 作者仓库的公开历史。见[方法复核](CAVITY_ORBIT.md)与[请求记录](CAVITY_ORBIT_2027-01-02.csv)。保留 DNS 失败及限流响应，未执行第三方代码。

## 2027-01-02 纽约大学三维基准

沿 D04 题名、作者组目录和 [GCL 项目主页](https://cims.nyu.edu/gcl/fluids/)追溯，分开核对常规展示页和大规模基准，取回两个域名下的同一份三维网页数据。见[覆盖分析](NYU_BENCHMARK.md)与[请求记录](NYU_BENCHMARK_2027-01-02.csv)。公开统计不足以认定拥有体场的再分发许可。

## 2027-01-02 · 三维稳态体场

[请求与摘要](STEADY_VOLUMES_2027-01-02.csv)保留字段、时间、HTTP、字节数、curl 退出码与响应 SHA-256。DataCite 数据集查询按稳态层流管道、VTU/VTK 及三维速度压力体场三组返回 11、0、19 条。精确 DOI 去重后 29 条，未合并概念版与具体版本。顶盖方腔补查两次及精简字段重试均超时，不能计为零命中。Science Data Bank 首次页面达到 650,000 字节上限，退出码 63，随后重取完整页面 801,078 字节。

另从作者页面和 Dryad 核查[三项来源](STEADY_VOLUMES.md)。D27 由作者公开链接进入，目录只取名称、类别、大小及核对标识所需的元数据。[快照](SANDSTONE_2027-01-02.csv)不含账户、权限或字段值。D28 核对单项 DOI 详情，D29 核对平台数据说明。排除二维[简化狭窄流道](https://doi.org/10.5281/zenodo.25213357)与[高斯狭窄流道](https://doi.org/10.5281/zenodo.24353028)的三维用途。检索依赖登记用词及当日可见性，不代表全部研究。

## 2027-01-02 · 已知数据回查

用 OpenAlex 与 Zenodo 补查立方方腔，另查 Crossref 与 OpenAlex 中的 D28 题名。[结果及请求记录](SOURCE_RECHECK.md)显示维度限定漏掉已知 D16。重取 56 对标识与旧记录完全吻合。DataCite 的超时仍未解决。
