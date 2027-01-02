//! Public folder inventory only. No access to any field, model or pressure values.
#![forbid(unsafe_code)]
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs,
};

const CSV: &str = "research/literature/SANDSTONE_2027-01-02.csv";
const PIN: &str = "5b529a3991dcdd1b50847acb4a02c1d3fe9833fe734fc491de4047b58caa590c";
const ROCKS: [&str; 9] = [
    "Bent",
    "Berea",
    "CastleGate",
    "bandera_brown",
    "bandera_gray",
    "berea_sistergray",
    "berea_uppergray",
    "kirby",
    "leo",
];

/// n/m lies within half a unit in the last printed place of k.
/// All inputs are scaled to the printed unit before this call.
fn matches_ratio(n: u64, m: u64, k: u64) -> bool {
    m > 0 && u128::from(n).abs_diff(u128::from(m) * u128::from(k)) <= u128::from(m / 2)
}

#[derive(Default)]
struct Files {
    geometry: Option<u64>,
    csv: Option<(u32, u64)>,
    vti: Option<(u32, u64)>,
}
fn numeric(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|b| b.is_ascii_digit())
}
impl Files {
    fn add(&mut self, name: &str, bytes: &str) -> Option<()> {
        let size = bytes.parse::<u64>().ok().filter(|s| *s > 0)?;
        if name == "porousMedium.vti" {
            return self.geometry.replace(size).is_none().then_some(());
        }
        let (step, ext) = name.strip_prefix("vtk")?.split_once('.')?;
        if !numeric(step, 6) {
            return None;
        }
        let slot = match ext {
            "csv" => &mut self.csv,
            "vti" => &mut self.vti,
            _ => return None,
        };
        slot.replace((step.parse().ok()?, size))
            .is_none()
            .then_some(())
    }
    fn checked(&self) -> Option<(u32, [u64; 3])> {
        let (step, csv) = self.csv?;
        let (other, vti) = self.vti?;
        (step == other).then_some((step, [self.geometry?, csv, vti]))
    }
}
type Blocks<'a> = BTreeMap<(&'a str, usize, &'a str), Files>;
fn parse(raw: &str) -> Option<Blocks<'_>> {
    let mut lines = raw.lines();
    if lines.next()? != "rock,axis,block,file,bytes" {
        return None;
    }
    let mut blocks = Blocks::new();
    for row in lines {
        let cells: Vec<_> = row.split(',').collect();
        let [rock, axis, id, file, size] = cells.as_slice() else {
            return None;
        };
        let axis = ["x", "y", "z"].iter().position(|v| v == axis)?;
        if !ROCKS.contains(rock) || !numeric(id, 3) {
            return None;
        }
        let key = (*rock, axis, *id);
        if *rock == "kirby" {
            blocks.entry(key).or_default().add(file, size)?;
        } else if !file.is_empty()
            || !size.is_empty()
            || blocks.insert(key, Files::default()).is_some()
        {
            return None;
        }
    }
    Some(blocks)
}
fn summarize(raw: &str) -> Option<String> {
    let blocks = parse(raw)?;
    let mut out = String::from("rock,x,y,z,blocks,distinct_suffixes,multiaxis_suffixes\n");
    let mut totals = [0u64; 3];
    let mut steps = BTreeMap::<u32, usize>::new();
    for rock in ROCKS {
        let mut axes = [0usize; 3];
        let mut suffix = BTreeMap::<&str, BTreeSet<usize>>::new();
        for (&(name, axis, id), files) in &blocks {
            if name != rock {
                continue;
            }
            axes[axis] += 1;
            suffix.entry(id).or_default().insert(axis);
            if rock == "kirby" {
                let (step, sizes) = files.checked()?;
                *steps.entry(step).or_default() += 1;
                for (a, b) in totals.iter_mut().zip(sizes) {
                    *a = a.checked_add(b)?;
                }
            }
        }
        let count = axes.iter().sum::<usize>();
        if count == 0 || (rock == "kirby" && count != 70) {
            return None;
        }
        let multiple = suffix.values().filter(|v| v.len() > 1).count();
        let [x, y, z] = axes;
        writeln!(
            out,
            "{rock},{x},{y},{z},{count},{},{multiple}",
            suffix.len()
        )
        .ok()?;
    }
    let grad = |m| matches_ratio(50_000_000, m, 393_701);
    let [g, c, v] = totals;
    writeln!(out,"blocks={} kirby_steps={steps:?} geometry_bytes={g} csv_bytes={c} vti_bytes={v} total_bytes={}",blocks.len(),g.checked_add(c)?.checked_add(v)?).ok()?;
    writeln!(
        out,
        "gradient_127={} gradient_128={} viscosity={}",
        grad(127),
        grad(128),
        matches_ratio(1_000_000, 6, 166_667)
    )
    .ok()?;
    Some(out)
}

fn main() -> Result<(), String> {
    let s = fs::read_to_string(CSV)
        .map_err(|e| e.to_string())?
        .replace("\r\n", "\n");
    if format!("{:x}", Sha256::digest(s.as_bytes())) != PIN {
        return Err("公开目录记录已变".into());
    }
    print!("{}", summarize(&s).ok_or("元数据格式、配对或数量不符")?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const SOURCE: &str = include_str!("../../../research/literature/SANDSTONE_2027-01-02.csv");
    #[test]
    fn half_unit_and_wide_products() {
        assert!(matches_ratio(3, 2, 2) && matches_ratio(5, 2, 2));
        assert!(!matches_ratio(2, 2, 2) && !matches_ratio(1, 0, 1));
        assert!(!matches_ratio(u64::MAX, u64::MAX, u64::MAX));
        assert!(matches_ratio(50_000_000, 127, 393_701));
        assert!(!matches_ratio(50_000_000, 128, 393_701));
    }
    #[test]
    fn folder_order_is_irrelevant() {
        let (header, body) = SOURCE.split_once('\n').unwrap();
        let reversed = format!(
            "{header}\n{}",
            body.lines().rev().collect::<Vec<_>>().join("\n")
        );
        let s = summarize(SOURCE).unwrap();
        assert_eq!(summarize(&reversed).unwrap(), s);
        assert!(s.contains("kirby_steps={30000: 70}"));
    }
    #[test]
    fn refuse_missing_mismatched_duplicate_and_unknown_members() {
        let row = SOURCE
            .lines()
            .find(|s| s.contains("vtk030000.csv"))
            .unwrap();
        for bad in [
            row.replace("030000", "029999"),
            row.replace(".csv", ".exe"),
            format!("{row}\n{row}"),
            String::new(),
            format!("{},0", row.rsplit_once(',').unwrap().0),
        ] {
            assert!(summarize(&SOURCE.replacen(row, &bad, 1)).is_none());
        }
        let s = SOURCE.replacen("Bent,x", "Bent,u", 1);
        assert!(summarize(&s).is_none());
    }
}
