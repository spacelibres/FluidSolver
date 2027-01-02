use std::fs;
#[test]
#[ignore = "requires local development runs P2-SIM-011 through 018"]
fn pressure_sampling_replay() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for i in [15, 17] {
        let s = fs::read_to_string(root.join(format!("results/P2-SIM-0{i}/sim.csv"))).unwrap();
        assert_eq!(
            s,
            fs::read_to_string(root.join(format!("results/P2-SIM-0{}/sim.csv", i + 1))).unwrap()
        );
        let mut points = [[[f64::NAN; 64]; 4]; 3];
        let mut ng = 0;
        let parent =
            fs::read_to_string(root.join(format!("results/P2-SIM-0{}/sim.csv", i - 4))).unwrap();
        let old = parent
            .lines()
            .find(|row| row.starts_with("space,1,"))
            .unwrap();
        for (j, tag) in ["4-8", "8-16", "native8-16"].into_iter().enumerate() {
            let previous = old.split(',').nth(j + 2).unwrap().parse::<f64>().unwrap();
            let new = s
                .lines()
                .find(|row| row.starts_with(&format!("gap,Volume,{tag},")))
                .unwrap()
                .split(',')
                .nth(3)
                .unwrap()
                .parse::<f64>()
                .unwrap();
            assert!((previous - new).abs() <= 1e-12);
        }
        for l in s.lines().filter(|l| l.starts_with("point,")) {
            let v: Vec<_> = l.split(',').collect();
            let p = &mut points[["Volume", "Near", "Four"]
                .iter()
                .position(|&a| a == v[1])
                .unwrap()];
            let j: usize = v[2].parse().unwrap();
            for k in 0..4 {
                assert!(p[k][j].is_nan());
                p[k][j] = v[k + 3].parse().unwrap();
                assert!(p[k][j].is_finite());
            }
        }
        assert!(points.iter().flatten().flatten().all(|x| x.is_finite()));
        assert_eq!(points[0][1], points[1][1]);
        assert_eq!(points[1][2], points[2][2]);
        for (m, name) in ["Volume", "Near", "Four"].into_iter().enumerate() {
            let mut trends = [0.; 2];
            for (q, (a, b, tag)) in [
                (0, 1, "4-8"),
                (1, 3, "8-16"),
                (0, 2, "4-12"),
                (1, 2, "8-12"),
                (2, 3, "12-16"),
                (2, 2, "mean-direct12"),
            ]
            .into_iter()
            .enumerate()
            {
                if q == 5 && m != 0 {
                    continue;
                }
                let diff: Vec<_> = (0..64)
                    .map(|j| points[m][a][j] - points[if q == 5 { 1 } else { m }][b][j])
                    .collect();
                let lo = diff.iter().copied().reduce(f64::min).unwrap();
                let hi = diff.iter().copied().reduce(f64::max).unwrap();
                let read = [
                    lo.abs().max(hi.abs()),
                    (hi - lo) / 2.,
                    diff.iter().sum::<f64>() / 64.,
                ];
                let row = s
                    .lines()
                    .find(|l| l.starts_with(&format!("gap,{name},{tag},")))
                    .unwrap();
                for (k, value) in read.iter().enumerate() {
                    assert!(
                        (value - row.split(',').nth(k + 3).unwrap().parse::<f64>().unwrap()).abs()
                            < 1e-16
                    );
                    ng += 1;
                }
                if q < 2 {
                    for k in 0..2 {
                        trends[k] += if q == 0 { -read[k] } else { read[k] };
                    }
                }
            }
            assert!(trends.iter().all(|v| v.abs() > 1e-12));
            let increasing = m == 1 || (m == 0 && i == 15);
            assert!(trends.iter().all(|v| (*v > 0.) == increasing));
        }
        assert_eq!(ng, 48);
    }
}
