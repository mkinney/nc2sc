//! The interpreter: reads a 3-axis milling program block by block, keeps the modal state and
//! turns the motion into straight tool moves in millimetres, work coordinates.
//! Provenance: the RS-274/NGC block order and modal groups (NIST RS274NGC v3, public) and the
//! control facts of `dialect.rs`; our own code.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use nc_lint::token::{Block, Code};

use crate::comments::{Reading, Refused, quote};
use crate::cycles::CycleState;
use crate::dialect::{self, Control, Dialect};
use crate::grbl_block::Feed;
use crate::issue::{Issue, Severity, Units};
use crate::mazak::Seen;
use crate::threads::{Helix, Rates, Tapped};
use crate::tools::{AssumedAngles, Tool};
use crate::transform::Transform;
use crate::transform_codes;
pub(crate) use crate::words::fmt_code;
use crate::words::{NO_GEOMETRY, has_axis, has_centre, is_other_axis};

pub use crate::motion::{Arc, MoveKind};

/// One straight tool move. Arcs arrive here as short chords.
#[derive(Debug, Clone, PartialEq)]
pub struct Move {
    pub line: usize,
    pub kind: MoveKind,
    /// Start X, Y, Z (mm). `None` is not known; a `None` Z is above the stock (after G53, G28,
    /// G30 or a tool change, assumed).
    pub from: [Option<f64>; 3],
    pub to: [f64; 3],
    pub tool: Option<u32>,
    /// The move is part of a canned drilling cycle.
    pub cycle: bool,
    pub spindle_on: bool,
    /// An S above 0 is in force. Only the thread checks read it (#16).
    pub has_speed: bool,
    /// No M3 or M4 since the last tool change, which stops the spindle. Also for threads only.
    pub after_change: bool,
}

/// What the caller decides about the run.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// The unit before the program sets one (a control setting); `None` refuses to guess.
    pub default_units: Option<Units>,
    /// Largest distance between an arc and its chords (mm).
    pub chord_mm: f64,
    /// The codes that the control's facts name; a code outside it is reported.
    pub known_codes: Option<BTreeSet<Code>>,
    /// The point angles of drills and spot drills whose comments give none (#54).
    pub assumed: AssumedAngles,
    /// The tool table: G41/G42 with D<n> offset by the radius of its tool n (#1).
    pub tools: BTreeMap<u32, Tool>,
}

/// The program, interpreted.
#[derive(Debug, Clone, Default)]
pub struct Program {
    pub moves: Vec<Move>,
    pub arcs: Vec<Arc>,
    pub issues: Vec<Issue>,
    /// Tools described by the program's own comments (CamCraft posts write them).
    pub comment_tools: BTreeMap<u32, Tool>,
    /// Tools that get no shape from their comments, with each rule and reason ([`Refused`], #54).
    pub refused_tools: BTreeMap<u32, Refused>,
    /// Tools in a canned cycle or a tapping code, also with no move (`G84` alone); `None`: no tool.
    pub cycled_tools: BTreeSet<Option<u32>>,
    pub units: Option<Units>,
    pub work_offsets: BTreeSet<String>,
    /// Z moves at an XY that is not known (after G28, G30 or G53): line and Z (mm).
    pub blind_z: Vec<(usize, f64)>,
    /// Moves of X or Y to a machine position (G28, G30, G53) with Z at a known level: line and
    /// that Z (mm).
    pub low_home: Vec<(usize, f64)>,
    /// The holes that a tapping code threads, and the XY helices, each in program order (#16).
    pub tapped: Vec<Tapped>,
    pub helices: Vec<Helix>,
    /// The moves of each call of the main program, and the line of that call (#9).
    pub subs: Vec<(Range<usize>, usize)>,
}

#[derive(Debug, Clone)]
pub(crate) struct State {
    pub units: Option<Units>,
    pub absolute: bool,
    pub arc_absolute: bool,
    pub plane: u8,
    pub motion: Option<i64>,
    /// Programmed coordinates; `transform` gives the place of the tool.
    pub pos: [Option<f64>; 3],
    pub transform: Transform,
    pub spindle_on: bool,
    pub tool_sel: Option<u32>,
    pub tool: Option<u32>,
    pub retract_r: bool,
    pub cycle: CycleState,
    pub rates: Rates,
    /// Kept for Grbl and grblHAL only.
    pub feed: Feed,
}

pub(crate) struct Interp<'a> {
    pub d: &'a Dialect,
    pub o: &'a Options,
    pub st: State,
    pub out: Program,
    pub said: BTreeSet<String>,
    /// Blocks (line, text) whose comments were read before the unit was known.
    pub waiting: Vec<(usize, String)>,
    /// The comments read so far, by the reader of #62 and by main's (#54).
    pub comments: Reading,
    /// The tools in a tapping cycle, with its first line and code (#54); any cycle: `cycled_tools`.
    pub tapping: BTreeMap<u32, (usize, String)>,
    /// Cutter compensation (G40, G41, G42): `comp_run.rs` (#1).
    pub comp: crate::comp_run::CompState,
    /// The modes that a Mazak program has set (#7).
    pub seen: Seen,
    /// Most moves to keep, and whether one more was asked for (which ends the run).
    pub max_moves: usize,
    pub full: bool,
}

pub use crate::limits::MAX_MOVES;

/// Reads a program for the dialect. More than [`MAX_MOVES`] moves is an error, and ends the run.
pub fn interpret(text: &str, d: &Dialect, o: &Options) -> Program {
    interpret_up_to(text, d, o, MAX_MOVES)
}

/// [`interpret`] with a lower cap on the moves, for a caller with less memory (the web page, #23).
/// A program over the [`crate::limits`] is not read: one error and no moves (#39).
pub fn interpret_up_to(text: &str, d: &Dialect, o: &Options, max_moves: usize) -> Program {
    if let Some(refused) = crate::limits::refuse_program(text) {
        return refused;
    }
    let mut it = Interp {
        d,
        o,
        st: State {
            units: None,
            absolute: true,
            arc_absolute: false,
            plane: 17,
            // Grbl starts in G0 (wiki p.2).
            motion: (d.control == Control::Grbl).then_some(0),
            pos: [None; 3],
            transform: Transform::default(),
            spindle_on: false,
            tool_sel: None,
            tool: None,
            retract_r: false,
            cycle: CycleState::default(),
            rates: Rates::default(),
            feed: Feed::default(),
        },
        out: Program::default(),
        said: BTreeSet::new(),
        waiting: Vec::new(),
        comments: Reading::default(),
        tapping: BTreeMap::new(),
        comp: Default::default(),
        seen: Seen::default(),
        max_moves,
        full: false,
    };
    it.note_once(
        0,
        "assume-high",
        "the tool is taken to be above the stock at the start and after G53, G28, G30 and a tool change"
            .into(),
    );
    it.run_program(text);
    it.settle_grbl_tool();
    it.comp_off(0);
    it.settle_comment_tools();
    it.out.units = it.st.units;
    it.out
}

impl Interp<'_> {
    /// One block; false ends the run (M2, M30).
    pub(crate) fn block(&mut self, b: &Block) -> bool {
        let go_on = self.run_block(b);
        // After the run: an arc that Grbl refuses gives the unit of its block back.
        self.read_comments(b);
        go_on
    }

    fn run_block(&mut self, b: &Block) -> bool {
        // Grbl runs all of a block or nothing of it, so its check comes before the unit.
        let before = self.st.clone();
        let offsets = (self.d.control == Control::Grbl).then(|| self.out.work_offsets.clone());
        let refused = self.grbl_refuses(b) || self.hal_refuses(b);
        // The unit of a block holds for the whole block, its comments included.
        match b.codes('G').filter(|c| matches!(c.1, 200 | 210)).last() {
            _ if refused => {}
            Some((_, 200)) => self.set_units(Units::Inch),
            Some(_) => self.set_units(Units::Mm),
            None => {}
        }
        if b.is_macro {
            self.issue(
                b.line,
                Severity::Error,
                "macro",
                format!(
                    "macro statement not simulated, it may move the tool: `{}`",
                    quote(&b.text)
                ),
            );
            return true;
        }
        let checked = self.mazak_checked(b);
        let b = checked.as_ref();
        // A block with no word but with other text (`123`) is reported on Grbl and grblHAL only.
        let stray = self.d.is_grbl_family() && !b.format_issues.is_empty();
        if b.is_percent || (b.words.is_empty() && !stray) {
            return true;
        }
        for (what, raw) in &b.format_issues {
            self.issue(
                b.line,
                Severity::Error,
                "word-format",
                format!("{what:?} in `{}`: not simulated", quote(raw)),
            );
        }
        for w in &b.words {
            if is_other_axis(w.letter) {
                self.issue(
                    b.line,
                    Severity::Error,
                    "axis-not-simulated",
                    format!(
                        "{} axis word `{}` is not simulated (3 axes only)",
                        w.letter,
                        quote(&w.raw)
                    ),
                );
            }
        }
        self.check_known(b);
        if refused {
            return true;
        }
        self.note_rates(b);
        self.check_hal_codes(b);
        let ms: Vec<i64> = b.codes('M').map(|c| c.1).collect();
        self.select_tool(b, ms.contains(&60));
        self.name_loaded_tool(b, &ms);
        if ms.iter().any(|m| matches!(m, 30 | 40)) {
            self.st.spindle_on = true;
        }
        if ms.contains(&50) {
            self.st.spindle_on = false;
        }
        // M97, M98 and M99 are in `subprogram.rs`, but for a control with no rules; M198 calls a file.
        let no_rules = crate::calls::rules(self.d.control).is_none();
        if ms.contains(&1980) || no_rules && ms.iter().any(|m| matches!(m, 970 | 980 | 990)) {
            let text = "subprogram call or return (M97/M98/M99/M198) not simulated".into();
            self.issue(b.line, Severity::Error, "subprogram", text);
        }
        // M72 restores the units and modes that M70 saved (LinuxCNC p.985).
        if self.d.linuxcnc_codes() && ms.contains(&720) {
            self.issue(
                b.line,
                Severity::Error,
                "not-simulated",
                "M72 (restore modal state) not simulated: later moves may be wrong".into(),
            );
        }
        let gs: Vec<i64> = b.codes('G').map(|c| c.1).collect();
        let cancel_words = self.transform_off(b, &gs); // reads the plane before the block
        // The plane is set before G40 to G42, in any word order (LinuxCNC p.927).
        if let Some(g) = gs.iter().rfind(|g| matches!(g, 170 | 180 | 190)) {
            self.st.plane = (g / 10) as u8;
        }
        let mut non_modal = None;
        // G40, G41 and G42 are one modal group: two of them in a block run none of them.
        let clash = self.comp_group_clash(b, &gs);
        for &g in &gs {
            match g {
                400 | 410 | 420 if clash => {}
                170 | 180 | 190 | 200 | 210 => {} // set above
                900 => self.st.absolute = true,
                910 => self.st.absolute = false,
                901 | 911 if self.d.arc_centre_modes => self.st.arc_absolute = g == 901,
                911 if self.d.control == Control::Grbl => {} // its only mode
                980 => self.st.retract_r = false,
                990 => self.st.retract_r = true,
                400 => self.comp_cancel(b),
                410 | 420 => self.comp_on(b, g == 410),
                540..=599 => {
                    let p = b.word('P').and_then(|w| w.value).filter(|_| g == 541);
                    let p = p.map(|p| format!(" P{p}")).unwrap_or_default();
                    self.out.work_offsets.insert(format!("G{}{p}", fmt_code(g)));
                }
                g if transform_codes::runs(self.d.control, g) => {} // in `transform_on`
                100 | 160 | 510 | 511 | 520 | 680 | 920 => {
                    self.issue(b.line, Severity::Error, "not-simulated", format!("G{} (offsets, rotation, scaling, mirror or polar) not simulated: later moves may be shifted", fmt_code(g)));
                }
                530 | 280 | 300 => non_modal = Some(g),
                730 | 740 | 760 | 810..=890 if !self.d.runs_cycle(g) => {
                    self.tapping_not_run(b.line, g)
                }
                0 | 10 | 20 | 30 | 730 | 740 | 760 | 810..=890 => self.st.motion = Some(g),
                800 => {
                    // Back to G1 on grblHAL (p.13).
                    self.st.motion = (self.d.control == Control::GrblHal).then_some(10);
                    self.st.cycle = CycleState::default();
                }
                382..=385 => {
                    self.issue(
                        b.line,
                        Severity::Error,
                        "probe",
                        "probing move not simulated: the axes it names are unknown afterwards"
                            .into(),
                    );
                    self.unknown_axes(b);
                    return true;
                }
                921 => {} // cancels a G92 offset; the G92 itself is already an error
                // Smoothing on FANUC; a spline move on LinuxCNC (p.938), PathPilot and grblHAL.
                51 if !self.d.linuxcnc_codes() => {}
                331 if self.d.linuxcnc_family() => self.st.motion = Some(g),
                g if dialect::tapping_codes(self.d.control).contains(&g) => {
                    self.tapping_not_run(b.line, g)
                }
                g if NO_GEOMETRY.contains(&g) => {}
                g => self.once(
                    b.line,
                    Severity::Error,
                    "code-not-interpreted",
                    format!(
                        "G{} is not interpreted by gcode-sim: it may move the tool",
                        fmt_code(g)
                    ),
                ),
            }
        }
        self.note_cycle(b, &gs);
        let axes = !self.dwell_with_x(b);
        if axes {
            self.check_whole_numbers(b);
        }
        // The axis words of an offset are no move, nor are those of a transform code.
        let axes = axes && !self.only_sets_offset(b, &gs);
        let axes = !self.transform_on(b, &gs) && !cancel_words && axes;
        self.comp_gate(b, &ms, &gs, non_modal.is_some(), axes);
        let arc = matches!(self.st.motion, Some(20 | 30)) && has_centre(b);
        let tap = self.st.motion == Some(331) && gs.contains(&331);
        if self.rigid_tap_clash(b, &gs) {
            // An error: no motion of the block is run.
        } else if let Some(g) = non_modal.filter(|_| axes) {
            self.home_or_machine(b, g);
        } else if axes && (has_axis(b) || arc || tap) {
            match self.st.motion {
                Some(331) => self.rigid_tap(b),
                Some(m @ (0 | 10)) => self.linear(b, m),
                Some(m @ (20 | 30)) => {
                    if !self.arc(b, m == 30) {
                        self.st = before;
                        self.out.work_offsets = offsets.unwrap_or_default();
                        return true;
                    }
                }
                Some(m @ (730 | 740 | 760 | 810..=890)) if self.d.runs_cycle(m) => self.cycle(b, m),
                // A tapping code or cycle that is not run (`tapping_not_run`): its axes are not known after.
                Some(_) => self.unknown_axes(b),
                None => self.issue(
                    b.line,
                    Severity::Error,
                    "no-motion-mode",
                    "axis words with no motion mode in force: the move is not simulated".into(),
                ),
            }
        }
        !ms.iter().any(|m| matches!(m, 20 | 300))
    }
}
