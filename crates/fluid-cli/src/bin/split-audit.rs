//! P2 可信资料核查工具。只按锁定清单访问本地的非预留原件。
//! 不向候选提供文件句柄，不提供切换预留状态或授予盲测资格的选项。
#[path = "split-audit/design.rs"]
mod design;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::Path,
};

const PINS: [(&str, &str); 4] = [
    (
        "STARTER_DATA.csv",
        "c4c5e3b726255cf8ae59780246622dc8594489893a29ca9f971b7a3a831aaa63",
    ),
    (
        "SOURCE_INDEX.csv",
        "f521297fbb0f5477d4da275697b7d407f4ccf7c3404386f3ab4a2c357071f999",
    ),
    (
        "PHASE2_DATA.csv",
        "f11c7d1e194e2ed11f859f7c6b2b24397cc80be0f54e2b97a52ae50dc867dc95",
    ),
    (
        "SPLITS.jsonl",
        "8ec1b90ce3d1371b5920f76542900ec618e6d47fcafcf5f51b5c850c6e138f13",
    ),
];
type Checked<T> = Result<T, String>;
const HEADER: &str = "source,license,local_path,mode,first_byte,last_byte,bytes,sha256,source_url";
#[derive(Deserialize, PartialEq, Eq, Copy, Clone, Debug, Ord, PartialOrd)]
#[serde(rename_all = "lowercase")]
enum Role {
    Discovery,
    Calibration,
    Specialist,
    Reserved,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    source: String,
    id: String,
    family: String,
    role: Role,
    geometry: String,
    conditions: String,
    limit: String,
    files: Vec<String>,
}
struct Entry<'a> {
    path: &'a str,
    source: &'a str,
    role: Role,
    bytes: u64,
    hash: &'a str,
}

fn pinned(root: &Path) -> Checked<[String; 4]> {
    let mut tables = std::array::from_fn(|_| String::new());
    for ((name, hash), slot) in PINS.iter().zip(&mut tables) {
        *slot = fs::read_to_string(root.join("research/manifests").join(name))
            .map_err(|e| format!("{name} {e}"))?
            .replace("\r\n", "\n");
        if format!("{:x}", Sha256::digest(slot.as_bytes())) != *hash {
            return Err(format!("{name} 摘要已变，须复核划分"));
        }
    }
    Ok(tables)
}

fn parse(tables: &[String; 4]) -> Checked<Vec<Entry<'_>>> {
    let mut names = BTreeSet::new();
    let mut digests = BTreeSet::new();
    let mut entries = Vec::new();
    for (idx, csv) in tables[..3].iter().enumerate() {
        let mut lines = csv.lines();
        let header = if idx == 2 {
            format!("{HEADER},publisher_digest,role")
        } else {
            HEADER.into()
        };
        if lines.next() != Some(header.as_str()) {
            return Err("源清单头不符".into());
        }
        for line in lines {
            let f: Vec<_> = line.split(',').collect();
            if f.len() != if idx == 2 { 11 } else { 9 } || line.contains('"') {
                return Err("仅接受当前无引号清单格式".into());
            }
            let (source, path, hash) = (f[0], f[2], f[7]);
            let bytes = f[6].parse::<u64>().map_err(|_| "字节数字段异常")?;
            if bytes == 0
                || !f[8].starts_with("https://")
                || f[1].is_empty()
                || hash.len() != 64
                || !hash
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            {
                return Err("来源或校验信息缺失".into());
            }
            if !path.starts_with("datasets/")
                || path.contains(['\\', ':'])
                || path
                    .split('/')
                    .any(|s| s.is_empty() || s.ends_with([' ', '.']))
                || !names.insert(path.to_ascii_lowercase())
                || !digests.insert(hash)
            {
                return Err("来源路径异常或文件重复".into());
            }
            let role = match (source, f.get(10).copied()) {
                ("D01" | "D02", None) | (_, Some("discovery")) => Role::Discovery,
                ("D03" | "D15", None) | (_, Some("calibration")) => Role::Calibration,
                ("D05", None) | (_, Some("specialist")) => Role::Specialist,
                ("D05" | "D17", Some("reserved")) => Role::Reserved,
                _ => return Err("未知来源或用途".into()),
            };
            if path.to_ascii_lowercase().starts_with("datasets/sealed/") != (role == Role::Reserved)
            {
                return Err("预留状态与位置不符".into());
            }
            entries.push(Entry {
                source,
                path,
                hash,
                role,
                bytes,
            });
        }
    }
    Ok(entries)
}

fn verify_groups(entries: &[Entry<'_>], json: &str) -> Checked<Vec<Group>> {
    let mut pending: BTreeMap<_, _> = entries.iter().map(|e| (e.hash, e)).collect();
    let mut ids = BTreeSet::new();
    let mut groups = Vec::new();
    for line in json.lines() {
        let g: Group = serde_json::from_str(line).map_err(|e| e.to_string())?;
        if !ids.insert(g.id.clone())
            || g.files.is_empty()
            || [&g.id, &g.family, &g.geometry, &g.conditions, &g.limit]
                .iter()
                .any(|s| s.trim().is_empty())
        {
            return Err("组号重复或信息不全".into());
        }
        for key in &g.files {
            let e = pending.remove(key.as_str()).ok_or("文件不明或被重复划分")?;
            if g.role != e.role || g.source != e.source {
                return Err("划分与源清单不符".into());
            }
        }
        groups.push(g);
    }
    if !pending.is_empty() {
        return Err("存在未分组文件".into());
    }
    design::check_roles(&groups)?;
    Ok(groups)
}

// 对任何预留组，报告与已接触组的潜在联系。没有发现冲突也不授予盲测资格。
fn overlaps(groups: &[Group]) -> BTreeSet<(&str, &str)> {
    let mut out = BTreeSet::new();
    for sealed in groups.iter().filter(|g| g.role == Role::Reserved) {
        for known in groups.iter().filter(|g| g.role != Role::Reserved) {
            if known.source == sealed.source || known.family == sealed.family {
                out.insert((sealed.id.as_str(), known.id.as_str()));
            }
        }
    }
    out
}

fn verify_file(root: &Path, e: &Entry<'_>) -> Checked<()> {
    if e.role == Role::Reserved {
        return Err("禁止验证进程打开预留标签".into());
    }
    let mut file = checked_open(root, e.path)?;
    verify_content(&mut file, e)
}

fn checked_open(root: &Path, relative: &str) -> Checked<fs::File> {
    let mut path = root.to_owned();
    for part in relative.split('/') {
        path.push(part);
        let metadata = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if metadata.file_attributes() & 0x400 != 0 {
                return Err("拒绝重解析点".into());
            }
        }
        if metadata.file_type().is_symlink() {
            return Err("拒绝符号链接".into());
        }
    }
    fs::File::open(path).map_err(|err| err.to_string())
}

fn verify_content(file: &mut fs::File, e: &Entry<'_>) -> Checked<()> {
    let mut h = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    let mut n = 0_u64;
    loop {
        let size = file.read(&mut buffer).map_err(|err| err.to_string())?;
        if size == 0 {
            break;
        }
        h.update(&buffer[..size]);
        n += size as u64;
        if n > e.bytes {
            return Err("超过已登记文件长度".into());
        }
    }
    if n != e.bytes || format!("{:x}", h.finalize()) != e.hash {
        return Err(format!("{} 文件长度或摘要异常", e.path));
    }
    Ok(())
}

fn audit(root: &Path, local: bool) -> Checked<String> {
    let tables = pinned(root)?;
    let entries = parse(&tables)?;
    let groups = verify_groups(&entries, &tables[3])?;
    let mut totals: BTreeMap<Role, (usize, u64)> = BTreeMap::new();
    let mut verified = 0;
    for e in &entries {
        let (count, bytes) = totals.entry(e.role).or_default();
        *count += 1;
        *bytes += e.bytes;
        if local && e.role != Role::Reserved {
            verify_file(root, e)?;
            verified += 1;
            eprintln!("已复核 {verified} 份非预留材料");
        }
    }
    let mut msg = format!(
        "{} 个文件或区段，{} 个分组。本地复核 {verified} 份。预留标签未打开，正式盲测准入 0。\n",
        entries.len(),
        groups.len()
    );
    for (role, (count, bytes)) in totals {
        msg.push_str(&format!("{role:?} {count} {bytes} B\n"));
    }
    for (sealed, known) in overlaps(&groups) {
        msg.push_str(&format!("待排查同源或同族 {sealed} / {known}\n"));
    }
    msg.push_str("D17 二维薄层，不能与 D16 三维方腔作同题比较。D05 同源旋转档不支持跨形状族。\n");
    Ok(msg)
}

fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let (local, design) = match (args.next().as_deref().and_then(|s| s.to_str()), args.next()) {
        (Some("--check"), None) => (false, false),
        (Some("--case-design"), None) => (false, true),
        (Some("--local"), None) => (true, false),
        _ => return Err("用法：split-audit --check、--case-design 或 --local".into()),
    };
    let root = Path::new(".");
    let mut report = audit(root, local)?;
    if design {
        report.push_str(&design::check_inputs(root)?);
    }
    print!("{report}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> [String; 4] {
        pinned(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
    }
    #[test]
    fn coupled_thin_domain_matches_square_cavity_only() {
        let t = tables();
        let files = parse(&t).unwrap();
        assert_eq!(files.len(), 57);
        let g = verify_groups(&files, &t[3]).unwrap();
        assert_eq!(g.len(), 18);
        assert_eq!(
            overlaps(&g),
            BTreeSet::from([("cavity-coupled", "asimov"), ("rotation-2d", "circle-2d")])
        );
        let reserved: Vec<_> = files.iter().filter(|e| e.role == Role::Reserved).collect();
        assert_eq!(reserved.len(), 2);
        for e in reserved {
            assert!(
                verify_file(Path::new("missing"), e)
                    .unwrap_err()
                    .contains("禁止")
            );
        }
    }
    #[test]
    fn reject_unknown_duplicate_or_missing_assets_and_relabelling() {
        let t = tables();
        let files = parse(&t).unwrap();
        let mut lines = t[3].lines();
        let first = lines.next().unwrap();
        assert!(verify_groups(&files, &lines.collect::<Vec<_>>().join("\n")).is_err());
        assert!(
            verify_groups(
                &files,
                &format!("{}{}", t[3], first.replace("aneumo-1-3", "other"))
            )
            .is_err()
        );
        for invalid in [
            t[3].replace("cavity-xpinn", "other-xpinn"),
            t[3].replace(
                "\"cavity-xpinn\",\"family\":\"cube-cavity\"",
                "\"cavity-xpinn\",\"family\":\"square-ldc\"",
            ),
            t[3].replacen("reserved", "discovery", 1),
            t[3].replacen("discovery", "reserved", 1),
            t[3].replacen("specialist", "blind", 1),
            t[3].replace(files[0].hash, files[1].hash),
            t[3].replace(files[0].hash, &"0".repeat(64)),
            t[3].replacen("D02", "D01", 1),
            t[3].replacen("square-ldc", "cube-cavity", 1),
            t[3].replacen("ms-cofd-2dsl", "circle-rotation", 1),
        ] {
            assert!(verify_groups(&files, &invalid).is_err());
        }
    }
    #[test]
    fn reject_aliases_and_escape_from_sealed_directory() {
        for change in [
            "datasets/visible/",
            "datasets/../",
            "datasets/sealed/../",
            "datasets\\sealed\\",
        ] {
            let mut t = tables();
            t[2] = t[2].replace("datasets/sealed/", change);
            assert!(parse(&t).is_err());
        }
        let mut t = tables();
        let row = t[0].lines().nth(1).unwrap().to_owned();
        t[0].push_str(&row);
        assert!(parse(&t).is_err());
    }
    #[test]
    fn digest_and_length_must_both_match() {
        let dir = std::env::temp_dir().join(format!("fluid-split-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("sample");
        fs::write(&path, b"abc").unwrap();
        let mut e = Entry {
            source: "D01",
            role: Role::Discovery,
            path: "sample",
            hash: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            bytes: 3,
        };
        verify_file(&dir, &e).unwrap();
        e.bytes = 4;
        assert!(verify_file(&dir, &e).is_err());
        e.bytes = 3;
        fs::write(&path, b"abd").unwrap();
        assert!(verify_file(&dir, &e).is_err());
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
