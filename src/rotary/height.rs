//! The room at each turn of A (#207): how high the tip of the tool is there, and what of the tool is
//! then in the circle that the bar and the chuck sweep. A height that does not follow from the
//! program and the numbers that the user gives is never passed over: the turn is a warning, unless
//! the tool is clear at any height that it can have.
//! Provenance: our own checks; the facts of the controls are named in `source.rs`.

use std::collections::BTreeMap;

use super::source::{Frame, Lengths, Source, Taken};
use super::turner::{FAR, Turner, a};
use super::words::{Point, Turn};
use crate::body::Part;
use crate::catalog::{f3, names, t, tr};
use crate::dialect::Dialect;
use crate::interp::Program;
use crate::issue::Severity;
use crate::tools::Tool;
use crate::travel::{self, Travel};

/// Closer than this (mm) is rounding.
const NOISE_MM: f64 = 1e-6;

/// What the heights are worked out with.
#[derive(Debug, Clone)]
pub(crate) struct Known<'a> {
    pub travel: Option<&'a Travel>,
    lengths: &'a Lengths,
    /// The work offset that the program uses. With more than one the run fails (`a-work-offsets`).
    offset: String,
    /// The program names a work offset.
    named: bool,
    /// G43 and G49 move nothing (LinuxCNC 2.9.7 p.900; PathPilot is built on it). On FANUC they can
    /// (D74F-0210-PB11/02.1 p.159, p.160), and no fact says it for the others.
    length_moves_nothing: bool,
}

/// The turns so far.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Rooms {
    pub turns: usize,
    pub not_judged: usize,
    /// The least room of a turn, with its line.
    pub closest: Option<(f64, usize)>,
}

/// Why a height is not known.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Why {
    Start,
    Home(i64),
    Change,
    Lost,
    /// At a machine position, and a number of the machine is missing.
    Machine,
    /// Written before the program names its work offset.
    Unnamed,
    NoLength,
    OtherLength,
    /// The length offset may have moved the tool, or not.
    Changed,
    Shape,
}

/// The height of the tip (mm), or how low it can be and why it is not known better.
type Height = Result<f64, (f64, Why)>;

const ANY: f64 = f64::NEG_INFINITY;

impl<'a> Known<'a> {
    pub fn new(prog: &'a Program, d: &Dialect, travel: Option<&'a Travel>) -> Known<'a> {
        let first = prog.work_offsets.iter().next();
        Known {
            travel,
            lengths: &prog.lengths,
            offset: first.map_or_else(|| travel::start(d.control).into(), String::clone),
            named: first.is_some(),
            length_moves_nothing: d.linuxcnc_family(),
        }
    }

    fn length(&self, tool: u32) -> Option<f64> {
        self.travel?.tool_length(tool)
    }

    fn zero(&self, axis: usize) -> Option<f64> {
        self.travel?.zero(&self.offset, axis)
    }

    fn height(&self, p: &Point, tool: u32) -> Height {
        let length = self.length(tool);
        // With a length that is in force or not: not lower than this.
        let lower = |z: f64, why: Why| match length {
            Some(l) => Err((z.min(z - l), why)),
            None => Err((ANY, why)),
        };
        let moved = |changes: usize| changes != p.changes && !self.length_moves_nothing;
        match (p.from[2], p.at[2]) {
            (Source::Written(f), Some(_)) if self.unnamed(&f) => Err((ANY, Why::Unnamed)),
            (Source::Written(f), Some(z)) if moved(f.changes) => {
                match self.written(&f, z, length) {
                    Err((ANY, why)) => Err((ANY, why)),
                    _ => lower(z, Why::Changed),
                }
            }
            (Source::Written(f), Some(z)) => self.written(&f, z, length),
            (Source::Machine(v, changes), _) => match (self.zero(2), length) {
                (Some(zero), Some(l)) if moved(changes) => lower(v - zero - l, Why::Changed),
                (Some(zero), Some(l)) => Ok(v - zero - l),
                _ => Err((ANY, Why::Machine)),
            },
            (Source::Start, _) => Err((ANY, Why::Start)),
            (Source::Home(g), _) => Err((ANY, Why::Home(g))),
            (Source::Change, _) => Err((ANY, Why::Change)),
            (Source::Lost | Source::Written(_), _) => Err((ANY, Why::Lost)),
        }
    }

    fn unnamed(&self, f: &Frame) -> bool {
        self.named && !f.offset
    }

    /// The tip when the program has written `z`.
    fn written(&self, f: &Frame, z: f64, length: Option<f64>) -> Height {
        match f.taken {
            Taken::Own => Ok(z),
            // The number of another tool of the program: G43 was not changed with the tool.
            Taken::Number(h) if self.lengths.tools.iter().any(|t| f64::from(*t) == h) => {
                Err((ANY, Why::OtherLength))
            }
            Taken::Number(_) => Ok(z),
            Taken::Doubt => Err((ANY, Why::OtherLength)),
            Taken::Perhaps => match length {
                Some(l) => Err((z.min(z - l), Why::NoLength)),
                None => Err((ANY, Why::NoLength)),
            },
            // One tool that was set by hand, as in `length_cancel.rs`.
            Taken::No if !self.lengths.used && f.tools <= 1 => Ok(z),
            Taken::No => match length {
                Some(l) if self.lengths.used => Ok(z - l),
                _ => Err((ANY, Why::NoLength)),
            },
        }
    }

    /// X or Y of a point: as the program has it, and only when its zero is known.
    fn place(&self, p: &Point, axis: usize) -> [Option<f64>; 2] {
        match p.from[axis] {
            Source::Written(f) if self.unnamed(&f) => [p.at[axis], None],
            Source::Machine(v, _) => [self.zero(axis).map(|zero| v - zero); 2],
            _ => [p.at[axis]; 2],
        }
    }

    /// What to give for a height at a machine position.
    fn missing(&self, tool: u32) -> String {
        let mut all = Vec::new();
        if self.travel.is_none() {
            all.push(t("rotary.height.travel").to_string());
        }
        if self.zero(2).is_none() {
            all.push(tr!("rotary.height.offset", name = self.offset));
        }
        if self.length(tool).is_none() {
            all.push(tr!("rotary.height.length", tool = tool));
        }
        all.join(", ")
    }

    fn why(&self, why: Why, tool: u32) -> String {
        match why {
            Why::Start => t("rotary.height.start").into(),
            Why::Home(g) => tr!("rotary.height.home", code = g / 10),
            Why::Change => t("rotary.height.change").into(),
            Why::Lost => t("rotary.height.lost").into(),
            Why::Machine => tr!("rotary.height.machine", missing = self.missing(tool)),
            Why::Unnamed => t("rotary.height.unnamed").into(),
            Why::NoLength => tr!("rotary.height.no_length", tool = tool),
            Why::OtherLength => tr!("rotary.height.other_length", tool = tool),
            Why::Changed => tr!("rotary.height.changed", tool = tool),
            Why::Shape => t("rotary.height.shape").into(),
        }
    }
}

/// From the lowest to the highest, or anywhere when one is not known.
fn span(places: impl Iterator<Item = Option<f64>>) -> [f64; 2] {
    let mut out = [f64::INFINITY, f64::NEG_INFINITY];
    for at in places {
        let Some(v) = at else { return [-FAR, FAR] };
        out = [out[0].min(v), out[1].max(v)];
    }
    out
}

impl Turner<'_> {
    /// The tool is out of the circle that the bar and the chuck sweep, on its whole way in the block.
    pub(super) fn check_room(
        &mut self,
        turn: &Turn,
        from: f64,
        prog: &Program,
        tools: &BTreeMap<u32, Tool>,
    ) {
        self.rooms.turns += 1;
        let shape = turn.tool.and_then(|n| {
            let listed = tools.get(&n);
            listed.or_else(|| prog.comment_tools.get(&n))
        });
        let number = turn.tool.unwrap_or(0);
        let bare = Part {
            what: "cutter",
            radius: 0.0,
            up: 0.0,
        };
        let parts = shape.map_or_else(|| vec![bare], super::solid::parts);
        let heights: Vec<Height> = (turn.path.iter())
            .map(|p| self.room_facts.height(p, number))
            .collect();
        let facts = &self.room_facts;
        let over = |k: usize| {
            [0, 1].map(|sure: usize| span(turn.path.iter().map(|p| facts.place(p, k)[sure])))
        };
        let (x, y) = (over(0), over(1));
        // What is known is enough for an error.
        let low = heights.iter().filter_map(|h| h.ok());
        let low = low.fold(f64::INFINITY, f64::min);
        let room = (low < f64::INFINITY).then(|| self.room(&parts, [x[0], y[0]], low));
        let room = room.flatten();
        if let Some((room, thing, part, lying)) = room
            && room < -NOISE_MM
        {
            self.closer(room, turn.line);
            let text = tr!(
                "rotary.turner.turns_low",
                from = if self.known_angle() {
                    a(from)
                } else {
                    "A?".into()
                },
                to = angle(turn),
                what = names::part(part),
                thing = thing,
                by = f3(-room),
                low = f3(low),
                safe = f3(lying.line[1] + lying.radius)
            );
            self.issues
                .add("a-turns-low", Severity::Error, turn.line, text);
            return;
        }
        let mut why = heights.iter().find_map(|h| h.err().map(|e| e.1));
        if x[0] != x[1] || y[0] != y[1] {
            why = why.or(Some(Why::Unnamed));
        }
        let lowest = (heights.iter()).map(|h| h.unwrap_or_else(|e| e.0));
        let lowest = lowest.fold(f64::INFINITY, f64::min);
        let top = self.top();
        // A tool with no shape can be of any size, but none of it is under its tip.
        let room = if shape.is_none() {
            why = why.or(Some(Why::Shape));
            Some(lowest - top)
        } else if why.is_none() {
            room.map(|r| r.0)
        } else if lowest == ANY && !shape.is_some_and(whole) {
            Some(ANY)
        } else {
            let room = self.room(&parts, [x[1], y[1]], lowest.max(-FAR));
            room.map(|r| r.0)
        };
        match (room, why) {
            (Some(room), Some(why)) if room < -NOISE_MM => {
                self.rooms.not_judged += 1;
                let text = tr!(
                    "rotary.height.not_judged",
                    to = angle(turn),
                    why = self.room_facts.why(why, number),
                    safe = f3(top)
                );
                self.issues
                    .add("a-turn-not-judged", Severity::Warning, turn.line, text);
            }
            (Some(room), _) => self.closer(room, turn.line),
            // The tool is past the end of all that turns.
            (None, _) => {}
        }
    }

    fn closer(&mut self, room: f64, line: usize) {
        if self.rooms.closest.is_none_or(|c| room < c.0) {
            self.rooms.closest = Some((room, line));
        }
    }

    /// The highest place that anything reaches while A turns.
    fn top(&self) -> f64 {
        let all = self.swept().map(|(_, thing)| thing.line[1] + thing.radius);
        all.fold(ANY, f64::max)
    }
}

/// The holder and the spindle nose are given: beside the bar, the tool is clear at any height only
/// when they are.
fn whole(tool: &Tool) -> bool {
    !tool.body.holder.is_empty() && tool.body.nose.is_some()
}

fn angle(turn: &Turn) -> String {
    turn.to.map_or(t("rotary.turner.zero").to_string(), a)
}
