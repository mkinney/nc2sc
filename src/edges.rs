//! The columns that a proper cut (at feed, with the spindle on) had at exactly its radius and left
//! standing (#119). Rounding decides if a tool takes such a column, so a later pass with its edge at
//! the same place can take it with no metal in its way. A column that no such cut had at its edge is
//! metal, also when the column beside it is down. Provenance: our own geometry on our Z-dexel stock.

use std::collections::HashMap;

use crate::dexel::ON_RADIUS;
use crate::sim::TOUCH_MM;
use crate::tools::Tool;

/// Two ways from a column to the axis are the same when their cosine is this near to 1 (about
/// 0.08 degrees): the nearest point of a piece of a move can be off by the rounding of its end.
const SAME_WAY: f64 = 1e-6;

/// A tool at exactly its radius from the centre of a column.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Edge {
    /// From the column to the tool's axis, of length 1: the side that the tool is on.
    way: [f64; 2],
    /// The lowest height of the tool's edge at the column.
    z: f64,
}

impl Edge {
    /// The edge of `tool` at the column (x, y) on a move from `q0` to `q1`, when the column is within
    /// [`ON_RADIUS`] of its radius and no nearer at any time.
    pub(crate) fn of(
        tool: &Tool,
        [q0, q1]: [[f64; 3]; 2],
        (x, y): (f64, f64),
        bottom: f64,
    ) -> Option<Edge> {
        let r = tool.radius();
        let (ux, uy) = (q1[0] - q0[0], q1[1] - q0[1]);
        let uu = ux * ux + uy * uy;
        let still = uu < 1e-18;
        let s = if still {
            0.0
        } else {
            (((x - q0[0]) * ux + (y - q0[1]) * uy) / uu).clamp(0.0, 1.0)
        };
        let (dx, dy) = (q0[0] + s * ux - x, q0[1] + s * uy - y);
        let d = dx.hypot(dy);
        if (d - r).abs() > ON_RADIUS || d == 0.0 {
            return None;
        }
        let tip = if still {
            q0[2].min(q1[2])
        } else {
            q0[2] + s * (q1[2] - q0[2])
        };
        Some(Edge {
            way: [dx / d, dy / d],
            z: (tip + tool.profile(d.min(r))?).max(bottom),
        })
    }
}

/// The edges of the proper cuts, by column.
#[derive(Debug, Clone, Default)]
pub(crate) struct Edges(HashMap<usize, Vec<Edge>>);

impl Edges {
    fn same(a: &Edge, b: &Edge) -> bool {
        a.way[0] * b.way[0] + a.way[1] * b.way[1] > 1.0 - SAME_WAY
    }

    /// A proper cut left column `k` at its edge.
    pub(crate) fn keep(&mut self, k: usize, edge: Edge) {
        let all = self.0.entry(k).or_default();
        match all.iter_mut().find(|e| Self::same(e, &edge)) {
            Some(e) => e.z = e.z.min(edge.z),
            None => all.push(edge),
        }
    }

    /// A proper cut had its edge here, from the same side and as deep: no metal is in the way.
    pub(crate) fn has(&self, k: usize, edge: &Edge) -> bool {
        let mut all = self.0.get(&k).into_iter().flatten();
        all.any(|e| Self::same(e, edge) && e.z <= edge.z + TOUCH_MM)
    }

    /// A proper cut had its edge at column `k`, on any side.
    pub(crate) fn at(&self, k: usize) -> bool {
        self.0.contains_key(&k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::parse_table;

    #[test]
    fn an_edge_excuses_only_its_own_side_and_depth() {
        let tools = parse_table("1 flat 6\n2 flat 10\n").unwrap();
        // The column at X0 Y0, with the edge of the tool at it from Y+ or from Y-.
        let edge = |t: u32, y: f64, z: f64| {
            Edge::of(&tools[&t], [[-5.0, y, z], [5.0, y, z]], (0.0, 0.0), -10.0)
        };
        assert!(edge(1, 3.0 + 1e-6, -8.0).is_none());
        assert!(edge(1, 3.0 - 1e-6, -8.0).is_none());
        let mut edges = Edges::default();
        edges.keep(7, edge(1, 3.0, -8.0).unwrap());
        let has = |k, e: Option<Edge>| edges.has(k, &e.unwrap());
        assert!(has(7, edge(1, 3.0, -8.0)) && has(7, edge(1, 3.0, -4.0)));
        // Any tool along the same wall.
        assert!(has(7, edge(2, 5.0, -8.0)));
        // Another column, deeper, and a thin wall from its other side.
        assert!(!has(8, edge(1, 3.0, -8.0)));
        assert!(!has(7, edge(1, 3.0, -8.1)));
        assert!(!has(7, edge(1, -3.0, -8.0)));
    }
}
