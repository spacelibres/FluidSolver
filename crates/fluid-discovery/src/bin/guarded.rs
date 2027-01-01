//! 固定的 Windows 隔离演练入口。拒绝提供外部程序、模块、路径和标签。
#[cfg(windows)]
#[path = "guarded/trial.rs"]
mod trial;
#[cfg(windows)]
#[path = "guarded/windows.rs"]
mod windows;

#[cfg(windows)]
fn main() -> std::io::Result<()> {
    match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => trial::exercise(),
        [arg] if arg == "--access" => trial::access(),
        [arg] if arg == "--sleep" => trial::delay(),
        _ => Err(std::io::Error::other("unsupported arguments")),
    }
}
#[cfg(not(windows))]
fn main() -> std::io::Result<()> {
    Err(std::io::Error::other("requires Windows AppContainer"))
}
