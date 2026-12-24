//! The checks of the cuts against the pieces they leave: a path that does not close, a cut in a
//! piece that already fell out, a pierce or a lead-in on a part, and the kerf on the wrong side or
//! with no offset. The rules and their limits: docs/decisions/24-sheet-cutting.md.
//! Provenance: our own rules, from how sheet cutting works in general.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use gcode_sim::catalog::{f1, f3, t, tr};
use gcode_sim::issue::{Issue, Severity};

use crate::cuts::Cut;
use crate::field::Field;
use crate::gap::{Metal, bridge, scrap_stays};
use crate::geom::{P, add, dist, left, mul, unit};
use crate::held::Held;
use crate::join::{Effect, Join};
use crate::pieces::{Kind, Piece};
use crate::ring::leaves_sheet;
use crate::start::{Start, on_own_corner};
use crate::tabs;
use crate::trail::{Return, Trail};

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
    /// A bridge that still holds what is inside of the path; a gap that `--tabs` allows is none.
    pub bridge: Option<Return>,
    /// The width of a bridge that only holds scrap: the tongue in the notch of a part that came out.
    pub scrap: Option<f64>,
    /// The width of a bridge that can be a missed end or a shape on purpose.
    pub doubt: Option<f64>,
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
            let mut metal = |p| {
                let piece = l.join.piece(l.f, l.f.nearest(p))?;
                let held = l.join.is_held(piece);
                let part = l.of.get(&piece).is_some_and(|p| p.kind == Kind::Part);
                Some(Metal { piece, held, part })
            };
            let found = bridge(&c.pts, c.kerf, half + gap, &freed, &mut metal);
            b.bridge = found.holds;
            b.doubt = found.doubt.map(|r| r.gap);
            let t = Trail::new(&c.pts);
            let end = t.end_returns(3.0 * c.kerf);
            let end = end.min_by(|a, b| a.gap.total_cmp(&b.gap));
            let end = end.filter(|r| r.gap > c.kerf && r.gap <= 5.0 * c.kerf);
            let end = end.filter(|r| scrap_stays(&t, r, [half + gap, c.kerf], &mut metal));
            b.scrap = end.or(found.scrap).map(|r| r.gap);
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

/// The rules. `f` is the last state of the sheet. `offset_path`: the caller says that the program's
/// path is the middle of the kerf. `held`: the contours that tabs hold; `beside` is then read with
/// their gaps closed.
pub fn check(
    cuts: &[Cut],
    beside: &[Beside],
    effects: &[Effect],
    pieces: &[Piece],
    f: &Field,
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
        let gap = held.own.get(&k);
        let gone = leaves_sheet(&c.pts, c.kerf, &f.sheet)
            || gap.is_some_and(|g| leaves_sheet(&g.ring, c.kerf, &f.sheet));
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
        if let Some(g) = held.crossed.get(&k) {
            let text = tr!("sheet.checks.leads_cross_gap", n = n, gap = f3(g.wide));
            say(Severity::Warning, off, "leads-cross", text);
        }
        let mut bridge = b.bridge;
        if let Some(g) = gap.filter(|_| !closed) {
            say(Severity::Note, off, "tab", tabs::text(n, g.wide - c.kerf));
        } else if !e.parts && !closed {
            let linked = held.linked.contains(&k);
            // Nearly back at its own path: a piece was meant to come out, and it does not.
            let end = back.filter(|(d, along)| *d <= 5.0 * c.kerf && *d < 0.25 * along);
            let end = end.filter(|(d, _)| *d <= c.kerf || !linked && b.scrap.is_none());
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
                        gap = f3(bridge?.gap),
                        kerf = f3(c.kerf)
                    ))
                });
            match near {
                Some(text) => {
                    say(Severity::Error, off, "not-closed", text);
                    // Said once.
                    bridge = None;
                }
                None => {
                    let text = match b.scrap {
                        Some(gap) => tr!("sheet.checks.cut_leaves_scrap", n = n, gap = f3(gap)),
                        None => tr!("sheet.checks.cut_open_cut_parts", n = n),
                    };
                    say(Severity::Warning, off, "open-cut", text);
                }
            }
            if !linked {
                continue;
            }
        } else if !e.parts && !gone && bridge.is_none() && c.only_a_lead_closes() {
            let text = tr!("sheet.checks.cut_side_missing", n = n);
            say(Severity::Warning, off, "open-cut", text);
        }
        // It parts something, a slug at a corner for example, and a larger piece was meant to come
        // out.
        if let Some(r) = bridge {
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
        } else if let Some(gap) = b.doubt.filter(|_| e.parts) {
            let text = tr!("sheet.checks.cut_parts_doubt", n = n, gap = f3(gap));
            say(Severity::Warning, off, "open-cut", text);
        }
        if !c.offset() {
            plain.push(n);
        }
        let start = c.values.start;
        let corner = on_own_corner(c);
        if b.pierce.in_part() && !corner {
            let text = tr!(
                "sheet.checks.cut_pierces_lead_part",
                n = n,
                pierce = b.pierce.name
            );
            say(Severity::Error, on, "lead-in-part", text);
        } else if b.pierce.part > 0 && start == Start::Steady {
            let text = tr!(
                "sheet.checks.cut_starts_edge_m3",
                n = n,
                pierce = b.pierce.name
            );
            say(Severity::Warning, on, "start-on-edge", text);
        } else if b.pierce.part > 0 && start == Start::InPlace {
            let text = tr!(
                "sheet.checks.cut_pierces_edge",
                n = n,
                pierce = b.pierce.name
            );
            say(Severity::Error, on, "pierce-on-edge", text);
        } else if b.near_pierce.part > 0 && start == Start::InPlace {
            let text = tr!(
                "sheet.checks.cut_pierces_less_half",
                n = n,
                near_pierce = b.near_pierce.name
            );
            say(Severity::Warning, on, "pierce-near-edge", text);
        }
        let end_in = b.end.in_part() && !(corner && c.ends_at_start());
        if end_in {
            let text = tr!("sheet.checks.cut_ends_lead_out", n = n, end = b.end.name);
            say(Severity::Error, off, "lead-out-in-part", text);
        }
        let leads_in_part = b.pierce.in_part() && !corner || end_in;
        if b.through > 2.0 * c.kerf && !leads_in_part && !e.in_loose && !e.in_own {
            let text = tr!("sheet.checks.cut_through_part", n = n, way = f1(b.through));
            say(Severity::Warning, on, "cut-through-part", text);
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
