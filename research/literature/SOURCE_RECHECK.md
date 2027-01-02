# 三维方腔检索的已知样本复查

2027-01-02 · 0.0.61 · P2.1c-2c-4al · [请求记录](SOURCE_RECHECK_2027-01-02.csv) · [标识对照](CAVITY_RECHECK_2027-01-02.csv)

## 用已有知识检查检索方法

上轮 [DataCite 方腔组合查询](STEADY_VOLUMES.md)超时。本轮分别检索两个短语，随后增加较宽的对照检索。以下是事后诊断，只检验能否召回[已实读的 D16](../D16_AUDIT.md)。不据此估计对未知资料的召回率。

| 接口及条件 | 结果 | 对收录的影响 |
|---|---|---|
| OpenAlex，type=dataset，短语 lid-driven cubic cavity | 0 | 漏掉 D16 |
| OpenAlex，type=dataset，短语 3D lid-driven cavity | 0 | 也漏掉 D16 |
| OpenAlex，type=dataset，短语 lid-driven cavity | 56 | 找回 D16 概念 DOI，仍须追到具体版本 |
| Zenodo，不限类型，短语 lid-driven cubic cavity | 1 | [加热块与纳米流体](https://zenodo.org/records/15275166)，不符合空腔条件 |
| Zenodo，不限类型，短语 3D lid-driven cavity | 2 | [旋转圆柱和粗糙面](https://zenodo.org/records/1316452)改变边界，[NSLW](https://zenodo.org/records/24664957)已有[附件检查](CAVITY_ATTACHMENTS.md) |
| DataCite，两短语和上轮精简字段组合查询 | 未取得结果 | 保留超时，不作阴性证据 |

两次 OpenAlex 窄检索均为接口成功返回零条。宽检索 56 个 OpenAlex ID 与 DOI 组合和[旧表](CAVITY_IDS_2027-01-02.csv)中 phrase_search=1 的集合相同。去掉 DOI 网址前缀后与[第二份表](CAVITY_DOIS_2027-01-02.csv)按 DOI 比较，有 23 个重合。另 33 个中有 27 个条目的题名直接等于 DOI，不能按题名判定它们的维度。对照表 prior_openalex、prior_registries 分别代表两份表中的 DOI 命中，doi_title 记录题名与 DOI 相同。Zenodo 三项中只有 15275166 未在第二份表按 DOI 命中。

D16 的目录入口为 [10.5281/zenodo.23085680](https://doi.org/10.5281/zenodo.23085680)，已取的[具体版本](https://zenodo.org/records/23178513)仍按同源计算。后续保留宽检索，再按几何、维度、边界、场和版本逐项筛查。应补查仅有标识的附件与母论文关联，不能用增加维度词后命中减少来证明资料已搜全。

## 异形通道原文追溯

以 [D28](https://doi.org/10.57760/sciencedb.38455) 英文题名去掉数据与代码前缀后查询。OpenAlex 的 title.search 只返回 D28 本身，Crossref 的 query.title 相关度前十项无相同题名。数据集的 DataCite 记录没有提供关联论文标识。不能据此断言论文未发表。保留更名、预印本和出版索引延迟的可能。待核对作者与工况，不能引用题名相似的其他论文代填流热耦合条件。

## 取证边界

16 次请求中 7 次成功，逐份对照本地响应与登记的 SHA-256。zcube3、zthree3 与带 -native 的记录通过 Invoke-WebRequest 取得或重试，退出列 1 代表捕获超时，其他记录使用 curl，6 表示域名解析失败，28 表示超时。Zenodo 初始解析失败后已重取，DataCite 未恢复。记录仅涉及公开目录。未读取任一原始场、预留标签或模型参数，未增加独立参考。
