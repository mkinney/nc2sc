//! A cut that goes across the mouth of a notch and stops short, in one go with the cut round the part
//! (#186). Provenance: our own rule, elementary geometry.

use super::{MOST, MOSTLY, Metal, ROUND, goes_on};
use crate::geom::{P, dot, unit};
use crate::trail::{Return, Trail};

/// The shortest run of the slit with the tongue on both sides, in kerfs.
const RUN: f64 = 0.5;
/// The cosine of 10 degrees: the most between the gap and a side that stops before the lip. That side
/// can be an arc. The path is straight when it turns by less.
const IN_LINE: f64 = 0.985;
/// The cosine of 30 degrees: at a corner the path turns by more.
const CORNER: f64 = 0.866;
/// How far from the gap the lip can be, in kerfs. A cut that is deeper in the notch can be a lead.
const LIP: f64 = 2.5;
/// How far a lead that is an arc is looked at behind the gap, in kerfs.
const ARC: f64 = 3.0;
/// Places looked at in each kerf for that run.
const FINE: usize = 8;

/// The cut goes across the mouth of a notch and stops short: what is inside of the path between the
/// two places is a tongue that hangs on the sheet, and the outside is the edge of one part that came
/// out, but for a slit of more than a kerf with the metal of the tongue there. The cut goes on along
/// that part past the two places, so one cut goes round the piece and the part.
/// Two shapes of an open notch are not this: one with the part along all of its outside, and one with
/// corner loops at its lips. A loop goes through the sheet too, but it has its own slug on its inside.
/// So the slit must have the tongue on both of its sides, in one run ([`RUN`]). At the start and at the
/// tip of a slanted loop the slug is narrower than the look to the side: a place that is behind another
/// leg of the path is not beside this one.
/// None when it is no such cut, else whether that is sure. A lead of a right, open notch can lie the same
/// way, so it is sure only when the side is [`in_line`] with the gap, comes from a lead of its own
/// ([`own_end`]) and stops before the lip ([`at_lip`]).
pub fn across_mouth(
    t: &Trail,
    r: &Return,
    [beside, step]: [f64; 2],
    mut metal: impl FnMut(P) -> Option<Metal>,
) -> Option<bool> {
    let inner = if r.on_left { beside } else { -beside };
    let count = (r.way / step).ceil().clamp(ROUND as f64, MOST) as usize;
    let mut side = |off: f64| -> Vec<Option<Metal>> {
        let ways = (0..count).map(|k| r.from + r.way * (k as f64 + 0.5) / count as f64);
        ways.map(|way| t.beside(way, off).and_then(&mut metal))
            .collect()
    };
    let (inside, outside) = (side(inner), side(-inner));
    let share = |of: &[Option<Metal>], m: Metal| of.iter().filter(|n| **n == Some(m)).count();
    let most = |of: &[Option<Metal>], ask: fn(&Metal) -> bool| {
        let all = of.iter().flatten().filter(|m| ask(m));
        all.copied().max_by_key(|m| share(of, *m))
    };
    let enough =
        |n: usize, of: &[Option<Metal>]| n as f64 >= MOSTLY * of.iter().flatten().count() as f64;
    let tongue = most(&inside, |m| m.held)?;
    let part = most(&outside, |m| m.part && !m.held)?;
    let slit = share(&outside, tongue);
    let long = r.way / count as f64;
    let is = enough(share(&inside, tongue), &inside)
        && enough(slit + share(&outside, part), &outside)
        && slit as f64 * long > step;
    if !is {
        return None;
    }
    let slit = |k: usize| outside[k.saturating_sub(1)..count.min(k + 2)].contains(&Some(tongue));
    let (mut run, mut longest, mut last) = (0_usize, 0_usize, 0);
    for k in 0..count * FINE {
        let way = r.from + long * (k as f64 + 0.5) / FINE as f64;
        let mut on = |off: f64| t.beside(way, off).and_then(&mut metal) == Some(tongue);
        let both = slit(k / FINE) && on(inner) && on(-inner) && !behind(t, way, inner);
        run = if both { run + 1 } else { 0 };
        if run > longest {
            (longest, last) = (run, k + 1);
        }
    }
    // The last one goes along all of the path, so it is asked last.
    let fine = long / FINE as f64;
    let is = longest as f64 * fine > RUN * step && goes_on(t, r, -inner, step, part, &mut metal);
    let ways = [last - longest, last].map(|k| r.from + k as f64 * fine);
    let first = ways[0] - r.from < r.from + r.way - ways[1];
    is.then(|| {
        in_line(t, r, ways, first, step) && !own_end(t, r, first, step) && at_lip(t, r, first, step)
    })
}

/// The run of the slit between the two `ways` along the path is in line with the gap, in the kerf of it
/// that is nearest to the gap: the side stops before the lip. A lead that comes over the mouth of an open
/// notch passes the near lip at its side.
/// `first`: the run is at the earlier place of the gap.
fn in_line(t: &Trail, r: &Return, [from, to]: [f64; 2], first: bool, kerf: f64) -> bool {
    let kerf = kerf.min(to - from);
    let ways = if first {
        [from, from + kerf]
    } else {
        [to - kerf, to]
    };
    let run = t.place(ways[0]).zip(t.place(ways[1]));
    run.is_some_and(|(a, b)| dot(unit(a, b), unit(r.at[0], r.at[1])).abs() > IN_LINE)
}

/// The directions of the path at `way`, in steps of half a kerf: the one up to there and those after it,
/// for `kerfs` kerfs. `out` is a kerf, below zero to go back along the path. None: the path ends there.
fn turns(t: &Trail, way: f64, out: f64, kerfs: f64) -> Vec<Option<P>> {
    let count = (2.0 * kerfs) as usize;
    let place = |k: usize| t.place(way + (0.5 * k as f64 - 0.5) * out);
    let step = |k: usize| Some(unit(place(k)?, place(k + 1)?));
    (0..=count).map(step).collect()
}

/// The side is the lead itself: it stops at the pierce or at the end of the cut, to a kerf, or it goes on
/// round an arc that starts before the gap. A lead from the scrap of an open notch, square to the side
/// where the contour starts, looks just like that.
fn own_end(t: &Trail, r: &Return, first: bool, kerf: f64) -> bool {
    let (way, lead, out) = if first {
        (r.from, r.from, kerf)
    } else {
        let way = r.from + r.way;
        (way, t.length() - way, -kerf)
    };
    if lead <= kerf {
        return true;
    }
    let all = turns(t, way, out, ARC);
    match (all.first(), all.get(1), all.last()) {
        (Some(Some(a)), Some(Some(b)), Some(Some(c))) => {
            dot(*a, *b) > CORNER && dot(*b, *c) < IN_LINE
        }
        _ => false,
    }
}

/// Outside of the gap, the path turns within 2.5 kerfs of the place that the side stops before, or ends
/// there: that is the lip. A lead deeper in an open notch has a straight side of the notch before it.
fn at_lip(t: &Trail, r: &Return, first: bool, kerf: f64) -> bool {
    let all = if first {
        turns(t, r.from + r.way, kerf, LIP)
    } else {
        turns(t, r.from, -kerf, LIP)
    };
    let along = all.first().copied().flatten();
    let straight = |d: &Option<P>| d.zip(along).is_some_and(|(d, a)| dot(d, a) > IN_LINE);
    !all.iter().all(straight)
}

/// Another leg of the path lies between the place `way` along it and the point `off` beside that.
fn behind(t: &Trail, way: f64, off: f64) -> bool {
    let ends = t.beside(way, 0.05 * off).zip(t.beside(way, off));
    ends.is_some_and(|(a, b)| t.crosses(a, b))
}
