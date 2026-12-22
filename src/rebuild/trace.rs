//! Connected regions of grid cells and the closed loops of cell sides round them.
//! Provenance: our own code (flood fill and boundary following, textbook).

/// A grid of region numbers, 0 for no region.
pub struct Regions {
    pub nx: usize,
    pub ny: usize,
    pub id: Vec<u32>,
    pub count: u32,
}

/// One side of a cell: 0 is -Y, 1 is +X, 2 is +Y, 3 is -X. The cell is on the left of the side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Side {
    pub i: usize,
    pub j: usize,
    pub dir: u8,
}

impl Regions {
    /// The regions of the cells that `inside` takes; cells connect over their sides.
    pub fn new(nx: usize, ny: usize, inside: impl Fn(usize) -> bool) -> Regions {
        let mut r = Regions {
            nx,
            ny,
            id: vec![0; nx * ny],
            count: 0,
        };
        let mut stack = Vec::new();
        for k in 0..nx * ny {
            if r.id[k] != 0 || !inside(k) {
                continue;
            }
            r.count += 1;
            r.id[k] = r.count;
            stack.push(k);
            while let Some(c) = stack.pop() {
                for dir in 0..4 {
                    let Some((i, j)) = r.step(c % nx, c / nx, dir) else {
                        continue;
                    };
                    let n = j * nx + i;
                    if r.id[n] == 0 && inside(n) {
                        r.id[n] = r.count;
                        stack.push(n);
                    }
                }
            }
        }
        r
    }

    /// The cell over a side, when it is in the grid.
    pub fn step(&self, i: usize, j: usize, dir: u8) -> Option<(usize, usize)> {
        let (i, j) = match dir {
            0 => (i, j.checked_sub(1)?),
            1 => (i + 1, j),
            2 => (i, j + 1),
            _ => (i.checked_sub(1)?, j),
        };
        (i < self.nx && j < self.ny).then_some((i, j))
    }

    /// The cell over the side, when it is in the same region.
    fn same(&self, i: usize, j: usize, dir: u8) -> Option<(usize, usize)> {
        let (a, b) = self.step(i, j, dir)?;
        (self.id[b * self.nx + a] == self.id[j * self.nx + i]).then_some((a, b))
    }

    fn next(&self, s: Side) -> Side {
        let left = (s.dir + 1) % 4;
        let Some((i, j)) = self.same(s.i, s.j, left) else {
            return Side { dir: left, ..s };
        };
        match self.same(i, j, s.dir) {
            None => Side { i, j, dir: s.dir },
            Some((i, j)) => Side {
                i,
                j,
                dir: (s.dir + 3) % 4,
            },
        }
    }

    /// The cell of each region with the most steps to a side of the region.
    pub fn middles(&self) -> Vec<usize> {
        let at = |k: usize| (k % self.nx, k / self.nx);
        let mut steps = vec![0u32; self.id.len()];
        let mut best = vec![(0u32, 0usize); self.count as usize];
        let relax = |steps: &mut [u32], k: usize, dirs: [u8; 2]| {
            let (i, j) = at(k);
            dirs.into_iter()
                .map(|d| {
                    self.same(i, j, d)
                        .map_or(1, |(a, b)| steps[b * self.nx + a] + 1)
                })
                .fold(u32::MAX, u32::min)
        };
        for k in 0..self.id.len() {
            steps[k] = relax(&mut steps, k, [0, 3]);
        }
        for k in (0..self.id.len()).rev() {
            steps[k] = steps[k].min(relax(&mut steps, k, [1, 2]));
            if let Some(b) = (self.id[k] as usize)
                .checked_sub(1)
                .and_then(|n| best.get_mut(n))
                && steps[k] > b.0
            {
                *b = (steps[k], k);
            }
        }
        best.into_iter().map(|(_, k)| k).collect()
    }

    /// The loops of each region, by region number less 1. The region is on the left.
    pub fn loops(&self) -> Vec<Vec<Vec<Side>>> {
        let mut out = vec![Vec::new(); self.count as usize];
        let mut seen = vec![0u8; self.id.len()];
        for k in (0..self.id.len()).filter(|&k| self.id[k] != 0) {
            for dir in 0..4 {
                let first = Side {
                    i: k % self.nx,
                    j: k / self.nx,
                    dir,
                };
                if seen[k] & (1 << dir) != 0 || self.same(first.i, first.j, dir).is_some() {
                    continue;
                }
                let mut l = Vec::new();
                let mut s = first;
                loop {
                    seen[s.j * self.nx + s.i] |= 1 << s.dir;
                    l.push(s);
                    s = self.next(s);
                    if s == first {
                        break;
                    }
                }
                out[self.id[k] as usize - 1].push(l);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_and_a_cell_that_touches_it_at_a_corner() {
        let rows = ["###..", "#.#..", "###..", "...#."];
        let r = Regions::new(5, 4, |k| rows[k / 5].as_bytes()[k % 5] == b'#');
        assert_eq!(r.count, 2);
        let l = r.loops();
        let mut n: Vec<usize> = l[0].iter().map(Vec::len).collect();
        n.sort_unstable();
        assert_eq!(n, [4, 12]);
        assert_eq!(l[1].len(), 1);
        // In a full block the middle is the centre cell.
        assert_eq!(Regions::new(5, 5, |_| true).middles(), [12]);
    }
}
