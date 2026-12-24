//! A contour that comes to earlier ones again. A skim has the same programmed edge as they have, all of it and no
//! more, and the cut of a tab goes in one move from one end of an open contour to the other, as its edge goes on there.
//! Anything else can be a wrong
//! coordinate as well as what is wanted, so it is refused.
//! Provenance: our own rules and code; elementary plane geometry.

use gcode_sim::catalog::tr;
use gcode_sim::issue::Severity;

use super::check::{Case, Say};
use super::drawn::{Drawn, SAME};
use super::stops::around;
use crate::geom::{Elem, P, cross, dist, dot, inside, mul, seg_cross, seg_dist};

/// Two kerfs that share less than this (mm) only touch.
const TOUCH: f64 = 0.02;
/// The cut of a tab turns less than this (radians) from the edge that it goes on with.
const SMOOTH: f64 = 0.01;

/// The way of the wire in one contour, its kerf, and the box round both.
struct Track<'a> {
    of: &'a Drawn,
    pts: Vec<Vec<P>>,
    kerf: f64,
    bounds: [P; 2],
}

fn track<'a>(c: &Case, of: &'a Drawn) -> Track<'a> {
    let (mut pts, mut kerf) = (Vec::new(), 0.0_f64);
    for cut in &c.cuts[of.passes[0]..=of.passes[1]] {
        kerf = kerf.max(cut.kerf);
        let on = cut
            .pts
            .windows(2)
            .zip(&cut.by)
            .filter(|(_, by)| **by != 0.0);
        pts.extend(on.map(|(w, _)| w.to_vec()));
    }
    if pts.is_empty() {
        // A register that holds zero: the wire is on the programmed path.
        pts.push(of.points());
    }
    let all: Vec<P> = pts.iter().flatten().copied().collect();
    Track {
        of,
        bounds: around(&all, kerf / 2.0),
        pts,
        kerf,
    }
}

/// The two contours take some of the same material.
fn meet(a: &Track, b: &Track) -> bool {
    let apart = |a: &[P; 2], b: &[P; 2]| (0..2).any(|k| a[0][k] > b[1][k] || b[0][k] > a[1][k]);
    if apart(&a.bounds, &b.bounds) {
        return false;
    }
    let near = (a.kerf + b.kerf) / 2.0 - TOUCH;
    let lines = |t: &Track| -> Vec<[P; 2]> {
        let all = t.pts.iter().flat_map(|p| p.windows(2));
        all.map(|w| [w[0], w[1]]).collect()
    };
    // Only what is in the box of the other one can meet it.
    let of = |t: &Track, o: &Track| -> Vec<[P; 2]> {
        let mut all = lines(t);
        all.retain(|w| !apart(&around(w, near.max(0.0)), &o.bounds));
        all
    };
    let (first, second) = (of(a, b), of(b, a));
    first.iter().any(|[p, q]| {
        second.iter().any(|[r, s]| {
            seg_cross(*p, *q, *r, *s).is_some()
                || seg_dist(*p, *r, *s) < near
                || seg_dist(*q, *r, *s) < near
                || seg_dist(*r, *p, *q) < near
                || seg_dist(*s, *p, *q) < near
        })
    })
}

/// One contour lies in the other, and both are openings or both are punches: the second one is cut in what
/// the first one took out.
fn nested(a: &Drawn, b: &Drawn) -> bool {
    let within = |a: &Drawn, b: &Drawn| {
        let first = a.elems.first().map(Elem::start);
        first.is_some_and(|p| inside(p, &b.points()))
    };
    a.opening() == b.opening() && (within(a, b) || within(b, a))
}

/// What a contour is to the earlier ones that it comes to.
enum Again {
    /// It has the same edge, or it cuts the tab.
    Right,
    /// It has the same edge, with the wire on its other side.
    Across,
    Other,
}

fn again_as(k: &Drawn, before: &[&Drawn]) -> Again {
    let bits = k.bits(before);
    // The way of the wire and G41 or G42 say together on which side of the edge it is.
    let side = |j: &Drawn, bit: &Elem, right: bool| {
        j.along(bit)
            .any(|ahead| (ahead == (j.left == k.left)) == right)
    };
    let beside = |right: bool| {
        let new = bits
            .iter()
            .filter(|b| !before.iter().any(|j| side(j, b, right)));
        new.collect::<Vec<&Elem>>()
    };
    let new = beside(true);
    if new.is_empty() {
        // Each bit of the earlier contours has to be in this one too.
        let all = before
            .iter()
            .all(|j| j.bits(&[k]).iter().all(|b| k.along(b).next().is_some()));
        return if all { Again::Right } else { Again::Other };
    }
    // The cut of a tab has one new bit, from an open end of the earlier contours to another one, and it goes on
    // as the edge does there. At a corner a line for an arc, or a wrong end of the first cut, would not show.
    let ends: Vec<(P, P)> = before.iter().filter_map(|j| j.ends()).flatten().collect();
    let open = |p: P, way: P| {
        let on = |o: P| cross(o, way).abs() < SMOOTH && dot(o, way) > 0.0;
        ends.iter().any(|(q, o)| dist(p, *q) < SAME && on(*o))
    };
    if let [bit] = new[..]
        && let [first, last] = bit.tangents()
        && open(bit.start(), first)
        && open(bit.end(), mul(last, -1.0))
    {
        return Again::Right;
    }
    if beside(false).is_empty() {
        Again::Across
    } else {
        Again::Other
    }
}

/// Tells of each contour that comes to an earlier one and is no skim and no tab of it. Gives the passes that
/// it told of.
pub(super) fn again(c: &Case, out: &mut Say) -> Vec<usize> {
    let mut told = Vec::new();
    let all: Vec<Track> = c.wired.drawn.iter().map(|d| track(c, d)).collect();
    for (n, k) in all.iter().enumerate() {
        let pass = k.of.passes[0];
        let line = c.wired.passes[pass].line;
        let mut error = |rule, text| {
            out.say(Severity::Error, line, rule, text);
            told.push(pass);
        };
        if k.of.laps() {
            let text = tr!("sheet.wire.check.again_with_no_offset", n = pass + 1);
            error("skim-order", text);
        }
        let near = all[..n].iter().filter(|j| meet(j, k) || nested(j.of, k.of));
        let near: Vec<&Drawn> = near.map(|j| j.of).collect();
        let Some(j) = near.last() else {
            continue;
        };
        let before = j.passes[0] + 1;
        match again_as(k.of, &near) {
            Again::Right => {}
            Again::Across => {
                let text = tr!("sheet.wire.check.other_side", n = pass + 1, before = before);
                error("kerf-wrong-side", text);
            }
            Again::Other => {
                let text = tr!("sheet.wire.check.other_edge", n = pass + 1, before = before);
                error("skim-order", text);
            }
        }
    }
    told
}
