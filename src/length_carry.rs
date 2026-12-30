//! The tool length offset from one program on a bar to the next (#208), so that several programs are
//! judged as one file is (`length_cancel.rs`). A G49 stays. An offset that is in force when a program
//! ends is not sure in the next one: no fact settles what the end does to it.
//! Provenance: ncfacts claims, page-checked, in our own words. Haas: M30 cancels it (96-8210 p.387,
//! Workbook p.49), and does not since software 100.16.000.1041 (96-8210 p.476). FANUC: M30 is a reset
//! (America training p.121), and P5003#6 decides if that cancels it (B-64697EN/01 p.289). Centroid: M30
//! does nothing, but a macro can change that (CNC12 p.282). What the pages say that M30 sets back does
//! not name it: LinuxCNC 2.9.7 p.978, PathPilot KB p.19, grblHAL p.16, Mach3 p.137, Mach4 p.84.
//! LinuxCNC: a program that ends with `%` alone leaves the modes on (p.927), so the offset too.

use crate::catalog::tr;
use crate::dialect::Control;
use crate::interp::{Interp, Program};
use crate::length_cancel::{Length, Off, Why};
use crate::rotary::source::Taken;

/// What a program leaves for the next one on the bar.
#[derive(Debug, Clone, Default)]
pub(crate) struct Carried {
    now: Length,
    tool: Option<u32>,
    zero: Option<u32>,
    /// The program that the lines in `now` are of. `None`: the one that leaves this.
    program: Option<String>,
}

/// What a program on a bar must know of the others.
#[derive(Debug, Default)]
pub(crate) struct Others {
    pub before: Carried,
    /// The line, with its program, where a later one first takes a length offset.
    pub later: Option<String>,
}

impl Others {
    /// For the program after `prog`, which has the name `name`. `later` is to be set again.
    pub(crate) fn after(&mut self, prog: &mut Program, name: &str) {
        self.before = std::mem::take(&mut prog.lengths.left);
        self.before.program.get_or_insert_with(|| name.to_string());
        self.later = None;
    }
}

pub(crate) fn line_of(line: usize, program: &str) -> String {
    tr!("length_cancel.line_of", line = line, program = program)
}

impl Interp<'_> {
    /// Before the first block.
    pub(crate) fn carry_in(&mut self, from: &Carried) {
        self.lengths.before.zero = from.zero;
        self.turns.sources.taken = match &from.now {
            Length::Unused => return,
            Length::On { of, .. } => of.map_or(Taken::Doubt, Taken::Number),
            Length::Off(o) if o.why == Why::Cancelled => Taken::No,
            Length::Off(_) => Taken::Perhaps,
        };
        self.out.lengths.used = true;
        self.lengths.now = from.now.clone();
        self.lengths.tool = from.tool;
        self.lengths.program = from.program.clone();
    }

    /// After the last block.
    pub(crate) fn carry_out(&mut self, others: &Others) {
        if let (Length::Unused, Some(from)) = (&self.lengths.now, &others.later) {
            self.cuts_before(from);
            self.out.lengths.used = true;
        }
        let stays = self.d.control == Control::LinuxCnc && !self.lengths.ended;
        let now = match std::mem::take(&mut self.lengths.now) {
            Length::On { line, .. } if !stays => Length::Off(Off::new(Why::Ended, line)),
            Length::Off(o) if !stays && o.why != Why::Cancelled => {
                Length::Off(Off::new(Why::Ended, o.line))
            }
            // The next program is told again.
            Length::Off(mut o) => {
                o.said = [false; 2];
                Length::Off(o)
            }
            same => same,
        };
        self.out.lengths.left = Carried {
            now,
            tool: self.st.tool.or(self.lengths.tool),
            zero: self.lengths.before.zero,
            program: self.lengths.program.take(),
        };
    }
}
