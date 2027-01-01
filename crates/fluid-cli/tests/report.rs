use std::{fs, path::Path, process::Command};

#[test]
#[ignore = "需要本地 D16 发现档"]
fn rebuilds_steady_profiles_without_overwriting_results() {
    let root = std::env::temp_dir().join(format!(
        "fluidsolver-d16-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let input = Path::new("datasets/openfoam/23178513/LDC_3D_lid_driven_cavity.h5");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_d16-report"))
            .arg("P2-D16-001")
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let dest = root.join("results/P2-D16-001");
    assert!(!run().status.success());
    assert!(!dest.exists());
    fs::create_dir_all(root.join(input.parent().unwrap())).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(input),
        root.join(input),
    )
    .unwrap();
    let output = run();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let file = |name: &str| fs::read_to_string(dest.join(name)).unwrap();
    let profiles = file("profiles.csv");
    let slice = file("slice.csv");
    assert_eq!(profiles.lines().count(), 1 + 4 * 3 * 48);
    assert_eq!(slice.lines().count(), 1 + 4 * 48 * 48);
    let metrics = file("metrics.csv");
    let mut table = std::collections::BTreeMap::new();
    for row in metrics.lines().skip(1) {
        let mut cols = row.split(',');
        let re = cols.next().unwrap().parse::<u32>().unwrap();
        let key = cols.next().unwrap();
        let value = cols.next().unwrap().parse::<f64>().unwrap();
        assert!(cols.next().is_none() && value.is_finite());
        assert!(table.insert((re, key), value).is_none());
    }
    assert_eq!(table.len(), 4 * 22);
    let full = file("pressure.csv");
    let mut pressure = full.lines().skip(1);
    for re in [100, 400, 1000, 2000] {
        for name in [
            "pressure_mean",
            "pressure_zero_mean",
            "mirror_z_max_abs",
            "mirror_velocity_rms",
            "mirror_pressure_rms",
            "wall_x0_rms",
            "wall_x1_rms",
            "wall_y0_rms",
            "wall_y1_rms",
            "wall_z0_rms",
            "wall_z1_rms",
            "divergence_rms",
            "divergence_inner_rms",
            "divergence_max_abs",
            "flux_sum",
            "profile_u_max_delta",
            "profile_v_max_delta",
            "profile_w_max_delta",
            "slice_u_max_delta",
            "slice_v_max_delta",
            "slice_w_max_delta",
            "slice_p_max_delta",
        ] {
            assert!(table.contains_key(&(re, name)));
        }
        for row in 0..48_usize.pow(3) {
            let mut cells = pressure.next().unwrap().split(',');
            assert_eq!(cells.next().unwrap().parse::<u32>().unwrap(), re);
            assert_eq!(cells.next().unwrap().parse::<usize>().unwrap(), row);
            let p = cells.next().unwrap().parse::<f64>().unwrap();
            let zero = cells.next().unwrap().parse::<f64>().unwrap();
            assert!(cells.next().is_none() && p.is_finite() && zero.is_finite());
            assert_eq!(zero, p - table[&(re, "pressure_mean")]);
        }
    }
    assert_eq!(pressure.next(), None);
    for data in [&profiles, &slice] {
        assert!(!data.contains("NaN"));
        assert!(!data.contains("inf,"));
        for row in data.lines().skip(1) {
            assert!(matches!(
                row.split(',').next(),
                Some("100" | "400" | "1000" | "2000")
            ));
        }
    }
    // 从输出切片沿另一轴重新内插，检查插值方向、分量和行序。
    let rows: Vec<_> = slice
        .lines()
        .skip(1)
        .map(|row| {
            let values: Vec<f64> = row.split(',').map(|v| v.parse().unwrap()).collect();
            assert_eq!(values.len(), 9);
            assert!(values.iter().all(|v| v.is_finite()));
            assert_eq!(values[3], 0.5);
            assert!(
                (values[7] - values[8] - table[&(values[0] as u32, "pressure_mean")]).abs() < 1e-13
            );
            values
        })
        .collect();
    let mut lines = profiles.lines().skip(1);
    for (part, re) in rows
        .as_chunks::<{ 48 * 48 }>()
        .0
        .iter()
        .zip([100, 400, 1000, 2000])
    {
        for (component, name) in ["u_y", "v_x", "w_z"].into_iter().enumerate() {
            for i in 0..48 {
                let line: Vec<_> = lines.next().unwrap().split(',').collect();
                assert_eq!(line.len(), 5);
                assert_eq!(line[0], re.to_string());
                assert_eq!(line[1], name);
                assert!(line[4].parse::<f64>().unwrap().is_finite());
                if component == 2 {
                    assert!(
                        (line[2].parse::<f64>().unwrap() - (i as f64 + 0.5) / 48.0).abs() < 3e-8
                    );
                    assert!(line[3].parse::<f64>().unwrap().is_finite());
                    continue;
                }
                let index = if component == 0 {
                    23 + 48 * i
                } else {
                    i + 48 * 23
                };
                let a = &part[index];
                let b = &part[index + if component == 0 { 1 } else { 48 }];
                assert_eq!(a[0], f64::from(re));
                assert_eq!(a[2 - component], line[2].parse::<f64>().unwrap());
                let t = (0.5 - a[1 + component]) / (b[1 + component] - a[1 + component]);
                assert!((0.0..1.0).contains(&t));
                let speed = a[4 + component] * (1.0 - t) + b[4 + component] * t;
                assert!((speed - line[3].parse::<f64>().unwrap()).abs() < 1e-13);
            }
        }
    }
    let svg = file("cavity.svg");
    assert_eq!(svg.matches("<polyline ").count(), 12);
    assert!(svg.contains("data-stroke-role=\"planet\""));
    assert_eq!(file("COMPLETE"), env!("CARGO_PKG_VERSION"));
    assert!(!dest.join("COMPLETE.tmp").exists());
    fs::write(dest.join("profiles.csv"), "existing").unwrap();
    assert!(!run().status.success());
    assert_eq!(file("profiles.csv"), "existing");
    fs::remove_dir_all(root).unwrap();
}
