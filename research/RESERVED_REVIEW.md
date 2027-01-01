# 预留组公开证据复核

2027-01-02 · 0.0.27 · P2.2b-2b · [接触记录](DATA_SPLITS.md) · [来源台账](DATASETS.md)

## 复核问题和判据

检查 D17 是否可经坐标旋转与 D16 的三维单位方腔作同问题比较，以及 D05 旋转档能否代表未见形状族。仅接触公开的算例设置、划分设计与既有清单。禁止读取两个预留场档及其目标统计。公开配置已人工阅读，本次自动核验为回顾性复核。

- 只有物理维数、外域、全部边界类型及工况相容，才进入同问题参考质量审查。仅驱动方向、Re 或网格维数相同不够。凡二维问题的薄层实现，不计入全三维方腔。
- 区分母形状、参数变体、网格和发布源。生成器和形状族已见时，不能把参数范围变化记成跨形状族泛化。具体原型未核及时继续限制。
- 用 Rust 按固定摘要核对 D17 三份公开材料及公开清单。配置不符、标签角色漂移、绑定丢失一律拒绝。只核验源文本及名义设置，不编译或执行作者代码。复跑两次，单次 30 秒、256 MiB、1 MiB 输出。任何结果都不授予盲测资格。

## D17 的三维等价判断撤回

[Ian Hinder 的 Zenodo 记录](https://zenodo.org/records/7232085)描述 Re=400、单位立方体、X=0 的驱动面及正 Y 驱动方向，并指定复现教程。此前依据摘要推测，通过 (X,Y,Z)=(1−y,x,z) 可与 D16 旋转对齐。这只匹配驱动面和速度方向，忽略了跨向长度与端面条件。

1. [作者教程第 3 行](https://github.com/cfdemons/cs-luma-archer/blob/b03d780d8e7d6a2871a21e8f1ab3fe06a5092ba7/tutorial.md#L3)直接把问题称为二维，[第 119 行](https://github.com/cfdemons/cs-luma-archer/blob/b03d780d8e7d6a2871a21e8f1ab3fe06a5092ba7/tutorial.md#L119)又指回同一 Zenodo 记录。作者仓库锁定提交和数据的发布日期均为 2022-10-20。日期一致不能代替原始运行清单。
2. LUMA 左域的[宏定义](https://github.com/cfdemons/cs-luma-archer/blob/b03d780d8e7d6a2871a21e8f1ab3fe06a5092ba7/cases/ldc_left_right/LEFT/definitions.h#L177-L186)采用三维格子、单位长度 200 格、Z 方向长度 0.025。对应名义 5 层。右域 Code_Saturne 的[笛卡尔网格](https://github.com/cfdemons/cs-luma-archer/blob/b03d780d8e7d6a2871a21e8f1ab3fe06a5092ba7/cases/ldc_left_right/RIGHT/DATA/setup.xml#L143-L149)直接给出 Z∈[0,0.025] 的 5 层，[两端边界](https://github.com/cfdemons/cs-luma-archer/blob/b03d780d8e7d6a2871a21e8f1ab3fe06a5092ba7/cases/ldc_left_right/RIGHT/DATA/setup.xml#L51-L59)均为对称面。不能把右域的边界类型套给左域。[工程报告](https://zenodo.org/records/7248901/files/ARCHER2_eCSE_MultiResCoupling.pdf#page=3)概述跨向周期处理。配置与报告在端面细节上有差异，原运行的具体设置未独立确认。
3. 刚体旋转保持长度，不能把单位跨度变为 0.025，也不会把固壁变为对称面。按公开证据排除 D17 作为 D16 三维同题参考。即使后续核实是另一设置，也须重新审计全部边界。当前不对实体档结构、速度跨向变化、压力质量、稳态或收敛作任何断言。

[划分清单](manifests/SPLITS.jsonl)改将 D17 与 D21 的二维正方形方腔部分归入 square-ldc，提示相同问题族。D21 同档的 Taylor–Green 涡与此无关。D21 的两个方腔 Re 和 D17 的名义 Re 不同，不能推断重复算例。两个耦合子域有重叠，未来若研究二维耦合，还需明确时间截面、重叠权重及两种方法的压力定义。

## D05 的旋转档只能用于同源变化研究

[论文的 Geometry 与 Splits](https://arxiv.org/html/2611.18763v1)及[发布方数据卡](https://huggingface.co/datasets/asaydam/ms-cofd-2dsl)说明，二维通道的五种形状族来自同一生成过程。旋转档按绝对旋转角的高端范围划分，重合时先归入阻塞率档，再考虑旋转、位置。旋转会改变外接框高度，阻塞率和尺寸构成可能随之变化。禁止将其解释为独立生成器、新形状族、固定其余因素的纯旋转效应或三维泛化。

保留旧组号 circle-2d 以兼容历史。它含首批训练档和同源圆障碍多配置，并非全组只含圆形。将两组的族标识统一为 ms-cofd-2dsl。没有查看逐例标签或读取同时携带标签的整张元数据表。尚未验证具体轮廓去平移、旋转或镜像后的重复关系，标签保管方须在独立环境另查。不得从公开划分规则推算任一具体样本的独立性。

## 公开输入与重放

固定仓库 [cfdemons/cs-luma-archer](https://github.com/cfdemons/cs-luma-archer/tree/b03d780d8e7d6a2871a21e8f1ab3fe06a5092ba7)。将下列三个链接的原始字节按文件名保存在本地 tmp/p2/eligibility/，不转码、不执行。这里保存的是公开算例说明与配置缓存，未扩充场数据清单。

| 缓存文件 | 字节 | SHA-256 |
|---|---:|---|
| [tutorial.md](https://raw.githubusercontent.com/cfdemons/cs-luma-archer/b03d780d8e7d6a2871a21e8f1ab3fe06a5092ba7/tutorial.md) | 10,989 | `27f40c0457f480d4eb2004019b9e20aaeb187d91c7218f7e28fd8ed893f5f6c2` |
| [definitions.h](https://raw.githubusercontent.com/cfdemons/cs-luma-archer/b03d780d8e7d6a2871a21e8f1ab3fe06a5092ba7/cases/ldc_left_right/LEFT/definitions.h) | 21,948 | `0545df6c8680ebca52567c5a5c3ca1c669a542fb5b7c4d7187a0b6f1cc4602ed` |
| [setup.xml](https://raw.githubusercontent.com/cfdemons/cs-luma-archer/b03d780d8e7d6a2871a21e8f1ab3fe06a5092ba7/cases/ldc_left_right/RIGHT/DATA/setup.xml) | 8,243 | `ccf25f8b751c2af9f6b05d56ad777aef4533ebbf88117ec05be07b506c9b3f14` |

在根目录运行 `cargo run --release --locked -p fluid-cli --bin split-audit -- --case-design`。[核查实现](../crates/fluid-cli/src/bin/split-audit/design.rs)检查特定版本的文本、LUMA 条件分支前的选项及 XML 网格与两面属性，不是 C++ 预处理器。D05 论文的物理判断为人工复核，程序只检查已审定的来源、几何族与角色绑定。`--check` 仍只需四份仓库内清单。[运行档案](EXPERIMENTS.jsonl) P2-SPLIT-003、004 两次标准输出摘要同为 `a88ceccb77f2f864f865cfad528309107283fa2fac49ce9dbe77c99f0b024dd4`。初始协议摘要覆盖开头至判据第 3 项末，UTF-8、LF、单个末尾换行。

## 2027-01-02 追加检索

按三维单位立方体、单顶盖、不可压牛顿流体、Re=100、速度与压力、网格和收敛证据筛查公开说明。以下三处均未纳入清单，未下载场。检索不穷尽其他来源。

- [Zeta 3D Lid-driven Cavity](https://www.zetacomp.com/benchmarks/benchmarks3d.asp) 的 XZ 截面为单位正方形，Y 向长度仅 0.1。几何不匹配。
- [Mendeley Data 微极流体算例 v1](https://data.mendeley.com/datasets/fkc4pn5zjs/1) 提供含微旋转方程的求解程序。未核实退化至目标牛顿工况的独立解与误差记录。
- [Zenodo 液态金属磁流体方腔](https://zenodo.org/records/19857524)是二维磁流体时序，含感应磁场通道。磁雷诺数不能用作目标工况的流动雷诺数。
