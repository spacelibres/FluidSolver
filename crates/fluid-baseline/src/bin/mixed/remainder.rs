//! Keep a second number for rounding residuals in the normal component.
//! Only for a common coordinate plane. The selected weak modes stay fixed.
use super::{BTreeMap, Frame, Key, Pair, Trial, Triple, Vector, norm2};

pub(super) fn accepts(mode: &str) -> bool {
    matches!(
        mode,
        "trace-loop" | "direct-read" | "fine-read" | "fine-write" | "fine-both" | "carry"
    )
}

#[derive(Default, Copy, Clone)]
struct Sum {
    high: f64,
    low: f64,
}

impl Sum {
    fn add(&mut self, x: f64) {
        let s = self.high + x;
        let t = s - self.high;
        self.low += (self.high - (s - t)) + (x - t);
        self.high = s;
    }
    fn product(&mut self, x: f64, y: f64) {
        let p = x * y;
        self.add(p);
        self.low += x.mul_add(y, -p);
    }
    fn scale(self, k: f64) -> Self {
        let mut s = Self::default();
        s.product(self.high, k);
        s.add(self.low * k);
        s
    }
    fn parts(self) -> (f64, f64) {
        let s = self.high + self.low;
        let t = s - self.high;
        (s, (self.high - (s - t)) + (self.low - t))
    }
}

fn extract(
    frame: &Frame,
    f: &[Vector],
    k: Vector,
    z: usize,
    shift: Pair,
    plain: bool,
) -> (Pair, Pair) {
    let n = frame.n;
    let mut re = Sum::default();
    let mut im = Sum::default();
    for (i, v) in f.iter().enumerate() {
        let r = [i % n, i / n % n, i / n / n].map(|j| (j as f64 + 0.5) / n as f64);
        let (s, c) = (-(k[0] * r[0] + k[1] * r[1] + k[2] * r[2])).sin_cos();
        if plain {
            re.high += v[z] * c;
            im.high += v[z] * s;
        } else {
            re.product(v[z], c);
            im.product(v[z], s);
        }
    }
    let factor = 1. / (n.pow(3) as f64 * 0.05 * norm2(k));
    let finish = |sum: Sum, dx: f64| {
        if plain {
            return (sum.high * factor + dx, 0.);
        }
        let mut value = sum.scale(factor);
        value.add(dx);
        value.parts()
    };
    let (a, b) = finish(re, shift.0);
    let (c, d) = finish(im, shift.1);
    (Pair(a, c), Pair(b, d))
}

pub(super) struct Plan {
    axis: usize,
    write: bool,
    low: BTreeMap<Key, Pair>,
}

impl Plan {
    pub(super) fn new(
        frame: &Frame,
        f: &[Vector],
        mode: &str,
        initial: &[(Key, Triple)],
        u: &mut [(Key, Triple)],
    ) -> Trial<Self> {
        let axis = (0..3)
            .find(|&j| {
                !initial.is_empty()
                    && u.iter().all(|(key, _)| key[j] == 0)
                    && initial
                        .iter()
                        .all(|(key, _)| (0..3).all(|b| b == j || key[b] % 2 != 0))
            })
            .ok_or("shape")?;
        let mut low = BTreeMap::new();
        for (&(a, old), (key, row)) in initial.iter().zip(u.iter_mut()) {
            if a != *key {
                return Err("shape");
            }
            let mut rest = Pair::default();
            if !matches!(mode, "trace-loop" | "fine-write") {
                // Preserve the actual correction applied by return-loop.
                let shift = row[axis] - old[axis];
                let (value, tail) =
                    extract(frame, f, frame.wave(a), axis, shift, mode == "direct-read");
                row[axis] = value;
                if mode == "carry" {
                    rest = tail;
                }
            }
            let [x, y, z] = a;
            let Pair(r, i) = row[axis];
            eprintln!(
                "strong,{x},{y},{z},{axis},{r:e},{i:e},{:e},{:e}",
                rest.0, rest.1
            );
            low.insert(a, rest);
        }
        Ok(Self {
            axis,
            write: matches!(mode, "fine-write" | "fine-both" | "carry"),
            low,
        })
    }

    pub(super) fn assemble(
        &self,
        frame: &Frame,
        u: &[(Key, Triple)],
        x: Vector,
        out: &mut [f64; 4],
        unit: f64,
    ) {
        if !self.write {
            return;
        }
        let mut acc = Sum::default();
        for &(key, row) in u {
            let k = frame.wave(key);
            let r = Pair::rot(k[0] * x[0] + k[1] * x[1] + k[2] * x[2]);
            let v = row[self.axis];
            acc.product(r.0, v.0);
            acc.product(-r.1, v.1);
            if let Some(l) = self.low.get(&key) {
                acc.product(r.0, l.0);
                acc.product(-r.1, l.1);
            }
        }
        if unit != 1. {
            for (j, value) in out[..3].iter_mut().enumerate() {
                if j != self.axis {
                    *value *= unit;
                }
            }
            acc = acc.scale(unit);
        }
        out[self.axis] = acc.parts().0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scaling_can_expose_the_low_part() {
        let mut s = Sum::default();
        s.add(1.);
        s.add(f64::EPSILON / 2.);
        assert_eq!(s.parts().0 * 0.75, 0.75);
        assert_eq!(s.scale(0.75).parts().0, 0.75_f64.next_up());
        assert_eq!(s.scale(0.5).parts().0, 0.5);
    }
    #[test]
    fn cancelled_high_leaves_low() {
        let mut s = Sum::default();
        s.add(1.);
        s.add(2_f64.powi(-60));
        assert_eq!(s.parts(), (1., 2_f64.powi(-60)));
        s.add(-1.);
        assert_eq!(s.scale(8.).parts().0, 2_f64.powi(-57));
    }
    #[test]
    fn product_keeps_the_second_order_term() {
        let mut s = Sum::default();
        let d = 2_f64.powi(-30);
        s.product(1. + d, 1. - d);
        s.add(-1.);
        assert_eq!(s.parts().0, -d * d);
    }
}
