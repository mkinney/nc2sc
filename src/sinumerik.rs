//! The SINUMERIK mill dialect (#5), a first subset: straight moves and arcs, units, G90/G91 with
//! `AC()` and `IC()`, work offsets, T and M6. Its codes differ too much from the other controls to
//! share their block reader (G70 and G71 are units, G74 is a reference move), so it has its own, and
//! that one is closed by default: a word or a code that is not named here is an error.
//! Provenance: ncfacts claims (data/ncfacts/sinumerik-828d-mill.jsonl, page-checked), in our own
//! words.

use nc_lint::token::{Block, tokenize};

use crate::comments::quote;
use crate::dialect::{Control, Dialect, LCNC_RADIUS};
use crate::interp::{Interp, State};
use crate::issue::{Severity, Units};
use crate::sinumerik_lex::{Line, Value, header, read, tool_use};

const DOC: &str = "SINUMERIK 828D NC programming, Programming Manual, A5E48764001B AH (07/2024)";
const ROMI: &str = "ROMI Programming and Operation Manual, ROMI D Line, CNC Siemens 828D (T45698A)";

pub(crate) fn dialect() -> Dialect {
    Dialect {
        control: Control::Sinumerik,
        name: "sinumerik",
        facts_id: "sinumerik-828d-mill",
        arc_centre_modes: false,
        g98_higher_of_initial_and_r: false,
        arc_radius_rule: Some(LCNC_RADIUS),
        whole_number_is_smallest_unit: false,
        sources: vec![
            format!("{DOC} p.172: G70 and G700 are inch, G71 and G710 are millimetre"),
            format!(
                "{DOC} p.163 and p.166: AC() is absolute and IC() incremental, for its own word only"
            ),
            format!(
                "{DOC} p.203: I, J and K are incremental from the arc start; a zero may be left out"
            ),
            format!(
                "{ROMI} p.26: a negative CR is an arc over 180 degrees; an arc with a centre and no end point is a full circle"
            ),
            format!(
                "{ROMI} p.27: TURN is the number of full circles before the arc to the end point; {DOC} p.218: 0 to 999"
            ),
            format!(
                "{DOC} p.158: G53, G153 and SUPA suppress the work offset in their own block; G500 turns it off"
            ),
            format!(
                "{DOC} p.67: M6 loads the tool that T selected, with the offset that D selected; p.1098: D0 turns the tool offsets off"
            ),
            format!(
                "{DOC} p.63: the plane (G17 to G19) decides the axis of the tool length, and it is G18 at power-on"
            ),
            format!(
                "{DOC}: no fact gives a number for the arc radius check; gcode-sim takes LinuxCNC's limits (0.5 mm, or 0.005 mm and 0.1 % of the radius)"
            ),
        ],
    }
}

/// What a block leaves in force, besides the interpreter's own state.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Modes {
    /// D0: the tool length is not applied, until D1. M6 keeps it: it takes the offset that D
    /// selected.
    pub no_length: bool,
    /// G500: no work offset is applied.
    pub no_offset: bool,
    /// A block of the program was read, so a `%` line is not its header any more.
    begun: bool,
}

/// What a block does besides its moves.
#[derive(Debug, Default)]
pub(crate) struct Does {
    /// Something in it is not simulated, so its moves are not run.
    refused: bool,
    pub dwell: bool,
    /// G53, G153 or SUPA.
    pub machine: bool,
    pub tool_change: bool,
    /// Its refused text selects a tool, or may.
    names_tool: bool,
    end: bool,
}

/// The unit that a code sets.
fn unit(g: i64) -> Option<Units> {
    match g {
        70 | 700 => Some(Units::Inch),
        71 | 710 => Some(Units::Mm),
        _ => None,
    }
}

/// The group of a G code that is run; a block has at most one code of each.
fn group(g: i64) -> Option<u8> {
    match g {
        0..=3 => Some(1),
        17..=19 => Some(6),
        40..=42 => Some(7),
        54..=57 | 500 | 505..=599 => Some(8),
        53 | 153 => Some(9),
        70 | 71 | 700 | 710 => Some(13),
        90 | 91 => Some(14),
        93..=95 => Some(15),
        _ => None,
    }
}

impl Line {
    pub(crate) fn get(&self, name: &str) -> Option<Value> {
        self.words.iter().find(|w| w.name == name)?.value
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.words.iter().any(|w| w.name == name)
    }

    /// The whole numbers of an address, in order.
    fn numbers(&self, name: &str) -> Vec<i64> {
        let of = self.words.iter().filter(|w| w.name == name);
        of.filter_map(|w| whole(w.value)).collect()
    }
}

/// A comment as the shared reader of tool comments takes it. Only `;` starts a comment here, so
/// `; T8 ...` and `; (T8 ...)` say what `(T8 ...)` says on the other controls. With other brackets
/// in it, it goes there as it is, and gives no shape.
fn comment_text(comment: &str) -> String {
    let text = comment.trim_start_matches(';').trim();
    let inner = text
        .strip_prefix('(')
        .and_then(|t| t.strip_suffix(')'))
        .unwrap_or(text);
    if inner.is_empty() || inner.contains(['(', ')', ';']) {
        return comment.to_string();
    }
    format!("({inner})")
}

/// A word's value as a whole number, as each code, tool and offset number is.
pub(crate) fn whole(value: Option<Value>) -> Option<i64> {
    match value {
        Some(Value::Plain(v)) if v.fract() == 0.0 && (0.0..=1e6).contains(&v) => Some(v as i64),
        _ => None,
    }
}

impl Interp<'_> {
    /// Runs the whole program.
    pub(crate) fn run_sinumerik(&mut self, text: &str) {
        let mut modes = Modes::default();
        // The plane at power-on (p.63), until the program selects one.
        self.st.plane = 18;
        for (i, line) in text.lines().enumerate() {
            // The name of the program in a file, such as `%_N_PART_MPF`.
            if !modes.begun && header(line) {
                continue;
            }
            let b = read(line);
            modes.begun |= !b.words.is_empty() || b.refused.is_some();
            let goes_on = self.sinumerik_block(&mut modes, i + 1, &b);
            if !goes_on && !self.full {
                self.sinumerik_after_end(text, i + 1);
            }
            if !goes_on || self.full {
                break;
            }
        }
    }

    pub(crate) fn error(&mut self, line: usize, rule: &'static str, text: String) {
        self.issue(line, Severity::Error, rule, text);
    }

    /// One block; false ends the run. A refused block is not run: the state before it is put back.
    fn sinumerik_block(&mut self, modes: &mut Modes, line: usize, b: &Line) -> bool {
        let gs = b.numbers("G");
        let (state, was) = (self.st.clone(), *modes);
        // The unit of a block holds for the whole block, its comment included. The comments that
        // wait for a unit are read after it (`set_units`), when the block is not refused.
        let units = gs.iter().copied().filter_map(unit).next_back();
        self.st.units = units.or(self.st.units);
        let mut does = Does::default();
        self.check_words(line, b, &mut does);
        self.facts_name(line, b, &gs);
        for &g in &gs {
            self.g_code(modes, line, g, &mut does);
        }
        if let Some(&t) = b.numbers("T").first() {
            self.st.tool_sel = u32::try_from(t).ok();
        }
        let ms = b.numbers("M");
        for &m in &ms {
            self.m_code(line, m, &mut does);
        }
        self.sinumerik_spindle(line, b, &ms, does.dwell);
        match b.numbers("D").first() {
            Some(0) => modes.no_length = true,
            Some(1) => modes.no_length = false,
            Some(d) => {
                let text = format!(
                    "D{d} not simulated: another cutting edge than D1 can have another length, so later moves may be shifted"
                );
                self.once(line, Severity::Error, "not-simulated", text);
            }
            None => {}
        }
        does.machine |= b.has("SUPA");
        if let Some(text) = &b.refused {
            self.refused_text(line, text, &mut does);
        }
        if does.refused || !self.sinumerik_motion(modes, line, b, &does) {
            // Not known after it: the position, the motion mode, and a tool that it names.
            let selects = does.names_tool || b.has("T");
            self.st = State {
                pos: [None; 3],
                motion: None,
                tool: state.tool.filter(|_| !does.tool_change),
                tool_sel: state.tool_sel.filter(|_| !selects),
                ..state
            };
            *modes = was;
            does.end = false;
        } else {
            if let Some(u) = units {
                self.set_units(u);
            }
            self.program_stop(line, &ms.iter().map(|m| m * 10).collect::<Vec<_>>());
            let offsets = gs.iter().filter(|g| matches!(g, 54..=57 | 505..=599));
            self.out
                .work_offsets
                .extend(offsets.map(|g| format!("G{g}")));
        }
        self.read_comments(&Block {
            line,
            text: comment_text(&b.comment),
            ..Block::default()
        });
        !does.end
    }

    /// Reports each word that is not simulated, and each address that is there twice.
    fn check_words(&mut self, line: usize, b: &Line, does: &mut Does) {
        for (i, w) in b.words.iter().enumerate() {
            let name = w.name.as_str();
            let plain = matches!(w.value, Some(Value::Plain(_)));
            let (rule, text) = match name {
                "G" | "M" | "N" | "T" | "D" if whole(w.value).is_none() => {
                    does.tool_change |= name == "M"; // `M=AC(6)` may be a tool change
                    ("word-format", format!("{name} without a whole number"))
                }
                "F" | "S" | "CR" if !plain => ("word-format", format!("{name} with AC() or IC()")),
                "G" | "M" => continue,
                _ if b.words[..i].iter().any(|o| o.name == w.name) => {
                    ("word-format", format!("two {name} words in one block"))
                }
                "N" | "T" | "D" | "F" | "S" | "X" | "Y" | "Z" | "I" | "J" | "K" | "CR" | "TURN"
                | "SUPA" | "MSG" | "WORKPIECE" => continue,
                "A" | "B" | "C" | "U" | "V" | "W" => (
                    "axis-not-simulated",
                    format!("{name} axis word (3 axes only)"),
                ),
                "L" => ("subprogram", "L (subprogram call)".to_string()),
                _ => (
                    "code-not-interpreted",
                    format!("{name} is not interpreted by gcode-sim, it may move the tool"),
                ),
            };
            self.error(line, rule, format!("{text}: the block is not simulated"));
            does.refused = true;
        }
        let gs = b.numbers("G");
        for (i, &g) in gs.iter().enumerate() {
            let same = |o: &&i64| group(g).is_some() && group(**o) == group(g);
            if let Some(o) = gs[..i].iter().find(same) {
                let text = format!(
                    "G{o} and G{g} in one block are of one group: the block is not simulated"
                );
                self.error(line, "word-format", text);
                does.refused = true;
            }
        }
    }

    /// Reports a code that is run and that the control's facts do not name.
    fn facts_name(&mut self, line: usize, b: &Line, gs: &[i64]) {
        // The facts name G505 to G599 as one claim, under G505.
        let g = gs.iter().map(|&g| match g {
            505..=599 => "G505 ".to_string(),
            _ => format!("G{g} "),
        });
        let m = b.numbers("M").into_iter().map(|m| format!("M{m} "));
        let codes: String = g.chain(m).collect();
        if let Some(block) = tokenize(&codes).into_iter().next() {
            self.check_known(&Block { line, ..block });
        }
    }

    fn g_code(&mut self, modes: &mut Modes, line: usize, g: i64, does: &mut Does) {
        match g {
            0..=3 => self.st.motion = Some(g * 10),
            4 => does.dwell = true,
            // Exact stop, compensation off and the feed modes change no geometry.
            9 | 40 | 60 | 601..=603 | 93..=95 => {}
            64 => self.note_once(
                line,
                "path-mode",
                "G64 rounds corners by an amount that the control decides: gcode-sim shows them sharp"
                    .into(),
            ),
            17 => self.st.plane = 17,
            18 => self.st.plane = 18,
            19 => self.st.plane = 19,
            70 | 71 | 700 | 710 => {} // set at the start of the block
            90 => self.st.absolute = true,
            91 => self.st.absolute = false,
            41 | 42 => self.error(
                line,
                "cutter-comp",
                "cutter compensation (G41/G42) is not applied: the path is simulated as programmed"
                    .into(),
            ),
            53 | 153 => does.machine = true,
            54..=57 | 505..=599 => modes.no_offset = false,
            500 => modes.no_offset = true,
            58 | 59 => {
                let text = format!(
                    "G{g} not simulated: it selects a work offset on the 828D and shifts the zero on the 840D and the ONE"
                );
                self.error(line, "not-simulated", text);
                does.refused = true;
            }
            _ => {
                let text = format!("G{g} is not interpreted by gcode-sim: it may move the tool");
                self.error(line, "code-not-interpreted", text);
                does.refused = true;
                if matches!(g, 33 | 63 | 331 | 332) {
                    self.taps(line, format!("G{g}"));
                }
            }
        }
    }

    fn m_code(&mut self, line: usize, m: i64, does: &mut Does) {
        match m {
            // Stops, coolant and the gear stages.
            0 | 1 | 7..=9 | 40..=45 => {}
            2 | 17 | 30 => does.end = true,
            3 | 4 => self.st.spindle_on = true,
            5 => self.st.spindle_on = false,
            6 => {
                does.tool_change = true;
                self.st.tool = self.st.tool_sel;
                self.st.pos[2] = None;
            }
            // Turns the spindle to an angle and stops it there.
            19 => self.st.spindle_on = false,
            _ => {
                let text = format!(
                    "M{m} is not interpreted by gcode-sim: the machine decides what it does, and it may move the tool"
                );
                self.once(line, Severity::Error, "code-not-interpreted", text);
            }
        }
    }

    /// Text that is not a word: a cycle or subprogram call, a frame, a variable, an expression.
    fn refused_text(&mut self, line: usize, text: &str, does: &mut Does) {
        does.refused = true;
        let shown = quote(text);
        self.error(
            line,
            "macro",
            format!(
                "`{shown}` is not simulated: it may move the tool, or shift the moves after it"
            ),
        );
        let (selects, loads) = tool_use(text);
        does.names_tool |= selects;
        does.tool_change |= loads;
        let upper = text.to_ascii_uppercase();
        let call = upper.strip_prefix("MCALL").unwrap_or(&upper).trim_start();
        if call.starts_with("CYCLE84") {
            self.taps(line, "CYCLE84".into());
        } else if call.starts_with("CYCLE") {
            self.out.cycled_tools.insert(self.st.tool);
        }
    }

    /// The tool in the spindle taps, so it takes no assumed angle (#54). A tool with no shape, or no
    /// tool, is reported although the block moves nothing (#63).
    fn taps(&mut self, line: usize, code: String) {
        if let Some(t) = self.st.tool {
            self.tapping.entry(t).or_insert((line, code));
        }
        self.out.cycled_tools.insert(self.st.tool);
    }
}
