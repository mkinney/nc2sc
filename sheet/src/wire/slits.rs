//! Slits: where a wire cuts in solid material and the same piece is on both sides of it in the end.
//! A lead is one. A contour that does not close is one too, also when other contours of the same
//! threading close, and so is a cut into the part that comes back. The limits are our own:
//! docs/decisions/28-wire-edm.md.
//! Provenance: our own rules and code.

use std::collections::HashMap;
use std::ops::Range;

use gcode_sim::catalog::{f2, f3, tr};
use gcode_sim::issue::Severity;

use super::check::{Case, Say};
use crate::cuts::Cut;
use crate::geom::{P, cross, dist, dot, seg_dist, unit};
use crate::pieces::Kind;

/// The passes of one chain as one path. Places are the way from its start (mm).
struct Chain<'a> {
    c: &'a Case<'a>,
    of: Range<usize>,
    pts: Vec<P>,
    ways: Vec<f64>,
    /// Where each pass begins.
    base: Vec<f64>,
}

/// A stretch of the path in or along one piece.
#[derive(Clone, Copy)]
struct Slit {
    piece: usize,
    at: [f64; 2],
}

fn overlap(a: [f64; 2], b: [f64; 2]) -> Option<[f64; 2]> {
    let r = [a[0].max(b[0]), a[1].min(b[1])];
    (r[0] < r[1]).then_some(r)
}

impl<'a> Chain<'a> {
    fn new(c: &'a Case<'a>, of: Range<usize>) -> Chain<'a> {
        let (mut pts, mut ways, mut base) = (Vec::<P>::new(), Vec::new(), Vec::new());
        let mut way = 0.0;
        for cut in &c.cuts[of.clone()] {
            for (n, p) in cut.pts.iter().enumerate() {
                way += pts.last().map_or(0.0, |l| dist(*l, *p));
                if n == 0 {
                    base.push(way);
                }
                pts.push(*p);
                ways.push(way);
            }
            // A pass with no point: its place is where the path is.
            if cut.pts.is_empty() {
                base.push(way);
            }
        }
        Chain {
            c,
            of,
            pts,
            ways,
            base,
        }
    }

    fn end(&self) -> f64 {
        self.ways.last().copied().unwrap_or(0.0)
    }

    fn at(&self, way: f64) -> P {
        let n = self.ways.partition_point(|w| *w < way).max(1);
        let (Some(a), Some(b)) = (self.pts.get(n - 1), self.pts.get(n)) else {
            return self.pts.last().copied().unwrap_or([0.0; 2]);
        };
        let long = self.ways[n] - self.ways[n - 1];
        let f = if long > 0.0 {
            (way - self.ways[n - 1]) / long
        } else {
            0.0
        };
        [0, 1].map(|k| a[k] + (b[k] - a[k]) * f)
    }

    /// The pass at a place of the path.
    fn pass(&self, way: f64) -> usize {
        self.of.start + self.base.partition_point(|b| *b <= way).max(1) - 1
    }

    fn cut(&self, way: f64) -> &'a Cut {
        &self.c.cuts[self.pass(way)]
    }

    /// The stretches that cut in solid material, of the ones that `list` gives for each pass.
    fn solid(&self, list: impl Fn(usize) -> Vec<(usize, [f64; 2])>) -> Vec<Slit> {
        let mut out: Vec<Slit> = Vec::new();
        for (k, base) in self.of.clone().zip(&self.base) {
            let room = 4.0 * self.c.cuts[k].kerf;
            let mut solid = self.c.effects[k].solid.clone();
            solid.sort_by(|a, b| a[0].total_cmp(&b[0]));
            for (piece, at) in list(k) {
                let first = solid.partition_point(|s| s[1] <= at[0]);
                let on = solid[first..].iter().take_while(|s| s[0] < at[1]);
                for s in on.filter_map(|s| overlap(*s, at)) {
                    let at = s.map(|w| w + base);
                    match out.last_mut() {
                        Some(l)
                            if l.piece == piece && (-1e-6..=room).contains(&(at[0] - l.at[1])) =>
                        {
                            l.at[1] = at[1];
                        }
                        _ => out.push(Slit { piece, at }),
                    }
                }
            }
        }
        out
    }

    fn slits(&self) -> Vec<Slit> {
        self.solid(|k| self.c.seen[k].slits.clone())
    }

    /// With an offset: the stretches of the leads with something to keep beside them.
    fn leads(&self, contours: &[[f64; 2]]) -> Vec<Slit> {
        let of = |k: usize| {
            let runs = self.c.seen[k]
                .runs
                .iter()
                .filter(|(p, _)| self.keeps(**p, k));
            let all = runs.flat_map(|(p, list)| list.iter().map(|r| (*p, *r)));
            all.collect()
        };
        let mut out = Vec::new();
        for s in self.solid(of) {
            // What is left of it between the contours.
            let mut from = s.at[0];
            for r in contours.iter().chain([&[f64::MAX; 2]]) {
                if let Some(at) = overlap([from, r[0]], s.at) {
                    out.push(Slit { at, ..s });
                }
                from = from.max(r[1]);
            }
        }
        out
    }

    /// The piece is one that you keep: a part, or the workpiece round an opening.
    fn keeps(&self, piece: usize, k: usize) -> bool {
        let kind = self.c.pieces[piece].kind;
        kind == Kind::Part || kind == Kind::Sheet && from_slug(self.c, k)
    }

    /// The stretches of the path with the offset on, without the line that brings it on.
    fn contours(&self) -> Vec<[f64; 2]> {
        let mut out: Vec<[f64; 2]> = Vec::new();
        let mut on = false;
        for (k, base) in self.of.clone().zip(&self.base) {
            let cut = &self.c.cuts[k];
            let mut way = *base;
            for (w, by) in cut.pts.windows(2).zip(&cut.by) {
                let to = way + dist(w[0], w[1]);
                match (on, *by != 0.0) {
                    (false, true) => out.push([to, to]),
                    (true, true) => {
                        if let Some(l) = out.last_mut() {
                            l[1] = to;
                        }
                    }
                    _ => {}
                }
                on = *by != 0.0;
                way = to;
            }
        }
        out
    }

    /// The narrowest place where the stretch comes back near itself: the gap. It goes round an area
    /// that is wider than `wide` gaps.
    fn gap(&self, s: &Slit, wide: f64) -> Option<f64> {
        let kerf = self.cut(s.at[0]).kerf;
        let (reach, step) = (5.0 * kerf, kerf / 2.0);
        let n = ((s.at[1] - s.at[0]) / step).ceil() as usize;
        let cell = |p: P| p.map(|v| (v / reach).floor() as i64);
        let mut near: HashMap<[i64; 2], Vec<usize>> = HashMap::new();
        // The points, and twice the area that the path to each one sweeps.
        let mut seen: Vec<(P, f64)> = Vec::with_capacity(n + 1);
        let mut best: Option<f64> = None;
        for j in 0..=n {
            let p = self.at((s.at[0] + j as f64 * step).min(s.at[1]));
            let area = seen.last().map_or(0.0, |(q, a)| a + cross(*q, p));
            let [x, y] = cell(p);
            for (dx, dy) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (a, b))) {
                for &i in near.get(&[x + dx, y + dy]).into_iter().flatten() {
                    let (q, before) = seen[i];
                    let (d, along) = (dist(p, q), (j - i) as f64 * step);
                    if d > reach || d >= 0.25 * along || best.is_some_and(|b| b <= d) {
                        continue;
                    }
                    // A way out and back round no area, such as from one part to the next, is as
                    // wide as the gap.
                    let round = (area - before + cross(p, q)).abs() / (along + d);
                    if round > (wide * d).max(kerf) {
                        best = Some(d);
                    }
                }
            }
            near.entry([x, y]).or_default().push(j);
            seen.push((p, area));
        }
        best
    }

    /// With no offset: the stretch turns round most of an area and ends not far from there.
    fn turns_round(&self, s: &Slit) -> bool {
        const TURN: f64 = 250.0 * std::f64::consts::PI / 180.0;
        let first = self.ways.partition_point(|w| *w <= s.at[0]);
        let last = self.ways.partition_point(|w| *w < s.at[1]);
        let mut list = vec![(self.at(s.at[0]), s.at[0], 0.0)];
        let (mut turn, mut before) = (0.0, None::<P>);
        let inside = first..last.max(first);
        let ends = inside.map(|n| (self.pts[n], self.ways[n]));
        for (p, way) in ends.chain([(self.at(s.at[1]), s.at[1])]) {
            let from = list[list.len() - 1].0;
            if dist(from, p) < 1e-9 {
                continue;
            }
            let u = unit(from, p);
            if let Some(v) = before {
                turn += cross(v, u).atan2(dot(v, u));
            }
            before = Some(u);
            list.push((p, way, turn));
        }
        // The turn at a point is the one of the line that ends there.
        let every = list.len().div_ceil(300);
        let some: Vec<_> = list.iter().step_by(every).chain(list.last()).collect();
        let kerf = self.cut(s.at[0]).kerf;
        some.iter().enumerate().any(|(n, a)| {
            some[n + 1..].iter().any(|b| {
                let along = b.1 - a.1;
                along > 20.0 * kerf && (b.2 - a.2).abs() >= TURN && dist(a.0, b.0) < 0.4 * along
            })
        })
    }

    fn on_sheet(&self, p: P) -> bool {
        let sheet = self.c.sheet;
        (0..2).all(|k| p[k] >= sheet.min[k] && p[k] <= sheet.max[k])
    }

    /// How the path goes on after a slit in what stays: back in it, or out over the edge.
    fn comes_back(&self, s: &Slit) -> bool {
        let kerf = self.cut(s.at[0]).kerf;
        let next = self.at((s.at[1] + 2.0 * kerf).min(self.end()));
        if !self.on_sheet(next) {
            return true;
        }
        let n = self.ways.partition_point(|w| *w <= s.at[0]).max(1);
        let to = self.ways.partition_point(|w| *w < s.at[1]);
        (n..=to.min(self.pts.len() - 1))
            .any(|n| seg_dist(next, self.pts[n - 1], self.pts[n]) < kerf / 2.0)
    }
}

/// The start hole of the pass is in a slug, so the workpiece round it is what stays.
pub(super) fn from_slug(c: &Case, k: usize) -> bool {
    let passes = c.wired.passes.iter().zip(c.seen);
    let mut first = passes.filter(|(p, _)| p.thread == c.wired.passes[k].thread);
    let start = first.next().and_then(|(_, s)| s.start.as_ref());
    start.is_some_and(|r| r.within(c.pieces, Kind::Scrap))
}

/// Tells of each contour of the chain that does not close. True when there is one.
pub(super) fn open(c: &Case, of: Range<usize>, out: &mut Say) -> bool {
    let chain = Chain::new(c, of);
    if chain.pts.len() < 2 {
        return false;
    }
    let slits = chain.slits();
    let part = in_part(&chain, &slits);
    let mut told: Vec<[f64; 2]> = Vec::new();
    for s in &slits {
        // Where most of a contour is a slit, no other reason for a narrow place is left.
        let contour = part.iter().any(|r| overlap(*r, s.at).is_some());
        if let Some(gap) = chain.gap(s, if contour { 0.0 } else { 2.0 }) {
            let k = chain.pass((s.at[0] + s.at[1]) / 2.0);
            let text = tr!(
                "sheet.wire.check.does_not_close",
                n = k + 1,
                gap = f3(gap),
                kerf = f3(c.cuts[k].kerf)
            );
            out.say(Severity::Error, c.cuts[k].lines[1], "not-closed", text);
            told.push(s.at);
        }
    }
    let near = |r: &[f64; 2]| told.iter().any(|t| overlap(*t, *r).is_some());
    let part: Vec<[f64; 2]> = part.into_iter().filter(|r| !near(r)).collect();
    for r in &part {
        let k = chain.pass((r[0] + r[1]) / 2.0);
        let text = tr!("sheet.wire.check.open_cut", n = k + 1);
        out.say(Severity::Warning, c.cuts[k].lines[1], "open-cut", text);
    }
    told.extend(part);
    kept(&chain, &slits, &told, out);
    !told.is_empty()
}

/// The contours that are a slit for the most part.
fn in_part(chain: &Chain, slits: &[Slit]) -> Vec<[f64; 2]> {
    let c = chain.c;
    let mut part = Vec::new();
    for r in chain.contours() {
        let ways = |list: &mut dyn Iterator<Item = [f64; 2]>| -> f64 {
            list.filter_map(|s| overlap(s, r))
                .map(|s| s[1] - s[0])
                .sum()
        };
        let slit = ways(&mut slits.iter().map(|s| s.at));
        let solid = chain.of.clone().zip(&chain.base).flat_map(|(k, base)| {
            let of = c.effects[k].solid.iter();
            of.map(move |s| s.map(|w| w + base))
        });
        let solid = ways(&mut solid.into_iter());
        if slit > (solid / 2.0).max(4.0 * chain.cut(r[0]).kerf) {
            part.push(r);
        }
    }
    for s in slits {
        let k = chain.pass((s.at[0] + s.at[1]) / 2.0);
        if !c.cuts[k].offset() && chain.turns_round(s) {
            part.push(s.at);
        }
    }
    part
}

/// A slit in what you keep, or a lead that takes a corner out of it. `told` has another error.
fn kept(chain: &Chain, slits: &[Slit], told: &[[f64; 2]], out: &mut Say) {
    let c = chain.c;
    let offset = c.cuts[chain.of.clone()].iter().any(Cut::offset);
    let mut all: Vec<(Slit, bool)> = slits.iter().map(|s| (*s, false)).collect();
    if offset {
        let leads = chain.leads(&chain.contours());
        all.extend(leads.into_iter().map(|s| (s, true)));
    }
    let mut said: Vec<[f64; 2]> = told.to_vec();
    for (s, lead) in all {
        let k = chain.pass((s.at[0] + s.at[1]) / 2.0);
        let (cut, way) = (&c.cuts[k], s.at[1] - s.at[0]);
        let room = 4.0 * cut.kerf;
        let wide = [s.at[0] - room, s.at[1] + room];
        let before = said.iter().any(|t| overlap(*t, wide).is_some());
        if way <= 2.0 * cut.kerf || before || !chain.keeps(s.piece, k) {
            continue;
        }
        // The path ends in it: `sides` tells that.
        let ends = s.at[1] > chain.end() - 2.0 * cut.kerf;
        if !lead && ends && chain.on_sheet(chain.at(chain.end())) {
            continue;
        }
        said.push(s.at);
        let severity = if offset && (lead || chain.comes_back(&s)) {
            Severity::Error
        } else {
            Severity::Warning
        };
        let text = tr!(
            "sheet.wire.check.slit_in_part",
            n = k + 1,
            way = f2(way),
            piece = c.pieces[s.piece].name
        );
        out.say(severity, cut.lines[1], "lead-out-in-part", text);
    }
}
