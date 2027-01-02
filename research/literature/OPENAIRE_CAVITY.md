# OpenAIRE 方腔检索与检索方法复核

2027-01-02 · 0.0.67 · P2.1c-2c-4ao · [请求记录](OPENAIRE_REQUESTS_2027-01-02.csv) · [逐条标识](OPENAIRE_IDS_2027-01-02.csv) · [上次中断](CAVITY_RECORDS.md)

## 对研究决策的影响

本轮补齐 OpenAIRE 的定向查询。复核对象是题录、摘要和标识。没有确认可独立验证 D16 的 Re=100 匀速单顶盖、单位立方体、无障碍不可压牛顿流体稳态速度及压力全场。新增一条与评价方法有关的论文证据，建议把区域动量残差和速度误差作为两个单独的验收量。没有新增可训练样本、独立真值或盲测组。

## 覆盖和去重

按 [OpenAIRE Graph 接口](https://graph.openaire.eu/docs/apis/graph-api/)改用 v3 的 research-products。[查询语法](https://graph.openaire.eu/docs/11.3.0/apis/graph-api/research-products/filtering/)中将短语加双引号。元数据来自 [OpenAIRE Graph](https://graph.openaire.eu/docs/license/)，按 CC BY 标注来源。只公开检索条件、响应摘要、行号、目录标识和 DOI 对应关系，原始响应仅本地保留。元数据许可不能替代附件许可。

| 查询键 | 限定 | 条目 | 对照 |
|---|---|---:|---|
| v3 | lid-driven cavity，数据集 | 48 | 包含旧版 D16、D21 及 Zhou 的配图包 |
| software | 同短语，软件 | 46 | 命中 [D26](../XPINN_CAVITY.md) 和[正则化顶盖例](CAVITY_ATTACHMENTS.md) |
| cubic | cubic cavity，数据集 | 3 | 旧版 D16、微极流体、热振动对流 |
| zhou | Zirun Zhou，数据集 | 0 | 漏掉已知阳性 |
| surname | Zhou, Zirun，数据集 | 1 | [配图包](https://zenodo.org/records/24618168) |
| both | 两个姓名词各自加引号后用 AND 连接，数据集 | 1 | 同一目录标识 |
| swauthor | Zhou, Zirun，软件 | 0 | 仅限所列写法和类型 |

每次成功查询页长 100，核对第一页长度等于 numFound。按查询保留 99 行、95 个不同 Graph ID。逐条取 pids 中 scheme 为 doi 的值，转小写、行内去重、用竖线分隔，保留版本后缀。两行没有 DOI。158 个不同 DOI 中 88 个出现在[先前的 155 项对照表](CAVITY_DOIS_2027-01-02.csv)，余 70 个仅表示相对此表未命中。两表时间、收录范围和标识层级不同，不能把差集计作新增独立数据。

- v3 的第 7 与 10 行有两个 Graph ID，共享版本 DOI 10.5281/zenodo.23178513。再计第 5 行的旧版，三个条目仍只有[一份已核实的 D16 方腔场](CAVITY_RECORDS.md)。software 第 42、44 行也共享同一个 [Kraken.jl DOI](https://doi.org/10.5281/zenodo.22747127)，发布说明中的三维例为 Re=32。
- v3 第 15 行的[粗网格误差资料](https://data.mendeley.com/datasets/9y86jkf9dz/1)说明为 Re=6000 至 12000。第 11 行的 [ASiMoV-CCS](https://zenodo.org/records/14357034) 已按[六份原始配置](../CAVITY_REFERENCE.md)判为二维方腔。软件第 17 行的 D26 是 Re=1000。以上均无法给当前工况定标。
- 已知 Zhou 配图包在 v3 第 25 行、surname 与 both 各出现一次。其附件只含[有障碍切面和统计](CAVITY_RECORDS.md)。本轮未确认另发的无障碍原场。只凭第一种姓名写法会错过已知原件。后续每次换目录或改条件先用已知原件检验召回，再报告未找到的目标。不同作者同名及未索引资料仍可能影响结论。

## 新方法证据与可检验假设

Jung、Lenz、Constantinescu、Peterka，[A physics-informed B-spline reconstruction of flow data](https://doi.org/10.1016/j.cma.2026.119436)，CMAME 463 B (2027), 119436。[出版社摘要和公开预览](https://www.sciencedirect.com/science/article/pii/S0045782526007097)报告，在方腔重建中固定强形式权重、加入积分平衡项后，q=4 的两个区域动量均方根残差分别降低 72.9% 与 92.1%，速度误差略有增加。该结果属于作者所选数据和重建方法。未复现全文实验，不能推断 D16 的误差幅度、原生通量或稳态性。

software 第 15 行的[配套档案](https://doi.org/10.5281/zenodo.22282680)说明含方腔数据，但未提供生成这些数据的 Firedrake 求解器、环境及生成脚本。本轮只核对目录描述。后续先查维数、时间序列、压力基准、网格与许可。另一条待查线索是 software 第 30 行的[虚拟传感资料](https://doi.org/10.5281/zenodo.21224752)，条目说明其模拟数据使用 Fluent，数据为 CC BY-NC 4.0。两个入口均未授予首评资格。

对 HL 的具体约束是检验“加入平衡项能同时改善两类误差”。后续在可比校准工况上固定采样、表示容量、强形式权重和计算预算，仅改变平衡项，在预先留出的区域同时报告分量残差、全域与边带速度误差、独立求积复查结果。若只在优化使用的求积点改善，应优先检查离散求积偏差。若独立求积也改善而速度误差恶化，拒绝同时改善的主张。容差须在评价前依据参考误差确定。此处只登记待验假设，不改变有效 HL 规则，不计一次候选训练。

## 失败和恢复

15 次请求均保留 HTTP 状态、传输退出码和返回体摘要。7 次成功。按 [Dataverse 文档](https://guides.dataverse.org/en/latest/api/search.html)复查 Harvard 仍为 429。words 未给逻辑运算的各项加引号，返回 400，已用 both 纠正。两次 Zenodo 元数据查询各重试一次仍未完成域名解析。两次 Mendeley 文件目录请求超时。无响应的行留空摘要。均未计入零命中。优先恢复文件目录并审查 [Palabos 发布页](https://data.mendeley.com/datasets/cx7j83pr69/1)对应材料是否包含独立场、原始网格与稳态记录。预留标签保持封存。
