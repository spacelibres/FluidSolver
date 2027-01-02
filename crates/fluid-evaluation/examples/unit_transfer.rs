//! Preselected physical cases for a paired rounding-order challenge.
fn main() {
    println!(
        "id,partition,axes,a,b,c,phi,theta,k,waves,grids,length,nu,speed,physical_waves,environment,family"
    );
    let mut id = 0;
    for (family, axes, speed, c, phi, theta, p, q) in [
        ("epsilon", "xyz", 0.102, -0.45, 0.73, -0.31, 0.54, -0.88),
        ("zeta", "yzx", 0.118, 0.37, -0.23, 0.91, -0.39, 0.74),
        ("eta", "zxy", 0.109, -0.42, -0.79, -0.48, 0.15, 0.41),
    ] {
        for (env, length, nu, gain) in [
            ("unit", 1., 0.05, 1.),
            ("half", 2., 0.05, 1.),
            ("fraction", 2., 0.073, 1.),
            ("fast", 2., 0.073, 1.5),
        ] {
            let v = nu / (0.05 * length);
            let a = speed * gain;
            let h = 1.4e-16;
            let first = ("1/1/0", h, p);
            let second = ("1/-1/0", -h, q);
            let wide = [
                ("2/0/0", 1.2e-15, 0.37),
                ("0/2/0", -1.1e-15, -0.46),
                ("2/-1/0", 1.6e-15, -0.12),
                ("1/2/0", 1.3e-15, 0.28),
            ];
            let mut five = wide.to_vec();
            five.push(first);
            for (offset, waves) in [
                vec![("2/-1/0", 0., 0.21)],
                vec![first],
                vec![second],
                vec![first, second],
                vec![(first.0, h / 2., p)],
                vec![(second.0, -h / 4., q)],
                wide.to_vec(),
                five,
            ]
            .into_iter()
            .enumerate()
            {
                let kind = match offset {
                    0 => "cell-check",
                    6 => "cell-blend",
                    _ => "cell-side",
                };
                let render = |factor: f64| {
                    waves
                        .iter()
                        .map(|(k, b, t)| format!("{k}:1:{:e}:{t}", b * gain * factor))
                        .collect::<Vec<_>>()
                        .join("|")
                };
                println!(
                    "X{id},{kind},{axes},{a},{a},{c},{phi},{theta},1,{},8|16,{length},{nu},{},{},{env},{family}",
                    render(1.),
                    a * v,
                    render(v * v)
                );
                id += 1;
            }
        }
    }
    assert_eq!(id, 96);
}
