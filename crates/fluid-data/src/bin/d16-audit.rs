//! 在仓库根目录运行 `cargo run --locked -p fluid-data --bin d16-audit [-- 100]`。
//! 省略工况时按 Re 升序输出四组，摘要按源字段逐标量编码为小端字节计算。

use fluid_data::{D16, SteadyRe};
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let cases = select(std::env::args_os().skip(1))?;
    let file = D16::open()?;
    // 所选工况全部通过后才写标准输出，避免留下不完整的清单。
    let mut csv = b"case,field,elements,sha256\n".to_vec();
    for re in cases {
        let case = file.read_case(re)?;
        for (field, values) in [
            ("U", case.velocity.as_flattened()),
            ("p", case.pressure.as_slice()),
            ("mesh/cell_centers", case.cell_centers.as_flattened()),
            ("mesh/cell_volumes", case.cell_volumes.as_slice()),
            ("mesh/points", case.points.as_flattened()),
        ] {
            row(&mut csv, re.value(), field, values, f64::to_le_bytes)?;
        }
        row(
            &mut csv,
            re.value(),
            "mesh/hex_cells",
            case.hex_cells.as_flattened(),
            i32::to_le_bytes,
        )?;
    }
    io::stdout().lock().write_all(&csv)
}

fn select(mut args: impl Iterator<Item = OsString>) -> io::Result<Vec<SteadyRe>> {
    let Some(arg) = args.next() else {
        return Ok(SteadyRe::ALL.to_vec());
    };
    let case = arg
        .to_str()
        .and_then(|s| s.parse().ok())
        .and_then(SteadyRe::new);
    match (case, args.next()) {
        (Some(re), None) => Ok(vec![re]),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "用法：d16-audit [100|400|1000|2000]",
        )),
    }
}

fn row<T: Copy, const N: usize>(
    csv: &mut Vec<u8>,
    re: u32,
    field: &str,
    values: &[T],
    to_bytes: fn(T) -> [u8; N],
) -> io::Result<()> {
    let mut hash = Sha256::new();
    for &value in values {
        hash.update(to_bytes(value));
    }
    writeln!(csv, "Re{re},{field},{},{:x}", values.len(), hash.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_row_uses_little_endian_and_scalar_count() {
        let mut out = Vec::new();
        let indices = [i32::from_le_bytes(*b"test")];
        row(&mut out, 100, "mesh/hex_cells", &indices, i32::to_le_bytes).unwrap();
        assert_eq!(out, b"Re100,mesh/hex_cells,1,9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08\n");
    }

    #[test]
    fn select_all_or_one_steady_case() {
        assert_eq!(select(std::iter::empty()).unwrap(), SteadyRe::ALL);
        assert_eq!(
            select(std::iter::once("400".into())).unwrap(),
            [SteadyRe::new(400).unwrap()]
        );
    }
}
