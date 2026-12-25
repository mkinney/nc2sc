//! The M codes that change neither the tool's path nor the order of the blocks (#170), for the
//! controls with no closed list of their own. Every other M code is an error: it may move the tool
//! or the part, or decide which blocks run.
//! Provenance: ncfacts claims (data/ncfacts, page-checked; the pages are named below), and for M7 on
//! FANUC the public RS-274 table (NIST RS274NGC v3 p.39), in our own words.

use nc_lint::token::Block;

use crate::catalog::tr;
use crate::dialect::Control;
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;
use crate::words::has_axis;

/// What the sources say of an M code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Does {
    /// Nothing that gcode-sim follows, or gcode-sim runs or reports it elsewhere.
    Nothing,
    /// It switches an output: what hangs on it is not in the program.
    Output,
    /// It turns the spindle to an angle on other controls; no fact names it for this one.
    Orient,
    /// Centroid M25: Z goes to its home position.
    ZHome,
    /// It can move the tool or the part, or change which blocks run.
    Acts,
    /// A page names it, but gcode-sim does not follow what it does.
    Named,
    /// No page of the control names it.
    Unknown,
}

/// The control has a closed list of its own: `grbl.rs`, `grblhal.rs`, `mazak_words.rs` and the
/// readers of Okuma and SINUMERIK.
fn closed(c: Control) -> bool {
    use Control::{Grbl, GrblHal, Mazak, Okuma, Sinumerik};
    matches!(c, Grbl | GrblHal | Mazak | Okuma | Sinumerik)
}

/// The stops, the ends, the spindle, the tool change and the calls have code of their own, and so
/// have M61, M72 and M73 of the LinuxCNC family, and what Mach does not name (`own_words.rs`).
fn elsewhere(c: Control, m: i64) -> bool {
    let family = matches!(c, Control::LinuxCnc | Control::Tormach);
    let mach = matches!(c, Control::Mach3 | Control::Mach4);
    match m {
        0..=6 | 30 | 97..=99 | 198 => true,
        61 | 72 => family || mach,
        73 => family,
        47 => mach,
        _ => false,
    }
}

fn does(c: Control, m: i64) -> Does {
    match c {
        _ if elsewhere(c, m) => Does::Nothing,
        Control::Fanuc => fanuc(m),
        Control::Haas => haas(m),
        Control::Centroid => centroid(m),
        Control::LinuxCnc => linuxcnc(m),
        Control::Tormach => pathpilot(m),
        Control::Mach3 => mach3(m),
        Control::Mach4 => mach4(m),
        _ => Does::Nothing,
    }
}

/// FANUC America D74F-0210: M8 and M9 p.97, M29 p.189. The builder of the machine gives the others.
/// M7 is the mist coolant of RS-274. For M19 there is only the name in general use (the Mach4 guide
/// calls it an industry standard, below).
fn fanuc(m: i64) -> Does {
    match m {
        7..=9 | 29 => Does::Nothing,
        19 => Does::Orient,
        _ => Does::Unknown,
    }
}

/// Haas 96-8210 Rev V, but where the Workbook (W) is named. Coolant and air: M7 to M9 p.472, M34 and
/// M35 p.476, M73 and M74 p.481, M83, M84, M88 and M89 p.483, M101 to M103 (W p.135), M116 and M117
/// p.491, M140 to M142 and M158 to M160 p.493, M161 to M163 p.494, M183 and M184 p.495. Probing: M75
/// sets a reference point, M78 and M79 can only stop with an alarm (p.482). M93 and M94 copy the
/// position of an auxiliary axis into a variable (W p.130). Brakes: M10
/// to M13 p.296. Orient: M19 p.473. Chips: M31 and M33 p.476. Gears: M41 and M42 p.478. Screen: M76
/// and M77 (W p.128), M130 and M131 p.491. Doors: M80 and M81 p.482, M180 and M181 p.495. Clamp
/// watch: M90 and M91 p.484. Speed variation: M138 and M139 p.492.
/// Relays: M21 to M28 (W p.126), M29 p.476, M51 to M59 p.479, M61 to M68 (W p.128), M69 p.301.
/// These act: M16 changes the tool (p.473), M17, M18, M36, M48 and M50 the pallet (W p.126 to p.128,
/// 96-8210 p.478), M39 the turret (W p.127), M46 and M96 jump (p.478, p.484), M70 and M71 the vise
/// (p.481), M82 and M86 the tool clamp (W p.129), M104 and M105 the probe arm (p.488), M109 asks for
/// a value (p.488), M199 ends the program (p.496), M300 calls a robot (p.496). M95 is a sleep
/// (p.484, W p.131): no fact says what the spindle does in it.
fn haas(m: i64) -> Does {
    match m {
        7..=13 | 19 | 31 | 33..=35 | 41 | 42 | 73..=81 | 93 | 94 => Does::Nothing,
        83 | 84 | 88..=91 | 101..=103 | 116 | 117 | 130 | 131 | 138..=142 => Does::Nothing,
        158..=163 | 180 | 181 | 183 | 184 => Does::Nothing,
        21..=29 | 51..=59 | 61..=69 => Does::Output,
        16..=18 | 36 | 39 | 46 | 48 | 50 | 70 | 71 | 82 | 86 | 96 => Does::Acts,
        104 | 105 | 109 | 199 | 300 => Does::Acts,
        95 => Does::Named,
        _ => Does::Unknown,
    }
}

/// Centroid CNC12 mill manual. Coolant M7 to M9 p.280, clamp on M10 and off M11 (Parameter 178 swaps
/// them) and orient M19 p.281, gears M41 to M43 p.283, waits M100 and M101 p.288, timer M104 p.289,
/// M107 sends the tool number to the PLC, overrides M108 and M109 p.290, files M120 to M123, M127,
/// M129 and M223 p.292 to p.298, the spindle encoder M150 p.295, messages M221 p.298 and M225 p.213,
/// limits on M298 p.301, M300 p.302, colours M1000 to M1015 p.302. PLC outputs: M94 and M95 p.218.
/// M200 and M201 stop with a message (p.297, p.298): `spindle.rs`, as M0.
/// These act: M25 moves Z and M26 sets a home (p.281), M39 drills (p.283), M93 frees an axis
/// (p.285), M102 restarts (p.289), M105 and M106 (p.212), M115, M116, M125 and M126 (p.291), M128
/// (p.294) and M151 (p.295) move, M130 runs a command (p.295), M294 and M295 pair axes (p.300), M297
/// turns the limits off (p.301), M333 gives an axis another role (p.302), M74 squares a gantry
/// (p.214), M91 and M92 go to a home switch (p.284, p.285).
/// Not followed: macros of the machine M17 (p.281), M55 to M58 (p.205) and M61 (p.218), and in Acorn
/// CNC12 Macro Programming M15 (p.8), M16 (p.13), M62 and M81 (p.14), M67 and M87 (p.28); laser M38
/// (p.283) and M299 (p.301); values of the operator M222 and M224 (p.298, p.299); M291 (p.300).
fn centroid(m: i64) -> Does {
    match m {
        7..=11 | 19 | 41..=43 | 100 | 101 | 104 | 107..=109 => Does::Nothing,
        120..=123 | 127 | 129 | 150 | 200 | 201 | 221 | 223 | 225 | 298 | 300 | 1000..=1015 => {
            Does::Nothing
        }
        94 | 95 => Does::Output,
        25 => Does::ZHome,
        26 | 39 | 93 | 102 | 105 | 106 | 115 | 116 | 125 | 126 => Does::Acts,
        74 | 91 | 92 | 128 | 130 | 151 | 294 | 295 | 297 | 333 => Does::Acts,
        15..=17 | 38 | 55..=58 | 61 | 62 | 67 | 81 | 87 => Does::Named,
        222 | 224 | 291 | 299 => Does::Named,
        _ => Does::Unknown,
    }
}

/// LinuxCNC Documentation (PDF): coolant and M19 p.980, overrides M48 to M53 p.981, M60 p.978 (a
/// stop, `spindle.rs`), M66 waits p.982, M70 p.984, M71 p.985. Outputs: M62 to M65 p.982, M67 p.983,
/// M68 p.984. M100 to M199 run a program of the user (p.987).
fn linuxcnc(m: i64) -> Does {
    match m {
        7..=9 | 19 | 48..=53 | 60 | 66 | 70 | 71 => Does::Nothing,
        62..=65 | 67 | 68 => Does::Output,
        100..=199 => Does::Acts,
        _ => Does::Unknown,
    }
}

/// PathPilot: Programming - 1100MX for M7 to M9, M50, M51 and M64 to M66 p.21, M60 p.4, M70 and M71
/// p.3, M301 to M303 p.22; Post Processor Guidelines for M19 p.7; Programming - 15L for M48 and M49
/// p.3; the list of codes p.1 for M52, M53, M59, the coolants M207 to M210 and the chip conveyor M231
/// and M233. M27 and M28 move the dust shoe (24R manual p.190), M29 unwinds an axis (list p.1), M101
/// to M199 are the operator's own (1100MX p.3). The list has these too, but gives no more than a name:
/// M10, M11, M44 to M47, M67, M68, M83, M400, M401 and M740; the 1100MX p.3 calls M62 to M68 not
/// supported.
fn pathpilot(m: i64) -> Does {
    match m {
        7..=9 | 19 | 48..=53 | 59 | 60 | 66 | 70 | 71 => Does::Nothing,
        207..=210 | 231 | 233 | 301..=303 => Does::Nothing,
        64 | 65 => Does::Output,
        27..=29 | 101..=199 => Does::Acts,
        10 | 11 | 44..=47 | 62 | 63 | 67 | 68 | 83 | 400 | 401 | 740 => Does::Named,
        _ => Does::Unknown,
    }
}

/// Using Mach3Mill: M7 to M9 p.137, M48 and M49 p.111, M40 opens a file for probing (p.125). The rest
/// are macros of the user.
fn mach3(m: i64) -> Does {
    match m {
        7..=9 | 48 | 49 => Does::Nothing,
        19 => Does::Orient,
        40 => Does::Named,
        _ => Does::Unknown,
    }
}

/// What the sources say of an M code (times ten). No list has a code with a decimal.
fn of_tenths(c: Control, m: i64) -> Does {
    match m % 10 {
        0 => does(c, m / 10),
        _ => Does::Unknown,
    }
}

/// Mach4 Mill Programming Guide: M48 and M49 p.84, outputs M62 to M65 p.84, M66 waits p.85. M7 to M9
/// and M19 are from its other edition (machsupport.com, p.57); M19 is a macro of the user there.
fn mach4(m: i64) -> Does {
    match m {
        7..=9 | 48 | 49 | 66 => Does::Nothing,
        19 => Does::Orient,
        62..=65 => Does::Output,
        _ => Does::Unknown,
    }
}

impl Interp<'_> {
    /// [`Self::check_m_codes`] has a finding for the code, so none is needed that the facts have no
    /// such code.
    pub(crate) fn m_code_told(&self, m: i64) -> bool {
        let c = self.d.control;
        !closed(c) && of_tenths(c, m) != Does::Nothing
    }

    /// Reports each M code of the block that gcode-sim does not run and that is not known to change
    /// nothing.
    pub(crate) fn check_m_codes(&mut self, b: &Block, ms: &[i64]) {
        let (c, control) = (self.d.control, self.d.name);
        if closed(c) {
            return;
        }
        for &m in ms {
            let code = fmt_code(m);
            let error = "code-not-interpreted";
            let (severity, rule, text) = match of_tenths(c, m) {
                Does::Nothing => continue,
                Does::ZHome if !has_axis(b) => {
                    self.note_home(b.line);
                    self.forget(2);
                    continue;
                }
                Does::Output => {
                    let text = tr!("m_codes.output", code = code, control = control);
                    (Severity::Warning, "m-code-unsure", text)
                }
                Does::Orient => {
                    let text = tr!("m_codes.orient", control = control);
                    (Severity::Warning, "m-code-unsure", text)
                }
                Does::Acts | Does::ZHome => {
                    let text = tr!("m_codes.acts", code = code, control = control);
                    (Severity::Error, error, text)
                }
                Does::Named => {
                    let text = tr!("m_codes.named", code = code, control = control);
                    (Severity::Error, error, text)
                }
                Does::Unknown => {
                    let text = tr!("m_codes.unknown", code = code, control = control);
                    (Severity::Error, error, text)
                }
            };
            self.once(b.line, severity, rule, text);
        }
    }
}
