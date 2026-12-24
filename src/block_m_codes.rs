//! Two M words of one modal group in a block (#100); the G words are in `modal_groups.rs`.
//! Provenance: ncfacts claims (data/ncfacts/*.jsonl, page-checked; the pages are named below) and the
//! public LinuxCNC M-code page (linuxcnc.org/docs/html/gcode/m-code.html), in our own words.

use std::borrow::Cow;

use nc_lint::token::Block;

use crate::dialect::Control;
use crate::interp::Interp;
use crate::modal_groups::{clash, linuxcnc_groups, names};

const SPINDLE: &[i64] = &[30, 40, 50];
const SPINDLE_AND_ORIENT: &[i64] = &[30, 40, 50, 190];

/// The other M groups of LinuxCNC (p.924), PathPilot (KB 1100MX p.4) and Mach3 (Using Mach3Mill
/// p.118; its tool change: Mach3Turn p.105): stop, tool change, coolant, override. PathPilot's table does not have the tool
/// change; two M6 in a block are doubtful there, so they are an error too.
const FAMILY: &[&[i64]] = &[STOP, &[60], &[70, 80, 90], &[480, 490]];
const STOP: &[i64] = &[0, 10, 20, 300, 600];

/// The output and input pins: M group 5 of LinuxCNC (p.924). PathPilot takes one relay in a block
/// (UM10564 p.190); no fact gives it the others as a group.
const LINUXCNC_PINS: &[i64] = &[620, 630, 640, 650, 660, 670, 680];
const PATHPILOT_PINS: &[i64] = &[640, 650];

/// M19 is in the group of M3, M4 and M5 on LinuxCNC (M-code page, M19). No fact says it for
/// PathPilot: beside M3 or M4 it is not known there whether the spindle turns, so that is an error;
/// beside M5 it stands still in any order.
fn spindle(c: Control, ms: &[i64]) -> &'static [i64] {
    let starts = ms.iter().any(|m| matches!(m, 30 | 40));
    match c {
        Control::LinuxCnc => SPINDLE_AND_ORIENT,
        Control::Tormach if starts => SPINDLE_AND_ORIENT,
        _ => SPINDLE,
    }
}

impl Interp<'_> {
    /// Reports each clash. The words of the spindle group are taken out, and the M2 or M30 beside a
    /// stop (`M0 M30`), so that the rest of the program is checked too. The others stay: they move
    /// nothing, or (M6 twice) have one meaning.
    pub(crate) fn drop_m_clashes(&mut self, b: &mut Cow<Block>, strict: bool) {
        let control = self.d.control;
        let ms: Vec<i64> = b.codes('M').map(|c| c.1).collect();
        // M100 to M199 are M group 10 of LinuxCNC (p.924).
        let user = |m: &i64| control == Control::LinuxCnc && (1000..2000).contains(m);
        let user: Vec<i64> = ms.iter().copied().filter(user).collect();
        let mut groups: Vec<&[i64]> = vec![&user];
        if linuxcnc_groups(control) {
            groups.extend(FAMILY);
        }
        match control {
            Control::LinuxCnc => groups.push(LINUXCNC_PINS),
            Control::Tormach => groups.push(PATHPILOT_PINS),
            _ => {}
        }
        let mut gone = clash(&ms, spindle(control, &ms), strict);
        if !gone.is_empty() {
            self.report_clash(b.line, &names('M', &gone), false);
        }
        for group in groups {
            let named = clash(&ms, group, strict);
            if named.is_empty() {
                continue;
            }
            self.report_clash(b.line, &names('M', &named), false);
            let end = |m: &i64| matches!(m, 20 | 300);
            if !named.iter().all(end) {
                gone.extend(named.into_iter().filter(end));
            }
        }
        if !gone.is_empty() {
            let gone = |c| matches!(c, Some(('M', m)) if gone.contains(&m));
            b.to_mut().words.retain(|w| !gone(w.code()));
        }
    }
}
