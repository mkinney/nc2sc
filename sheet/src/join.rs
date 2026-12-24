//! Which points of the sheet hang together, now and before each cut. The cuts are put back from the
//! last to the first, so the pieces join again: a cut that joins two pieces is the one that parts
//! them, and a cut in a piece that no longer hangs on the sheet's edge is a cut in a loose piece.
//! Provenance: union-find with the changes taken in reverse order, elementary; our own code.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

use crate::cuts::Cut;
use crate::field::{Field, NEVER, Node, T};

/// The pieces of the sheet as sets of points; a tile that no cut passes is one point.
pub struct Join {
    up: Vec<u32>,
    points: Vec<u32>,
    /// The piece reaches the edge of the sheet.
    held: Vec<bool>,
    /// A part of the last state is in the piece.
    part: Vec<bool>,
    tiles: usize,
}

/// What one cut does to the pieces.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Effect {
    /// The cut parts pieces from each other.
    pub parts: bool,
    /// The pieces (roots of the last state) that this cut is the last to let go.
    pub frees: Vec<u32>,
    /// It cuts in a piece that was loose already.
    pub in_loose: bool,
    /// After it let a part go, it cuts on in that part.
    pub in_own: bool,
    /// It lets a piece go that hangs on nothing, also when a later cut goes through that piece.
    pub drops: bool,
    /// How far it cuts with its full width in a piece that was loose before it (mm).
    pub into_loose: f64,
    /// After it let a part go, and after a stop at which that part was loose, it cuts on in it.
    pub in_own_held: bool,
    /// The steps that cut on in a part that it let go: where each one begins (mm), its points, and
    /// whether a stop came before.
    pub own: Vec<(f64, u32, bool)>,
    /// Where a piece comes free, as the way along the path (mm), with its root in the last state;
    /// no root when a later cut goes through the piece.
    pub releases: Vec<(f64, Option<u32>)>,
    /// The stretches of the path (mm) that cut with the full width in what hangs on the edge.
    pub solid: Vec<[f64; 2]>,
    /// The stretches that cut with the full width in a piece that hangs on nothing, and that no stop
    /// has looked at.
    pub inside: Vec<[f64; 2]>,
    /// It takes away no material.
    pub nothing: bool,
}

const NEAR: [Node; 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

impl Join {
    /// The pieces after the last cut.
    pub fn new(f: &Field) -> Join {
        let tiles = f.tiles[0] * f.tiles[1];
        let n = tiles + f.edge.len();
        let mut j = Join {
            up: (0..n as u32).collect(),
            points: vec![1; n],
            held: vec![false; n],
            part: vec![false; n],
            tiles,
        };
        for t in 0..tiles {
            let (tx, ty) = (t % f.tiles[0], t / f.tiles[0]);
            let corner = ((tx * T) as i64, (ty * T) as i64);
            if f.kept.contains_key(&(t as u32)) {
                for k in 0..T * T {
                    let n = (corner.0 + (k % T) as i64, corner.1 + (k / T) as i64);
                    j.link(f, n, &NEAR[..2]);
                }
                continue;
            }
            j.points[t] = (T * T) as u32;
            j.held[t] = tx == 0 || ty == 0 || tx + 1 == f.tiles[0] || ty + 1 == f.tiles[1];
            // An uncut tile hangs together, so its right and upper sides join what is beside them.
            for (d, count) in [((1, 0), f.tiles[0]), ((0, 1), f.tiles[1])] {
                let at = if d.0 == 1 { tx } else { ty };
                if at + 1 >= count {
                    continue;
                }
                let beside = t + if d.0 == 1 { 1 } else { f.tiles[0] };
                if !f.kept.contains_key(&(beside as u32)) {
                    j.unite(t as u32, beside as u32);
                    continue;
                }
                for s in 0..T as i64 {
                    let n = if d.0 == 1 {
                        (corner.0 + T as i64 - 1, corner.1 + s)
                    } else {
                        (corner.0 + s, corner.1 + T as i64 - 1)
                    };
                    j.link(f, n, &[d]);
                }
            }
        }
        j
    }

    fn id(&self, f: &Field, n: Node) -> u32 {
        match f.index(n) {
            Some(i) => (self.tiles + i) as u32,
            None => f.place(n).0,
        }
    }

    fn root(&mut self, mut a: u32) -> u32 {
        while self.up[a as usize] != a {
            let next = self.up[self.up[a as usize] as usize];
            self.up[a as usize] = next;
            a = next;
        }
        a
    }

    fn unite(&mut self, a: u32, b: u32) -> u32 {
        let (mut a, mut b) = (self.root(a), self.root(b));
        if a == b {
            return a;
        }
        if self.points[a as usize] < self.points[b as usize] {
            std::mem::swap(&mut a, &mut b);
        }
        self.up[b as usize] = a;
        self.points[a as usize] = self.points[a as usize].saturating_add(self.points[b as usize]);
        self.held[a as usize] |= self.held[b as usize];
        self.part[a as usize] |= self.part[b as usize];
        a
    }

    /// Joins the point `n`, if it is material, to its neighbours that are.
    fn link(&mut self, f: &Field, n: Node, near: &[Node]) {
        if !f.material(n) {
            return;
        }
        let id = self.id(f, n);
        let rim = n.0 == 0 || n.1 == 0 || n.0 as usize == f.last[0] || n.1 as usize == f.last[1];
        if rim {
            let r = self.root(id);
            self.held[r as usize] = true;
        }
        for d in near {
            let m = (n.0 + d.0, n.1 + d.1);
            if f.material(m) {
                let b = self.id(f, m);
                self.unite(id, b);
            }
        }
    }

    /// The piece of a point of the last state, if it is material.
    pub fn piece(&mut self, f: &Field, n: Node) -> Option<u32> {
        f.material(n).then(|| {
            let id = self.id(f, n);
            self.root(id)
        })
    }

    /// The piece hangs on the sheet's edge.
    pub fn is_held(&mut self, root: u32) -> bool {
        let r = self.root(root);
        self.held[r as usize]
    }

    /// A pierce with no move: whether its hole, one kerf wide, reaches a loose piece, and whether
    /// it meets no material. `there` says which points are material when it is made. The points
    /// looked at are a step inside of the hole's edge, so that a piece beside it does not count.
    fn pierce(&mut self, f: &Field, c: &Cut, sliver: u32, there: impl Fn(Node) -> bool) -> Effect {
        const ROUND: usize = 48;
        let mut e = Effect {
            nothing: true,
            ..Effect::default()
        };
        let Some(at) = c.pts.first() else { return e };
        let r = (c.kerf / 2.0 - f.cell()).max(0.0);
        for k in 0..=2 * ROUND {
            // The centre, then a circle at half of the way, then one at `r`.
            let far = r * k.div_ceil(ROUND) as f64 / 2.0;
            let t = TAU * k as f64 / ROUND as f64;
            let n = f.nearest([at[0] + far * t.cos(), at[1] + far * t.sin()]);
            if there(n) {
                e.nothing = false;
                let id = self.id(f, n);
                let r = self.root(id) as usize;
                e.in_loose |= !self.held[r] && self.points[r] >= sliver;
            }
        }
        e
    }

    /// Puts the cuts back from the last to the first and says what each one did. `pieces` are the
    /// roots of the last state to follow, `parts` those of them that are parts, `sliver` the number
    /// of points under which a piece is dust.
    pub fn undo(
        mut self,
        f: &Field,
        list: &[Cut],
        pieces: &[u32],
        parts: &[u32],
        sliver: u32,
    ) -> Vec<Effect> {
        for r in parts {
            self.part[*r as usize] = true;
        }
        let cuts = list.len();
        // The points that each cut takes away, with their steps.
        let mut of: Vec<Vec<(u32, Node)>> = vec![Vec::new(); cuts];
        for (&t, &slot) in &f.kept {
            let t = t as usize;
            let corner = (((t % f.tiles[0]) * T) as i64, ((t / f.tiles[0]) * T) as i64);
            for k in 0..T * T {
                let c = f.first[slot * T * T + k];
                let n = (corner.0 + (k % T) as i64, corner.1 + (k / T) as i64);
                if c != NEVER && f.on_sheet(n) {
                    of[f.steps[c as usize] as usize].push((c, n));
                }
            }
        }
        for v in &mut of {
            v.sort_unstable();
        }
        // The pieces of the last state that nothing has joined yet: root now -> root then.
        let mut alone: BTreeMap<u32, u32> = pieces.iter().map(|r| (*r, *r)).collect();
        // The point is material just before the step `s`.
        let there = |f: &Field, n: Node, s: usize| {
            f.on_sheet(n)
                && f.index(n)
                    .is_none_or(|i| f.edge[i] > 0.0 || f.first[i] as usize >= s)
        };
        let mut out = vec![Effect::default(); cuts];
        for k in (0..cuts).rev() {
            // The steps of this cut are `lo` to `hi`, `hi` not included.
            let lo = f.steps.partition_point(|c| (*c as usize) < k);
            let hi = f.steps.partition_point(|c| (*c as usize) <= k);
            // It takes no points away, so there is nothing to put back.
            if list[k].pts.len() < 2 {
                out[k] = self.pierce(f, &list[k], sliver, |n| there(f, n, lo));
                continue;
            }
            let e = &mut out[k];
            e.nothing = of[k].is_empty();
            // The pieces beside the cut before it is put back.
            let mut beside = BTreeSet::new();
            for (_, n) in &of[k] {
                for d in NEAR {
                    let m = (n.0 + d.0, n.1 + d.1);
                    if there(f, m, hi) {
                        let id = self.id(f, m);
                        beside.insert(self.root(id));
                    }
                }
            }
            beside.retain(|r| self.points[*r as usize] >= sliver);
            let mut loose: Vec<u32> = beside.iter().copied().collect();
            loose.retain(|r| !self.held[*r as usize]);
            let drops = !loose.is_empty();
            let large: BTreeMap<u32, u32> = loose
                .iter()
                .map(|r| (*r, self.points[*r as usize]))
                .collect();
            let mut ends = f.lengths(&list[k]);
            let lengths = ends.clone();
            let mut way = 0.0;
            for l in &mut ends {
                way += *l;
                *l = way;
            }
            let mut free: Vec<(f64, u32)> = Vec::new();
            // Step by step from its end, and count the points in a part that hangs on nothing.
            let (mut own, mut own_held) = (0, 0);
            for step in of[k].chunk_by(|a, b| a.0 == b.0).rev() {
                for (s, n) in step {
                    let id = self.id(f, *n);
                    let rim = n.0 == 0
                        || n.1 == 0
                        || n.0 as usize == f.last[0]
                        || n.1 as usize == f.last[1];
                    if rim {
                        let r = self.root(id);
                        self.held[r as usize] = true;
                    }
                    for d in NEAR {
                        let m = (n.0 + d.0, n.1 + d.1);
                        if there(f, m, *s as usize) {
                            let b = self.id(f, m);
                            self.unite(id, b);
                        }
                    }
                }
                let (mut solid, mut inside) = (0, 0);
                let before = (own, own_held);
                for (_, n) in step {
                    let id = self.id(f, *n);
                    let r = self.root(id) as usize;
                    solid += usize::from(self.held[r]);
                    let whole = !self.held[r] && self.points[r] >= sliver;
                    inside += usize::from(whole && f.mark(*n).is_none());
                    if self.part[r] && !self.held[r] {
                        // It was loose at a stop, and still whole here: the stop came between.
                        let held = f.mark(*n).is_some();
                        own += u32::from(!held);
                        own_held += u32::from(held);
                    }
                }
                let at = step[0].0 as usize - lo;
                let (Some(end), Some(long)) = (ends.get(at), lengths.get(at)) else {
                    continue;
                };
                for (n, held) in [(own - before.0, false), (own_held - before.1, true)] {
                    if n > 0 {
                        e.own.push((end - long, n, held));
                    }
                }
                let full = |n: usize| n as f64 * f.step[0] * f.step[1] > 0.5 * long * list[k].kerf;
                if full(solid) {
                    e.solid.push([end - long, *end]);
                }
                if full(inside) {
                    e.inside.push([end - long, *end]);
                }
                // A piece that this step joins to the rest came free with it.
                if !loose.is_empty() {
                    let mut roots: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
                    for r in &loose {
                        let most = roots.entry(self.root(*r)).or_default();
                        *most = (*most).max((large[r], *r));
                    }
                    // Two loose pieces that join were one: the larger one stays for the place where
                    // the two of them came free.
                    loose.retain(|r| {
                        let now = self.root(*r);
                        let joined = self.held[now as usize] || roots[&now].1 != *r;
                        if joined {
                            free.push((*end, *r));
                        }
                        !joined
                    });
                }
            }
            e.in_own = own >= sliver;
            e.in_own_held = own_held >= sliver;
            let then = |r: &u32| alone.get(r).copied();
            e.releases = free.iter().map(|(at, r)| (*at, then(r))).collect();
            let after: BTreeSet<u32> = beside.iter().map(|r| self.root(*r)).collect();
            e.parts = after.len() < beside.len();
            e.drops = e.parts && drops;
            if e.parts {
                e.frees = beside.iter().filter_map(|r| alone.remove(r)).collect();
            } else {
                for r in &beside {
                    if let Some(then) = alone.remove(r) {
                        alone.insert(self.root(*r), then);
                    }
                }
            }
            for step in of[k].chunk_by(|a, b| a.0 == b.0) {
                let mut count = 0;
                for (_, n) in step {
                    let id = self.id(f, *n);
                    let r = self.root(id) as usize;
                    count += usize::from(!self.held[r] && self.points[r] >= sliver);
                }
                e.in_loose |= count > 0;
                let way = lengths.get(step[0].0 as usize - lo).copied();
                let way = way.unwrap_or(0.0);
                let area = count as f64 * f.step[0] * f.step[1];
                if count > 0 && area > 0.5 * way * list[k].kerf {
                    e.into_loose += way;
                }
            }
        }
        out
    }
}
