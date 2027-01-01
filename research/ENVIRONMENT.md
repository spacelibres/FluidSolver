# FluidSolver 本机环境盘点

2027-01-02 00:52（UTC+08:00），按[工作计划 P1.1](../docs/WORK_PLAN.md)检查。以下为本机起始快照。可用内存、卷余量与网络均随时变化，运行前须按[预算与停机条件](BUDGET.md)复查。

## 仓库基线

- 当前目录经解析与 `git rev-parse --show-toplevel` 一致，`git rev-parse --show-prefix` 为空。以下用 `.` 表示根目录。盘点开始时 `git status --short --branch` 仅显示 `implementation/p1`，无已跟踪文件改动或未忽略的新文件。
- `git remote -v` 显示 `origin` 读写 URL 均为 `https://github.com/spacelibres/FluidSolver.git`。`git ls-remote --symref origin HEAD` 确认默认分支为 `main`。当时本地 HEAD、`main`、`origin/main` 与在线 `refs/heads/main` 均指向 `284e4cf5cd39335d0f28537a57dd454dc60366ea`（`0.0.3`），远端尚无同名实施分支。
- `git rev-list --max-parents=0 HEAD` 只返回 `424bea62a11f895e2667ab580be90250b5e3b1a2`。`git merge-base --is-ancestor 424bea6 HEAD` 返回 0。`git ls-tree -r --name-only 424bea6` 恰含 `.gitignore`、`AGENTS.md`、`CHANGELOG.md`、`README.md`、`docs/WORK_PLAN.md`。用 `git show 424bea6:docs/WORK_PLAN.md` 与 `git show 424bea6:CHANGELOG.md` 核对，两处均记为 2027-01-01 的 `0.0.0`。

## 主机与网络

| 项目 | 观测结果 | PowerShell 复查入口 |
|---|---|---|
| 系统 | Windows 11 企业版，64 位，10.0.26300，PowerShell 7.7.0 | `Get-CimInstance Win32_OperatingSystem`，`$PSVersionTable.PSVersion` |
| CPU | Intel Core Ultra X7 358H，16 个物理核、16 个逻辑处理器 | `Get-CimInstance Win32_Processor` |
| 内存 | 模块容量合计 32 GiB。系统可见 31.43 GiB，采样时空闲 17.56 GiB | `Win32_PhysicalMemory` 的 Capacity 求和，`Win32_OperatingSystem` 的 TotalVisibleMemorySize、FreePhysicalMemory 分别为 32,952,404、18,416,580 KiB |
| GPU | Intel Arc B390，驱动 32.0.101.8724。另有虚拟显示适配器。未验证计算后端、可用显存或吞吐量 | `Get-CimInstance Win32_VideoController` |
| 工作卷 | NTFS，USB SSD，容量 3,725.99 GiB，剩余 1,305.17 GiB | 在仓库执行 `Get-Volume -DriveLetter (Get-Location).Drive.Name` |
| 系统卷 | NTFS，NVMe SSD，容量 952.69 GiB，剩余 165.41 GiB | `Get-Volume -DriveLetter $env:SystemDrive[0]` |
| 连接 | 一块物理网卡为 Up，协商速率 288 Mbps。Git 远端读取成功 | `Get-NetAdapter -Physical`，`git ls-remote origin refs/heads/main refs/heads/implementation/p1` |

卷容量以字节除以 2³⁰。用 `Get-Partition` 的 DiskNumber 关联 `Get-Disk`，再核对 `Get-PhysicalDisk` 的介质类型。采样时两盘均在线、可写标志正常，健康状态为 Healthy。未做持续读写、热稳定性或断电测试。

对 [crates.io 索引配置](https://index.crates.io/config.json)、[Mathlib4 仓库](https://github.com/leanprover-community/mathlib4)、[D16 数据页](https://zenodo.org/records/23178513) 分别执行 `Invoke-WebRequest -Uri $url -Method Head -TimeoutSec 12`，均返回 HTTP 200。此检查只覆盖这些地址的响应，无法推断大附件、依赖缓存、镜像或持续带宽。

## 初始工具链与参考软件

| 范围 | 实查记录 |
|---|---|
| Git 与 Rust | `git --version` 为 2.56.1.windows.1，`rustup -V` 为 1.29.4。盘点时 `rustup show active-toolchain` 为默认 stable，`rustc -Vv` 与 `cargo -V` 均为 1.99.1。 |
| 拟选工具链 | `rustc +1.101.0 -Vv` 报告 1.101.0（4fe83d837，LLVM 23.1.8），主机为 `x86_64-pc-windows-msvc`。`cargo +1.101.0 -V` 为 1.101.0（6b5fa4792）。`rustup component list --toolchain 1.101.0 --installed` 确认 cargo、rustc、rust-std、clippy、rustfmt。 |
| MSVC | `vswhere -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64` 列出 17.14.37710.0、18.10.12210.168。较新实例下找到 x64 链接器，文件版本 14.51.36257.0。普通终端中 `cl`、`link` 不在 PATH。 |
| Lean 和辅助环境 | 初查 PATH 无 `elan`、`lean`、`lake`。Rust 与 Lean 的项目锁定及重建另由 P1.2 记录。`docker --version` 为 29.10.2，`wsl --list --quiet` 仅列 docker-desktop，未验证容器运行。 |
| 外部参考与数据工具 | `Get-Command` 未解析到 `simpleFoam`、`icoFoam`、`foamRun`、`SU2_CFD`、`fluent`、`cfx5solve`、`gmsh`、`paraview`、`h5dump`、`ncdump`、`mpiexec`、`nvcc`、`nvidia-smi`。另以相对路径运行 `tmp/HDF5-2.3.1-win64/bin/h5dump.exe -V`，确认本地便携版 HDF5 2.3.1 可用。未确认可运行的外部 CFD 求解器。 |

命令查找仅覆盖当前终端。另查本机和当前用户的 Windows 卸载登记，包括本机 32 位视图。未查其他用户、便携安装或镜像内部。首轮按 CPU 独立运行安排。引用外部软件计时前须另核版本、许可、工况和实际执行记录。已有[数据清单](DATASETS.md)中的上游求解器名称不能证明本机具备相应基线。
