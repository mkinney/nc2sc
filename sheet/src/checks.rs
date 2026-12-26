//! The checks of the cuts against the pieces they leave: a path that does not close, a cut in a
//! piece that already fell out, a pierce or a lead-in on a part, and the kerf on the wrong side or
//! with no offset. The rules and their limits: docs/decisions/24-sheet-cutting.md.
//! Provenance: our own rules, from how sheet cutting works in general.

use gcode_sim::catalog::{f1, f3, t, tr};
use gcode_sim::issue::{Issue, Severity};

use crate::beside::Beside;
use crate::contour;
use crate::cuts::Cut;
use crate::field::Field;
use crate::held::Held;
use crate::join::Effect;
use crate::pieces::{Kind, Piece};
use crate::ring::leaves_sheet;
use crate::start::{Start, on_own_corner};
use crate::tabs;
use crate::tongue;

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
            // A part of the same cut that did not come out: the cut is not right as a whole. `mouth` is
            // not in it: that can be the lead-in itself, and is a warning below.
            let notches = !b.notches.is_empty() || !b.across.is_empty();
            let missed = b.bridge.is_some() || b.doubt.is_some() || notches;
            match contour::flat_lead(n, c, e, pieces).filter(|_| !missed) {
                Some(text) => say(Severity::Note, off, "flat-lead-in", text),
                None => {
                    let text = tr!("sheet.checks.cut_lets_part_go", n = n);
                    say(Severity::Error, on, "cut-after-drop", text);
                }
            }
        }
        for (severity, rule, text) in contour::remarks(n, c, e, pieces, f.cell()) {
            say(severity, off, rule, text);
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
        let mut notches = b.notches.clone();
        for left in b.scrap.values() {
            say(Severity::Warning, off, "open-cut", tongue::stays(n, left));
        }
        if let Some(g) = gap.filter(|_| !closed) {
            say(Severity::Note, off, "tab", tabs::text(n, g.wide - c.kerf));
        } else if !e.parts && !closed {
            let linked = held.linked.contains(&k);
            // Nearly back at its own path: a piece was meant to come out, and it does not.
            let end = back.filter(|(d, along)| *d <= 5.0 * c.kerf && *d < 0.25 * along);
            let end = end.filter(|(d, _)| *d <= c.kerf || !linked);
            if end.is_some_and(|(d, _)| d > c.kerf) {
                notches.extend(&b.end_notches);
            }
            // What such an end leaves in a notch is said by its own text.
            let in_notch = b.end_named || !b.end_notches.is_empty();
            let end = end.filter(|(d, _)| *d <= c.kerf || b.open_end.is_some() || !in_notch);
            // With leads the ends are far from the outline: then any two places of the path.
            let near = end
                .map(|(d, _)| {
                    let gap = b.open_end.filter(|_| d > c.kerf).unwrap_or(d);
                    tr!(
                        "sheet.checks.cut_does_not_close",
                        n = n,
                        gap = f3(gap),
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
                None if b.scrap.is_empty() && notches.is_empty() => {
                    let text = tr!("sheet.checks.cut_open_cut_parts", n = n);
                    say(Severity::Warning, off, "open-cut", text);
                }
                // Said on its own.
                None => {}
            }
            for left in notches.drain(..) {
                say(
                    Severity::Error,
                    off,
                    "not-closed",
                    tongue::left_behind(n, &left),
                );
            }
            if !linked {
                continue;
            }
        } else if !e.parts
            && !gone
            && bridge.is_none()
            && notches.is_empty()
            && b.scrap.is_empty()
            && c.only_a_lead_closes()
        {
            let text = tr!("sheet.checks.cut_side_missing", n = n);
            say(Severity::Warning, off, "open-cut", text);
        }
        // The same as below, and the user says that it is a tab.
        for wide in &b.tabs {
            say(Severity::Note, off, "tab", tabs::text(n, wide - c.kerf));
        }
        // The part round the notch came out, and the piece in the notch did not.
        for left in &b.across {
            let text = tongue::left_behind(n, left);
            say(Severity::Error, off, "not-closed", text);
        }
        // It parts something, a slug at a corner for example, and a larger piece was meant to come
        // out. When only dust between the leads came off, nothing says that the cut is right.
        let mut loose = pieces.iter().filter(|p| p.kind != Kind::Sheet);
        let parted = loose.any(|p| e.frees.contains(&p.root));
        for left in &notches {
            let level = [Severity::Error, Severity::Warning][usize::from(parted)];
            say(level, off, "not-closed", tongue::left_behind(n, left));
        }
        let doubt = b.doubt.into_iter().chain(b.mouth).min_by(f64::total_cmp);
        if let Some(r) = bridge {
            let (gap, kerf) = (f3(r.gap), f3(c.kerf));
            let (severity, text) = if parted {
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
        } else if let Some(gap) = doubt.filter(|_| e.parts && b.across.is_empty()) {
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
