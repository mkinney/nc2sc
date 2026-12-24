//! Connected regions of grid cells and the closed loops of cell sides round them. Only the cells of
//! the regions asked for are visited, so a small cut in a large grid is quick (#96).
//! Provenance: our own code (flood fill and boundary following, textbook).

use std::ops::Range;

/// A grid of region numbers, 0 for no region.
pub struct Regions {
    pub nx: usize,
    pub ny: usize,
    id: Vec<u32>,
    /// The work of [`Regions::middle`] and [`Regions::loops`]; zero outside of them.
    steps: Vec<u32>,
    seen: Vec<u8>,
    /// The place in `runs` of each region number less 1.
    rank: Vec<usize>,
    /// The cells of each region as runs along X, by row and then by column; the regions by their
    /// first cell.
    pub runs: Vec<Vec<Range<usize>>>,
}

/// One side of a cell: 0 is -Y, 1 is +X, 2 is +Y, 3 is -X. The cell is on the left of the side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Side {
    pub i: usize,
    pub j: usize,
    pub dir: u8,
}

impl Regions {
    pub fn new(nx: usize, ny: usize) -> Regions {
        Regions {
            nx,
            ny,
            id: vec![0; nx * ny],
            steps: vec![0; nx * ny],
            seen: vec![0; nx * ny],
            rank: Vec::new(),
            runs: Vec::new(),
        }
    }

    /// Finds the regions of the cells that `inside` takes and that hold one of the `seeds`; cells
    /// connect over their sides. The regions of the last call go.
    pub fn find(&mut self, seeds: &[u32], inside: impl Fn(usize) -> bool) {
        for run in std::mem::take(&mut self.runs).into_iter().flatten() {
            self.id[run].fill(0);
        }
        for k in seeds.iter().map(|k| *k as usize) {
            if self.id[k] != 0 || !inside(k) {
                continue;
            }
            let n = self.runs.len() as u32 + 1;
            let mut all = vec![self.run(k, n, &inside)];
            let mut next = 0;
            while let Some(run) = all.get(next).cloned() {
                next += 1;
                let below = run.start.checked_sub(self.nx).map(|a| a..run.end - self.nx);
                let above = run.start + self.nx..run.end + self.nx;
                for row in below
                    .into_iter()
                    .chain((above.end <= self.id.len()).then_some(above))
                {
                    let mut k = row.start;
                    while k < row.end {
                        if self.id[k] == 0 && inside(k) {
                            let new = self.run(k, n, &inside);
                            k = new.end;
                            all.push(new);
                        }
                        k += 1;
                    }
                }
            }
            all.sort_unstable_by_key(|r| r.start);
            self.runs.push(all);
        }
        self.runs
            .sort_unstable_by_key(|r| r.first().map(|r| r.start));
        self.rank = vec![0; self.runs.len()];
        for (at, first) in self
            .runs
            .iter()
            .enumerate()
            .filter_map(|(at, r)| Some((at, r.first()?)))
        {
            self.rank[self.id[first.start] as usize - 1] = at;
        }
    }

    /// The cells beside `k` in its row that `inside` takes, `k` too: they become region `n`.
    fn run(&mut self, k: usize, n: u32, inside: &impl Fn(usize) -> bool) -> Range<usize> {
        let row = k - k % self.nx;
        let start = (row..k)
            .rev()
            .take_while(|c| inside(*c))
            .last()
            .unwrap_or(k);
        let end = (k + 1..row + self.nx)
            .find(|c| !inside(*c))
            .unwrap_or(row + self.nx);
        self.id[start..end].fill(n);
        start..end
    }

    /// The region of a cell, when it is in one.
    pub fn of(&self, k: usize) -> Option<usize> {
        let n = (self.id[k] as usize).checked_sub(1)?;
        self.rank.get(n).copied()
    }

    /// How many cells all the regions have.
    pub fn size(&self) -> usize {
        self.runs.iter().flatten().map(|r| r.len()).sum()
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

    /// The cells below and above are both in the region of the cell.
    fn inner(&self, k: usize) -> bool {
        let id = Some(&self.id[k]);
        k >= self.nx && self.id.get(k - self.nx) == id && self.id.get(k + self.nx) == id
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

    /// The cell of region `n` with the most steps to a side of the region.
    pub fn middle(&mut self, n: usize) -> usize {
        let Some(id) = self.runs[n].first().map(|r| self.id[r.start]) else {
            return 0;
        };
        let (ids, steps, nx) = (&self.id, &mut self.steps, self.nx);
        for run in &self.runs[n] {
            let mut left = 0;
            for k in run.clone() {
                let below = k.checked_sub(nx).filter(|o| ids[*o] == id);
                left = below.map_or(0, |o| steps[o]).min(left) + 1;
                steps[k] = left;
            }
        }
        let mut best = (0, 0);
        for run in self.runs[n].iter().rev() {
            let mut right = 0;
            for k in run.clone().rev() {
                let above = ids.get(k + nx).filter(|o| **o == id);
                right = (above.map_or(0, |_| steps[k + nx]).min(right) + 1).min(steps[k]);
                steps[k] = right;
                if right > best.0 {
                    best = (right, k);
                }
            }
        }
        for run in &self.runs[n] {
            steps[run.clone()].fill(0);
        }
        best.1
    }

    /// The loops of region `n`, the outer one first. The region is on the left.
    pub fn loops(&mut self, n: usize) -> Vec<Vec<Side>> {
        let mut out = Vec::new();
        let runs = std::mem::take(&mut self.runs[n]);
        // A cell that is not at the end of its run has the region on its left and its right.
        let cells = runs.iter().flat_map(|run| {
            let (a, b) = (run.start, run.end - 1);
            run.clone().map(move |k| (k, k == a || k == b))
        });
        for (k, end) in cells {
            if !end && self.inner(k) {
                continue;
            }
            for dir in 0..4 {
                let first = Side {
                    i: k % self.nx,
                    j: k / self.nx,
                    dir,
                };
                if self.seen[k] & (1 << dir) != 0 || self.same(first.i, first.j, dir).is_some() {
                    continue;
                }
                let mut l = Vec::new();
                let mut s = first;
                loop {
                    self.seen[s.j * self.nx + s.i] |= 1 << s.dir;
                    l.push(s);
                    s = self.next(s);
                    if s == first {
                        break;
                    }
                }
                out.push(l);
            }
        }
        for run in &runs {
            self.seen[run.clone()].fill(0);
        }
        self.runs[n] = runs;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_and_a_cell_that_touches_it_at_a_corner() {
        let rows = ["###..", "#.#..", "###..", "...#."];
        let mut r = Regions::new(5, 4);
        let inside = |k: usize| rows[k / 5].as_bytes()[k % 5] == b'#';
        // The last cell first: the regions still come by their first cell.
        let all: Vec<u32> = (0..20).rev().collect();
        // Twice: nothing of the first time is left.
        for _ in 0..2 {
            r.find(&all, inside);
            assert_eq!((r.runs.len(), r.size()), (2, 9));
            assert_eq!([r.of(0), r.of(18), r.of(4)], [Some(0), Some(1), None]);
            let n: Vec<usize> = r.loops(0).iter().map(Vec::len).collect();
            assert_eq!(n, [12, 4]);
            assert_eq!(r.loops(1).len(), 1);
        }
        // Only the region of the seed.
        r.find(&[18], inside);
        assert_eq!((r.runs.len(), r.size(), r.of(18)), (1, 1, Some(0)));
        // In a full block the middle is the centre cell.
        let mut r = Regions::new(5, 5);
        r.find(&[3], |_| true);
        assert_eq!(r.middle(0), 12);
    }
}
