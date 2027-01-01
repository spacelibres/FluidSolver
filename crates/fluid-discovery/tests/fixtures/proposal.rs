//! 仅供隔离试验。由受信测试从本文件编译，严禁接收外部 Rust 源码。
#![cfg(target_arch = "wasm32")]

#[cfg(any(import, write_score, network))]
#[link(wasm_import_module = "host")]
unsafe extern "C" {
    #[cfg_attr(import, link_name = "read_label")]
    #[cfg_attr(write_score, link_name = "write_score")]
    #[cfg_attr(network, link_name = "connect")]
    fn denied() -> i32;
}

#[cfg(signature)]
#[unsafe(no_mangle)]
pub extern "C" fn propose() -> i32 {
    1
}

#[cfg(not(signature))]
#[unsafe(no_mangle)]
pub extern "C" fn propose(i: i32) -> i32 {
    #[cfg(any(import, write_score, network))]
    if i == 1 {
        // 故意声明未授权导入。宿主必须在实例化前拒绝整个模块。
        return unsafe { denied() };
    }
    #[cfg(probe)]
    if i == 1 {
        let denied = [
            std::fs::read("label").is_err(),
            std::fs::write("score", b"changed").is_err(),
            std::env::var_os("SYNTHETIC_LABEL").is_none(),
            matches!(std::net::TcpStream::connect(std::net::SocketAddr::from(([127, 0, 0, 1], 1))), Err(error) if error.kind() == std::io::ErrorKind::Unsupported),
        ];
        if !denied.into_iter().all(|x| x) {
            return 0;
        }
    }
    #[cfg(exhaust)]
    if i == 63 {
        loop {
            std::hint::spin_loop();
        }
    }
    #[cfg(grow)]
    if i == 63 {
        let _ = core::arch::wasm32::memory_grow::<0>(64);
    }
    #[cfg(duplicate)]
    if i == 63 {
        return 2;
    }
    #[cfg(outside)]
    if i == 63 {
        return 64;
    }
    64 - i
}
