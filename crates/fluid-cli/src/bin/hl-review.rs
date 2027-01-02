//! 从已审定的反馈重建当前可用规则。只读科研台账，不加载数据或候选模型。
#[path = "hl-review/lineage.rs"]
mod lineage;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};

#[derive(Deserialize)]
struct Experiment {
    id: String,
    source: serde_json::Value,
    split: String,
    exit: i32,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Decision {
    Local,
    Reject,
    Open,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    id: String,
    scope: String,
    topic: String,
    parent: Option<String>,
    decision: Decision,
    runs: Vec<String>,
    trigger: String,
    action: String,
    alternative: String,
    falsifier: String,
    observation: String,
    next_test: String,
}

fn parse<T: serde::de::DeserializeOwned>(text: &str, file: &str) -> Result<Vec<T>, String> {
    text.lines()
        .enumerate()
        .map(|(i, line)| {
            serde_json::from_str(line).map_err(|e| format!("{file} 第 {} 行 {e}", i + 1))
        })
        .collect()
}

struct Ledger {
    entries: Vec<Rule>,
    current: BTreeMap<(String, String), usize>,
}

fn canonical_id(value: &str, prefix: &str, digits: usize) -> bool {
    value
        .strip_prefix(prefix)
        .is_some_and(|s| s.len() == digits && s.bytes().all(|b| b.is_ascii_digit()))
}

impl Ledger {
    fn replay(experiments: &str, history: &str) -> Result<Self, String> {
        let mut by_id = BTreeMap::new();
        for (position, e) in parse::<Experiment>(experiments, "EXPERIMENTS")?
            .into_iter()
            .enumerate()
        {
            if e.id.trim().is_empty() || by_id.insert(e.id.clone(), (position, e)).is_some() {
                return Err("实验编号为空或重复".into());
            }
        }
        let entries = parse::<Rule>(history, "HEURISTICS")?;
        let mut current: BTreeMap<(String, String), usize> = BTreeMap::new();
        let mut ids = BTreeSet::new();
        if entries.is_empty() {
            return Err("规则记录为空".into());
        }
        for (i, r) in entries.iter().enumerate() {
            let id = &r.id;
            if !canonical_id(id, "HL-", 3)
                || !ids.insert(id)
                || !canonical_id(&r.scope, "D", 2)
                || r.topic.is_empty()
                || !r.topic.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
            {
                return Err(format!("{id} 编号或范围错误"));
            }
            for field in [
                &r.trigger,
                &r.action,
                &r.alternative,
                &r.falsifier,
                &r.observation,
                &r.next_test,
            ] {
                if field.trim().is_empty() || field.chars().any(char::is_control) {
                    return Err(format!("{id} 规则字段为空或含控制字符"));
                }
            }
            let key = (r.scope.clone(), r.topic.clone());
            let previous = current.get(&key).map(|&p| &entries[p]);
            if previous.map(|p| &p.id) != r.parent.as_ref() {
                return Err(format!("{id} 必须引用同一来源和问题的上一条记录"));
            }
            if r.runs.is_empty() {
                return Err(format!("{id} 缺少实验依据"));
            }
            let mut seen = BTreeSet::new();
            let mut newest = 0;
            let mut success = false;
            for evidence in &r.runs {
                let (position, e) = by_id
                    .get(evidence)
                    .ok_or_else(|| format!("{id} 未知实验 {evidence}"))?;
                if !seen.insert(evidence) {
                    return Err(format!("{id} 重复引用 {evidence}"));
                }
                if e.split != "discovery" || e.source.as_str() != Some(r.scope.as_str()) {
                    return Err(format!("{id} 仅可引用本范围的发现集实验 {evidence}"));
                }
                newest = newest.max(*position);
                success |= e.exit == 0;
            }
            if r.decision == Decision::Local && !success {
                return Err(format!("{id} 无成功运行，不能列为可用规则"));
            }
            if let Some(p) = previous {
                let last = p.runs.iter().map(|k| by_id[k].0).max().unwrap();
                if newest <= last {
                    return Err(format!("{id} 没有追加新的实验证据"));
                }
                if r.decision == Decision::Local
                    && !r
                        .runs
                        .iter()
                        .any(|k| by_id[k].0 > last && by_id[k].1.exit == 0)
                {
                    return Err(format!("{id} 修订后须有新成功运行"));
                }
            }
            current.insert(key, i);
        }
        Ok(Self { entries, current })
    }

    fn report(&self, query: &str) -> Result<String, String> {
        use std::fmt::Write;
        let heads = self.current.values().map(|&i| &self.entries[i]);
        if query == "--check" {
            let count = |d| heads.clone().filter(|r| r.decision == d).count();
            return Ok(format!(
                "共 {} 条记录，{} 条已被修订。当前限定使用 {}，待查 {}，停用 {}。\n",
                self.entries.len(),
                self.entries.len() - self.current.len(),
                count(Decision::Local),
                count(Decision::Open),
                count(Decision::Reject)
            ));
        }
        let mut text = String::new();
        for r in heads.filter(|r| r.scope == query) {
            let label = match r.decision {
                Decision::Local => "限定使用",
                Decision::Open => "待查",
                Decision::Reject => "停用",
            };
            writeln!(
                text,
                "[{} · {}] {}（{}）",
                r.id,
                label,
                r.trigger,
                r.runs.join("、")
            )
            .unwrap();
            if r.decision == Decision::Local {
                writeln!(text, "  方法  {}", r.action).unwrap();
            }
            writeln!(
                text,
                "  观察  {}\n  竞争解释  {}\n  反证或解除条件  {}\n  下一项检验  {}",
                r.observation, r.alternative, r.falsifier, r.next_test
            )
            .unwrap();
        }
        if text.is_empty() {
            return Err("无本范围的记录，不跨来源套用经验".into());
        }
        Ok(text)
    }
}

fn run() -> Result<String, String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [query] = args.as_slice() else {
        return Err("用法：hl-review --check、--lineage、--lineage-local 或 D01".into());
    };
    let load = |file| fs::read_to_string(file).map_err(|e| format!("{file} {e}"));
    let experiments = load("research/EXPERIMENTS.jsonl")?;
    let ledger = Ledger::replay(&experiments, &load("research/HEURISTICS.jsonl")?)?;
    let audit = lineage::check(&ledger, &experiments, query == "--lineage-local")?;
    match query.as_str() {
        "--lineage" | "--lineage-local" => Ok(audit),
        _ => ledger.report(query),
    }
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(report) => {
            print!("{report}");
            std::process::ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn experiment(id: &str, exit: i32) -> String {
        json!({"id":id,"exit":exit,"source":"D01","split":"discovery"}).to_string()
    }
    fn event(id: &str, parent: Option<&str>, d: &str, run: &str) -> String {
        json!({"id":id,"parent":parent,"scope":"D01","topic":"face","decision":d,
            "runs":[run],"trigger":"全域","action":"待复用办法","alternative":"局部缺陷",
            "falsifier":"共享面同向","observation":"已检查","next_test":"核对坐标"})
        .to_string()
    }
    #[test]
    fn counterexample_withdraws_action_and_old_evidence_cannot_revive_it() {
        let log = format!("{}\n{}", experiment("a", 0), experiment("b", 1));
        let first = event("HL-001", None, "local", "a");
        let plan = Ledger::replay(&log, &first).unwrap();
        assert!(plan.report("D01").unwrap().contains("待复用办法"));
        let history = format!(
            "{first}\n{}",
            event("HL-002", Some("HL-001"), "reject", "b")
        );
        let updated = Ledger::replay(&log, &history)
            .unwrap()
            .report("D01")
            .unwrap();
        assert!(updated.contains("停用") && !updated.contains("待复用办法"));
        let stale = event("HL-003", Some("HL-002"), "local", "a");
        assert!(Ledger::replay(&log, &format!("{history}\n{stale}")).is_err());
    }

    #[test]
    fn rejects_cross_scope_duplicate_unknown_and_failed_support() {
        let event = event("HL-001", None, "local", "a");
        let ok = experiment("a", 0);
        for runs in [
            experiment("x", 0),
            experiment("a", 1),
            ok.replace("D01", "D02"),
            format!("{ok}\n{ok}"),
        ] {
            assert!(Ledger::replay(&runs, &event).is_err());
        }
        assert!(Ledger::replay(&ok, &format!("{event}\n{event}")).is_err());
        assert!(Ledger::replay(&ok, &event.replace("已检查", "")).is_err());
    }

    #[test]
    fn rejects_missing_parent_and_unreviewed_branch() {
        let runs = format!("{}\n{}", experiment("a", 0), experiment("b", 0));
        let first = event("HL-001", None, "local", "a");
        let second = event("HL-002", Some("HL-001"), "open", "b");
        assert!(Ledger::replay(&runs, &second).is_err());
        let history = format!("{first}\n{second}");
        let open = Ledger::replay(&runs, &history)
            .unwrap()
            .report("D01")
            .unwrap();
        assert!(open.contains("待查") && !open.contains("待复用办法"));
        let fork = event("HL-003", Some("HL-001"), "local", "b");
        assert!(Ledger::replay(&runs, &format!("{history}\n{fork}")).is_err());
    }
}
