//! Baseline process using the shared query and measurement boundaries.
use fluid_baseline::{BoxGrid, Config, Error, Output};
use std::{
    env,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
#[path = "measure/session.rs"]
mod session;
fn run(stamp: u128) -> Result<(), Error> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [cfg, mode] = args.as_slice() else {
        return Err(Error::Config);
    };
    let prefix = cfg
        .strip_prefix("prefix-")
        .map(|x| x.parse::<usize>().map_err(|_| Error::Config))
        .transpose()?;
    let cfg = if prefix.is_some() {
        if mode != "full" {
            return Err(Error::Config);
        }
        Config::Fixed128
    } else {
        Config::parse(cfg)?
    };
    let mut grid = None;
    session::run(stamp, mode, |n, f, _| {
        if grid.is_none() || mode == "resize" {
            drop(grid.take());
            grid = Some(BoxGrid::new(n)?);
        }
        let built = Instant::now();
        let active = grid.as_ref().ok_or(Error::Shape)?;
        let out = if let Some(steps) = prefix {
            Output {
                field: active.prefix(f, steps)?,
                windows: vec![],
            }
        } else {
            active.solve(f, cfg)?
        };
        let status = if prefix.is_some() {
            "unconverged"
        } else {
            out.status()
        };
        Ok((built, status, out))
    })
}
fn main() -> Result<(), Error> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    run(stamp)
}
