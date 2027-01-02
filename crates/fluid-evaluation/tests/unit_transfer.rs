//! Reconstruct X-group decisions solely from public development records.
use std::collections::BTreeMap;

type Table<'a> = BTreeMap<(&'a str, &'a str, &'a str), Vec<&'a str>>;

fn table(csv: &str, cols: [usize; 3], width: usize) -> Table<'_> {
    let mut rows = Table::new();
    for l in csv.lines().skip(1) {
        let r: Vec<_> = l.split(',').collect();
        assert_eq!(r.len(), width);
        let [id, n, m] = cols.map(|i| r[i]);
        assert!(rows.insert((id, n, m), r).is_none());
    }
    rows
}

fn metric(s: &str) -> f64 {
    let x = s.parse::<f64>().unwrap();
    assert!(x.is_finite() && x >= 0.);
    x
}

fn flag(s: &str) -> bool {
    s.parse().unwrap()
}

#[test]
fn recompute_transfer_gates() {
    let raw = table(
        include_str!("../../../research/manifests/UNIT_TRANSFER.csv"),
        [1, 2, 3],
        34,
    );
    let audit = table(
        include_str!("../../../research/manifests/UNIT_TRANSFER_AUDIT.csv"),
        [3, 5, 6],
        26,
    );
    assert_eq!((raw.len(), audit.len()), (960, 840));
    let design = include_str!("../../../research/manifests/UNIT_TRANSFER_DESIGN.csv");
    let cases: Vec<Vec<_>> = design
        .lines()
        .skip(1)
        .map(|l| l.split(',').collect())
        .collect();
    assert_eq!(cases.len(), 96);
    let methods = ["b2-512", "b3", "return-loop", "carry", "carry-physical"];
    let mut totals = [0; 5];
    let mut main = [[0; 7]; 2];
    let mut offsets = [[0; 2]; 7];
    for (idx, d) in cases.iter().enumerate() {
        let id = d[0];
        let offset = idx % 8;
        assert_eq!(id, format!("X{idx}"));
        assert_eq!(d[15], ["unit", "half", "fraction", "fast"][idx / 8 % 4]);
        assert_eq!(d[16], ["epsilon", "zeta", "eta"][idx / 32]);
        let base = cases[idx - offset][0];
        for n in ["8", "16"] {
            for (j, method) in methods.into_iter().enumerate() {
                let h = &raw[&(id, n, method)];
                assert_eq!(h[4], raw[&(id, n, "carry")][4]);
                if offset == 0 {
                    continue;
                }
                let l = &raw[&(base, n, method)];
                let r = &audit[&(id, n, method)];
                assert_eq!((r[0], r[1], r[2]), (d[16], d[15], base));
                assert_eq!(r[4], offset.to_string());
                let delivered = [l, h].iter().all(|e| !e[10].starts_with("refused-"));
                let fields = [l, h]
                    .map(|e| {
                        if e[10].starts_with("refused-") {
                            assert!(e[33].is_empty());
                            false
                        } else {
                            flag(e[33])
                        }
                    })
                    .into_iter()
                    .all(|ok| ok);
                assert_eq!((flag(r[12]), flag(r[13])), (delivered, fields));
                if !delivered {
                    assert!(r[14..20].iter().all(|v| v.is_empty()));
                    assert!(!fields);
                }
                for (first, pass) in [(14, 20), (17, 21)] {
                    let ok =
                        delivered && fields && r[first..first + 3].iter().all(|s| metric(s) < 0.01);
                    assert_eq!(flag(r[pass]), ok);
                }
                totals[j] += usize::from(flag(r[21]));
            }
            if offset == 0 {
                continue;
            }
            let old = &audit[&(id, n, "carry")];
            let new = &audit[&(id, n, "carry-physical")];
            let (a, b) = (flag(old[21]), flag(new[21]));
            assert_eq!(old[17], new[17]);
            if matches!(d[15], "unit" | "half") {
                assert_eq!(&old[17..22], &new[17..22]);
            }
            for (i, pass) in [a, b].into_iter().enumerate() {
                offsets[offset - 1][i] += usize::from(pass);
            }
            if offset <= 3 && matches!(d[15], "fraction" | "fast") {
                let group = &mut main[usize::from(d[15] == "fast")];
                let both = flag(old[12]) && flag(new[12]);
                let improved = both && metric(new[18]) < metric(old[18]);
                let worse = both && metric(new[19]) > metric(old[19]);
                for (count, event) in
                    group
                        .iter_mut()
                        .zip([true, a, b, !a && b, a && !b, improved, worse])
                {
                    *count += usize::from(event);
                }
            }
        }
    }
    assert_eq!(totals, [0, 0, 28, 110, 120]);
    assert_eq!(
        offsets,
        [
            [19, 24],
            [19, 24],
            [24, 24],
            [0, 0],
            [0, 0],
            [24, 24],
            [24, 24]
        ]
    );
    assert_eq!(
        main,
        [[18, 15, 18, 3, 0, 18, 10], [18, 11, 18, 7, 0, 15, 9]]
    );
    for [_, _, passes, gains, losses, lower, _] in main {
        assert!(passes >= 12 && gains > 0 && losses == 0 && lower >= 12);
    }
    for i in [2, 5] {
        assert!(main[0][i] + main[1][i] >= 27);
    }
}
