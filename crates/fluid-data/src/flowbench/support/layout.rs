//! 仅比较相同几何下的十例非零压力序列。相同存值不是相同来源的证明。
pub use super::prism::Prism;
use super::{N, coords, fill, invalid, io, prism};
use std::{collections::BTreeMap, path::Path};

#[derive(Default, Debug)]
pub struct Layout {
    pub sites: usize,
    pub classes: usize,
    pub singleton: usize,
    pub boxes: usize,
    pub face_connected: usize,
    pub wide_connected: usize,
    pub line: [usize; 3],
    pub adjacent: [usize; 3],
    pub span: [usize; 3],
    pub first_disconnected: Option<usize>,
}

fn connected(edges: &[u32]) -> bool {
    let mut seen = 1u32;
    let mut todo = seen;
    while todo != 0 {
        let i = todo.trailing_zeros() as usize;
        todo = (todo & (todo - 1)) | (edges[i] & !seen);
        seen |= edges[i];
    }
    seen.count_ones() as usize == edges.len()
}

impl Layout {
    fn add(&mut self, sites: &[usize]) -> io::Result<()> {
        if !(1..=31).contains(&sites.len())
            || sites.windows(2).any(|w| w[0] >= w[1])
            || sites.last().is_some_and(|&i| i >= N.pow(3))
        {
            return Err(invalid("同序列位置须有序且不重复，最多 31 项"));
        }
        self.classes += 1;
        self.sites += sites.len();
        if sites.len() == 1 {
            self.singleton += 1;
            return Ok(());
        }
        let v: Vec<_> = sites.iter().map(|&i| coords(i, N)).collect();
        let mut span = [0usize; 3];
        let mut face = [0u32; 31];
        let mut wide = face;
        for (i, a) in v.iter().enumerate() {
            for (j, b) in v[..i].iter().enumerate() {
                let delta: [usize; 3] = std::array::from_fn(|k| a[k].abs_diff(b[k]));
                for k in 0..3 {
                    span[k] = span[k].max(delta[k]);
                }
                if delta.iter().sum::<usize>() == 1 {
                    face[i] |= 1 << j;
                    face[j] |= 1 << i;
                    for (count, d) in self.adjacent.iter_mut().zip(delta) {
                        *count += d;
                    }
                }
                if delta.iter().all(|&d| d <= 1) {
                    wide[i] |= 1 << j;
                    wide[j] |= 1 << i;
                }
            }
        }
        for k in 0..3 {
            self.span[k] = self.span[k].max(span[k]);
            self.line[k] += usize::from(span[k] > 0 && span.iter().sum::<usize>() == span[k]);
        }
        let full = span.map(|x| x + 1).iter().product::<usize>() == sites.len();
        let close = connected(&face[..sites.len()]);
        let loose = connected(&wide[..sites.len()]);
        if (full && !close) || (close && !loose) {
            return Err(invalid("连通条件矛盾"));
        }
        self.boxes += usize::from(full);
        self.face_connected += usize::from(close);
        self.wide_connected += usize::from(loose);
        if !loose {
            self.first_disconnected = Some(
                self.first_disconnected
                    .map_or(sites[0], |s| s.min(sites[0])),
            );
        }
        Ok(())
    }
}

pub fn audit_at(root: &Path) -> io::Result<(Layout, Vec<Prism>)> {
    let fill::Input { sdf, fields, .. } = fill::read(root)?;
    let mut groups = BTreeMap::<[u32; 10], Vec<usize>>::new();
    let mut direct = [0usize; 3];
    let inside = |i: usize| sdf[i] < 0. && fields[0][i] != 0.;
    for i in 0..sdf.len() {
        if inside(i) {
            let key = std::array::from_fn(|j| fields[j][i].to_bits());
            groups.entry(key).or_default().push(i);
            for (a, step) in [N * N, N, 1].into_iter().enumerate() {
                let j = i + step;
                if (i / step) % N < N - 1 && inside(j) && fields.iter().all(|f| f[i] == f[j]) {
                    direct[a] += 1;
                }
            }
        }
    }
    let mut r = Layout::default();
    for v in groups.values() {
        r.add(v)?;
    }
    if (r.sites, r.classes, r.adjacent) != (70640, 8720, direct) {
        return Err(invalid("位置、类数或面邻接复算不符"));
    }
    let mut rows = Vec::new();
    for axis in 0..3 {
        for d in [127, 128] {
            rows.push(prism::audit(&sdf, axis, d)?);
        }
    }
    Ok((r, rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn face_corner_line_and_no_row_wrap() {
        let mut r = Layout::default();
        r.add(&[0]).unwrap();
        r.add(&[0, 1, N, N + 1]).unwrap();
        r.add(&[0, N + 1]).unwrap();
        r.add(&[N - 1, N]).unwrap();
        r.add(&[0, N * N, 3 * N * N]).unwrap();
        assert_eq!(r.singleton, 1);
        assert_eq!((r.boxes, r.face_connected, r.wide_connected), (1, 1, 2));
        assert_eq!(r.line, [1, 0, 0]);
        assert_eq!(r.adjacent, [1, 2, 2]);
        assert_eq!(r.span, [3, 1, 127]);
        assert_eq!(r.first_disconnected, Some(0));
        assert!(r.add(&[2, 2]).is_err());
        assert!(r.add(&[N.pow(3)]).is_err());
    }
}
