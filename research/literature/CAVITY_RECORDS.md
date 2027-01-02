# 三维方腔的版本、切面与开放数据缺口

2027-01-02 · 0.0.52 · P2.1c-2c-4ad · [请求与摘要](CAVITY_RECORDS_2027-01-02.csv) · [上轮去重](CAVITY_REGISTRIES.md) · [样本划分](../DATA_SPLITS.md)

**这批材料补充了版本和压力定义证据，独立 Re=100 空方腔参考场仍缺。** D16 两版实际为同一份场。D02 固定版与千例更新的两份 LFS 对象标识相同，但没有配套导出记录。Zhou 等公开了有障碍的压力切面与统计，不能由此恢复空方腔的三维场。保持 18 个既有分组。以下材料仅用于资料核查，不送入训练、校准或盲测。

## D16 旧版复取

从[旧版记录](https://zenodo.org/records/23085681)复取 [LDC 原件](https://zenodo.org/api/records/23085681/files/LDC_3D_lid_driven_cavity_OpenFOAM_reference.h5/content)，与[本地对应版](https://zenodo.org/records/23178513)的[已登记文件](../manifests/PHASE2_DATA.csv)按全长、摘要和逐字节三层比对。两个文件均为 7,935,823 字节，MD5 均为 `3f43e7c125a7fcec05dc8dae67e098bb`，SHA-256 均为 `a7e51c32ed68b112a86f52baa3f7d2dc8952b97195729725350f6383992edc28`，没有不同的字节。CC BY 4.0。沿用 D16 接触历史，不能将旧版改作外部验证，旧版本也没有额外的逐步残差。

## D02 发布链与目录陷阱

对照[合并版](https://huggingface.co/datasets/BGLab/FlowBench/tree/971d1d9272c5607a51ee692b84cf9a690fa6df18/LDC_NS_3D)、[千例替换提交](https://huggingface.co/datasets/BGLab/FlowBench/commit/48b084300651c45fdd9d06759b85e7f432747e19)和[项目锁定版](https://huggingface.co/datasets/BGLab/FlowBench/tree/937c672604d4c9f39aceedf1fa2f0a603695264b/LDC_NS_3D)。2024 年合并版的 X、Y 文件使用大写 D，分别为 25,165,824,358 与 41,943,040,358 字节。2025 年更新后改为小写 d，两个 LFS 标识均改变。千例版与项目锁定版对应目录的 API 响应逐字节相同，条目如下。

| 实际文件 | 文件字节 | 发布方 LFS SHA-256 |
|---|---:|---|
| `LDC_3d_X.npz` | 7,250,928,700 | `913849febee8662546309aff27e4f15fa826e11bbefffdae6366773b56bbe376` |
| `LDC_3d_Y.npz` | 26,194,477,231 | `b5c1d3c06e8a6ef97414c940387d8c37779c6bcf2897a32543591c79f6725907` |

三个根目录说明文件已按 Git 对象号校验。[README 目录图](https://huggingface.co/datasets/BGLab/FlowBench/blob/937c672604d4c9f39aceedf1fa2f0a603695264b/README.md)与 [Croissant](https://huggingface.co/datasets/BGLab/FlowBench/blob/937c672604d4c9f39aceedf1fa2f0a603695264b/croissant.json) 仍用大写 D，后者的两个 sha256 字段是占位文本，info.txt 为空。[公开讨论](https://huggingface.co/datasets/BGLab/FlowBench/discussions/1)提及的[时变绕流研究](https://arxiv.org/abs/2512.04434v2)不能证明 D02 的三维方腔后处理。只按锁定目录和[区段摘要](../FLOWBENCH_GROUP.md)取数，CC BY-NC 4.0。本次没有复取整档，表中整档摘要没有用本地前缀替代或验证。未取得清零前后的成对数组、原生网格、压力基准或逐例稳态记录。[HL-038](../FLOWBENCH_MASK.md)适用范围不变。

## 九个压力切面能验证什么

Zirun Zhou 等的[预印本](https://arxiv.org/html/2611.19741v1)讨论过无障碍参考库和分区误差。锁定[配图材料 v1](https://zenodo.org/records/24618168)，CC BY 4.0。两次取得的 [ZIP](https://zenodo.org/api/records/24618168/files/D39_Field_Figure_Replay_v1.zip/content) 均为 1,963,530 字节，逐字节相同。发布 MD5 为 `bfd78da5362877f38c8144eb5dcf6ce6`，本地 SHA-256 为 `9b23d84aa61f926f545e279fffe5692994f1675a976927987ba44674b59f75ff`。清单列出的 11 个成员全部通过 SHA-256 比对。只读档内说明、清单、数表与数组头。未安装或运行随附程序。

- 三个 NPZ 的 41 个 NPY 均为 128×128，C 顺序。32 个小端 Float32、9 个布尔数组，载荷长度分别为 65,536 和 16,384 字节。按工况与切面键合并得到 9 个切面，truth、fluid、sdf、d39 各 9 份，lift 仅 5 份。不将缺项补零。Re=100 对应两张带障碍切面。
- profiles.json 有 60 个不同工况标识，12 种几何各含 Re=10、30、100、300、900。每例有 13 档顶盖边缘统计和 12 档剔除外壳后的表面统计。把前者的真值平方和相加后除以全域真值平方和，与 1 的最大绝对偏差约 4.45×10⁻¹⁶。只说明已发汇总数内部相符。
- 按该包说明，压力是按顶盖速度平方缩放的运动压力，在三维流体区域减均值后切片。点误差图使用完整体域真值均方根。切面内重新去均值或改用切面均方根会改变指标。这个约定也不能填入 D02 或 D16 的未知压力字段。
- 预印本附录说明了 SIMPLE 的迭代上限与残差条件，并单列收紧容差后再迭代 100 步检查压力漂移的比较。该附件没有原生空腔体场、求解目录或连续迭代记录。保留“双重检查残差与后续漂移”作为待验证方法，阈值不直接移用。

## 检索边界与下一步

[请求表](CAVITY_RECORDS_2027-01-02.csv)登记 36 次直接请求，含失败和重试，23 次成功共 12,699,301 字节。utc 为请求完成时间，前六项 exit 为 curl 退出码，其余为 PowerShell 成功 0、异常 1。无 HTTP 响应记 0 或 000。响应及附件在本地 `tmp/p2/records/`，各用 key 定位。figure 和 replay 后缀为 zip，ldc_old 为 h5，其余成功响应按原始字节保存在 json 后缀文件中，其中 hfcard 是 Markdown、hfinfo 是空文件。公开仓库只保留元数据和自主分析。

| 入口 | 已核查结果 |
|---|---|
| DataCite 数据集 | cubic cavity 全文元数据检索 4 项，题名 1 项已包含。出现 D16 旧版、[微极流体程序的两级 DOI](https://data.mendeley.com/datasets/fkc4pn5zjs/1)及[热振动对流](https://doi.org/10.15129/d7e03984-b43c-4557-b4e4-497f62cd19d4)。driven cube、lid driven cubic 重试各 0 项。 |
| Zenodo | cubic cavity、driven cube、lid driven 与 3D 联合查询依次 5、0、7 项。两份[已查附件](CAVITY_ATTACHMENTS.md)重复出现。其余题录和文件清单没有确认匹配的稳态三维全场。 |
| Dryad、欧洲数据门户 | lid-driven cavity 短语各 0 项。 |
| 未完成的接口 | Harvard Dataverse 返回 429，OpenAIRE 两个入口返回 405，Figshare 按论文附件 DOI 查询返回 403。未把这些响应计入零命中。 |

本次收集不能证明其他机构没有公开解。下一步先找带独立求解记录的无障碍 Re=100 三维场。优先核查边界交线规则、原生网格、压力参考、时间或迭代终止条件及多网格误差。拟用于首评的来源须由独立保管者先查元数据，开发者不得打开标签。
