use fluid_baseline::{BoxGrid, Config, Error};
#[test]
fn fixed_prefix_domain_and_endpoint() {
    let grid = BoxGrid::new(4).unwrap();
    let force = [[0.; 3]; 64];
    assert_eq!(grid.prefix(&force, 129), Err(Error::Config));
    assert_eq!(grid.prefix(&force[1..], 1), Err(Error::Shape));
    assert_eq!(grid.prefix(&force, 0).unwrap(), vec![[0.; 4]; 64]);
    assert_eq!(
        grid.prefix(&force, 128).unwrap(),
        grid.solve(&force, Config::Fixed128).unwrap().field
    );
    let mut invalid = force;
    invalid[3][2] = f64::INFINITY;
    assert_eq!(grid.prefix(&invalid, 2), Err(Error::NonFinite));
}
