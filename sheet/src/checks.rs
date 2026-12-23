//! The checks of the cuts against the pieces they leave: a path that does not close, a cut in a
//! piece that already fell out, a pierce or a lead-in on a part, and the kerf on the wrong side or
//! with no offset. The rules and their limits: docs/decisions/24-sheet-cutting.md.
//! Provenance: our own rules, from how sheet cutting works in general.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use gcode_sim::catalog::{f3, t, tr};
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
            let text = tr!("sheet.checks.cut_pierce_no_move", n = n);
            say(Severity::Note, on, "mark", text);
        }
        if e.in_loose {
            let text = tr!("sheet.checks.cut_piece_earlier_cuts", n = n);
            say(Severity::Error, on, "cut-after-drop", text);
        }
        // A lead-out that ends in the part has its own rule below.
        if e.in_own && !e.in_loose && !b.end.in_part() {
            let text = tr!("sheet.checks.cut_lets_part_go", n = n);
            say(Severity::Error, on, "cut-after-drop", text);
        }
        let back = c.closest_return();
        let gone = leaves_sheet(&c.pts, c.kerf, &f.sheet);
        if gone {
            let what = if e.nothing {
                t("sheet.checks.closed_path_off_sheet")
            } else {
                t("sheet.checks.closed_path_leaves_sheet")
            };
            say(
                Severity::Error,
                on,
                "off-sheet",
                tr!("sheet.checks.cut_what", n = n, what = what),
            );
        }
        if e.nothing && !gone {
            let text = tr!("sheet.checks.cut_removes_nothing_off", n = n);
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
                .map(|(d, _)| {
                    tr!(
                        "sheet.checks.cut_does_not_close",
                        n = n,
                        gap = f3(d),
                        kerf = f3(c.kerf)
                    )
                })
                .or_else(|| {
                    Some(tr!(
                        "sheet.checks.cut_path_does_not_close",
                        n = n,
                        gap = f3(b.bridge?.gap),
                        kerf = f3(c.kerf)
                    ))
                });
            match near {
                Some(text) => say(Severity::Error, off, "not-closed", text),
                None => {
                    let text = tr!("sheet.checks.cut_open_cut_parts", n = n);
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
            let (gap, kerf) = (f3(r.gap), f3(c.kerf));
            let (severity, text) = if loose.any(|p| e.frees.contains(&p.root)) {
                let text = tr!(
                    "sheet.checks.cut_parts_piece_inside_stays",
                    n = n,
                    gap = gap,
                    kerf = kerf
                );
                (Severity::Warning, text)
            } else {
                let text = tr!(
                    "sheet.checks.cut_does_not_close_inside_stays",
                    n = n,
                    gap = gap,
                    kerf = kerf
                );
                (Severity::Error, text)
            };
            say(severity, off, "not-closed", text);
        }
        if !c.offset() {
            plain.push(n);
        }
        if b.pierce.in_part() {
            let text = tr!(
                "sheet.checks.cut_pierces_lead_part",
                n = n,
                pierce = b.pierce.name
            );
            say(Severity::Error, on, "lead-in-part", text);
        } else if b.pierce.part > 0 {
            let text = tr!(
                "sheet.checks.cut_pierces_edge",
                n = n,
                pierce = b.pierce.name
            );
            say(Severity::Error, on, "pierce-on-edge", text);
        } else if b.near_pierce.part > 0 {
            let text = tr!(
                "sheet.checks.cut_pierces_less_half",
                n = n,
                near_pierce = b.near_pierce.name
            );
            say(Severity::Warning, on, "pierce-near-edge", text);
        }
        if b.end.in_part() {
            let text = tr!("sheet.checks.cut_ends_lead_out", n = n, end = b.end.name);
            say(Severity::Error, off, "lead-out-in-part", text);
        }
        if b.wrong_side > b.right_side {
            let text = tr!("sheet.checks.cut_g41_g42_puts", n = n);
            say(Severity::Error, on, "kerf-wrong-side", text);
        }
    }
    if !plain.is_empty() && !offset_path {
        let some = plain.len() < cuts.iter().filter(|c| c.pts.len() > 1).count();
        let list: Vec<String> = plain.iter().take(20).map(usize::to_string).collect();
        let more = if plain.len() > 20 { ", ..." } else { "" };
        let text = tr!(
            "sheet.checks.no_kerf_offset_g41",
            any = if some { "" } else { t("sheet.checks.any_cut") },
            cuts = list.join(", "),
            more = more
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
