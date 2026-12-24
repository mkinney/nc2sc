//! The bucket index of one floor level: which tool paths reach each bucket of a grid over the stock.
//! Its size is counted, and refused when it is too large, before any of it is made (#96).
//! Provenance: our own code; a counting sort into one list, elementary.

use crate::catalog::tr;

/// Most entries of the index of one level: 2 GB. A program of the most moves that are read (#38) may
/// have 125 of them for each move.
pub const MAX_ENTRIES: u64 = 500_000_000;

/// The smallest size of a bucket (mm).
const BUCKET: f64 = 2.0;
/// Most buckets along one side: a large stock gets larger buckets.
const MAX_BUCKETS: f64 = 512.0;

/// The size of the buckets over a stock of this size in X and Y (mm).
pub fn bucket_size(size: [f64; 2]) -> f64 {
    (size[0].max(size[1]) / MAX_BUCKETS).max(BUCKET)
}

/// Which of `n` buckets the distance `d` from the first one is in, the nearest one outside of them.
pub fn place(d: f64, bucket: f64, n: usize) -> usize {
    (d / bucket).floor().clamp(0.0, (n - 1) as f64) as usize
}

/// The buckets that a path reaches: the first and the last column, the first and the last row.
pub type Span = [usize; 4];

/// The entries that the paths need together; an error when it is over [`MAX_ENTRIES`].
pub fn entries(spans: &[Span]) -> Result<u64, String> {
    let one = |[i0, i1, j0, j1]: &Span| ((i1 - i0 + 1) * (j1 - j0 + 1)) as u64;
    let sum = spans.iter().map(one).sum();
    if sum > MAX_ENTRIES {
        return Err(tr!("rebuild.stops_index_too_large", max = MAX_ENTRIES));
    }
    Ok(sum)
}

#[derive(Debug)]
pub struct Buckets {
    /// Where the entries of each bucket start in `ids`, and where the last ones end.
    start: Vec<usize>,
    ids: Vec<u32>,
}

impl Buckets {
    /// The index of a grid of `nx` by `ny` buckets. Ask [`entries`] first if it fits.
    pub fn new(spans: &[Span], nx: usize, ny: usize) -> Buckets {
        let each = |[i0, i1, j0, j1]: Span| {
            (j0..=j1).flat_map(move |j| (i0..=i1).map(move |i| j * nx + i))
        };
        // `next[b + 1]` is where the next entry of the bucket `b` goes.
        let mut next = vec![0usize; nx * ny + 2];
        for b in spans.iter().flat_map(|s| each(*s)) {
            next[b + 2] += 1;
        }
        for b in 2..next.len() {
            next[b] += next[b - 1];
        }
        let mut ids = vec![0u32; next[nx * ny + 1]];
        for (id, s) in spans.iter().enumerate() {
            for b in each(*s) {
                ids[next[b + 1]] = id as u32;
                next[b + 1] += 1;
            }
        }
        next.pop();
        Buckets { start: next, ids }
    }

    /// The numbers of the paths that reach the bucket `b`, the first path first.
    pub fn at(&self, b: usize) -> &[u32] {
        &self.ids[self.start[b]..self.start[b + 1]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_bucket_has_its_paths_in_their_order() {
        let spans = [[0, 1, 0, 0], [1, 2, 0, 1], [1, 1, 0, 1]];
        let b = Buckets::new(&spans, 3, 2);
        let all: Vec<&[u32]> = (0..6).map(|k| b.at(k)).collect();
        let none: &[u32] = &[];
        assert_eq!(all, [&[0][..], &[0, 1, 2], &[1], none, &[1, 2], &[1]]);
        assert_eq!(entries(&spans), Ok(8));
    }

    #[test]
    fn an_index_that_is_too_large_is_refused_before_it_is_made() {
        // 80,000 paths over all of the 512 by 512 buckets: 84 GB.
        let e = entries(&vec![[0, 511, 0, 511]; 80_000]).unwrap_err();
        assert!(e.contains("500000000") && e.contains("--rebuild"), "{e}");
    }
}
