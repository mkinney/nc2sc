//! The checks of the cuts against the pieces they leave: a path that does not close, a cut in a
//! piece that already fell out, a pierce or a lead-in on a part, and the kerf on the wrong side or
//! with no offset. The rules and their limits: docs/decisions/24-sheet-cutting.md.
//! Provenance: our own rules, from how sheet cutting works in general.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use gcode_sim::issue::{Issue, Severity};

use crate::cuts::Cut;
use crate::field::Field;
use crate::gap::{Metal, bridge};
use crate::geom::{P, add, dist, left, mul, unit};
use crate::join::{Effect, Join};
use crate::pieces::{Kind, Piece};
use crate::ring::leaves_sheet;
use crate::trail::Return;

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
    /// A bridge that still holds what is inside of the path.
    pub bridge: Option<Return>,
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
}

/// Looks at the sheet beside each cut.
pub fn look(
    f: &Field,
    join: &mut Join,
    pieces: &[Piece],
    cuts: &[Cut],
    effects: &[Effect],
) -> Vec<Beside> {
    let of = pieces.iter().map(|p| (p.root, p)).collect();
    let mut l = Look { f, join, of };
    let gap = 2.0 * f.cell();
    cuts.iter()
        .zip(effects)
        .map(|(c, e)| {
            let half = c.kerf / 2.0;
            let mut b = Beside::default();
            let (Some(first), Some(last)) = (c.pts.first(), c.pts.last()) else {
                return b;
            };
            b.pierce = l.around(*first, half + gap);
            b.near_pierce = l.around(*first, c.kerf.max(half + gap));
            b.end = l.around(*last, half + gap);
            let loose = e.frees.iter().filter_map(|r| l.of.get(r));
            let loose = loose.filter(|p| p.kind != Kind::Sheet);
            let freed = loose.map(|p| (p.root, p.area_mm2)).collect();
            b.bridge = bridge(&c.pts, c.kerf, half + gap, &freed, |p| {
                let piece = l.join.piece(l.f, l.f.nearest(p))?;
                let held = l.join.is_held(piece);
                Some(Metal { piece, held })
            });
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

/// The rules. `f` is the last state of the sheet. `offset_path`: the caller says that the program's path is the middle of the kerf.
pub fn check(
    cuts: &[Cut],
    beside: &[Beside],
    effects: &[Effect],
    pieces: &[Piece],
    f: &Field,
    offset_path: bool,
) -> Vec<Issue> {
    let mut out = Vec::new();
    let mut plain = Vec::new();
    for (k, ((c, b), e)) in cuts.iter().zip(beside).zip(effects).enumerate() {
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
        let gone = leaves_sheet(&c.pts, c.kerf, &f.sheet);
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
        if !e.parts && !closed {
            // Nearly back at its own path: a piece was meant to come out, and it does not.
            let end = back.filter(|(d, along)| *d <= 5.0 * c.kerf && *d < 0.25 * along);
            // With leads the ends are far from the outline: then any two places of the path.
            let near = end
                .map(|(d, _)| ("its end is", d, "from its path"))
                .or_else(|| Some(("its path comes back to", b.bridge?.gap, "from itself")));
            match near {
                Some((what, d, from)) => {
                    let text = format!(
                        "cut {n} does not close: {what} {d:.3} mm {from} and the kerf is {:.3} mm wide, so the piece stays on the sheet",
                        c.kerf
                    );
                    say(Severity::Error, off, "not-closed", text);
                }
                None => {
                    let text = format!("cut {n} is an open cut: it parts no piece from the sheet");
                    say(Severity::Warning, off, "open-cut", text);
                }
            }
            continue;
        }
        // It parts something, a slug at a corner for example, and a larger piece was meant to come
        // out.
        if let Some(r) = b.bridge {
            // Only dust between the leads came off: nothing says that the cut is right.
            let mut loose = pieces.iter().filter(|p| p.kind != Kind::Sheet);
            let (severity, what) = if loose.any(|p| e.frees.contains(&p.root)) {
                (Severity::Warning, "parts a piece, but its path also")
            } else {
                (Severity::Error, "does not close: its path")
            };
            let text = format!(
                "cut {n} {what} comes back to {:.3} mm from itself and the kerf is {:.3} mm wide, so what is inside of it stays on the sheet",
                r.gap, c.kerf
            );
            say(severity, off, "not-closed", text);
        }
        if !c.offset() {
            plain.push(n);
        }
        if b.pierce.in_part() {
            let text = format!(
                "cut {n} pierces in {}: the lead-in is on the part's side of the edge",
                b.pierce.name
            );
            say(Severity::Error, on, "lead-in-part", text);
        } else if b.pierce.part > 0 {
            let text = format!("cut {n} pierces on the edge of {}", b.pierce.name);
            say(Severity::Error, on, "pierce-on-edge", text);
        } else if b.near_pierce.part > 0 {
            let text = format!(
                "cut {n} pierces less than half a kerf from the edge of {}: a pierce hole is wider than the kerf",
                b.near_pierce.name
            );
            say(Severity::Warning, on, "pierce-near-edge", text);
        }
        if b.end.in_part() {
            let text = format!("cut {n} ends in {}: the lead-out cuts the part", b.end.name);
            say(Severity::Error, off, "lead-out-in-part", text);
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
