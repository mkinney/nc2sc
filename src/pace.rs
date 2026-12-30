//! What the program says about time (#21): the feed of each feed move, the dwells, the tool
//! changes, and what it does that has no time here. `cycle_time.rs` makes the table from it.
//! What no fact settles is noted as not known, never as no time.
//! Provenance: our own code; the control facts are ncfacts claims, cited where they are used.

use nc_lint::token::{Block, Word};

use crate::dialect::Control;
use crate::interp::Interp;
use crate::issue::Units;
use crate::pace_rules::small_unit_feed;
use crate::sinumerik::{Does, whole};
use crate::sinumerik_lex::{Line, Value};

/// How fast a feed move goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pace {
    /// The program does not give it: no F, or no S for a feed for each turn.
    Unknown,
    /// Millimetres a minute.
    PerMinute(f64),
    /// G93: all the moves of block number `block` together take this many seconds.
    Block { block: u64, seconds: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pause {
    /// M6 with another tool than the one in the spindle.
    ToolChange,
    /// Seconds: G4, or the dwell at the bottom of a hole.
    Dwell(f64),
}

/// A time in which no axis moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stop {
    /// How many moves of [`crate::interp::Program::moves`] come before it.
    pub at: usize,
    pub line: usize,
    /// The line in the main program: that of the call for a stop in a subprogram.
    pub main_line: usize,
    /// The tool in the spindle, after the change for a tool change.
    pub tool: Option<u32>,
    pub what: Pause,
}

/// How often something was seen, and its first line.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Seen {
    pub count: usize,
    pub first: usize,
}

impl Seen {
    pub(crate) fn at(&mut self, line: usize) {
        if self.count == 0 {
            self.first = line;
        }
        self.count += 1;
    }
}

/// The times that the program gives, and what has none.
#[derive(Debug, Clone, Default)]
pub struct Clock {
    /// The pace of the feed moves from this move on, up to the next entry.
    pub paces: Vec<(usize, Pace)>,
    pub stops: Vec<Stop>,
    /// Dwells whose time no fact settles.
    pub unread_dwells: Seen,
    /// Blocks that go to a machine position (G28, G30, G53).
    pub homes: Seen,
    /// Holes of G73 and G83: cut as one feed, without the way out and back of each peck.
    pub pecked: Seen,
    /// M0 and M1.
    pub program_stops: Seen,
    /// M6 for the tool that is in the spindle.
    pub same_tool: Seen,
    /// Feed moves before any G93, G94 or G95, on a control whose power-on mode no fact gives.
    pub mode_assumed: Seen,
    /// Feed moves on SINUMERIK, where a setting of the control can decide the unit of F.
    pub unit_assumed: Seen,
    /// Feed moves whose F has no decimal point, and dwells of Okuma as those, where a setting of
    /// the control can read it in a smaller unit.
    pub whole_feeds: Seen,
    pub whole_dwells: Seen,
    /// Tapped holes whose way out a setting of the control can make faster.
    pub tap_out_open: Seen,
    /// The line of the call, while a subprogram runs.
    pub(crate) called_at: Option<usize>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) enum Mode {
    /// None given: taken as [`Mode::Minute`].
    #[default]
    Unset,
    Minute,
    Turn,
    Inverse,
}

/// The words in force that make the pace of a feed move. They are kept in
/// [`crate::threads::Rates`], so that a move that waits for cutter compensation keeps those of its
/// own block.
#[derive(Debug, Clone, Default)]
pub(crate) struct FeedWords {
    pub(crate) mode: Mode,
    /// F as written, and the unit in force there.
    pub(crate) feed: Option<(f64, Option<Units>)>,
    /// The feed mode changed after the last F, which dropped it.
    pub(crate) changed: bool,
    /// That F has no decimal point.
    whole: bool,
    /// S in turns a minute; `None` under G96, a surface speed.
    speed: Option<f64>,
    surface: bool,
    block: u64,
    /// A tapping feed goes this far (mm) for each turn, whatever F is; the inner `None`: not known.
    pub turn: Option<Option<f64>>,
}

impl FeedWords {
    /// The words of a block. A new feed mode needs a new F (LinuxCNC p.975, Tormach KB 1100MX p.15),
    /// and under G93 each block needs its own (LinuxCNC p.975, Haas p.420, Mach3 p.136, Mach4 p.54).
    fn read(&mut self, gs: &[i64], f: Option<f64>, s: Option<f64>, units: Option<Units>) {
        self.block += 1;
        for g in gs {
            let mode = match g {
                930 => Mode::Inverse,
                940 => Mode::Minute,
                950 => Mode::Turn,
                960 | 970 => {
                    (self.surface, self.speed) = (*g == 960, None);
                    continue;
                }
                _ => continue,
            };
            // Unset is taken as G94, so a G94 after the F keeps it.
            if mode != self.mode && (self.mode, mode) != (Mode::Unset, Mode::Minute) {
                self.changed |= self.feed.is_some() || self.mode == Mode::Inverse;
                self.feed = None;
            }
            self.mode = mode;
        }
        if self.mode == Mode::Inverse {
            self.feed = None;
        }
        if let Some(f) = f {
            self.feed = Some((f, units));
            self.changed = false;
        }
        if s.is_some() {
            self.speed = s;
        }
    }

    /// The end of FANUC rigid tapping, as in [`crate::spindle`]: a feed for each turn has no time
    /// until the next S.
    pub(crate) fn clear_speed(&mut self) {
        self.speed = None;
    }

    /// The F in force has no decimal point, and a setting of the control can decide its unit.
    fn small_unit(&self, c: Control) -> bool {
        let mm = self.feed.is_some_and(|f| f.1 == Some(Units::Mm));
        let minute = matches!(self.mode, Mode::Unset | Mode::Minute);
        self.whole && small_unit_feed(c, mm && minute)
    }

    fn pace(&self, units: Option<Units>) -> Pace {
        let speed = self.speed.filter(|_| !self.surface);
        let found = match (self.turn, self.feed) {
            (Some(pitch), _) => pitch.zip(speed).map(|(p, s)| p * s),
            (None, None) => None,
            (None, Some((f, own))) => {
                let mm = f * own.or(units).map_or(1.0, Units::scale);
                match self.mode {
                    Mode::Unset | Mode::Minute => Some(mm),
                    Mode::Turn => speed.map(|s| mm * s),
                    Mode::Inverse if f > 0.0 => {
                        let (block, seconds) = (self.block, 60.0 / f);
                        return Pace::Block { block, seconds };
                    }
                    Mode::Inverse => None,
                }
            }
        };
        let found = found.filter(|v| v.is_finite() && *v > 0.0);
        found.map_or(Pace::Unknown, Pace::PerMinute)
    }
}

/// The seconds of a word that counts seconds, or milliseconds when `thousandths`.
fn seconds(w: &Word, thousandths: bool) -> Option<f64> {
    let v = w.value.filter(|v| v.is_finite() && *v >= 0.0)?;
    Some(if thousandths { v / 1000.0 } else { v })
}

/// The time of a G4 block; `None` when no fact settles it.
fn dwell(c: Control, b: &Block) -> Option<f64> {
    let p = b.word('P');
    match c {
        // LinuxCNC p.937, Tormach KB 1100MX p.8, CNC12 p.244, Grbl p.25, grblHAL p.4.
        Control::LinuxCnc
        | Control::Tormach
        | Control::Centroid
        | Control::Grbl
        | Control::GrblHal => seconds(p?, false),
        // Milliseconds without a decimal point (Haas p.366, Mach4 p.17).
        Control::Haas => seconds(p?, !p?.has_decimal),
        Control::Mach4 => {
            let w = p.or_else(|| b.word('X'));
            match (w, b.word('U')) {
                (Some(w), None) => seconds(w, !w.has_decimal),
                (None, Some(u)) if !u.has_decimal => seconds(u, true),
                _ => None,
            }
        }
        // P is in milliseconds and X in seconds (D74F-0210-PB11/02.1 p.139).
        Control::Fanuc => match (p, b.word('X')) {
            (Some(p), None) if !p.has_decimal => seconds(p, true),
            (None, Some(x)) if x.has_decimal => seconds(x, false),
            _ => None,
        },
        // F or P (P200M p.53, P300 p.313).
        Control::Okuma => seconds(p.or_else(|| b.word('F'))?, false),
        // A setting decides the unit (Mach3 p.122); no fact gives it (Mazak).
        Control::Mach3 | Control::Mazak | Control::Sinumerik => None,
    }
}

/// The dwell of cycle `g` at the bottom of its hole, from its P; `None` when no fact settles it.
fn hole_dwell(c: Control, g: i64, p: &Word) -> Option<f64> {
    let (cycles, thousandths): (&[i64], bool) = match c {
        // p.958, p.971 to p.973.
        Control::LinuxCnc => (&[740, 820, 840, 860, 890], false),
        // KB 1100MX p.14, p.18 and p.19.
        Control::Tormach => (&[820, 840, 860, 880, 890], false),
        // CNC12 p.259, p.265 and p.272.
        Control::Centroid => (&[740, 820, 840, 890], false),
        // p.12 and p.13.
        Control::GrblHal => (&[820, 890], false),
        // p.131 to p.134.
        Control::Mach3 => (&[820, 860, 880, 890], false),
        // D74F-0210-PB11/02.1 p.182, p.188, p.190, p.196 and p.197.
        Control::Fanuc if !p.has_decimal => (&[740, 760, 820, 840, 890], true),
        // As G4 (Haas Mill Programming Workbook p.32).
        Control::Haas => (&[730, 760, 820, 830, 880, 890], !p.has_decimal),
        // p.67, p.71, p.74 and p.75.
        Control::Mach4 if !p.has_decimal => (&[842, 843, 860, 880, 890], true),
        _ => return None,
    };
    if cycles.contains(&g) {
        seconds(p, thousandths)
    } else {
        None
    }
}

impl Interp<'_> {
    /// Notes what a block says about time, before its moves.
    pub(crate) fn note_times(&mut self, b: &Block) {
        let gs: Vec<i64> = b.codes('G').map(|c| c.1).collect();
        let pause = gs.contains(&40);
        let word = |l: char| b.word(l).and_then(|w| w.value);
        // The F of a dwell is its time on Okuma (P200M p.53); on the others no fact gives G4 an F.
        let f = word('F').filter(|_| !pause || self.d.control != Control::Okuma);
        let units = self.st.units;
        let words = &mut self.st.rates.words;
        words.read(&gs, f, word('S'), units);
        if f.is_some() {
            words.whole = b.word('F').is_some_and(|w| !w.has_decimal);
        }
        if pause {
            let time = b.word('P').or_else(|| b.word('F'));
            if self.d.control == Control::Okuma && time.is_some_and(|w| !w.has_decimal) {
                self.out.clock.whole_dwells.at(b.line);
            }
            self.note_dwell(b.line, dwell(self.d.control, b));
        }
        if b.codes('M').any(|c| matches!(c.1, 0 | 10)) {
            self.out.clock.program_stops.at(b.line);
        }
    }

    /// [`Self::note_times`] for a SINUMERIK block that is run: G4 F is in seconds (p.369). No fact
    /// here gives its other form, S.
    pub(crate) fn sinumerik_times(&mut self, line: usize, b: &Line, does: &Does) {
        let codes = |name: &'static str| {
            let of = b.words.iter().filter(move |w| w.name == name);
            of.filter_map(|w| whole(w.value))
        };
        let gs: Vec<i64> = codes("G").map(|g| g * 10).collect();
        let plain = |name| match b.get(name) {
            Some(Value::Plain(v)) => Some(v),
            _ => None,
        };
        let (f, s, units) = (plain("F"), plain("S"), self.st.units);
        if does.dwell {
            self.note_dwell(line, f.filter(|f| *f >= 0.0));
            self.st.rates.words.read(&gs, None, None, units);
        } else {
            self.st.rates.words.read(&gs, f, s, units);
        }
        if codes("M").any(|m| m <= 1) {
            self.out.clock.program_stops.at(line);
        }
    }

    fn note_dwell(&mut self, line: usize, seconds: Option<f64>) {
        match seconds {
            Some(s) => self.stop(line, self.st.tool, Pause::Dwell(s)),
            None => self.out.clock.unread_dwells.at(line),
        }
    }

    fn stop(&mut self, line: usize, tool: Option<u32>, what: Pause) {
        let at = self.made();
        let main_line = self.out.clock.called_at.unwrap_or(line);
        self.out.clock.stops.push(Stop {
            at,
            line,
            main_line,
            tool,
            what,
        });
    }

    /// An M6 that puts the tool `new` in the spindle, called before it does.
    pub(crate) fn note_change(&mut self, line: usize, new: Option<u32>) {
        if new.is_some() && new == self.st.tool {
            self.out.clock.same_tool.at(line);
        } else {
            self.stop(line, new, Pause::ToolChange);
        }
    }

    /// One hole of the cycle `g`, after its moves.
    pub(crate) fn note_hole(&mut self, line: usize, g: i64) {
        if matches!(g, 730 | 830) {
            self.out.clock.pecked.at(line);
        }
        if let Some(p) = &self.st.cycle.dwell {
            let seconds = hole_dwell(self.d.control, g, p);
            self.note_dwell(line, seconds);
            // FANUC rigid tapping pauses again at R (B-64694EN-2/01 p.77 and p.81).
            let rigid = self.d.control == Control::Fanuc && self.st.rates.rigid;
            if rigid && matches!(g, 740 | 840) && seconds.is_some() {
                self.note_dwell(line, seconds);
            }
        }
    }

    /// The pace of the feed move that comes next.
    pub(crate) fn note_pace(&mut self, line: usize) {
        let words = &self.st.rates.words;
        let pace = words.pace(self.st.units);
        // G94 at power-on: FANUC America p.176, Haas p.22, Grbl p.2, grblHAL p.14.
        let known = matches!(
            self.d.control,
            Control::Fanuc | Control::Haas | Control::Grbl | Control::GrblHal
        );
        let at = self.made();
        let clock = &mut self.out.clock;
        if pace != Pace::Unknown && words.small_unit(self.d.control) {
            clock.whole_feeds.at(line);
        }
        // The pitch of a tapping feed does not ask for the mode.
        if words.mode == Mode::Unset && words.turn.is_none() && !known {
            clock.mode_assumed.at(line);
        }
        if self.d.control == Control::Sinumerik {
            clock.unit_assumed.at(line);
        }
        if clock.paces.last().is_none_or(|(_, last)| *last != pace) {
            clock.paces.push((at, pace));
        }
    }

    /// A block that goes to a machine position.
    pub(crate) fn note_home(&mut self, line: usize) {
        self.out.clock.homes.at(line);
    }
}
