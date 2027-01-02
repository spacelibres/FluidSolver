use std::{fs, process::Command};

fn invoke(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_hl-review"))
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn real_registry_tracks_failures_and_does_not_offer_obsolete_rules() {
    let check = invoke(&["--check"]);
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    let out = invoke(&["D01"]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("HL-002") && text.contains("HL-004"));
    assert!(!text.contains("直接套用当前 VTK"));
    assert!(!text.contains("HL-006"));
    assert!(text.contains("HL-030") && !text.contains("HL-029"));
    assert!(text.contains("3193") && text.contains("P2-D01-017"));
    assert!(text.contains("978") && text.contains("P2-D01-019"));
    assert!(text.contains("待查") && text.contains("P2-D01-004"));
    assert!(!invoke(&["all"]).status.success());
    assert!(!invoke(&["D01", "extra"]).status.success());
}

#[test]
fn unknown_scope_never_falls_back_to_another_source() {
    let out = invoke(&["D99"]);
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
}

#[test]
fn refuses_blind_evidence_before_emitting_any_recommendation() {
    let dir = std::env::temp_dir().join(format!(
        "fluid-hl-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    fs::create_dir(dir.join("research")).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research");
    fs::copy(
        root.join("HEURISTICS.jsonl"),
        dir.join("research/HEURISTICS.jsonl"),
    )
    .unwrap();
    let lines = fs::read_to_string(root.join("EXPERIMENTS.jsonl")).unwrap();
    fs::write(
        dir.join("research/EXPERIMENTS.jsonl"),
        lines.replace("\"split\":\"discovery\"", "\"split\":\"blind\""),
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_hl-review"))
        .arg("D01")
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("发现集"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn d02_retains_momentum_counterexample_and_revises_axis_rule() {
    let out = invoke(&["D02"]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(!text.contains("HL-037") && text.contains("P2-D02-047") && text.contains("2816"));
    assert!(text.contains("HL-038") && text.contains("HL-027") && !text.contains("HL-025"));
    assert!(!text.contains("HL-036") && text.contains("P2-D02-045") && text.contains("2097152"));
    assert!(!text.contains("HL-035") && text.contains("P2-D02-043") && text.contains("144080"));
    assert!(!text.contains("HL-031") && text.contains("P2-D02-041") && text.contains("16384"));
    assert!(!text.contains("HL-028") && text.contains("295170") && text.contains("P2-D02-033"));
    assert!(!text.contains("HL-022") && text.contains("117800") && text.contains("P2-D02-029"));
    assert!(text.contains("309136") && text.contains("P2-D02-015"));
    assert!(!text.contains("HL-023") && !text.contains("HL-024"));
    assert!(text.contains("P2-D02-027") && text.contains("正负正"));
    assert!(text.contains("P2-D02-024") && text.contains("2CG"));
    assert!(text.contains("P2-D02-020") && text.contains("84992"));
    assert!(text.contains("P2-D02-017") && text.contains("76232"));
    assert!(text.contains("HL-034") && !text.contains("HL-006") && !text.contains("HL-032"));
    assert!(!text.contains("HL-033") && text.contains("6216") && text.contains("P2-D02-039"));
    assert!(text.contains("8720") && text.contains("P2-D02-037"));
    assert!(text.contains("P2-D02-035") && text.contains("24416"));
    assert!(!text.contains("HL-012") && !text.contains("HL-007"));
}

#[test]
fn d16_native_recalculation_does_not_certify_upstream_convergence() {
    let out = invoke(&["D16"]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        text.contains("HL-043 · 待查")
            && !text.contains("HL-042")
            && !text.contains("HL-041")
            && !text.contains("HL-040")
            && !text.contains("HL-039")
            && !text.contains("HL-009")
    );
    assert!(text.contains("P2-D16-037") && text.contains("P2-D16-038"));
    assert!(text.contains("速度 13 组") && text.contains("压力 26 组"));
    assert!(text.contains("P2-D16-035") && text.contains("P2-D16-036"));
    assert!(text.contains("1.233") && text.contains("1.862") && text.contains("43.89%"));
    assert!(!text.contains("P2-D16-033") && !text.contains("P2-D16-034"));
    assert!(text.contains("P2-D16-032") && text.contains("0.977529") && text.contains("1.050645"));
    assert!(text.contains("P2-D16-024") && text.contains("1.933e-7") && text.contains("506"));
    assert!(text.contains("P2-D16-020") && text.contains("1.835e-6"));
    assert!(text.contains("待查"));
}

#[test]
fn public_lineage_traces_calibration_without_opening_labels() {
    let out = invoke(&["--lineage"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8(out.stdout).unwrap();
    assert!(s.contains("直接实验 89") && s.contains("混合证据 18") && s.contains("校准父项 13"));
    assert!(
        s.contains("父子关联 43")
            && s.contains("HL-039、HL-040、HL-041、HL-042、HL-043")
            && !s.contains("复核")
    );
}
