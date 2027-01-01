use super::*;
#[test]
fn zero_motion_and_boundary_failure() {
    let mut g = Grid::new(8).unwrap();
    for _ in 0..10 {
        g.advance(0.).unwrap();
    }
    let r = g.residual(0.).unwrap();
    assert!(r.passes(1e-7) && r.energy == 0.);
    let r = g.residual(1.).unwrap();
    assert!(!r.passes(1e-7) && (r.mom - 1.28).abs() < 1e-14);
    assert!(g.advance(f64::NAN).is_err());
    assert!(Grid::new(7).is_err());
}
#[test]
fn shear_advection_diffusion_and_pressure_shift() {
    let mut g = Grid::new(8).unwrap();
    let s = g.step;
    let i = 4 * (1 + s[1] + s[2]);
    for (j, [x, y, _]) in g.cells().collect::<Vec<_>>() {
        g.u[j] = [y as f64, 2., 0.];
        g.p[j] = -(x as f64) * 2.;
    }
    // u=y, v=2，沿 y 的净流出为 2，压差为 −2，L=0。
    assert_eq!(momentum::<0>(&g.u, &g.p, i, s, 0.08), 0.);
    for p in &mut g.p {
        *p += 32.;
    }
    assert_eq!(momentum::<0>(&g.u, &g.p, i, s, 0.08), 0.);
    g.u[i][0] += 1.;
    assert!((momentum::<0>(&g.u, &g.p, i, s, 0.08) + 0.48).abs() < 1e-14);
    g.p.fill(0.);
    for (j, [x, _, _]) in g.cells().collect::<Vec<_>>() {
        g.u[j] = [x as f64, 0., 0.];
    }
    assert_eq!(momentum::<0>(&g.u, &g.p, i, s, 0.08), -8.);
}
#[test]
fn closed_faces_tangential_ghosts_and_local_flux() {
    let mut g = Grid::new(8).unwrap();
    let s = g.step;
    let i = 3 + 8 * s[1] + 3 * s[2];
    g.u[i] = [0.25, 2., 0.125];
    g.walls(1.);
    assert_eq!(g.u[i][1], 0.);
    assert_eq!(g.u[i + s[1]], [1.75, 0., -0.125]);
    assert_eq!(divergence(&g.u, i, s), 0.375);
    assert_eq!(divergence(&g.u, i + 1, s), -0.25);
    let r = g.residual(1.).unwrap();
    assert_eq!((r.net, r.div), (0., 3.));
    g.advance(1.).unwrap();
    for (j, pos) in g.cells() {
        for (k, x) in pos.into_iter().enumerate() {
            if x == 8 {
                assert_eq!(g.u[j][k], 0.);
            }
            if x == 1 {
                assert_eq!(g.u[j - s[k]][k], 0.);
            }
        }
        assert!((g.q[j] - g.p[j] + DAMPING * divergence(&g.u, j, s)).abs() < 1e-14);
    }
    let r = g.residual(1.).unwrap();
    assert!(r.net.abs() < 1e-14 && r.mean.abs() < 1e-14);
}
#[test]
fn layout_and_stop_thresholds() {
    let mut g = Grid::new(8).unwrap();
    let i = 1 + g.step[1] + g.step[2];
    g.u[i] = [2., 3., 4.];
    g.p[i + 1] = 5.;
    let mut bytes = Vec::new();
    g.save(&mut bytes).unwrap();
    assert_eq!(bytes.len(), 12 + 8 * 8 * 8 * 32);
    for j in 1..=4 {
        assert_eq!(
            bytes[12 + 8 * j..20 + 8 * j],
            ((j + 1) as f64).to_le_bytes()
        );
    }
    let mut r = Residual {
        div: 1e-7,
        mom: 1e-7,
        net: -1e-12,
        mean: 1e-12,
        ..Default::default()
    };
    assert!(r.passes(1e-7));
    r.mom = r.mom.next_up();
    assert!(!r.passes(1e-7));
}

#[test]
fn coarse_cavity_from_rest_reaches_steady_thresholds() {
    let mut grid = Grid::new(8).unwrap();
    let mut consecutive = 0;
    for step in 1..=2000 {
        grid.advance(1.).unwrap();
        if step % CHECK == 0 {
            let r = grid.residual(1.).unwrap();
            consecutive = if r.passes(1e-7) { consecutive + 1 } else { 0 };
            if consecutive == 3 {
                assert!((r.energy - 0.01564009).abs() < 1e-7);
                assert!((r.speed - 0.54624267).abs() < 1e-6);
                return;
            }
        }
    }
    panic!("粗网格未满足连续三次稳态检查")
}

#[test]
fn two_thresholds_are_independent_and_one_shot() {
    assert_eq!([8, 16, 32, 48, 64].map(lambda), [0.2, 0.2, 0.2, 0.15, 0.15]);
    let mut stops = Stops::default();
    let mut r = Residual {
        mom: 1e-9,
        div: 1e-9,
        ..Default::default()
    };
    assert_eq!(stops.observe(&r), [false, false]);
    r.mom = 1e-7;
    assert_eq!(stops.observe(&r), [false, false]);
    r.mom = 1e-9;
    assert_eq!(stops.observe(&r), [true, false]);
    r.net = 1e-10;
    assert_eq!(stops.observe(&r), [false, false]);
    r.net = 0.;
    for expected in [false, false, true, false] {
        assert_eq!(stops.observe(&r), [false, expected]);
    }
    let mut both = Stops::default();
    for fire in [false, false, true, false] {
        assert_eq!(both.observe(&r), [fire; 2]);
    }
}
