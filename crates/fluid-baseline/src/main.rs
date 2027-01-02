use fluid_baseline::{BoxGrid, Config, Error, read_force};
use std::{
    env,
    io::{self, Read, Write},
    process::ExitCode,
};
fn run() -> Result<(), Error> {
    let mut args = env::args().skip(1);
    let cfg = Config::parse(&args.next().ok_or(Error::Config)?)?;
    if args.next().is_some() {
        return Err(Error::Config);
    }
    let mut text = String::new();
    io::stdin()
        .take(2_000_001)
        .read_to_string(&mut text)
        .map_err(|_| Error::Io)?;
    if text.len() > 2_000_000 {
        return Err(Error::Shape);
    }
    let (n, f) = read_force(&text)?;
    let out = BoxGrid::new(n)?.solve(&f, cfg)?;
    for w in &out.windows {
        eprintln!(
            "window,{},{},{:e},{:e},{:e},{}",
            w.rate,
            w.step,
            w.velocity_change,
            w.pressure_change,
            w.acceleration,
            w.steady()
        );
    }
    let mut file = io::BufWriter::new(io::stdout().lock());
    writeln!(file, "n,i,j,k,u,v,w,p").map_err(|_| Error::Io)?;
    for (i, [x, y, z, p]) in out.field.iter().enumerate() {
        writeln!(
            file,
            "{n},{},{},{},{x:e},{y:e},{z:e},{p:e}",
            i % n,
            i / n % n,
            i / n / n
        )
        .map_err(|_| Error::Io)?;
    }
    file.flush().map_err(|_| Error::Io)?;
    eprintln!("status,{}", out.status());
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("failed,{e:?}");
            ExitCode::FAILURE
        }
    }
}
