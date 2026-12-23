//! The outlines of the pieces: a walk along the edge of the material between the grid points, with
//! the edge placed by the distance on each side, then fewer points and sharp corners again.
//! Provenance: marching squares and the Douglas-Peucker line simplification (Douglas and Peucker
//! 1973), both published; our own code.

use std::collections::HashSet;

use crate::field::{Field, Node, T};
use crate::geom::{P, area, cross, dist, seg_dist, sub};

/// One closed outline: the point of the grid that it started at (material), and its points.
/// Counterclockwise round a piece, clockwise round a hole in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Loop {
    pub from: Node,
    pub pts: Vec<P>,
    pub area: f64,
}

/// Where the edge is between the material point `l` and its neighbour `r`.
fn edge(f: &Field, l: Node, r: Node) -> P {
    let a = f.point(l);
    if !f.on_sheet(r) {
        return a;
    }
    let (va, vb) = (f.value(l), f.value(r));
    let t = if va - vb > 0.0 { va / (va - vb) } else { 0.0 };
    let b = f.point(r);
    [0, 1].map(|k| a[k] + (b[k] - a[k]) * t.clamp(0.0, 1.0))
}

/// The walk along one edge, the material on its left, from the points `l` and `r`.
fn walk(f: &Field, start: (Node, Node), seen: &mut HashSet<Node>) -> Vec<P> {
    let (mut l, mut r) = start;
    let mut pts: Vec<P> = Vec::new();
    loop {
        // The same start as [`loops`] uses: material with none on its left.
        if r == (l.0 - 1, l.1) {
            seen.insert(l);
        }
        let p = edge(f, l, r);
        if pts.last().is_none_or(|q| dist(*q, p) > 1e-9) {
            pts.push(p);
        }
        let d = (l.1 - r.1, r.0 - l.0);
        let (fl, fr) = ((l.0 + d.0, l.1 + d.1), (r.0 + d.0, r.1 + d.1));
        (l, r) = if !f.material(fl) {
            (l, fl)
        } else if !f.material(fr) {
            (fl, fr)
        } else {
            (fr, r)
        };
        if (l, r) == start {
            break;
        }
    }
    while pts.len() > 1 && dist(pts[0], pts[pts.len() - 1]) <= 1e-9 {
        pts.pop();
    }
    pts
}

/// All the outlines, from the bottom row of the sheet up.
pub fn loops(f: &Field) -> Vec<Loop> {
    let mut starts: Vec<Node> = Vec::new();
    for t in 0..f.tiles[0] * f.tiles[1] {
        let corner = (((t % f.tiles[0]) * T) as i64, ((t / f.tiles[0]) * T) as i64);
        // Without a cut in it, a tile has an edge of the material only at its left column.
        let wide = if f.kept.contains_key(&(t as u32)) {
            T
        } else {
            1
        };
        for j in 0..T as i64 {
            for i in 0..wide as i64 {
                let n = (corner.0 + i, corner.1 + j);
                if f.material(n) && !f.material((n.0 - 1, n.1)) {
                    starts.push(n);
                }
            }
        }
    }
    starts.sort_by_key(|n| (n.1, n.0));
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for n in starts {
        if seen.contains(&n) {
            continue;
        }
        let raw = walk(f, (n, (n.0 - 1, n.1)), &mut seen);
        let pts = sharpen(simplify(&raw, 0.04 * f.cell()), f.cell());
        if pts.len() >= 3 {
            let area = area(&pts);
            out.push(Loop { from: n, pts, area });
        }
    }
    out
}

/// Fewer points, each left out point at most `tol` from the new line. `p` is closed.
pub fn simplify(p: &[P], tol: f64) -> Vec<P> {
    if p.len() < 4 {
        return p.to_vec();
    }
    // The farthest point from the first one is a safe second end.
    let far = (0..p.len())
        .max_by(|a, b| dist(p[*a], p[0]).total_cmp(&dist(p[*b], p[0])))
        .unwrap_or(0);
    let mut closed = p.to_vec();
    closed.push(p[0]);
    let mut keep = vec![false; closed.len()];
    keep[0] = true;
    keep[far] = true;
    let mut todo = vec![(0, far), (far, closed.len() - 1)];
    while let Some((a, b)) = todo.pop() {
        let worst = (a + 1..b)
            .map(|i| (i, seg_dist(closed[i], closed[a], closed[b])))
            .max_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((i, d)) = worst
            && d > tol
        {
            keep[i] = true;
            todo.push((a, i));
            todo.push((i, b));
        }
    }
    let kept = (0..p.len()).filter(|i| keep[*i]).map(|i| p[i]).collect();
    drop_start(kept, tol)
}

/// The start of the walk is an accident: it goes when it lies on the line past it.
fn drop_start(mut p: Vec<P>, tol: f64) -> Vec<P> {
    let n = p.len();
    if n > 3 && seg_dist(p[0], p[n - 1], p[1]) <= tol {
        p.remove(0);
    }
    p
}

/// A sharp corner of the edge falls between grid points, so it comes out with a short side across
/// it. Two long sides with such a piece between them meet in their corner again.
fn sharpen(p: Vec<P>, cell: f64) -> Vec<P> {
    let n = p.len();
    if n < 4 {
        return p;
    }
    let side = |i: usize| (p[i % n], p[(i + 1) % n]);
    let len = |i: usize| dist(side(i).0, side(i).1);
    let long = |i: usize| len(i) >= 3.0 * cell;
    let Some(first) = (0..n).find(|i| long(*i)) else {
        return p;
    };
    let mut out = Vec::with_capacity(n);
    let mut i = first;
    // Each turn of the loop is at the end of a side that is kept.
    while i < first + n {
        let (mut k, mut short) = (i + 1, 0.0);
        while k < i + 4 && k < first + n && !long(k) {
            short += len(k);
            k += 1;
        }
        let corner = (long(i) && long(k) && k > i + 1 && short < 2.2 * cell)
            .then(|| meet(side(i), side(k)))
            .flatten()
            .filter(|c| {
                let near = |q: P| dist(*c, q) < 1.5 * cell;
                near(side(i).1)
                    && near(side(k).0)
                    && (i + 1..k).any(|s| seg_dist(*c, side(s).0, side(s).1) < 0.75 * cell)
            });
        match corner {
            Some(c) => {
                out.push(c);
                i = k;
            }
            None => {
                out.push(side(i).1);
                i += 1;
            }
        }
    }
    out
}

/// Where the lines through two sides meet, when they are not near to parallel.
fn meet((a, b): (P, P), (c, d): (P, P)) -> Option<P> {
    let (u, v) = (sub(b, a), sub(d, c));
    let den = cross(u, v);
    if den.abs() < 0.2 * dist(a, b) * dist(c, d) {
        return None;
    }
    let t = cross(sub(c, a), v) / den;
    Some([a[0] + u[0] * t, a[1] + u[1] * t])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_corner_is_sharp_again_and_a_real_chamfer_stays() {
        let cut = vec![
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 9.95],
            [9.95, 10.0],
            [0.0, 10.0],
        ];
        let p = sharpen(cut, 0.1);
        assert_eq!(p.len(), 4);
        assert!(p.iter().any(|q| dist(*q, [10.0, 10.0]) < 1e-9), "{p:?}");
        let real = vec![
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 9.0],
            [9.0, 10.0],
            [0.0, 10.0],
        ];
        assert_eq!(sharpen(real, 0.1).len(), 5);
    }

    #[test]
    fn points_on_a_line_go_and_corners_stay() {
        let mut p = Vec::new();
        for i in 0..40 {
            p.push([i as f64, 0.0]);
        }
        for i in 0..40 {
            p.push([40.0, i as f64]);
        }
        p.push([40.0, 40.0]);
        assert_eq!(simplify(&p, 1e-6), [[0.0, 0.0], [40.0, 0.0], [40.0, 40.0]]);
    }
}
