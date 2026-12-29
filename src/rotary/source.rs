//! Where the position of each axis is from, while a program for a bar is read (#207): a number of the
//! program, with the work offset and the length offset that it was written with, or a machine
//! position. The height of a turn of A follows from it (`height.rs`).
//! Provenance: ncfacts claims (data/ncfacts, page-checked; the pages are named below), in our own
//! words; our own code.

use std::collections::{BTreeMap, BTreeSet};

use nc_lint::token::Block;

use crate::dialect::Control;
use crate::interp::Interp;

/// The length offset in force, as the tool in the spindle sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Taken {
    /// None: Z is the height of the spindle, or of a tool that was set by hand.
    No,
    /// That of the tool in the spindle.
    Own,
    /// The one with this number, which is not the number of the tool.
    Number(f64),
    /// That of another tool, or no fact says which one.
    Doubt,
    /// That of the tool, or none: FANUC clears it when Z goes to a machine position, and a parameter
    /// says if it comes back (B-64694EN-2/01 p.119).
    Perhaps,
}

/// What a number of the program was written with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Frame {
    /// The program had named a work offset.
    pub offset: bool,
    pub taken: Taken,
    /// How often the length offset had changed.
    pub changes: usize,
    /// How many times a tool of another number had come into the spindle.
    pub tools: usize,
}

/// Where the position of an axis is from.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum Source {
    /// The program has not moved the axis.
    #[default]
    Start,
    Written(Frame),
    /// At this machine position (mm); how often the length offset had changed then.
    Machine(f64, usize),
    /// At the position of G28 or G30, which is in the control.
    Home(i64),
    /// After a tool change.
    Change,
    /// A code took the axis to a place that is not known.
    Lost,
}

/// The sources of the three axes, and the length offset.
#[derive(Debug, Clone)]
pub(crate) struct Sources {
    pub axes: [Source; 3],
    pub taken: Taken,
    pub changes: usize,
    pub tools: usize,
}

impl Default for Sources {
    fn default() -> Self {
        Sources {
            axes: [Source::Start; 3],
            taken: Taken::No,
            changes: 0,
            tools: 0,
        }
    }
}

/// What is known only when the whole program is read.
#[derive(Debug, Clone, Default)]
pub struct Lengths {
    /// The program takes a length offset somewhere.
    pub(crate) used: bool,
    /// The tools that the program puts into the spindle.
    pub(crate) tools: BTreeSet<u32>,
    /// The line of the first cut of each tool while the program has taken no length offset; empty once
    /// it takes one (`length_cancel.rs` reports them then).
    pub(crate) bare: BTreeMap<Option<u32>, usize>,
}

/// What a block does to the length offset (`length_cancel.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum Change {
    #[default]
    None,
    /// It takes the offset with this H.
    Takes(Option<f64>),
    Cancels,
    /// An H after H0, and no fact says if it takes its offset.
    Unsure,
}

impl Sources {
    fn set(&mut self, new: Taken) {
        if new == self.taken {
            return;
        }
        self.changes += 1;
        // An offset that is taken with Z at a machine position leaves the tool there, or lifts it by
        // its length (FANUC D74F-0210-PB11/02.1 p.159): it is not lower.
        if matches!(self.taken, Taken::No | Taken::Perhaps)
            && new != Taken::No
            && let Source::Machine(_, changes) = &mut self.axes[2]
        {
            *changes = self.changes;
        }
        self.taken = new;
    }

    /// Another tool is in the spindle: the length offset stays (LinuxCNC 2.9.7 p.979), so it is that
    /// of the old tool, but for one that was taken for the new tool before the change.
    fn tool(&mut self, old: Option<u32>, new: Option<u32>) {
        if old == new && new.is_some() {
            return;
        }
        self.tools += 1;
        let taken = match self.taken {
            Taken::No => Taken::No,
            Taken::Number(h) if new.is_some_and(|t| f64::from(t) == h) => Taken::Own,
            _ => Taken::Doubt,
        };
        self.set(taken);
    }
}

impl Interp<'_> {
    /// The program gives this axis an absolute position.
    pub(crate) fn axis_written(&mut self, axis: usize) {
        self.reach.written(axis, self.st.tool);
        let s = &mut self.turns.sources;
        s.axes[axis] = Source::Written(Frame {
            offset: !self.out.work_offsets.is_empty(),
            taken: s.taken,
            changes: s.changes,
            tools: s.tools,
        });
    }

    /// A tool change with `old` in the spindle before it. `a`: its block turns A too.
    pub(crate) fn source_of_change(&mut self, old: Option<u32>, a: bool) {
        let new = self.st.tool;
        self.turns.sources.tool(old, new);
        self.out.lengths.tools.extend(new);
        // Haas goes to machine zero for the change and stays there (96-8210 p.245, Workbook p.125).
        // Whether it does so for the tool that is in the spindle already, no fact says; nor which
        // comes first, the change or the A of its block.
        let zero = self.d.control == Control::Haas && old != new && !a;
        let s = &mut self.turns.sources;
        s.axes[2] = if zero {
            Source::Machine(0.0, s.changes)
        } else {
            Source::Change
        };
    }

    /// M61 names another tool, and nothing moves.
    pub(crate) fn source_of_name(&mut self, old: Option<u32>) {
        let new = self.st.tool;
        if old != new {
            self.turns.sources.tool(old, new);
            self.out.lengths.tools.extend(new);
        }
    }

    /// What the block does to the length offset, before its moves.
    pub(crate) fn source_of_length(&mut self, change: Change) {
        use Control::{GrblHal, LinuxCnc, Mach3, Tormach};
        let control = self.d.control;
        let tool = self.st.tool.map(f64::from);
        let taken = match change {
            Change::None => return,
            Change::Cancels => Taken::No,
            Change::Unsure => Taken::Doubt,
            // The offset is zero (Mach3 p.127).
            Change::Takes(None | Some(0.0)) if control == Mach3 => Taken::No,
            // That of the tool in the spindle: LinuxCNC p.952, grblHAL p.9; PathPilot is built on
            // LinuxCNC.
            Change::Takes(None) if matches!(control, LinuxCnc | Tormach | GrblHal) => Taken::Own,
            Change::Takes(Some(0.0)) if control == LinuxCnc => Taken::Own,
            // An H is needed (FANUC p.113, Haas 96-8210 p.380), or no fact says what it is without.
            Change::Takes(None | Some(0.0)) => Taken::Doubt,
            Change::Takes(Some(h)) if Some(h) == tool => Taken::Own,
            Change::Takes(Some(h)) => Taken::Number(h),
        };
        self.out.lengths.used |= matches!(change, Change::Takes(_)) && taken != Taken::No;
        self.turns.sources.set(taken);
    }

    /// G53, G28 or G30 (`g`) has moved these axes to a machine position.
    pub(crate) fn source_of_machine(&mut self, b: &Block, g: i64, all: bool) {
        let named = ['X', 'Y', 'Z'].map(|l| all || b.has(l));
        let clears = self.d.control == Control::Fanuc && named[2];
        if clears {
            self.length_cleared(b.line);
        }
        if clears && self.turns.sources.taken != Taken::No {
            self.turns.sources.set(Taken::Perhaps);
        }
        for (axis, l) in ['X', 'Y', 'Z'].into_iter().enumerate() {
            if !named[axis] {
                continue;
            }
            let to = match (g, b.word(l).and_then(|w| w.value)) {
                (530, Some(0.0)) => Some(0.0),
                (530, Some(v)) => self.st.units.map(|u| v * u.scale()),
                // Machine zero (Haas 96-8210 p.371, Workbook p.55). On the others it is a setting.
                (280, _) if self.d.control == Control::Haas => Some(0.0),
                _ => None,
            };
            let s = &mut self.turns.sources;
            s.axes[axis] = match to {
                Some(v) => Source::Machine(v, s.changes),
                None if g == 530 => Source::Lost,
                None => Source::Home(g),
            };
        }
    }
}
