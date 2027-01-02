use super::{Direction, TAU, num};
pub(super) struct Signal {
    pub(super) d: Direction,
    pub(super) phase: f64,
    pub(super) height: f64,
    pub(super) z: usize,
    pub(super) pressure: bool,
    pub(super) side: bool,
}
impl Signal {
    pub(super) fn from_row(row: &[&str]) -> Self {
        let map = match row[2] {
            "xyz" => [0, 1, 2],
            "yzx" => [1, 2, 0],
            "zxy" => [2, 0, 1],
            _ => panic!("axes"),
        };
        let data: Vec<_> = row[9].split(':').collect();
        let mut d = [0; 3];
        assert_eq!(data[1], "1");
        for (j, s) in data[0].split('/').enumerate() {
            d[map[j]] = s.parse::<i32>().unwrap();
        }
        assert_eq!(d[map[2]], 0);
        Self {
            d,
            z: map[2],
            phase: num(data[3]),
            height: num(data[2]),
            pressure: row[1] != "cell-side",
            side: row[1] != "cell-check",
        }
    }
    pub(super) fn targets(&self, n: usize) -> (Vec<[f64; 4]>, f64) {
        let k = self.d.map(|v| TAU * f64::from(v));
        let amplitude = self.height / (0.05 * k.iter().map(|v| v * v).sum::<f64>().sqrt());
        let field = (0..n.pow(3))
            .map(|i| {
                let x = [i % n, i / n % n, i / n / n].map(|j| (j as f64 + 0.5) / n as f64);
                let sine = (self.phase + (0..3).map(|j| k[j] * x[j]).sum::<f64>()).sin();
                let mut v = [0.; 4];
                if self.pressure {
                    v[3] = self.height * sine;
                }
                if self.side {
                    v[self.z] = amplitude * sine;
                }
                v
            })
            .collect();
        (field, amplitude.abs())
    }
}
