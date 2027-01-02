use fluid_baseline::{BoxGrid, Config, Error, Evidence, read_force};
#[test]
fn reject_unknown_and_invalid_inputs() {
    assert!(matches!(BoxGrid::new(12), Err(Error::Shape)));
    assert_eq!(Config::parse("audit"), Err(Error::Config));
    for s in [
        "",
        "n,i,j,k,fx,fy,fz\n4,0,0,0,1,2,3",
        "n,i,j,k,fx,fy,fz\n4,0,1,0,1,2,3",
    ] {
        assert!(read_force(s).is_err());
    }
    let g = BoxGrid::new(4).unwrap();
    let mut f = [[0.; 3]; 64];
    assert!(matches!(g.solve(&f, Config::Single), Err(Error::Domain)));
    f[1][0] = 1.;
    assert!(matches!(g.solve(&f, Config::Single), Err(Error::Domain)));
    f[0][0] = f64::NAN;
    assert!(matches!(
        g.solve(&f, Config::Early128),
        Err(Error::NonFinite)
    ));
}
#[test]
fn window_requires_all_three_bounds_and_minimum_time() {
    let mut w = Evidence {
        rate: 128,
        step: 128,
        velocity_change: 1e-6,
        pressure_change: 1e-6,
        acceleration: 1e-6,
    };
    assert!(!w.steady());
    w.step = 256;
    assert!(w.steady());
    w.acceleration = 1.01e-6;
    assert!(!w.steady());
    w.acceleration = 0.;
    w.pressure_change = 1.01e-6;
    assert!(!w.steady());
    w.pressure_change = 0.;
    w.velocity_change = 1.01e-6;
    assert!(!w.steady());
}
#[test]
fn rest_only_stops_after_two_windows_and_queries_are_bounded() {
    let g = BoxGrid::new(4).unwrap();
    for (cfg, step) in [
        (Config::Early128, 256),
        (Config::Early256, 512),
        (Config::Fixed128, 128),
        (Config::Fixed256, 256),
        (Config::Fixed512, 512),
        (Config::Audit128, 1536),
        (Config::Audit256, 3072),
    ] {
        let out = g.solve(&[[0.; 3]; 64], cfg).unwrap();
        assert_eq!(out.windows.last().unwrap().step, step);
        assert_eq!(
            out.status(),
            if step == 128 { "unconverged" } else { "steady" }
        );
        for i in 0..64 {
            assert_eq!(out.at(i), Ok([0.; 4]));
        }
        assert_eq!(out.at(64), Err(Error::Query));
    }
}
#[test]
fn one_period_transverse_load_and_its_reversal() {
    use std::f64::consts::TAU;
    for n in [4usize, 8, 16] {
        let g = BoxGrid::new(n).unwrap();
        let mut f: Vec<_> = (0..n.pow(3))
            .map(|i| {
                let (s, c) = (TAU * (i % n) as f64 / n as f64).sin_cos();
                [0., s, c]
            })
            .collect();
        let out = g.solve(&f, Config::Single).unwrap();
        for (x, r) in out.field.iter().zip(&mut f) {
            assert!((x[1] * 0.05 * TAU * TAU - r[1]).abs() < 1e-14 && x[3].abs() < 1e-13);
            r[1] = -r[1];
        }
        assert!(matches!(g.solve(&f, Config::Single), Err(Error::Domain)));
    }
}
