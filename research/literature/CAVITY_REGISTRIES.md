# 方腔目录补查与跨版本去重

2027-01-02 · 0.0.41 · P2.1c-2c-4s · [上一轮](CAVITY_SEARCH.md) · [请求记录与摘要](CAVITY_REGISTRIES_2027-01-02.csv) · [DOI 对照](CAVITY_DOIS_2027-01-02.csv)

## 方法与覆盖

上轮 DataCite、Zenodo 和 Hugging Face 接口均未取到新增目录。本轮先查有无相同物理条件的三维方腔数据。以 Re=100 为先，同时保留其他已见工况可用于核验的来源。不以树形目录、软件或概念 DOI 数量代替独立求解场数。原始公开响应留在 `tmp/p2/registries/`。共 18 次请求，15 次成功。DataCite 两次超时，Zenodo 请求 100 条时返回 400，调整为每页 25 条并逐页核对。失败不计入零命中。

| 接口 | 成功检索 | 条目 | 检查范围 |
|---|---|---:|---|
| [DataCite](https://api.datacite.org/dois?query=%22lid-driven%20cavity%22&resource-type-id=dataset&page%5Bsize%5D=100) | 数据集，短语 lid-driven cavity | 64 | 与元数据总数一致 |
| [DataCite 题名](https://api.datacite.org/dois?query=titles.title%3A%22lid-driven%20cavity%22&resource-type-id=dataset&page%5Bsize%5D=100) | 数据集，题名含上述短语 | 35 | 23 项与上一行重复，不能预设两种索引包含关系 |
| [Zenodo](https://zenodo.org/api/records?q=%22lid-driven%20cavity%22&size=25&page=1) | 同短语，不限资源类型 | 88 | 四页，88 个不同记录号，含软件、论文和数据 |
| [Hugging Face](https://huggingface.co/api/datasets?search=cavity&limit=200) | 数据集名含 cavity 或 lid-driven | 14、0 | 另取五份固定版本数据卡元数据，不解包 |

DOI 转小写后按精确字符串合并。两次 DataCite 合并 76 个，和 Zenodo 重复 9 个，合计 155 个，其中 23 个与上次 OpenAlex 清单匹配。仅比较标识，不合并版本后缀。其余 132 个不能当成 132 份新数据。Hugging Face 与前述 DOI 表分开。检索未覆盖不同拼写、未索引资料或所有机构库，摘要不足以判定的资料保留待查。

## 证据与下一步

- [El Halabi 与 Takahashi 的软件附件](https://doi.org/10.5281/zenodo.25578162)仅在本轮 Zenodo 检索中命中。题名未点明方腔，资源类型为软件，包含 Re=1000 的 64³ 参考场。已取作 [D26 同族校准](../XPINN_CAVITY.md)。后续检索须同时检查软件附件说明，不能只看数据集分类。
- [D16 旧记录](https://zenodo.org/records/23085681)与[本地对应版本](https://zenodo.org/records/23178513)均属 10.5281/zenodo.23085680。查 versions/latest 返回 23178513。两版的方腔文件名不同，均为 7,935,823 字节且发布 MD5 同为 `3f43e7c125a7fcec05dc8dae67e098bb`。这支持把二者计作同一来源。没有下载旧文件逐字节复查。
- [NSLW](https://doi.org/10.5281/zenodo.24664957)提供单位立方体上的 Legendre 离散与数值记录。[另一份方腔及 Lean 附件](https://doi.org/10.5281/zenodo.20665834)自述含 Chorin 投影、稳定性与索引证明。[两包原件复核](CAVITY_ATTACHMENTS.md)已确认前者采用正则化顶盖，后者的证明有网距下界等前提。均未提供可用的独立稳态全场。
- [SISSA](https://huggingface.co/datasets/SISSAmathLab/lid-cavity/tree/e37a9b54a101692d9e7c2726b6406a9ccc75a2e8)说明为方形区域及速度大小。[kshitij-pandey](https://huggingface.co/datasets/kshitij-pandey/lid_cavity_dataset/tree/131b8822fad55a3927aa2f0b43107ccfd54c8188)坐标配置仅两列。[Ghia 留出集](https://huggingface.co/datasets/PINNeAPPle-Labs/lpm-cavity-ghia-heldout/tree/01d109f8073373532e277d62f63516797b83408a)以中心线为主。[danelcsb](https://huggingface.co/datasets/danelcsb/cavity/tree/5f60cc7a1c0c476d1d41f8f420659b740d26ebfd)为图像对象标注。[azx](https://huggingface.co/datasets/azx-u6763786te/cavity_dataset/tree/95e00dbdba462282f9143be687780d0308d49b6d)只列压缩包及属性，缺少物理定义。均未取得与目标匹配的三维全场证据。

本轮没有确认新的 Re=100 独立全场，也没有检测预留标签。后续检索继续要求全场、与工况匹配的边界条件和独立质量证据。
