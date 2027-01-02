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

## P1.2 构建与重建

以下命令从仓库根目录启动。Rust 用 [rustup](https://rustup.rs/) 安装的 1.101.0，使用 MSVC x64 链接环境。使用已锁定的 Cargo 工作区和锁文件。首个包只依赖标准库，未启用快速数学优化。

```powershell
rustup toolchain install 1.101.0 --profile minimal --component clippy,rustfmt
rustc -Vv
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo test --locked --workspace --release
```

Lean 使用 [4.37.1 官方发布](https://github.com/leanprover/lean4/releases/tag/v4.37.1)，提交 `6be762c4573d467cf3159beda61a8e74cc269a36`。本机选用便携版 `lean-4.37.1-windows.tar.zst`，688,151,277 字节。按发布记录核对 SHA-256 为 `a1e619c20898254ca487566410ff56fcaf896c8ce7e93a6dcd73119dcd66bdc1` 后解到 `tmp/p1/portable/`。其他平台按 [lean-toolchain](../proofs/lean-toolchain) 准备对应发行版。只将该版本的 bin 加入当前会话。不要把本机缓存或编译器提交到仓库。

[Mathlib4 v4.37.1](https://github.com/leanprover-community/mathlib4/tree/58f6e1abecd1dd1ec62c854c5c1d0aa266502bcf) 与 Lean 配套。以 [Lake 清单](../proofs/lake-manifest.json) 的九个 Git 修订为准。初次生成清单时用 `MATHLIB_NO_CACHE_ON_UPDATE=1` 环境变量执行 `lake update`。复现已有版本时保留清单，避免刷新依赖。只获取目标模块及其依赖的编译缓存。

```powershell
$env:PATH = "$(Resolve-Path tmp/p1/portable/lean-4.37.1-windows/bin);$env:PATH"
$env:LEAN_NUM_THREADS = '4'
$env:MATHLIB_CACHE_DIR = Join-Path (Get-Location) 'tmp/p1/mathlib-cache'
Set-Location proofs
lean --version
lake --version
lake exe cache get Mathlib.Algebra.Group.Basic
lake --wfail build
lake --wfail build
Set-Location ..
```

如果使用 elan 管理的同一版本，可以跳过便携版的 PATH 设置。在本机首次准备时，按 Git 远端地址和锁定修订浅取源码，将九个工作副本置于 `proofs/.lake/packages/<name>`，逐项核对 origin、HEAD 和工作副本无改动。Lake 读取依赖后仅取所需的 333 个缓存条目。缓存不可达时可从锁定源码构建，另计耗时。

### 核验记录与失败诊断

- Rust 0.0.5 工作区在 1.101.0 编译器上通过格式检查、Clippy 拒绝警告模式、调试和发布测试。每次运行 5 个集成测试和 1 个预期编译失败示例。将未包装的浮点数传给 `difference` 单独编译时，rustc 返回 1 并报告 E0308。方法参数要求 `KinematicPressure`，不能把任意数值当作同量纲压力。
- Lean 首次严格构建发现导入新模块制 Mathlib 的警告，退出 1。两个项目文件改为显式模块并公开导入，重建及再次构建均通过，保持 `--wfail`。另对 `example : (1 : Nat) = 0 := by rfl` 单独运行 lean，返回 1 并指出等式两边不定义相等。错误示例仅保留在本地诊断目录。
- 将暂存源码和锁文件导出到全新目录，不复制项目输出和数据。Rust 从空 target 执行 `cargo test --workspace --frozen -j 1`。Lean 只复用外部 `.lake/packages`，在无项目 `.lake/build` 的目录执行 `lake --wfail build`。日志确认重新编译 FluidMath.Pressure 和 FluidMath。结果与原目录一致。未验证另一台主机或无网络首次下载。
- 核查[证明记录](PROOFS.md)时，在 proofs 目录先执行 `lake --wfail build Mathlib.Algebra.Group.Int.Defs`。将下列内容存入本地 `../tmp/p1/Audit.lean`，运行 `lake env lean -DwarningAsError=true ../tmp/p1/Audit.lean`。检查退出码为 0、定理类型一致且公理仅 `propext`。

```lean
module
import Mathlib.Algebra.Group.Int.Defs
import FluidMath
#print axioms FluidMath.pressureDifference_add_right
#check FluidMath.pressureDifference_add_right
example : FluidMath.pressureDifference ((3 : ℤ) + 7) (1 + 7) = 2 := by rfl
```

### P2 数据工具

0.0.6 的 [fluid-data](../crates/fluid-data/Cargo.toml) 使用 hdf5-reader 0.13.1（关闭默认特性）和 sha2，具体修订与校验值见 [Cargo.lock](../Cargo.lock)。从空依赖缓存复建时先运行 `cargo fetch --locked`。读取无需本机 HDF5 动态库。HDF5 官方工具仅用于独立导出对照。常规测试默认跳过真实文件，完整命令见 [D16 核验](D16_AUDIT.md)。已有压差定理的构建和假设不变。

### 0.0.53 本机串行 OpenFOAM

2027-01-02 未连接到 Docker Desktop Linux Engine。在工作卷的 `tmp/p2/native/` 使用 [OpenCFD Windows v2412](CAVITY_NATIVE.md) 解包目录。未运行安装程序，没有系统环境变更。使用已有 Docker 配套 7zr 26.02 提取 [7-Zip 26.07 x64](https://github.com/ip7z/7zip/releases/tag/26.07) 中的 7z.exe 及 DLL，安装包 SHA-256 `8e060d5a418d7f546bfe731676c8eccf7955f529f17b15a33bf4059200c37e49` 与发布记录一致。OpenFOAM 的 NSIS 外包内含 msys64.7z。保留 etc、COPYING、win64MingwDPInt32Opt/bin 的 DLL、串行 Pstream 和三项命令。程序输出只留在实验目录。首次默认库启动缺少运行依赖，改用包内串行库。本机未验证多进程。
