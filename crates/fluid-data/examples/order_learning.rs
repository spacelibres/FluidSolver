//! 受控的单故障试验，见 research/ORDER_PROTOCOL.md。绝不用于多故障数据。
use fluid_core::KinematicPressure as Pressure;
use fluid_data::pressure_anchor::compare;
use std::{
    array,
    cmp::Reverse,
    time::{Duration, Instant},
};

const N: usize = 64;
const LABELS: [&str; 5] = ["fixed", "shuffle", "frozen", "recent", "select"];
const OPTIONS: [usize; 3] = [0, 2, 3];
type Order = [usize; N - 1];
type Batch = [Option<usize>; N];
type Costs = [usize; 5];
type Field = [i32; N];

struct Stream(u64);
impl Stream {
    fn draw(&mut self, width: usize) -> usize {
        let n = width as u64;
        loop {
            self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
            z ^= z >> 31;
            if z >= n.wrapping_neg() % n {
                return (z % n) as usize;
            }
        }
    }
}

fn ordered(hist: &[usize; N]) -> Order {
    let mut order = array::from_fn(|i| i + 1);
    order.sort_unstable_by_key(|&i| (Reverse(hist[i]), i));
    order
}

fn inspect(p: &Field, q: &Field, order: &Order) -> (Option<usize>, usize) {
    let offset = q[0] - p[0];
    for (j, &i) in order.iter().enumerate() {
        if q[i] - p[i] != offset {
            return (Some(i), j + 1);
        }
    }
    (None, N - 1)
}

// 单故障域内，先前被选方法看到的首个失败位置足以计算其余方法的成本。
fn replay(order: &Order, feedback: &Batch) -> usize {
    let mut rank = [0; N];
    for (k, &i) in order.iter().enumerate() {
        rank[i] = k + 1;
    }
    feedback.iter().map(|x| x.map_or(N - 1, |i| rank[i])).sum()
}

struct Learner {
    warm: [usize; N],
    last: [usize; N],
    choice: usize,
}
impl Learner {
    fn new() -> Self {
        Self {
            warm: [0; N],
            last: [0; N],
            choice: 0,
        }
    }

    fn prepare(&self, shuffle: &mut Stream) -> [Order; 5] {
        let fixed = array::from_fn(|i| i + 1);
        let mut orders = [
            fixed,
            fixed,
            ordered(&self.warm),
            ordered(&self.last),
            fixed,
        ];
        for k in (1..N - 1).rev() {
            orders[1].swap(k, shuffle.draw(k + 1));
        }
        orders[4] = orders[self.choice];
        orders
    }

    fn update(&mut self, orders: &[Order; 5], seen: &Batch, training: bool) -> [usize; 3] {
        self.last.fill(0);
        for &i in seen.iter().flatten() {
            self.last[i] += 1;
            if training {
                self.warm[i] += 1;
            }
        }
        let costs = OPTIONS.map(|idx| replay(&orders[idx], seen));
        self.choice = OPTIONS[(0..3).min_by_key(|&j| costs[j]).unwrap()];
        costs
    }
}

fn generate(group: &str, step: usize, rng: &mut Stream) -> Batch {
    let (start, width) = match (group, step) {
        (_, 0..=1) => (56, 8),
        ("stable", _) | ("shift", 2..=3) => (56, 8),
        ("shift", _) => (1, 8),
        ("alternate", k) if k % 2 == 0 => (56, 8),
        ("alternate", _) => (1, 8),
        ("uniform", _) => (1, 63),
        _ => unreachable!(),
    };
    array::from_fn(|i| (i % 4 != 0).then(|| start + rng.draw(width)))
}

fn verify(p: &Field, q: &Field, injected: Option<usize>) {
    let pressure = |x: i32| Pressure::from_m2_per_s2(f64::from(x)).unwrap();
    let result = compare(&p.map(pressure), &q.map(pressure), 0).unwrap();
    assert_eq!(result.conflicts, usize::from(injected.is_some()));
    assert_eq!(result.first, injected);
}

#[derive(Default)]
struct Times {
    setup: Duration,
    update: Duration,
    check: Duration,
    scan: [Duration; 5],
}

fn trial(group: &str, seed: u32, time: &mut [Times; 2]) -> [Costs; 2] {
    let mut learner = Learner::new();
    let mut data = Stream(u64::from(seed));
    let mut shuffle = Stream(u64::from(seed) ^ (1u64 << 63));
    let mut totals = [[0; 5]; 2];
    let p = array::from_fn(|i| (i * i + 3 * i) as i32 + seed as i32);
    for step in 0..10 {
        let phase = usize::from(step >= 2);
        let t = &mut time[phase];
        let now = Instant::now();
        let orders = learner.prepare(&mut shuffle);
        t.setup += now.elapsed();
        for mut order in orders {
            order.sort_unstable();
            assert_eq!(order, array::from_fn(|i| i + 1));
        }
        let faults = generate(group, step, &mut data);
        let fields = faults.map(|failure| {
            let mut q = p.map(|x| x + 7);
            if let Some(i) = failure {
                q[i] += 1;
            }
            q
        });
        let mut seen = [None; N];
        let mut costs = [0; 5];
        for (j, order) in orders.iter().enumerate() {
            let now = Instant::now();
            let observations = fields.each_ref().map(|q| inspect(&p, q, order));
            t.scan[j] += now.elapsed();
            let detected = observations.map(|x| x.0);
            assert_eq!(detected, faults);
            if j == 4 {
                seen = detected;
            }
            costs[j] = observations.iter().map(|x| x.1).sum();
            totals[phase][j] += costs[j];
        }
        let now = Instant::now();
        for (q, fault) in fields.iter().zip(faults) {
            verify(&p, q, fault);
        }
        assert_eq!(costs[4], costs[learner.choice]);
        t.check += now.elapsed();
        let now = Instant::now();
        let inferred = learner.update(&orders, &seen, phase == 0);
        t.update += now.elapsed();
        assert_eq!(inferred, OPTIONS.map(|j| costs[j]));
    }
    totals
}

fn main() {
    println!("group,phase,seed,method,checks,delta_select_minus_method");
    let mut time = [Times::default(), Times::default()];
    for group in ["stable", "shift", "alternate", "uniform"] {
        for seed in 1..=32 {
            for (phase, costs) in trial(group, seed, &mut time).iter().enumerate() {
                for (name, &cost) in LABELS.iter().zip(costs) {
                    let diff = costs[4] as i32 - cost as i32;
                    println!("{group},{phase},{seed},{name},{cost},{diff}");
                }
            }
        }
    }
    for (phase, t) in time.iter().enumerate() {
        eprintln!(
            "phase={phase} setup_ns={} update_ns={} verify_ns={} scan_ns={:?}",
            t.setup.as_nanos(),
            t.update.as_nanos(),
            t.check.as_nanos(),
            t.scan.map(|d| d.as_nanos())
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_single_fault_has_the_rank_cost_and_passing_checks_every_point() {
        let p = [0; N];
        let mut order = ordered(&[0; N]);
        order.reverse();
        assert_eq!(inspect(&p, &[7; N], &order), (None, N - 1));
        for i in 1..N {
            let mut q = [7; N];
            q[i] += 1;
            assert_eq!(inspect(&p, &q, &order), (Some(i), N - i));
            assert_eq!(replay(&order, &[Some(i); N]), N * (N - i));
        }
    }

    #[test]
    fn no_future_feedback_and_frozen_counts_stay_fixed() {
        let mut learner = Learner::new();
        let mut rng = Stream(9);
        let first = learner.prepare(&mut rng);
        assert_eq!(first[4], first[0]);
        learner.update(&first, &[Some(63); N], true);
        assert_eq!(learner.choice, 0);
        let second = learner.prepare(&mut rng);
        assert_eq!(second[2][0], 63);
        learner.update(&second, &[Some(63); N], true);
        let third = learner.prepare(&mut rng);
        assert_eq!(third[4][0], 63);
        learner.update(&third, &[Some(55); N], false);
        let fourth = learner.prepare(&mut rng);
        assert_eq!(fourth[2], third[2]);
        assert_eq!(fourth[3][0], 55);
        learner.update(&fourth, &[Some(55); N], false);
        assert_eq!(learner.choice, 3);
        assert_eq!(learner.prepare(&mut rng)[4][0], 55);
    }

    #[test]
    fn multiple_faults_break_counterfactual_replay() {
        let fixed = ordered(&[0; N]);
        let mut reverse = fixed;
        reverse.reverse();
        let mut q = [7; N];
        q[1] += 1;
        q[63] += 1;
        let observed = inspect(&[0; N], &q, &fixed).0;
        assert_eq!(observed, Some(1));
        assert_eq!(replay(&reverse, &[observed; N]), 63 * N);
        assert_eq!(inspect(&[0; N], &q, &reverse), (Some(63), 1));
    }
}
