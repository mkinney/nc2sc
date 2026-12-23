//! Blocks that name or keep a canned cycle and give it no hole position (#98), a move to a machine
//! position while a cycle is in force (#99), and a cycle or an arc beside such a move (#104), on
//! LinuxCNC, PathPilot, FANUC, Centroid and Haas. The other controls have their own checks.
//! Provenance: ncfacts claims (data/ncfacts, page-checked; the pages are named below), in our own
//! words.

use nc_lint::token::Block;

use crate::cycles::CycleState;
use crate::dialect::Control;
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;
use crate::mazak::is_cycle;
use crate::transform_codes::takes_axes;
use crate::words::has_axis;

/// The FANUC cycles whose facts say that a block with none of X, Y, Z, R or another axis does not
/// drill (B-64694EN-2/01 p.43 to p.66). So a block with R alone does.
const FANUC_R_DRILLS: &[i64] = &[730, 740, 760, 810, 820, 830, 860, 870, 890];

/// The page of B-64694EN-2/01 that says that G0 to G3 in the block of this FANUC cycle cancel it. No
/// fact says it for G81, G82 and G83.
fn cancel_page(cycle: i64) -> Option<u16> {
    Some(match cycle {
        730 => 43,
        740 => 45,
        760 => 47,
        840 => 58,
        850 => 60,
        860 => 61,
        870 => 63,
        880 => 65,
        890 => 67,
        _ => return None,
    })
}

impl Interp<'_> {
    /// G0 to G3 or a cycle comes in force. G0 to G3 end a cycle, also in a block with no axis word,
    /// so its Z, its R and the level that it started from do not stay for a later one.
    pub(crate) fn motion_code(&mut self, g: i64) {
        self.st.motion = Some(g);
        if !is_cycle(g) {
            self.st.cycle = CycleState::default();
        }
    }

    /// FANUC: G0 to G3 beside a cycle code, in any order. True: it is an error, and no motion of the
    /// block is run. G28, G30 or G53 (`home`) in the block is the error of [`Self::cycle_beside`].
    pub(crate) fn cycle_cancelled(&mut self, b: &Block, gs: &[i64], home: Option<i64>) -> bool {
        let last = gs.iter().rfind(|g| matches!(g, 0 | 10 | 20 | 30));
        let cycle = gs.iter().find(|g| is_cycle(**g));
        let (Some(&motion), Some(&cycle)) = (last, cycle) else {
            return false;
        };
        if self.d.control != Control::Fanuc || home.is_some() {
            return false;
        }
        let (m, c) = (fmt_code(motion), fmt_code(cycle));
        let why = match cancel_page(cycle) {
            Some(page) => format!("G{m} cancels the cycle on FANUC (B-64694EN-2/01 p.{page})"),
            None => format!("no fact says if G{m} cancels the cycle"),
        };
        let text = format!("G{m} beside G{c}: {why}; the motion of the block is not run");
        self.issue(b.line, Severity::Error, "modal-group", text);
        self.motion_code(motion);
        self.unknown_axes(b);
        true
    }

    /// The controls whose cycle blocks are checked here.
    fn checks_cycle_blocks(&self) -> bool {
        matches!(
            self.d.control,
            Control::LinuxCnc
                | Control::Tormach
                | Control::Fanuc
                | Control::Centroid
                | Control::Haas
        )
    }

    /// The R of the block belongs to a code that is no cycle: a level of FANUC G05.1 (B-64694EN-2/01
    /// p.208), a path deviation of PathPilot G64 (Tormach KB, G64/M59 Guide p.1), the angle of G68.
    pub(crate) fn other_r(&self, b: &Block) -> bool {
        let code = |n: i64| b.has_code(('G', n));
        match self.d.control {
            Control::Fanuc => code(51) || code(680),
            Control::Haas => code(680),
            Control::Tormach => code(640),
            _ => false,
        }
    }

    /// The block has an R that can only be that of the cycle.
    fn has_cycle_r(&self, b: &Block) -> bool {
        // G10, G65, G66 and G68 take an R; each is an error already where it is not run.
        let taken = |g: i64| matches!(g, 100 | 650 | 660 | 680) || takes_axes(self.d.control, g);
        b.has('R') && !self.other_r(b) && !b.codes('G').any(|c| taken(c.1))
    }

    /// G28, G30, G53 (`home`) or a dwell in a block that also names a cycle or an arc, or while a
    /// cycle is in force. True: two codes want the axis words, and no motion of the block is run.
    pub(crate) fn cycle_beside(&mut self, b: &Block, gs: &[i64], home: Option<i64>) -> bool {
        if self.two_homes(b, gs) {
            return true;
        }
        if !self.checks_cycle_blocks() {
            return false;
        }
        let cycle = self.st.motion.filter(|m| is_cycle(*m));
        let dwells = gs.contains(&40) && (self.x_is_dwell_time(b) || !has_axis(b));
        if let Some(m) = cycle.filter(|_| (home.is_some() || dwells) && self.has_cycle_r(b)) {
            let text = format!(
                "R of G{} in a block that does not run it (G4, G28, G30 or G53): no fact says how it is read, and it is not used",
                fmt_code(m)
            );
            self.issue(b.line, Severity::Error, "cycle", text);
        }
        let Some(home) = home else {
            return false;
        };
        let linear = home == 530 && self.d.linuxcnc_family();
        let needs = "G53 needs G0 or G1 (LinuxCNC p.954, PathPilot KB 1100MX p.13)";
        let cuts = |g: &&i64| matches!(g, 20 | 30 | 331) || is_cycle(**g);
        if let Some(&g) = gs.iter().find(cuts) {
            let why = if linear {
                needs
            } else {
                "no fact says which of them takes the axis words"
            };
            let text = format!(
                "G{} beside G{}: {why}; the motion of the block is not run",
                fmt_code(g),
                fmt_code(home)
            );
            self.issue(b.line, Severity::Error, "motion-codes", text);
            // The data of an older cycle must not drill the next hole.
            self.st.cycle = CycleState::default();
            self.home_not_run(b);
            return true;
        }
        if linear && self.st.motion.is_some_and(|m| !matches!(m, 0 | 10)) {
            let text = format!("neither G0 nor G1 is in force: {needs}");
            self.issue(b.line, Severity::Error, "machine-move", text);
        } else if let Some(m) = cycle {
            let (g, m) = (fmt_code(home), fmt_code(m));
            if self.d.control == Control::Fanuc && home != 530 {
                // The fact of the parameter is of G28 only.
                let set = if home == 280 {
                    ", if parameter 5162 bit 0 is set (p.296)"
                } else {
                    ""
                };
                let text = format!(
                    "G{g} with G{m} in force: alarm PS0044 on FANUC (B-64697EN/01 p.412){set}; write G80 first"
                );
                self.issue(b.line, Severity::Error, "machine-move", text);
            } else {
                let text = format!(
                    "G{g} with G{m} in force: no fact says what the control does; write G80 first"
                );
                self.once(b.line, Severity::Warning, "machine-move", text);
            }
        }
        false
    }

    /// Two different codes of G28, G30 and G53 in one block, on each control that comes here (Mazak,
    /// Grbl and grblHAL have refused it before): the last one must not hide the other.
    fn two_homes(&mut self, b: &Block, gs: &[i64]) -> bool {
        let mut homes = [280, 300, 530].into_iter().filter(|g| gs.contains(g));
        let (Some(first), Some(second)) = (homes.next(), homes.next()) else {
            return false;
        };
        let why = match self.d.control {
            Control::Tormach => {
                "both are in group 0 (KB 1100MX p.4), and PathPilot allows one code of a group in a block (KB 15L p.4)"
            }
            _ => "no fact says which of them takes the axis words",
        };
        let text = format!(
            "G{} beside G{}: {why}; the motion of the block is not run",
            fmt_code(first),
            fmt_code(second)
        );
        self.issue(b.line, Severity::Error, "motion-codes", text);
        self.st.cycle = CycleState::default();
        self.home_not_run(b);
        true
    }

    /// The axes that a machine move names, or all of them, are not known after it.
    fn home_not_run(&mut self, b: &Block) {
        if has_axis(b) {
            self.unknown_axes(b);
        } else {
            (0..3).for_each(|axis| self.forget(axis));
        }
    }

    /// A block with no X, Y or Z that names a canned cycle, or that has an R while one is in force.
    /// True: the control drills at the XY where the tool is (FANUC), so the cycle is run. Else what
    /// the control does is reported, and a new R is kept for the next hole (LinuxCNC p.962, PathPilot
    /// KB 1100MX p.15). The time of a dwell in the block, also when it is an X, is no position.
    pub(crate) fn cycle_without_axes(&mut self, b: &Block, gs: &[i64]) -> bool {
        let Some(m) = self.st.motion.filter(|m| is_cycle(*m)) else {
            return false;
        };
        // A word given twice has taken the axes out of the block, and is reported.
        let elsewhere = |g: &i64| matches!(g, 280 | 300 | 530) || takes_axes(self.d.control, *g);
        if !self.checks_cycle_blocks() || self.seen.held_cycle || gs.iter().any(elsewhere) {
            return false;
        }
        let named = gs.contains(&m);
        let r = self.has_cycle_r(b);
        let dwell = gs.contains(&40);
        let axes = has_axis(b) && !self.x_is_dwell_time(b);
        if dwell && !axes && (r || b.has('Y') || b.has('Z')) {
            return false; // an error of `cycle_beside` or `dwell_with_x`
        }
        let code = format!("G{}", fmt_code(m));
        let count = b.word('L').and_then(|w| w.value);
        if axes {
            let here = named && !b.has('X') && !b.has('Y') && count != Some(0.0);
            if here && self.d.control == Control::Haas {
                let text = format!(
                    "{code} with no X or Y: Haas drills at the present XY only with Setting 28 on (96-8210 p.510); gcode-sim drilled there"
                );
                self.once(b.line, Severity::Warning, "cycle-no-axis", text);
            }
            return false;
        }
        if !named && !r {
            return false;
        }
        let why = match self.d.control {
            // Beside a dwell, no fact says whose the P or the X is.
            Control::Fanuc if FANUC_R_DRILLS.contains(&m) && !dwell => return r,
            // L0 only stores the data, whatever Setting 28 says (p.462, p.510).
            Control::Haas if named && count == Some(0.0) => None,
            Control::Haas if named => {
                Some("Haas drills at the present XY only with Setting 28 on (96-8210 p.510)")
            }
            Control::LinuxCnc => Some("LinuxCNC gives an error (p.963)"),
            Control::Tormach => Some("PathPilot gives an error (KB 1100MX p.16)"),
            _ => Some("no fact says if the control drills on it"),
        };
        if let Some(why) = why {
            let no_axis = if dwell {
                "beside G4, with no position for the hole"
            } else {
                "in a block with no X, Y or Z"
            };
            let text = format!("{code} {no_axis}: {why}; no hole is simulated");
            self.issue(b.line, Severity::Error, "cycle-no-axis", text);
        }
        if let Some(v) = b.word('R').and_then(|w| w.value).filter(|_| r) {
            self.st.cycle.r = Some(v * self.scale(b.line));
        }
        false
    }
}
