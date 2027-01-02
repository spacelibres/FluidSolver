use std::fs;
type Grid = Vec<[f64; 4]>;
fn collect(g: &Grid, n: usize, m: usize) -> Grid {
    let r = n / m;
    let mut v = Vec::new();
    for z in 0..m {
        for y in 0..m {
            for x in 0..m {
                let mut sums = [0.; 4];
                let mut count = [0; 4];
                for dx in 0..r {
                    for dy in 0..r {
                        for dz in 0..r {
                            let p = g[((z * r + dz) * n + y * r + dy) * n + x * r + dx];
                            for (k, last) in [dx, dy, dz, r - 1].into_iter().enumerate() {
                                if last == r - 1 {
                                    sums[k] += p[k];
                                    count[k] += 1;
                                }
                            }
                        }
                    }
                }
                assert_eq!(count, [r * r, r * r, r * r, r * r * r]);
                v.push(std::array::from_fn(|k| sums[k] / count[k] as f64));
            }
        }
    }
    v
}
fn dif(a: &Grid, b: &Grid) -> [f64; 2] {
    assert_eq!(a.len(), b.len());
    let mut d = [0.0_f64; 2];
    for i in 0..a.len() {
        for j in 0..4 {
            let k = j / 3;
            d[k] = d[k].max((a[i][j] - b[i][j]).abs());
        }
    }
    d
}
#[test]
#[ignore = "requires locally generated P2-SIM-011 through 014"]
fn reassemble_from_local_endpoints() {
    for k in [11, 13] {
        let source =
            |i| fs::read_to_string(format!("../../results/P2-SIM-{i:03}/sim.csv")).unwrap();
        let a = source(k);
        assert_eq!(a, source(k + 1));
        let mut fields: Vec<Grid> = vec![];
        let mut expected = vec![];
        let mut size = 0;
        for line in a.lines() {
            let v = line.split(',').collect::<Vec<_>>();
            let val = |j: usize| {
                let t = v[j].parse::<f64>().unwrap();
                assert!(t.is_finite());
                t
            };
            match v[0] {
                "state" => {
                    if let Some(f) = fields.last() {
                        assert_eq!(f.len(), size);
                    }
                    size = v[2].parse::<usize>().unwrap().pow(3);
                    fields.push(vec![]);
                }
                "field" => {
                    let f = fields.last_mut().unwrap();
                    assert_eq!(val(5), f.len() as f64);
                    f.push([val(6), val(7), val(8), val(9)]);
                }
                "space" => expected.push([val(2), val(3), val(4)]),
                _ => {}
            }
        }
        assert_eq!(
            fields.iter().map(Vec::len).collect::<Vec<_>>(),
            [64, 64, 512, 512, 4096, 4096, 4096]
        );
        assert_eq!(expected.len(), 2);
        assert_eq!(fields[6].len(), 4096);
        let b = collect(&fields[2], 8, 4);
        let c = collect(&fields[4], 16, 4);
        let h = collect(&fields[4], 16, 8);
        let mut worst = 0.0_f64;
        for (i, d) in [dif(&fields[0], &b), dif(&b, &c), dif(&fields[2], &h)]
            .iter()
            .enumerate()
        {
            for j in 0..2 {
                worst = worst.max((d[j] - expected[j][i]).abs());
            }
        }
        assert!(worst < 1e-12);
        println!(
            "run={k} rows={} max_diff={worst:e}",
            fields.iter().map(Vec::len).sum::<usize>()
        );
    }
}
