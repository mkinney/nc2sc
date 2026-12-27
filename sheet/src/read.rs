//! Reads a 2D cutting program: the moves in the plane of the sheet and where the cutting goes on
//! and off. A code that it does not know is an error, never a guess.
//! Provenance: RS-274/NGC words, modes and arcs (NIST RS274NGC v3, public) and the code tables.

use std::collections::{BTreeMap, BTreeSet};

use gcode_sim::catalog::{t, tr};
use gcode_sim::issue::{Issue, Severity, Units};
use nc_lint::token::{Block, Code, tokenize};

use crate::codes::{Act, Table};
use crate::geom::{Elem, P};
use crate::start::Start;

mod beam;
mod end;
mod groups;
mod head;
mod jet;
mod moves;
mod words;

/// Farthest coordinate that is followed (mm), as in gcode-sim (#35).
const MAX_MM: f64 = gcode_sim::motion::MAX_COORD_MM;

/// The kerf offset in force for a move.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Comp {
    /// The offset (mm), above zero to the left of the path (G41), below zero to its right.
    pub by: f64,
    /// Which G41 or G42 of the program it is.
    pub id: usize,
}

/// The values of a cut that the program or the control's table gives.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Values {
    pub set: BTreeMap<&'static str, f64>,
    /// The control takes the others from its own table (M200 on PathPilot).
    pub from_table: bool,
    /// It marks the sheet and does not cut through (a laser under the user's `--cut-power`).
    pub mark: bool,
    pub start: Start,
}

/// The cut that is open.
#[derive(Debug, Default)]
struct Open {
    /// Its [`Item::On`] in the items.
    at: usize,
    /// The head has moved in it.
    moved: bool,
    /// Its error for the abrasive is given.
    told: bool,
    /// The line of a move with an abrasive code beside it: which comes first is not known.
    unsure: usize,
}

/// What the program does, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Move {
        line: usize,
        rapid: bool,
        elem: Elem,
        comp: Option<Comp>,
    },
    /// The head comes from a place that is not known (after G28 or G30) to this one.
    Jump {
        to: P,
    },
    On {
        line: usize,
        at: Option<P>,
        kerf: Option<f64>,
        values: Values,
    },
    Off {
        line: usize,
    },
    /// The program stops with the cutting on (a wire that stays in the work).
    Stop,
}

#[derive(Debug, Default)]
pub struct Read {
    pub items: Vec<Item>,
    pub issues: Vec<Issue>,
    pub units: Option<Units>,
    pub offsets: BTreeSet<String>,
}

struct Reader<'a> {
    t: &'a Table,
    out: Read,
    motion: Option<i64>,
    absolute: bool,
    centre_absolute: bool,
    pos: [Option<f64>; 2],
    z: Option<f64>,
    /// Z is zero on the sheet (a probe came before).
    z_on_sheet: bool,
    comp: Option<Comp>,
    comps: usize,
    lit: bool,
    /// The width of the options (mm); it wins over the comment's.
    kerf_mm: Option<f64>,
    /// The width of the newest tool comment, in the program's unit.
    kerf_comment: Option<f64>,
    values: Values,
    open: Open,
    beam: beam::Beam,
    nozzle: jet::Nozzle,
}

/// The number after `KERF` in a tool comment `(T<n> ... - KERF 1.5)`, in the program's unit.
/// CamCraft's posts write it.
fn kerf_comment(text: &str) -> Option<f64> {
    let up = text.to_ascii_uppercase();
    let inner = up.trim().strip_prefix("(T")?.split(')').next()?.to_string();
    inner
        .starts_with(|c: char| c.is_ascii_digit())
        .then(|| inner.rsplit_once("- KERF ")?.1.trim().parse().ok())?
        .filter(|k: &f64| k.is_finite() && *k > 0.0)
}

/// `kerf` (mm) wins over the program's tool comments. `through`: the lowest S of a laser that cuts
/// through the sheet; without it, each does.
pub fn read(text: &str, t: &Table, kerf: Option<f64>, through: Option<f64>) -> Read {
    let mut r = Reader {
        t,
        out: Read::default(),
        motion: None,
        absolute: true,
        centre_absolute: false,
        pos: [None; 2],
        z: None,
        z_on_sheet: false,
        comp: None,
        comps: 0,
        lit: false,
        kerf_mm: kerf,
        kerf_comment: None,
        values: Values::default(),
        open: Open::default(),
        beam: beam::Beam::default(),
        nozzle: jet::Nozzle::default(),
    };
    if r.is_laser() {
        r.beam.through = through;
        r.motion = Some(0); // Grbl starts in G0 (wiki p.2)
        r.beam_refusals(text);
    }
    r.after_semicolons(text);
    let mut last = 0;
    for (i, line) in text.lines().enumerate() {
        for b in tokenize(line) {
            let b = Block { line: i + 1, ..b };
            last = b.line;
            if r.block(&b) {
                r.end(b.line);
                r.after_end(text, b.line);
                return r.out;
            }
        }
    }
    r.end(last);
    r.out
}

impl Reader<'_> {
    fn issue(&mut self, line: usize, severity: Severity, rule: &'static str, text: String) {
        self.out.issues.push(Issue {
            line,
            severity,
            rule,
            text,
        });
    }

    fn error(&mut self, line: usize, rule: &'static str, text: impl Into<String>) {
        self.issue(line, Severity::Error, rule, text.into());
    }

    fn end(&mut self, line: usize) {
        self.beam_end(line);
        if self.lit {
            self.error(line, "head-on-at-end", t("sheet.read.program_ends_cutting"));
        }
    }

    fn scale(&mut self, line: usize) -> f64 {
        if self.out.units.is_none() {
            self.out.units = Some(Units::Mm);
            self.error(line, "no-units", t("sheet.read.length_before_g20_g21"));
        }
        self.out.units.map_or(1.0, Units::scale)
    }

    /// The kerf width (mm) that is known at this line.
    fn kerf(&mut self, line: usize) -> Option<f64> {
        match (self.kerf_mm, self.kerf_comment) {
            (Some(k), _) => Some(k),
            (None, Some(k)) => Some(k * self.scale(line)),
            (None, None) => None,
        }
    }

    fn word(&self, b: &Block, l: char) -> Option<f64> {
        b.word(l).and_then(|w| w.value)
    }

    /// Reads one block; true at the end of the program.
    fn block(&mut self, b: &Block) -> bool {
        if b.is_percent {
            return false;
        }
        if let Some(k) = kerf_comment(&b.text) {
            self.kerf_comment = Some(k);
        }
        if self.beam.refused.contains(&b.line) {
            return false;
        }
        for (_, raw) in &b.format_issues {
            let raw: String = raw.chars().take(40).collect();
            self.error(b.line, "bad-word", tr!("sheet.read.cannot_read", raw = raw));
        }
        if b.is_macro {
            self.error(
                b.line,
                "not-interpreted",
                t("sheet.read.macro_statement_value_block"),
            );
            self.pos = [None; 2];
            return false;
        }
        if b.text.starts_with('/') && !b.words.is_empty() {
            let text = t("sheet.read.block_operator_can_switch").into();
            self.issue(b.line, Severity::Warning, "optional-block", text);
        }
        let twice = b.words.iter().enumerate().find(|(i, w)| {
            !matches!(w.letter, 'G' | 'M') && b.words[..*i].iter().any(|v| v.letter == w.letter)
        });
        if let Some((_, w)) = twice {
            let text = tr!("sheet.read.two_words_block", letter = w.letter);
            self.error(b.line, "bad-word", text);
        }
        let codes: Vec<Code> = b.codes('G').chain(b.codes('M')).collect();
        let rounded = words::rounded(b).map(|raw| {
            let raw: String = raw.chars().take(40).collect();
            let text = tr!("sheet.read.not_code_known_block", raw = raw);
            ("not-interpreted", text)
        });
        if let Some((rule, text)) = rounded.or_else(|| groups::conflict(self.t, &codes)) {
            self.error(b.line, rule, text);
            self.pos = [None; 2];
            self.z = None;
            return false;
        }
        // Units first: the other words of the block are in them.
        for (_, n) in codes.iter().filter(|c| c.0 == 'G') {
            match n {
                200 => self.out.units = Some(Units::Inch),
                210 => self.out.units = Some(Units::Mm),
                _ => {}
            }
        }
        let (mut switch, mut home, mut plain, mut done) = (None, false, true, false);
        for &c in &codes {
            match self.t.act(c) {
                Some(a @ (Act::On | Act::Off)) => switch = Some(a),
                Some(a) => self.set(b, a),
                None => match self.common(b, c) {
                    Next::Go => {}
                    Next::Home => home = true,
                    Next::Skip => plain = false,
                    Next::End => done = true,
                },
            }
        }
        let arc = self.motion.is_some_and(|m| m >= 20);
        // An arc can be a full circle with no X or Y.
        let moves = ['X', 'Y', 'Z', 'I', 'J'].iter().any(|l| b.has(*l))
            || arc && (b.has('K') || b.has('R'));
        // The arc words are read only when the block moves in an arc.
        self.unread(b, &codes, arc && moves && plain && !home);
        if switch.is_some() && (home || moves) {
            let text = t("sheet.read.cutting_goes_off_block");
            self.error(b.line, "order-not-known", text);
        }
        if self.is_laser() {
            self.beam_before(b, plain && moves, home);
        }
        self.jet_before(b, home || moves);
        if home {
            self.home(b);
        } else if plain && moves {
            self.motion(b);
        }
        match switch {
            Some(Act::On) => self.on(b.line),
            Some(_) => {
                self.water_off(b.line);
                self.off(b.line);
            }
            None => {}
        }
        if self.is_laser() {
            self.beam_after(b, done);
        }
        self.jet_stop(b);
        self.torch_stop(b);
        done
    }

    /// The codes that all the tables share.
    fn common(&mut self, b: &Block, c: Code) -> Next {
        match c {
            ('G', 0 | 10 | 20 | 30) => self.motion = Some(c.1),
            ('G', 800) => self.motion = None,
            ('G', 40) => self.dwell(b),
            ('G', 930 | 940) => self.nozzle.inverse_time = c.1 == 930,
            ('G', 170 | 200 | 210 | 430 | 490 | 610 | 611 | 640 | 950 | 980 | 990) => {}
            ('G', 281 | 301) => {
                if ['X', 'Y', 'Z', 'I', 'J'].iter().any(|l| b.has(*l)) {
                    let text = t("sheet.read.axis_words_beside_g28_1");
                    self.error(b.line, "not-interpreted", text);
                    self.pos = [None; 2];
                    self.z = None;
                }
                return Next::Skip;
            }
            ('G', 280 | 300) => return Next::Home,
            ('G', 400) => self.comp = None,
            ('G', 410 | 420 | 411 | 421) => {
                let side = if c.1 / 10 == 41 { 1.0 } else { -1.0 };
                self.start_comp(b, side, c.1 % 10 == 1);
            }
            ('G', 540 | 550 | 560 | 570 | 580 | 590 | 591 | 592 | 593) => {
                let name = format!("G{}", c.1 as f64 / 10.0);
                if self.out.offsets.insert(name) && self.out.offsets.len() == 2 {
                    let text = t("sheet.read.second_work_offset_where");
                    self.error(b.line, "work-offsets", text);
                }
            }
            ('G', 900) => self.absolute = true,
            ('G', 910) => self.absolute = false,
            ('G', 901) => self.centre_absolute = true,
            ('G', 911) => self.centre_absolute = false,
            ('M', 0 | 10 | 60 | 70 | 80 | 90 | 480 | 490 | 500 | 510) => {}
            ('M', 20 | 300) => return Next::End,
            (l, n) => {
                let text = tr!(
                    "sheet.read.not_interpreted",
                    letter = l,
                    number = n as f64 / 10.0
                );
                self.error(b.line, "not-interpreted", text);
                if l == 'G' {
                    self.pos = [None; 2];
                    return Next::Skip;
                }
            }
        }
        Next::Go
    }
}

/// What a common code leaves for the rest of its block.
enum Next {
    Go,
    /// G28 or G30.
    Home,
    /// The axis words of the block are not a move.
    Skip,
    End,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kerf_is_read_from_a_tool_comment_only() {
        assert_eq!(
            kerf_comment("(T1 PT-KERF-150 - PLASMA TORCH - KERF 1.5)"),
            Some(1.5)
        );
        for no in [
            "(KERF 1.5)",
            "(T1 TORCH)",
            "(TEST - KERF 2)",
            "(T1 - KERF x)",
            "(T1 - KERF 0)",
        ] {
            assert_eq!(kerf_comment(no), None, "{no}");
        }
    }
}
