//! 独立验证本机 D02 发现样本的报告，仅在显式启用时运行。
use std::{collections::BTreeSet, fs, path::Path, process::Command};

fn check_face_and_layers(text: &str) {
    let mut seen = BTreeSet::new();
    for row in text.lines().skip(1) {
        let cells: Vec<_> = row.split(',').collect();
        let [id, x, region, ch, count, zeros, ones, min, max] = cells[..] else {
            panic!("字段数错")
        };
        assert!(seen.insert((id, region, ch)));
        assert!(["Y0", "Y1", "Y2", "Y3"].contains(&ch));
        let known = [198, 20, 279, 28, 418, 42, 734, 73][id.parse::<usize>().unwrap()];
        assert_eq!(x, known.to_string());
        match region {
            "negative" => {
                assert_eq!(count, "202752");
                assert_eq!(zeros, if ch == "Y3" { "132112" } else { count });
            }
            "zero" => {
                assert_eq!((count, zeros, ones, min, max), ("0", "0", "0", "", ""));
                continue;
            }
            "positive" => assert_eq!(count, "1894400"),
            "A0" | "A127" | "B0" | "B127" | "C0" | "C127" => {
                assert_eq!(count, "15876");
                if ch != "Y3" {
                    if ch == "Y0" && region == "B127" {
                        assert_eq!(ones, count);
                    } else {
                        assert_eq!(zeros, count);
                    }
                }
            }
            _ => panic!("未知区域"),
        }
        assert!(min.parse::<f32>().unwrap().is_finite());
        assert!(max.parse::<f32>().unwrap().is_finite());
    }
    assert_eq!(seen.len(), 8 * 9 * 4);
}

// 从首例旧通道块单独取差。按 C、B、A 的嵌套次序遍历，逐轴累加分母。
fn independent_ratios(root: &Path) -> [f64; 2] {
    let [mask, u, v, w] = ["x0", "y0", "y1", "y2"].map(|name| {
        let bytes = fs::read(root.join(format!("discovery/sample000-{name}.f32le"))).unwrap();
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&b| f64::from(f32::from_le_bytes(b)))
            .collect::<Vec<_>>()
    });
    let mut count = 0;
    let mut numerator = [0.; 2];
    let mut energy = [[0.; 3]; 2];
    for k in 2..126 {
        for j in 2..126 {
            for i in 2..126 {
                let p = k + 128 * (j + 128 * i);
                if ![1, 128, 16384]
                    .iter()
                    .all(|&step| (0..=4).all(|s| mask[p + s * step - 2 * step] > 0.0))
                {
                    continue;
                }
                count += 1;
                for t in 0..2 {
                    let h = t + 1;
                    let du = u[p + 16384 * h] - u[p - 16384 * h];
                    let dv = v[p + 128 * h] - v[p - 128 * h];
                    let dw = w[p + h] - w[p - h];
                    energy[t][0] += du * du;
                    energy[t][1] += dv * dv;
                    energy[t][2] += dw * dw;
                    numerator[t] += (du + dv + dw).powi(2);
                }
            }
        }
    }
    assert_eq!(count, 1_667_904);
    [0, 1].map(|i| (numerator[i] / energy[i].iter().sum::<f64>()).sqrt())
}

fn check_orders(text: &str, reference: [f64; 2]) {
    let mut distinct = BTreeSet::new();
    let mut ranks: [[Vec<_>; 2]; 8] = Default::default();
    for row in text.lines().skip(1) {
        let cols: Vec<_> = row.split(',').collect();
        let [id, _, centers, a, b, c, s, t, r1, r2] = cols[..] else {
            panic!("字段数错")
        };
        assert_eq!(centers, "1667904");
        assert!(distinct.insert((id, a, b, c, s, t)));
        assert!(a != b && b != c && a != c);
        assert!(
            [a, b, c]
                .iter()
                .all(|x| ["Y0", "Y1", "Y2", "Y3"].contains(x))
        );
        assert!([s, t].iter().all(|x| ["-1", "1"].contains(x)));
        let nominal = (a, b, c, s, t) == ("Y0", "Y1", "Y2", "1", "1");
        for (h, raw) in [r1, r2].into_iter().enumerate() {
            let ratio = raw.parse::<f64>().unwrap();
            assert!((0.0..=3_f64.sqrt()).contains(&ratio));
            if nominal && id == "0" {
                assert!((ratio - reference[h]).abs() < 1e-10);
            }
            ranks[id.parse::<usize>().unwrap()][h].push((ratio, nominal));
        }
    }
    for mut scores in ranks.into_iter().flatten() {
        assert_eq!(scores.len(), 96);
        scores.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!(scores[0].1 && scores[0].0 < scores[1].0);
    }
}

#[test]
#[ignore = "需要 D02 两份前缀和旧解码样本，建议使用 release"]
fn reproduces_discovery_audit() {
    let root = std::env::temp_dir().join(format!(
        "flowbench-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let base = Path::new("datasets/flowbench/937c672");
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(base);
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_d02-audit"))
            .arg("P2-D02-001")
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let dest = root.join("results/P2-D02-001");
    assert!(!run().status.success());
    assert!(!dest.exists());
    fs::create_dir_all(root.join(base).join("ranges")).unwrap();
    for name in ["ranges/x.combined.bin", "ranges/y.combined.bin"] {
        fs::copy(source.join(name), root.join(base).join(name)).unwrap();
    }
    let out = run();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let read = |name: &str| fs::read_to_string(dest.join(name)).unwrap();
    assert_eq!(read("COMPLETE"), env!("CARGO_PKG_VERSION"));
    check_face_and_layers(&read("regions.csv"));
    check_orders(&read("orders.csv"), independent_ratios(&source));
    let mirrors = read("mirrors.csv");
    assert_eq!(mirrors.lines().count(), 121);
    for line in mirrors.lines().skip(1) {
        let cols: Vec<_> = line.split(',').collect();
        let [_, _, axis, ch, pairs, _, even, odd] = cols[..] else {
            panic!("字段数错")
        };
        let even = even.parse::<f64>().unwrap();
        let odd = odd.parse::<f64>().unwrap();
        assert!(even.is_finite() && odd.is_finite());
        if ch == "X0" {
            assert_eq!(pairs, "1048576");
            assert_eq!(even, 0.0);
        } else {
            assert_eq!(pairs, "947200");
            if axis == "C" {
                assert_eq!(odd < even, ch == "Y2");
            }
        }
    }
    fs::remove_dir_all(root).unwrap();
}
