//! Only public records and explicitly audited OpenFOAM calibration inputs are in scope.
use super::{BTreeMap, BTreeSet, Decision, Deserialize, Ledger, fs};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{io::Read, path::PathBuf};

type Check<T> = Result<T, String>;
const REVIEW: &str = "1ce8d0fa5461fc798a2b378f5c8b9a723509cef355ae3c35d6942635541b9dce";
const SPLIT: &str = "8ec1b90ce3d1371b5920f76542900ec618e6d47fcafcf5f51b5c850c6e138f13";
const FOAM: &str = "OpenFOAM-v2412";
fn pinned(name: &str, sha: &str) -> Check<String> {
    let raw = fs::read_to_string(format!("research/manifests/{name}"))
        .map_err(|e| format!("{name} {e}"))?
        .replace("\r\n", "\n");
    if format!("{:x}", Sha256::digest(raw.as_bytes())) != sha {
        return Err(format!("{name} 摘要已变"));
    }
    Ok(raw)
}
#[derive(Deserialize, Clone)]
struct Origin {
    source: String,
    role: String,
}
#[derive(Deserialize)]
struct Group {
    #[serde(flatten)]
    origin: Origin,
    files: Vec<String>,
}
type Index = BTreeMap<String, Origin>;
fn sources(data: &str) -> Check<Index> {
    let mut index = BTreeMap::new();
    for g in super::parse::<Group>(data, "SPLITS")? {
        for key in g.files {
            if index.insert(key, g.origin.clone()).is_some() {
                return Err("重复文件摘要".into());
            }
        }
    }
    Ok(index)
}

fn raw(index: &Index, source: &str, hash: &str) -> Check<()> {
    if index
        .get(hash)
        .is_some_and(|g| g.role == "discovery" && g.source == source)
    {
        Ok(())
    } else {
        Err("输入不是同来源发现集原件".into())
    }
}

#[derive(Deserialize)]
struct Record {
    id: String,
    source: Value,
    split: String,
    exit: i32,
    #[serde(default)]
    input_sha256: Value,
    parent: Option<String>,
    simulation: Option<Value>,
}
impl Record {
    fn parents(&self) -> Check<Vec<&str>> {
        let mut v = Vec::new();
        if let Some(id) = &self.parent {
            v.push(id.as_str());
        }
        match &self.simulation {
            None => (),
            Some(Value::String(id)) => v.push(id),
            Some(Value::Array(ids)) if !ids.is_empty() => {
                for key in ids {
                    v.push(key.as_str().ok_or("父项格式错误")?);
                }
            }
            _ => return Err("父项格式错误".into()),
        }
        if v.iter().collect::<BTreeSet<_>>().len() != v.len() {
            return Err("重复父项".into());
        }
        Ok(v)
    }
}
struct Evidence {
    scope: String,
    parents: Vec<String>,
    hash: String,
}
fn reviewed(csv: &str) -> Check<BTreeMap<&str, Evidence>> {
    let mut lines = csv.lines();
    if lines.next() != Some("id,scope,parents,record_sha256") {
        return Err("审查表头错误".into());
    }
    let mut out = BTreeMap::new();
    for line in lines {
        let cells: Vec<_> = line.split(',').collect();
        let [id, scope, parents, sha] = cells.as_slice() else {
            return Err("审查列数错误".into());
        };
        let parents = if parents.is_empty() {
            vec![]
        } else {
            parents.split('+').map(str::to_owned).collect()
        };
        if out
            .insert(
                *id,
                Evidence {
                    scope: scope.to_string(),
                    parents,
                    hash: sha.to_string(),
                },
            )
            .is_some()
        {
            return Err("重复审查号".into());
        }
    }
    Ok(out)
}

type Files = BTreeMap<String, String>;
fn add_file(files: &mut Files, path: String, hash: &str) -> Check<()> {
    let mut parts = path.split('/');
    if !parts
        .next()
        .is_some_and(|id| super::canonical_id(id, "P2-FOAM-", 3))
        || path.contains(['\\', ':'])
        || parts.any(|s| s.is_empty() || s.ends_with(['.', ' ']))
        || hash.len() != 64
        || !hash.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("校准路径或摘要格式错误".into());
    }
    if files
        .insert(path, hash.into())
        .is_some_and(|old| old != hash)
    {
        return Err("同路径内容冲突".into());
    }
    Ok(())
}
fn inputs(r: &Record, parents: &[&str], index: &Index, files: &mut Files) -> Check<()> {
    let scope = r.source.as_str().ok_or("来源格式不符")?;
    if scope != FOAM && parents.is_empty() {
        return match &r.input_sha256 {
            Value::String(h) => raw(index, scope, h),
            Value::Array(v) if !v.is_empty() => v
                .iter()
                .try_for_each(|h| raw(index, scope, h.as_str().ok_or("摘要格式错误")?)),
            _ => Err("直接输入未登记".into()),
        };
    }
    let fields = r
        .input_sha256
        .as_object()
        .filter(|m| !m.is_empty())
        .ok_or("缺少校准清单")?;
    if scope != FOAM {
        if scope != "D16" || fields.len() < 2 {
            return Err("未评审的混合证据".into());
        }
        raw(
            index,
            scope,
            fields
                .get(scope)
                .and_then(Value::as_str)
                .ok_or("缺少 D16")?,
        )?;
    }
    let mut touched = BTreeSet::new();
    for (k, v) in fields {
        if scope != FOAM && k == scope {
            continue;
        }
        let h = v.as_str().ok_or("校准摘要格式")?;
        if index.contains_key(h) {
            return Err("校准项引用外部文件".into());
        }
        let path = if scope == FOAM {
            format!("{}/case/{k}", r.id)
        } else if let [id] = parents {
            format!("{id}/{k}")
        } else {
            let (id, _) = k.split_once('/').ok_or("未指定校准父项")?;
            if !parents.contains(&id) {
                return Err("未知校准目录".into());
            }
            touched.insert(id);
            k.clone()
        };
        add_file(files, path, h)?;
    }
    if parents.len() > 1 && parents.len() != touched.len() {
        return Err("有父项未参与".into());
    }
    Ok(())
}
fn local(files: &Files) -> Check<u64> {
    let mut total = 0;
    let mut buf = vec![0; 1 << 20];
    for (key, hash) in files {
        let mut path = PathBuf::new();
        for part in std::iter::once("results").chain(key.split('/')) {
            path.push(part);
            let md = path.symlink_metadata().map_err(|_| format!("缺少 {key}"))?;
            if md.is_symlink() {
                return Err("拒绝目录或文件链接".into());
            }
            #[cfg(windows)]
            if std::os::windows::fs::MetadataExt::file_attributes(&md) & 0x400 != 0 {
                return Err("拒绝重解析点".into());
            }
        }
        let mut f = fs::File::open(path).map_err(|_| format!("无法打开 {key}"))?;
        let mut digest = Sha256::new();
        loop {
            let n = f.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            total += n as u64;
            digest.update(&buf[..n]);
        }
        if format!("{:x}", digest.finalize()) != *hash {
            return Err(format!("{key} 校准文件摘要不符"));
        }
    }
    Ok(total)
}
fn trace(ledger: &Ledger, log: &str, csv: &str, split: &str, verify_local: bool) -> Check<String> {
    let index = sources(split)?;
    let mut approved = reviewed(csv)?;
    let direct: BTreeSet<_> = ledger
        .entries
        .iter()
        .flat_map(|e| e.runs.iter().map(String::as_str))
        .collect();
    let mut seen = BTreeSet::new();
    let mut parents_used = BTreeSet::new();
    let mut mixed = BTreeSet::new();
    let mut files = Files::new();
    let mut edges = 0;
    for line in log.lines() {
        let r: Record = serde_json::from_str(line).map_err(|e| e.to_string())?;
        let Some(item) = approved.remove(r.id.as_str()) else {
            if direct.contains(r.id.as_str()) {
                return Err(format!("{} 缺少来源审查", r.id));
            }
            continue;
        };
        let parents = r.parents()?;
        if r.source.as_str() != Some(&item.scope) || parents != item.parents {
            return Err(format!("{} 来源或父链变化", r.id));
        }
        if item.scope == FOAM {
            if r.split != "calibration" || r.exit != 0 || r.simulation.is_some() {
                return Err("校准父项资格错误".into());
            }
        } else if !direct.contains(r.id.as_str()) || r.split != "discovery" || r.parent.is_some() {
            return Err("发现集用途或直接引用不符".into());
        } else if !parents.is_empty() {
            mixed.insert(r.id.clone());
        }
        for &id in &parents {
            if !seen.contains(id) {
                return Err(format!("{} 缺少在先校准父项 {id}", r.id));
            }
            parents_used.insert(id.to_owned());
            edges += 1;
        }
        inputs(&r, &parents, &index, &mut files).map_err(|e| format!("{} {e}", r.id))?;
        if format!("{:x}", Sha256::digest(line.as_bytes())) != item.hash {
            return Err(format!("{} 实验记录摘要已变", r.id));
        }
        if item.scope == FOAM {
            seen.insert(r.id);
        }
    }
    if !approved.is_empty() || seen != parents_used {
        return Err("审查项缺失或存在未引用父项".into());
    }
    let mut limited = Vec::new();
    for rule in &ledger.entries {
        if rule.runs.iter().any(|id| mixed.contains(id)) {
            if rule.decision == Decision::Local {
                return Err(format!("{} 引用校准场的规则只能待查或停用", rule.id));
            }
            limited.push(rule.id.as_str());
        }
    }
    let mut report = format!(
        "直接实验 {}，其中混合证据 {}，校准父项 {}，父子关联 {}。\n仅诊断的历史规则 {}。\n",
        direct.len(),
        mixed.len(),
        seen.len(),
        edges,
        limited.join("、")
    );
    if verify_local {
        report.push_str(&format!(
            "校准文件 {} 份，复核 {} 字节。\n",
            files.len(),
            local(&files)?
        ));
    }
    Ok(report)
}
pub(super) fn check(ledger: &Ledger, log: &str, verify_local: bool) -> Check<String> {
    trace(
        ledger,
        log,
        &pinned("HL_LINEAGE.csv", REVIEW)?,
        &pinned("SPLITS.jsonl", SPLIT)?,
        verify_local,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    const LOG: &str = include_str!("../../../../../research/EXPERIMENTS.jsonl");
    const HISTORY: &str = include_str!("../../../../../research/HEURISTICS.jsonl");
    const GROUPS: &str = include_str!("../../../../../research/manifests/SPLITS.jsonl");
    const CSV: &str = include_str!("../../../../../research/manifests/HL_LINEAGE.csv");
    fn changed(id: &str, key: &str, value: Value) -> String {
        let target = LOG
            .lines()
            .find(|l| l.contains(&format!(r#""id":"{id}""#)))
            .unwrap();
        let mut row: Value = serde_json::from_str(target).unwrap();
        row[key] = value;
        LOG.replace(target, &row.to_string())
    }
    fn attempt(log: &str) -> Check<String> {
        trace(&Ledger::replay(log, HISTORY)?, log, CSV, GROUPS, false)
    }
    #[test]
    fn grandfather_cannot_supply_blind_or_failed_evidence() {
        for (k, v) in [("split", Value::from("blind")), ("exit", Value::from(1))] {
            let log = changed("P2-FOAM-004", k, v);
            assert!(Ledger::replay(&log, HISTORY).is_ok());
            assert!(attempt(&log).unwrap_err().contains("父项资格"));
        }
    }
    #[test]
    fn unregistered_or_wrong_scope_input_cannot_hide_behind_discovery() {
        let map = sources(GROUPS).unwrap();
        let hash = |role: &str| {
            map.iter()
                .find(|(_, o)| o.role == role && o.source != "D01")
                .unwrap()
                .0
        };
        for h in [
            hash("reserved"),
            hash("specialist"),
            hash("calibration"),
            hash("discovery"),
            &"0".repeat(64),
        ] {
            let log = changed("P2-D01-019", "input_sha256", Value::from(h.clone()));
            assert!(attempt(&log).unwrap_err().contains("发现集原件"));
        }
    }
    #[test]
    fn requires_unmodified_records_and_topological_order() {
        let log = changed("P2-D16-032", "command", Value::from("changed"));
        assert!(attempt(&log).unwrap_err().contains("记录摘要"));
        let mut lines: Vec<_> = LOG.lines().collect();
        let i = lines
            .iter()
            .position(|s| s.contains(r#""id":"P2-FOAM-004""#))
            .unwrap();
        let parent = lines.remove(i);
        assert!(attempt(&lines.join("\n")).unwrap_err().contains("在先"));
        lines.push(parent);
        assert!(attempt(&lines.join("\n")).unwrap_err().contains("在先"));
        let log = changed("P2-FOAM-009", "parent", Value::from("P2-FOAM-009"));
        assert!(attempt(&log).unwrap_err().contains("父链"));
    }
    #[test]
    fn grid_family_requires_each_parent_and_both_restart_origins() {
        for id in [
            "P2-FOAM-001",
            "P2-FOAM-003",
            "P2-FOAM-005",
            "P2-FOAM-006",
            "P2-FOAM-007",
            "P2-FOAM-013",
            "P2-FOAM-014",
            "P2-FOAM-009",
        ] {
            let log = changed(id, "split", Value::from("blind"));
            assert!(attempt(&log).unwrap_err().contains("父项资格"), "{id}");
        }
        let log = changed("P2-D16-035", "simulation", Value::from("P2-FOAM-009"));
        assert!(attempt(&log).unwrap_err().contains("父链"));
    }
    #[test]
    fn mixed_results_never_become_local_rules() {
        let mut ledger = Ledger::replay(LOG, HISTORY).unwrap();
        let r = ledger
            .entries
            .iter_mut()
            .find(|r| r.id == "HL-042")
            .unwrap();
        r.decision = Decision::Local;
        assert!(
            trace(&ledger, LOG, CSV, GROUPS, false)
                .unwrap_err()
                .contains("只能待查")
        );
    }
    #[test]
    fn confines_files_and_rejects_conflicting_digests() {
        let mut files = Files::new();
        for path in [
            "P2-FOAM-004/../private",
            "P2-FOAM-004/x\\a",
            "datasets/sealed/x",
            "P2-FOAM-004//p",
        ] {
            assert!(add_file(&mut files, path.into(), &"a".repeat(64)).is_err());
        }
        let p = "P2-FOAM-004/case/0/p";
        add_file(&mut files, p.into(), &"a".repeat(64)).unwrap();
        assert!(add_file(&mut files, p.into(), &"b".repeat(64)).is_err());
    }
}
