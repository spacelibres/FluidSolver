//! Read-only transport of observed predictions. Only force and output arrays are admitted.
use fluid_baseline::{State, Vector, read_force};
use std::{
    env,
    fmt::Write,
    fs,
    io::{self, Read},
};

#[derive(Clone, Copy, Debug)]
struct Map {
    n: usize,
    turn: usize,
    offset: [usize; 3],
}
impl Map {
    fn source(self, i: usize) -> usize {
        let n = self.n;
        let xyz = [i % n, i / n % n, i / n / n];
        let [x, y, z] = [0, 1, 2].map(|j| (xyz[(j + self.turn) % 3] + self.offset[j]) % n);
        x + n * (y + n * z)
    }
    fn vector(self, v: Vector) -> Vector {
        [0, 1, 2].map(|j| v[(j + 3 - self.turn) % 3])
    }
    fn pull(self, field: &[State]) -> Vec<State> {
        (0..field.len())
            .map(|i| {
                let [a, b, c, p] = field[self.source(i)];
                let [u, v, w] = self.vector([a, b, c]);
                [u, v, w, p]
            })
            .collect()
    }
}
struct Memory {
    force: Vec<Vector>,
    field: Vec<State>,
}
fn load(n: usize, slot: usize) -> Memory {
    let root = env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join("reuse_bank")
        .join(n.to_string())
        .join(slot.to_string());
    let (size, force) = read_force(&fs::read_to_string(root.join("force.csv")).unwrap()).unwrap();
    assert_eq!(size, n);
    let raw = fs::read_to_string(root.join("field.csv")).unwrap();
    let mut lines = raw.lines();
    assert_eq!(lines.next(), Some("n,i,j,k,u,v,w,p"));
    let field = lines
        .enumerate()
        .map(|(i, s)| {
            let row = s.split(',').collect::<Vec<_>>();
            assert_eq!(row.len(), 8);
            assert_eq!(
                [0, 1, 2, 3].map(|j| row[j].parse::<usize>().unwrap()),
                [n, i % n, i / n % n, i / n / n]
            );
            let x = [4, 5, 6, 7].map(|j| row[j].parse::<f64>().unwrap());
            assert!(x.iter().all(|v| v.is_finite()));
            x
        })
        .collect::<Vec<_>>();
    assert_eq!(field.len(), force.len());
    Memory { force, field }
}

fn lookup(
    n: usize,
    bank: &[Memory],
    query: &[Vector],
    partial: bool,
) -> Result<Vec<State>, &'static str> {
    let start = if partial { query.len() - n * n } else { 0 };
    let mut chosen: Option<Vec<State>> = None;
    let mut comparisons = 0usize;
    let mut matches = 0;
    let mut spread = 0_f64;
    for (slot, entry) in bank.iter().enumerate() {
        for turn in 0..3 {
            for offset in 0..n.pow(3) {
                let t = Map {
                    n,
                    turn,
                    offset: [offset % n, offset / n % n, offset / n / n],
                };
                if !(start..query.len()).all(|i| {
                    comparisons += 1;
                    t.vector(entry.force[t.source(i)]).map(f64::to_bits)
                        == query[i].map(f64::to_bits)
                }) {
                    continue;
                }
                matches += 1;
                let candidate = t.pull(&entry.field);
                if let Some(ref first) = chosen {
                    for (x, y) in first.iter().flatten().zip(candidate.iter().flatten()) {
                        spread = spread.max((x - y).abs());
                    }
                } else {
                    eprintln!("mapping,{slot},{turn},{offset}");
                    chosen = Some(candidate);
                }
            }
        }
    }
    eprintln!("search,{comparisons},{matches},{spread:e}");
    if !partial && spread > 1e-10 {
        return Err("ambiguous");
    }
    chosen.ok_or("unseen")
}

#[path = "reuse/consensus.rs"]
mod consensus;
#[path = "reuse/increment.rs"]
mod increment;
#[path = "reuse/routing.rs"]
mod routing;
fn main() {
    let method = env::args().nth(1).unwrap();
    assert!(
        matches!(method.as_str(), "reuse" | "plane")
            || increment::accepts(&method)
            || consensus::accepts(&method)
            || routing::accepts(&method)
    );
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let (n, f) = read_force(&input).unwrap();
    assert!(matches!(n, 8 | 16));
    let bank = [load(n, 0), load(n, 1)];
    let candidate = if routing::accepts(&method) {
        routing::predict(n, &bank, &f, &input, &method)
    } else if consensus::accepts(&method) {
        consensus::predict(n, &bank, &f, &method)
    } else if increment::accepts(&method) {
        increment::predict(n, &bank, &f, &method)
    } else {
        lookup(n, &bank, &f, method == "plane")
    };
    let out = match candidate {
        Ok(p) => p,
        Err(reason) => {
            eprintln!("reject,{reason}");
            std::process::exit(2);
        }
    };
    let mut csv = String::from("n,i,j,k,u,v,w,p\n");
    for (i, [u, v, w, p]) in out.iter().enumerate() {
        writeln!(
            csv,
            "{n},{},{},{},{u:e},{v:e},{w:e},{p:e}",
            i % n,
            i / n % n,
            i / n / n
        )
        .unwrap();
    }
    print!("{csv}");
    eprintln!("status,predicted");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shift_and_rotation_preserve_faces() {
        for turn in 0..3 {
            let t = Map {
                n: 4,
                turn,
                offset: [1, 3, 2],
            };
            let mut indices = (0..64).map(|i| t.source(i)).collect::<Vec<_>>();
            indices.sort_unstable();
            assert_eq!(indices, (0..64).collect::<Vec<_>>());
            for i in 0..64 {
                for axis in 0..3 {
                    let ahead = |j: usize, stride: usize| {
                        if j / stride % 4 == 3 {
                            j - 3 * stride
                        } else {
                            j + stride
                        }
                    };
                    let from = [1, 4, 16][axis];
                    let to = [1, 4, 16][(axis + turn) % 3];
                    assert_eq!(t.source(ahead(i, to)), ahead(t.source(i), from));
                }
            }
        }
    }
    #[test]
    fn unobserved_plane_and_inconsistent_memory() {
        let mut query = vec![[0.; 3]; 64];
        let mut bank = [Memory {
            force: query.clone(),
            field: vec![[0.; 4]; 64],
        }];
        query[3][1] = 1e-20;
        assert!(lookup(4, &bank, &query, true).is_ok());
        assert_eq!(lookup(4, &bank, &query, false), Err("unseen"));
        query[3][1] = 0.;
        bank[0].field[0][3] = 1.;
        assert_eq!(lookup(4, &bank, &query, false), Err("ambiguous"));
    }
}
