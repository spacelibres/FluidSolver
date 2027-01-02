//! Only the force query and the two stored input fields determine whether to search.
use super::{Memory, State, Vector, consensus};
use std::{
    io::Write,
    process::{Command, Stdio},
};

pub(super) fn accepts(mode: &str) -> bool {
    matches!(mode, "route" | "retry" | "limited")
}

fn extrema(v: &[Vector]) -> [f64; 2] {
    v.iter()
        .flatten()
        .fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], &x| {
            [lo.min(x), hi.max(x)]
        })
}

fn possible(input: &[Vector], bank: &[Memory]) -> bool {
    let [lo, hi] = extrema(input);
    bank.iter().any(|s| {
        let [a, b] = extrema(&s.force);
        (a - lo).abs() < 0.05 && (b - hi).abs() < 0.05
    })
}

fn direct(raw: &str) -> ! {
    let path = std::env::current_exe().unwrap().with_file_name("mixed.exe");
    let mut child = Command::new(path)
        .arg("select")
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(raw.as_bytes())
        .unwrap();
    let status = child.wait().unwrap();
    std::process::exit(status.code().expect("direct process stopped"))
}

fn retry(mode: &str, reason: &str) -> bool {
    match reason {
        "unseen" => true,
        "weak" | "curl" | "winding" | "shape" | "path" | "ambiguous" | "disagreement" => {
            mode != "limited"
        }
        _ => false,
    }
}

pub(super) fn predict(
    n: usize,
    bank: &[Memory],
    f: &[Vector],
    raw: &str,
    mode: &str,
) -> Result<Vec<State>, &'static str> {
    if mode == "route" && !possible(f, bank) {
        eprintln!("branch,direct,extrema");
        direct(raw);
    }
    match consensus::predict(n, bank, f, "consensus") {
        Ok(field) => {
            eprintln!("branch,memory,matched");
            Ok(field)
        }
        Err(reason) if retry(mode, reason) => {
            eprintln!("branch,direct,{reason}");
            direct(raw)
        }
        Err(reason) => {
            eprintln!("branch,refused,{reason}");
            Err(reason)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extrema_must_leave_room_for_a_strict_match() {
        let bank = [Memory {
            field: vec![],
            force: vec![[-1., 0., 0.]],
        }];
        assert!(possible(&[[0., 0.049, -1.]], &bank));
        assert!(!possible(&[[0., 0.05, -1.]], &bank));
        assert!(!possible(&[[-1.07, 0., 0.]], &bank));
    }
    #[test]
    fn never_hide_a_range_or_system_failure() {
        for mode in ["route", "retry", "limited"] {
            assert!(retry(mode, "unseen"));
            assert_eq!(retry(mode, "curl"), mode != "limited");
            assert!(!retry(mode, "range"));
            assert!(!retry(mode, "io"));
        }
    }
}
