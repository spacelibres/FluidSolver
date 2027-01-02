//! D04 public plotting table. Treat JavaScript as bytes, never as executable input.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, io};

const METHODS: [&str; 6] = ["fem", "flip", "fv", "split", "split2", "split3"];
const HASH: &str = "acfa6e5fd31cab3b260bb58ef09191f6dc285a8658c08409882a343dd808f177";

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Row {
    mesh: String,
    solver: String,
    elem_n: u64,
    edge_n: u64,
    v_n: u64,
    dof: u64,
    h_min: f64,
    h_avg: f64,
    h_max: f64,
    err_l2: f64,
    err_h1_semi: f64,
    err_h1: f64,
    time_solving: f64,
    memory: f64,
}

impl Row {
    fn counts(&self) -> [u64; 3] {
        [self.v_n, self.edge_n, self.elem_n]
    }
    fn lengths(&self) -> [f64; 3] {
        [self.h_min, self.h_avg, self.h_max]
    }
    fn flags(&self) -> [bool; 5] {
        [
            self.counts().contains(&0) || self.dof == 0,
            self.h_min <= 0. || self.h_min > self.h_avg || self.h_avg > self.h_max,
            [self.err_l2, self.err_h1_semi, self.err_h1]
                .into_iter()
                .any(|x| x < 0.),
            self.time_solving <= 0.,
            self.memory <= 0.,
        ]
    }
}
fn parse(src: &str) -> Option<Vec<Row>> {
    let payload = src.strip_prefix("var data_3d = ")?.strip_suffix(';')?;
    let rows: Vec<Row> = serde_json::from_str(payload).ok()?;
    (!rows.is_empty()
        && rows
            .iter()
            .all(|r| !r.mesh.trim().is_empty() && METHODS.contains(&r.solver.as_str())))
    .then_some(rows)
}

type Group<'a> = [Vec<&'a Row>; 6];
fn side(name: &str) -> (&str, usize) {
    name.strip_suffix("_tet").map_or((name, 0), |s| (s, 1))
}
fn audit(rows: &[Row]) -> String {
    let mut groups: BTreeMap<&str, Group<'_>> = BTreeMap::new();
    let mut flags = [0usize; 5];
    let mut bad = 0;
    for row in rows {
        let i = METHODS.iter().position(|m| *m == row.solver).unwrap();
        groups.entry(&row.mesh).or_default()[i].push(row);
        bad += usize::from(row.flags().contains(&true));
        for (total, flag) in flags.iter_mut().zip(row.flags()) {
            *total += usize::from(flag);
        }
    }
    let mut families: BTreeMap<&str, [bool; 2]> = BTreeMap::new();
    let mut coverage = [0usize; 7];
    let mut complete = 0;
    let mut duplicates = 0;
    let mut mixed = [0usize; 3];
    let mut by_method = [[0usize; 9]; 6];
    for (name, set) in &groups {
        let (base, s) = side(name);
        families.entry(base).or_default()[s] = true;
        coverage[set.iter().filter(|v| !v.is_empty()).count()] += 1;
        complete += usize::from(set.iter().all(|v| v.len() == 1));
        let first = set.iter().flatten().next().unwrap();
        let counts = set.iter().flatten().any(|r| r.counts() != first.counts());
        let lengths = set.iter().flatten().any(|r| r.lengths() != first.lengths());
        for (n, varies) in mixed.iter_mut().zip([counts, lengths, counts || lengths]) {
            *n += usize::from(varies);
        }
        for (cells, stats) in set.iter().zip(&mut by_method) {
            duplicates += cells.len().saturating_sub(1);
            stats[0] += cells.len();
            stats[1] += usize::from(cells.is_empty());
            stats[2] += usize::from(cells.len() > 1);
            if let ([a], [b]) = (set[0].as_slice(), cells.as_slice()) {
                stats[3] += 1;
                stats[4] += usize::from(a.elem_n == b.elem_n);
                stats[5] += usize::from(a.elem_n.checked_mul(8) == Some(b.elem_n));
                stats[6] += usize::from(a.counts() == b.counts());
                stats[7] += usize::from(a.lengths() == b.lengths());
                stats[8] += usize::from(a.counts() == b.counts() && a.lengths() == b.lengths());
            }
        }
    }
    let paired = families.values().filter(|v| **v == [true, true]).count();
    let mut out = format!(
        "rows={} names={} complete={} duplicate_extra={}\nfamilies={} paired={} orphan={}\ncoverage={coverage:?} mixed_counts_lengths_either={mixed:?}\nbad_rows={bad} flags_counts_lengths_errors_time_memory={flags:?}\n",
        rows.len(),
        groups.len(),
        complete,
        duplicates,
        families.len(),
        paired,
        families.len() - paired
    );
    out.push_str("method,rows,missing,duplicate_keys,paired_with_fem,same_elements,eightfold_elements,same_counts,same_lengths,same_signature\n");
    for (name, v) in METHODS.iter().zip(by_method) {
        out.push_str(&format!("{name},{}\n", v.map(|n| n.to_string()).join(",")));
    }
    out
}
fn main() -> io::Result<()> {
    let a = fs::read_to_string("tmp/p2/nyu-review/data_3d.js")?;
    let b = fs::read_to_string("tmp/p2/nyu-review/alt3d.js")?;
    if a != b || a.len() != 1_339_997 || format!("{:x}", Sha256::digest(a.as_bytes())) != HASH {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let rows = parse(&a).ok_or(io::ErrorKind::InvalidData)?;
    print!("{}", audit(&rows));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const ONE: &str = r#"var data_3d = [{"mesh":"q","solver":"fem","v_n":8,"edge_n":12,"elem_n":1,"dof":8,"h_min":1,"h_avg":1,"h_max":1,"err_l2":0,"err_h1":0,"err_h1_semi":0,"memory":1,"time_solving":1}];"#;
    #[test]
    fn inert_schema() {
        assert!(parse(&(ONE.to_owned() + "extra")).is_none());
        for value in ["NaN", "1e999", "null", "1,\"extra\":0", "1,\"memory\":2"] {
            assert!(parse(&ONE.replace("\"memory\":1", &format!("\"memory\":{value}"))).is_none());
        }
        assert!(parse(&ONE.replace("fem", "other")).is_none());
        assert_eq!(side("q_tet_suffix"), ("q_tet_suffix", 0));
    }
    #[test]
    fn matches_are_unique_and_order_independent() {
        let mut rows = parse(ONE).unwrap();
        let mut other = rows[0].clone();
        other.solver = "flip".into();
        other.elem_n = 8;
        rows.push(other.clone());
        other.mesh = "q_tet".into();
        rows.push(other);
        let report = audit(&rows);
        assert!(report.contains("families=1 paired=1 orphan=0"));
        assert!(report.contains("flip,2,0,0,1,0,1,0,1,0\n"));
        rows.reverse();
        assert_eq!(report, audit(&rows));
        rows.push(rows[2].clone());
        assert!(audit(&rows).contains("flip,2,0,0,0,0,0,0,0,0\n"));
    }
    #[test]
    fn flags_do_not_discard_rows() {
        let mut r = parse(ONE).unwrap();
        let a = &mut r[0];
        a.dof = 0;
        a.h_min = 2.;
        a.err_h1 = -1.;
        a.memory = 0.;
        a.time_solving = 0.;
        assert_eq!(a.flags(), [true; 5]);
        let report = audit(&r);
        assert!(report.contains("rows=1 names=1") && report.contains("bad_rows=1 "));
    }
}
