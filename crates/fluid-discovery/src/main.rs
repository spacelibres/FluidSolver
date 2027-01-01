//! 无宿主导入的提案执行器。只接受完整的非锚点检查顺序，不加载流场和评分器。
#![forbid(unsafe_code)]

use std::io::{self, Read, Write};
use std::process::ExitCode;
use wasmi::{Config, Engine, Linker, Module, Store, StoreLimitsBuilder};

const MAX_BYTES: u64 = 256 * 1024;
const COUNT: usize = 63;

fn order(mut input: impl Read) -> Result<[u8; COUNT], &'static str> {
    let mut bytes = Vec::new();
    input
        .by_ref()
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "input")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("size");
    }
    let mut config = Config::default();
    config
        .consume_fuel(true)
        .wasm_multi_memory(false)
        .set_max_recursion_depth(64);
    let engine = Engine::new(&config);
    let module = Module::new(&engine, &bytes[..]).map_err(|_| "module")?;
    if module.imports().next().is_some() {
        return Err("import");
    }
    if module.exports().any(|e| {
        !matches!(
            e.name(),
            "propose" | "memory" | "__data_end" | "__heap_base"
        )
    }) {
        return Err("export");
    }

    let limits = StoreLimitsBuilder::new()
        .instances(1)
        .memories(1)
        .tables(1)
        .memory_size(2 * 1024 * 1024)
        .table_elements(256)
        .trap_on_grow_failure(true)
        .build();
    let mut store = Store::new(&engine, limits);
    store.limiter(|limits| limits);
    // 初始化和所有位置共享一次燃料预算。链接器没有任何宿主函数或 WASI。
    store.set_fuel(500_000).map_err(|_| "fuel")?;
    let instance = Linker::new(&engine)
        .instantiate_and_start(&mut store, &module)
        .map_err(|_| "start")?;
    let propose = instance
        .get_typed_func::<i32, i32>(&store, "propose")
        .map_err(|_| "signature")?;
    let mut positions = [0; COUNT];
    let mut seen = [false; COUNT + 1];
    for (i, slot) in positions.iter_mut().enumerate() {
        let j = propose
            .call(&mut store, i as i32 + 1)
            .map_err(|err| match err.as_trap_code() {
                Some(wasmi::TrapCode::OutOfFuel) => "fuel",
                Some(wasmi::TrapCode::GrowthOperationLimited) => "growth",
                _ => "execution",
            })?;
        if !(1..=COUNT as i32).contains(&j) || seen[j as usize] {
            return Err("permutation");
        }
        seen[j as usize] = true;
        *slot = j as u8;
    }
    Ok(positions)
}

fn main() -> ExitCode {
    match order(io::stdin().lock()) {
        Ok(positions) if io::stdout().lock().write_all(&positions).is_ok() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_and_oversize_inputs_fail_closed() {
        assert_eq!(order(&b"invalid"[..]), Err("module"));
        assert_eq!(order(io::repeat(0)), Err("size"));
        assert_eq!(order(&b"\0asm\x01\0\0\0"[..]), Err("signature"));
    }
}
