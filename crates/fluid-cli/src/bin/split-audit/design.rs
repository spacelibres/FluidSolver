//! 对公开的算例说明、宏定义和网格设置做受限格式核对。只读固定文件。
use super::{Checked, Group, Role, checked_open};
use sha2::{Digest, Sha256};
use std::{io::Read, path::Path};

const INPUTS: [(&str, usize, &str); 3] = [
    (
        "tutorial.md",
        10989,
        "27f40c0457f480d4eb2004019b9e20aaeb187d91c7218f7e28fd8ed893f5f6c2",
    ),
    (
        "definitions.h",
        21948,
        "0545df6c8680ebca52567c5a5c3ca1c669a542fb5b7c4d7187a0b6f1cc4602ed",
    ),
    (
        "setup.xml",
        8243,
        "ccf25f8b751c2af9f6b05d56ad777aef4533ebbf88117ec05be07b506c9b3f14",
    ),
];

pub(super) fn check_roles(groups: &[Group]) -> Checked<()> {
    // 清单更新时，预留角色和与之对照的已见几何族都必须显式复审。
    for (source, id, role, family) in [
        ("D05", "circle-2d", Role::Specialist, "ms-cofd-2dsl"),
        ("D05", "rotation-2d", Role::Reserved, "ms-cofd-2dsl"),
        ("D16", "cavity-li", Role::Discovery, "cube-cavity"),
        ("D17", "cavity-coupled", Role::Reserved, "square-ldc"),
        ("D21", "asimov", Role::Calibration, "square-ldc"),
        ("D26", "cavity-xpinn", Role::Calibration, "cube-cavity"),
    ] {
        if !groups
            .iter()
            .any(|g| g.source == source && g.id == id && g.family == family && g.role == role)
        {
            return Err(format!("需复审物理维数、来源和分组 {id}"));
        }
    }
    if groups.iter().filter(|g| g.role == Role::Reserved).count() != 2 {
        return Err("预留组数量变化，需复审".into());
    }
    Ok(())
}

fn load(root: &Path, (name, n, hash): (&str, usize, &str)) -> Checked<String> {
    let mut bytes = Vec::new();
    checked_open(root, &format!("tmp/p2/eligibility/{name}"))?
        .take(n as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() != n || format!("{:x}", Sha256::digest(&bytes)) != hash {
        return Err(format!("公开配置摘要不符 {name}"));
    }
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

fn check_case(tutorial: &str, header: &str, setup: &str) -> Checked<String> {
    if !tutorial.contains("2-dimensional lid-driven cavity")
        || !tutorial.contains("zenodo.org/record/7232085")
    {
        return Err("教程未绑定二维算例和记录".into());
    }
    // 只核对已锁定版本中的配置段。后续条件分支为二维模式另设宏，不能用末次定义覆盖这里。
    let (config, _) = header
        .split_once("// Set dependent options")
        .ok_or("LUMA 配置段缺失")?;
    for (key, expected) in [("L_DIMS", "3"), ("L_RESOLUTION", "200"), ("L_BZ", "0.025")] {
        let mut defs = config.lines().filter_map(|line| {
            let mut words = line.split("//").next()?.split_whitespace();
            if words.next() != Some("#define") || words.next() != Some(key) {
                return None;
            }
            Some(words.collect::<Vec<_>>())
        });
        if defs.next() != Some(vec![expected]) || defs.next().is_some() {
            return Err(format!("LUMA {key} 缺失、重复或值不符"));
        }
    }
    let doc = roxmltree::Document::parse(setup).map_err(|e| e.to_string())?;
    let mut axes = doc.descendants().filter(|n| {
        n.has_tag_name("z_direction")
            && n.parent().is_some_and(|p| p.has_tag_name("mesh_cartesian"))
    });
    let axis = axes.next().ok_or("缺少 z 网格")?;
    if axes.next().is_some()
        || axis.attribute("ncells") != Some("5")
        || axis.attribute("min") != Some("0.0")
        || axis.attribute("max") != Some("0.025")
    {
        return Err("Code_Saturne 跨度或层数不符".into());
    }
    for side in ["Z0", "Z1"] {
        let mut ends = doc.descendants().filter(|n| {
            n.has_tag_name("boundary")
                && n.text() == Some(side)
                && n.parent()
                    .is_some_and(|p| p.has_tag_name("boundary_conditions"))
        });
        if ends.next().and_then(|e| e.attribute("nature")) != Some("symmetry")
            || ends.next().is_some()
        {
            return Err(format!("{side} 边界缺失、重复或非对称"));
        }
    }
    Ok("D17 公开配置 3 份。模型二维，LUMA 三维格子，Code_Saturne 跨度 0.025，5 层，Z0 和 Z1 为对称面。未核对预留档。\n".into())
}

pub(super) fn check_inputs(root: &Path) -> Checked<String> {
    let [a, b, c] = INPUTS.map(|spec| load(root, spec));
    check_case(&a?, &b?, &c?)
}

#[cfg(test)]
mod tests {
    use super::*;
    const EXAMPLE: &str = "2-dimensional lid-driven cavity zenodo.org/record/7232085";
    const CONFIG: &str = "#define L_DIMS 3\n#define L_BZ 0.025\n#define L_RESOLUTION 200\n// Set dependent options\n#define L_BZ 0";
    const XML: &str = r#"<case><mesh_cartesian><z_direction min="0.0" max="0.025" ncells="5"/></mesh_cartesian><boundary_conditions><boundary nature="symmetry">Z0</boundary><boundary nature="symmetry">Z1</boundary></boundary_conditions></case>"#;
    #[test]
    fn mesh_dimension_alone_does_not_establish_physics() {
        assert!(check_case(EXAMPLE, CONFIG, XML).is_ok());
        for xml in [
            XML.replace("symmetry", "wall"),
            XML.replace("0.025", "1.0"),
            XML.replace("Z1", "Z0"),
            XML.replace("ncells=\"5\"", "ncells=\"200\""),
        ] {
            assert!(check_case(EXAMPLE, CONFIG, &xml).is_err());
        }
        assert!(check_case(&EXAMPLE.replace("2-", "3-"), CONFIG, XML).is_err());
        assert!(check_case(EXAMPLE, &CONFIG.replace("200", "100"), XML).is_err());
        assert!(check_case(EXAMPLE, &format!("#define L_BZ 0.025\n{CONFIG}"), XML).is_err());
    }
}
