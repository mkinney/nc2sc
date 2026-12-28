//! The slugs that the leads of a loop cut off where they cross: they are no part, and count as the sheet
//! that they were cut from (#220). Provenance: our own rule, elementary geometry.

use std::collections::{BTreeMap, BTreeSet};

use super::turned::{collect, end};
use super::{MOST, Metal, ROUND};
use crate::geom::{P, inside};
use crate::trail::{Return, Trail};

/// Most places looked at where the leads of one loop cross.
const CROSSINGS: usize = 4;

/// The line that the two leads of a loop close where they cross, and the metal that was in it before.
pub struct Slug {
    line: Vec<P>,
    /// The pieces in it that the cut let go.
    pieces: BTreeSet<u32>,
    from: Metal,
}

impl Slug {
    /// The metal at `p` when `now` is there after the last cut: in the line, the slug and the kerf of the
    /// leads count as what they were cut from. So a slug that is hardly more than kerf counts too.
    pub fn read(&self, p: P, now: Option<Metal>) -> Option<Metal> {
        let of_leads = now.is_none_or(|m| self.pieces.contains(&m.piece));
        if of_leads && inside(p, &self.line) {
            return Some(self.from);
        }
        now
    }
}

/// The slugs beside the loop `ring`. The path after the loop comes back to the path before it, to within
/// half a kerf, so the two close a line. No contour is in that line: where the way out goes round a part of
/// its own before it comes back, the part is no slug. Both leads go on past the crossing for more than a
/// kerf: a loop at a lip of an open notch ends on the lead-in, and its slug says nothing about a piece.
/// `freed`, `beside` and `metal`: see [`super::turned`].
pub fn slugs(
    t: &Trail,
    ring: &Return,
    [beside, kerf]: [f64; 2],
    freed: &BTreeMap<u32, f64>,
    metal: &mut impl FnMut(P) -> Option<Metal>,
) -> Vec<Slug> {
    let (mut around, mut loops): (Vec<Return>, Vec<Return>) = (Vec::new(), Vec::new());
    t.any_return(
        0.5 * kerf,
        3.0 * kerf,
        |_, _| false,
        |_, _, r| {
            let leads = ring.from - r.from + end(&r) - end(ring);
            if r.from <= ring.from && end(&r) >= end(ring) {
                let past = r.from.min(t.length() - end(&r));
                if leads > 3.0 * kerf && past > kerf {
                    collect(&mut around, r, kerf);
                }
            } else if (end(&r) <= ring.from || r.from >= end(ring)) && r.area > kerf * kerf {
                collect(&mut loops, r, kerf);
            }
            false
        },
    );
    around.sort_by(|a, b| a.way.total_cmp(&b.way));
    let within = |b: &Return, r: &Return| b.from >= r.from && end(b) <= end(r);
    around.retain(|r| !loops.iter().any(|b| within(b, r)));
    let mut out = Vec::new();
    for r in around.iter().take(CROSSINGS) {
        // The two leads, from their crossing to the loop and from the loop back to it.
        let runs = [[r.from, ring.from], [end(ring), end(r)]];
        let line: Vec<P> = runs
            .iter()
            .flat_map(|[a, b]| {
                let mid = t.points(*a, *b).iter().copied();
                [*a].into_iter().chain(mid).chain([*b])
            })
            .filter_map(|way| t.place(way))
            .collect();
        let (mut pieces, mut sheet) = (BTreeSet::new(), Vec::<(Metal, usize)>::new());
        for [a, b] in runs {
            let count = ((b - a) / (0.25 * kerf)).ceil().clamp(ROUND as f64, MOST) as usize;
            for k in 0..count {
                let way = a + (b - a) * (k as f64 + 0.5) / count as f64;
                for p in [beside, -beside]
                    .iter()
                    .filter_map(|off| t.beside(way, *off))
                {
                    let Some(m) = metal(p) else { continue };
                    if inside(p, &line) {
                        if freed.contains_key(&m.piece) && !m.held {
                            pieces.insert(m.piece);
                        }
                    } else if m.held && !m.part {
                        match sheet.iter_mut().find(|(s, _)| *s == m) {
                            Some((_, n)) => *n += 1,
                            None => sheet.push((m, 1)),
                        }
                    }
                }
            }
        }
        // The metal that lies along most of the leads' other sides.
        if let Some((from, _)) = sheet.into_iter().max_by_key(|(_, n)| *n) {
            out.push(Slug { line, pieces, from });
        }
    }
    out
}
