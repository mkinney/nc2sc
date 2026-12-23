//! The checks of the cuts against the pieces they leave: a path that does not close, a cut in a
//! piece that already fell out, a pierce or a lead-in on a part, and the kerf on the wrong side or
//! with no offset. The rules and their limits: docs/decisions/24-sheet-cutting.md.
//! Provenance: our own rules, from how sheet cutting works in general.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use gcode_sim::issue::{Issue, Severity};

use crate::cuts::Cut;
use crate::field::{Field, Sheet};
use crate::geom::{P, add, dist, left, mul, unit};
use crate::held::Held;
use crate::join::{Effect, Join};
use crate::pieces::{Kind, Piece};
use crate::ring::leaves_sheet;
use crate::start::{Start, on_own_corner};
use crate::tabs;

/// What lies beside one cut, read from the last state of the sheet.
#[derive(Debug, Clone, Default)]
pub struct Beside {
    /// Round the pierce, just outside of its hole, and one kerf from its centre.
    pub pierce: Around,
    pub near_pierce: Around,
    pub end: Around,
    /// Places where the kerf offset puts the kerf on a part with no part on its other side, and
    /// the reverse.
    pub wrong_side: usize,
    pub right_side: usize,
    /// The way (mm) that the cut goes with one part on both of its sides.
    pub through: f64,
}

/// How many of the [`ROUND`] places round a point lie on a part, and the part met most.
#[derive(Debug, Clone, Default)]
pub struct Around {
    pub part: usize,
    pub name: String,
}

const ROUND: usize = 48;

impl Around {
    /// The point is the end of a slot in a part: the slot itself is a quarter of the round, the
    /// part is the rest. On the edge of a part, at most half of it is the part.
    fn in_part(&self) -> bool {
        self.part * 10 > ROUND * 6
    }
}

struct Look<'a> {
    f: &'a Field,
    join: &'a mut Join,
    of: BTreeMap<u32, &'a Piece>,
}

impl Look<'_> {
    fn at(&mut self, p: P) -> Option<&Piece> {
        let n = self.f.nearest(p);
        let root = self.join.piece(self.f, n)?;
        self.of.get(&root).copied()
    }

    fn around(&mut self, c: P, r: f64) -> Around {
        let mut out = Around::default();
        let mut names: BTreeMap<String, usize> = BTreeMap::new();
        for k in 0..ROUND {
            let t = TAU * k as f64 / ROUND as f64;
            let Some(p) = self.at(add(c, [r * t.cos(), r * t.sin()])) else {
                continue;
            };
            if p.kind == Kind::Part {
                out.part += 1;
                *names.entry(p.name.clone()).or_default() += 1;
            }
        }
        if let Some((n, _)) = names.into_iter().max_by_key(|(_, c)| *c) {
            out.name = n;
        }
        out
    }

    /// The way of the cut with the same part on both sides, in steps of a kerf at most.
    fn through(&mut self, c: &Cut, off: f64) -> f64 {
        let mut way = 0.0;
        for w in c.pts.windows(2) {
            let (n, long) = (mul(left(unit(w[0], w[1])), off), dist(w[0], w[1]));
            let steps = (long / c.kerf).ceil().max(1.0);
            for k in 0..steps as usize {
                let t = (k as f64 + 0.5) / steps;
                let p = add(mul(w[0], 1.0 - t), mul(w[1], t));
                let [a, b] = [n, mul(n, -1.0)].map(|n| {
                    self.at(add(p, n))
                        .filter(|p| p.kind == Kind::Part)
                        .map(|p| p.root)
                });
                if a.is_some() && a == b {
                    way += long / steps;
                }
            }
        }
        way
    }
}

/// Looks at the sheet beside each cut.
pub fn look(f: &Field, join: &mut Join, pieces: &[Piece], cuts: &[Cut]) -> Vec<Beside> {
    let of = pieces.iter().map(|p| (p.root, p)).collect();
    let mut l = Look { f, join, of };
    let gap = 2.0 * f.cell();
    cuts.iter()
        .map(|c| {
            let half = c.kerf / 2.0;
            let mut b = Beside::default();
            let (Some(first), Some(last)) = (c.pts.first(), c.pts.last()) else {
                return b;
            };
            b.pierce = l.around(*first, half + gap);
            b.near_pierce = l.around(*first, c.kerf.max(half + gap));
            b.end = l.around(*last, half + gap);
            if c.kerf > 0.0 {
                b.through = l.through(c, half + gap);
            }
            for (w, by) in c.pts.windows(2).zip(&c.by).filter(|(_, by)| **by != 0.0) {
                if dist(w[0], w[1]) < 1e-9 {
                    continue;
                }
                let mid = mul(add(w[0], w[1]), 0.5);
                // Away from the kerf's middle, towards the side that G41 or G42 names.
                let n = mul(left(unit(w[0], w[1])), by.signum() * (half + gap));
                let part = |p: Option<&Piece>| p.is_some_and(|p| p.kind == Kind::Part);
                let named = part(l.at(add(mid, n)));
                let edge = part(l.at(add(mid, mul(n, -1.0))));
                match (named, edge) {
                    (true, false) => b.wrong_side += 1,
                    (false, true) => b.right_side += 1,
                    _ => {}
                }
            }
            b
        })
        .collect()
}

/// The rules. `offset_path`: the caller says that the program's path is the middle of the kerf.
/// `held`: the contours that tabs hold; `beside` is then read with their gaps closed.
pub fn check(
    cuts: &[Cut],
    beside: &[Beside],
    effects: &[Effect],
    sheet: &Sheet,
    offset_path: bool,
    held: &Held,
) -> Vec<Issue> {
    let mut out = tabs::marks(cuts, effects);
    let mut plain = Vec::new();
    for (k, ((c, b), e)) in cuts.iter().zip(beside).zip(effects).enumerate() {
        if c.values.mark {
            continue;
        }
        let n = k + 1;
        let mut say = |severity, line, rule, text| {
            out.push(Issue {
                line,
                severity,
                rule,
                text,
            });
        };
        let [on, off] = c.lines;
        let mark = c.pts.len() < 2;
        if mark {
            let text =
                format!("cut {n} is a pierce with no move: taken as a mark, it cuts no edge");
            say(Severity::Note, on, "mark", text);
        }
        if e.in_loose {
            let text = format!(
                "cut {n} is in a piece that earlier cuts already let go: it may have moved or dropped; cut it before the outline around it"
            );
            say(Severity::Error, on, "cut-after-drop", text);
        }
        // A lead-out that ends in the part has its own rule below.
        if e.in_own && !e.in_loose && !b.end.in_part() {
            let text = format!(
                "cut {n} lets a part go and then cuts on in it with no stop: it may have moved or dropped; cut the outline around it last"
            );
            say(Severity::Error, on, "cut-after-drop", text);
        }
        let back = c.closest_return();
        let gap = held.own.get(&k);
        let gone = leaves_sheet(&c.pts, c.kerf, sheet)
            || gap.is_some_and(|g| leaves_sheet(&g.ring, c.kerf, sheet));
        if gone {
            let what = if e.nothing {
                "is a closed path off the sheet: it cuts no piece"
            } else {
                "is a closed path that leaves the sheet: the piece is cut off by the sheet's edge"
            };
            say(Severity::Error, on, "off-sheet", format!("cut {n} {what}"));
        }
        if e.nothing && !gone {
            let text = format!("cut {n} removes nothing: it is off the sheet or on earlier cuts");
            say(Severity::Warning, on, "cuts-nothing", text);
        }
        if e.nothing || mark {
            continue;
        }
        // A closed path parts the sheet, also when the piece in it is dust or all of it is kerf.
        let closed = gone || back.is_some_and(|(d, _)| d <= c.kerf) && c.encloses();
        if let Some(g) = held.crossed.get(&k) {
            let text = format!(
                "cut {n} stops {:.3} mm before its start, but its leads cross in front of that gap: there is no tab, and the piece comes out with a bump",
                g.wide
            );
            say(Severity::Warning, off, "leads-cross", text);
        }
        if let Some(g) = gap.filter(|_| !closed) {
            say(Severity::Note, off, "tab", tabs::text(n, g.wide - c.kerf));
        } else if !e.parts && !closed {
            let linked = held.linked.contains(&k);
            // Nearly back at its own path: a piece was meant to come out, and it does not.
            let near = back.filter(|(d, along)| *d <= 5.0 * c.kerf && *d < 0.25 * along);
            match near {
                Some((d, _)) if d <= c.kerf || !linked => {
                    let text = format!(
                        "cut {n} does not close: its end is {d:.3} mm from its path and the kerf is {:.3} mm wide, so the piece stays on the sheet",
                        c.kerf
                    );
                    say(Severity::Error, off, "not-closed", text);
                }
                _ => {
                    let text = format!("cut {n} is an open cut: it parts no piece from the sheet");
                    say(Severity::Warning, off, "open-cut", text);
                }
            }
            if !linked {
                continue;
            }
        }
        if !c.offset() {
            plain.push(n);
        }
        let start = c.values.start;
        let corner = on_own_corner(c);
        if b.pierce.in_part() && !corner {
            let text = format!(
                "cut {n} pierces in {}: the lead-in is on the part's side of the edge",
                b.pierce.name
            );
            say(Severity::Error, on, "lead-in-part", text);
        } else if b.pierce.part > 0 && start == Start::Steady {
            let text = format!(
                "cut {n} starts on the edge of {} with M3 and no lead-in: the beam has its full power while the head speeds up, which can scorch the edge",
                b.pierce.name
            );
            say(Severity::Warning, on, "start-on-edge", text);
        } else if b.pierce.part > 0 && start == Start::InPlace {
            let text = format!("cut {n} pierces on the edge of {}", b.pierce.name);
            say(Severity::Error, on, "pierce-on-edge", text);
        } else if b.near_pierce.part > 0 && start == Start::InPlace {
            let text = format!(
                "cut {n} pierces less than half a kerf from the edge of {}: a pierce hole is wider than the kerf",
                b.near_pierce.name
            );
            say(Severity::Warning, on, "pierce-near-edge", text);
        }
        let end_in = b.end.in_part() && !(corner && c.ends_at_start());
        if end_in {
            let text = format!("cut {n} ends in {}: the lead-out cuts the part", b.end.name);
            say(Severity::Error, off, "lead-out-in-part", text);
        }
        let leads_in_part = b.pierce.in_part() && !corner || end_in;
        if b.through > 2.0 * c.kerf && !leads_in_part && !e.in_loose && !e.in_own {
            let text = format!(
                "cut {n} goes {:.1} mm through a part, with the part on both sides: a slot on purpose, or a move to the next contour with the beam on (no G0)",
                b.through
            );
            say(Severity::Warning, on, "cut-through-part", text);
        }
        if b.wrong_side > b.right_side {
            let text = format!(
                "cut {n}: G41 or G42 puts the kerf on the part, not on the scrap: the part loses the kerf's width"
            );
            say(Severity::Error, on, "kerf-wrong-side", text);
        }
    }
    if !plain.is_empty() && !offset_path {
        let some = plain.len() < cuts.iter().filter(|c| c.pts.len() > 1).count();
        let list: Vec<String> = plain.iter().take(20).map(usize::to_string).collect();
        let more = if plain.len() > 20 { ", ..." } else { "" };
        let text = format!(
            "no kerf offset (G41 or G42) in {}cuts {}{more}: the path is taken as the middle of the kerf, so each edge is half a kerf from it; right when the CAM moved the path (say so with --offset-path), else the parts are too small and their holes too large",
            if some { "" } else { "any cut: " },
            list.join(", ")
        );
        out.push(Issue {
            line: cuts[plain[0] - 1].lines[0],
            severity: Severity::Warning,
            rule: "no-kerf-offset",
            text,
        });
    }
    out
}
