//! The checks of the codes of a whole block before any of it runs: two codes of one modal group
//! (#100), a code with more than one decimal (#103), and a block with text but no word (#102).
//! Provenance: ncfacts claims (data/ncfacts/*.jsonl, page-checked; the pages are named below) and
//! the modal groups of the public LinuxCNC G-code overview (linuxcnc.org, Table 5), in our own words.

use std::borrow::Cow;

use nc_lint::token::Block;

use crate::block_codes::is_path;
use crate::catalog::{t, tr};
use crate::comments::quote;
use crate::cycles::CycleState;
use crate::dialect::{Control, Dialect};
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;
use crate::mach::plain_comments;
use crate::mazak::is_cycle;
use crate::mazak_words::NOT_RUN;
use crate::words::{inexact_code, is_inexact};

/// What is not known when the control's choice between two codes of a group is not known.
#[derive(Clone, Copy, PartialEq)]
enum Loses {
    /// The motion in force, and where the axes go.
    Motion,
    /// Where the axes go.
    Axes,
    /// Nothing that the block moves.
    Mode,
}

type Group = (Loses, &'static [i64]);

/// The groups that the controls have in common, times ten: plane, feed mode, tool length, return
/// level, work offset, path mode and spindle mode (`in_modal_group` in the facts: Tormach KB 1100MX
/// p.4, FANUC B-64694EN-2/01 p.27-29, Haas p.351-354, Centroid p.239-240, Mach4 p.11-13), and units.
/// G40, G41 and G42 are checked in `comp_words.rs`.
const COMMON: &[Group] = &[
    (Loses::Mode, &[170, 180, 190]),
    (Loses::Mode, &[930, 940, 950]),
    (Loses::Mode, &[430, 431, 440, 490]),
    (Loses::Mode, &[980, 990]),
    (
        Loses::Mode,
        &[540, 541, 550, 560, 570, 580, 590, 591, 592, 593],
    ),
    (Loses::Mode, &[610, 611, 640]),
    (Loses::Mode, &[960, 970]),
];
const UNITS: Group = (Loses::Axes, &[200, 210]);
/// Mach3 has G70 and G71 too (p.128).
const UNITS_MACH3: Group = (Loses::Axes, &[200, 210, 700, 710]);
const DISTANCE: Group = (Loses::Axes, &[900, 910]);
const ARC_CENTRE: Group = (Loses::Mode, &[901, 911]);

/// LinuxCNC, PathPilot (KB 1100MX p.4) and Mach3 (Using Mach3Mill p.118): G80 and the cycles are in
/// the group of G0 to G3. G33.1 has its own check (`rigid_tap_clash`).
const FAMILY: &[Group] = &[
    (
        Loses::Motion,
        &[
            0, 10, 20, 30, 330, 382, 383, 384, 385, 730, 740, 760, 800, 810, 820, 830, 840, 850,
            860, 870, 880, 890,
        ],
    ),
    (
        Loses::Axes,
        &[40, 100, 280, 281, 300, 301, 520, 530, 920, 921, 922, 923],
    ),
];
/// The other controls: G0 to G3 and the cycles are two groups (FANUC 01 and 09, Haas 01 and 09,
/// Centroid A and G, Mach4 01 and 09). The one-shot codes are a group too: FANUC 00 (p.27-29),
/// Centroid B (p.239-240), Mach4 00 (p.11-13).
const OTHERS: &[Group] = &[
    (Loses::Motion, &[0, 10, 20, 30, 330]),
    (Loses::Motion, CYCLES),
];
const CENTROID_ONE_SHOT: Group = (Loses::Axes, &[40, 90, 100, 280, 290, 300, 520, 530, 920]);
const MACH4_ONE_SHOT: Group = (
    Loses::Axes,
    &[
        40, 90, 100, 110, 280, 281, 300, 520, 530, 600, 650, 920, 921,
    ],
);
/// Group 00 of FANUC (B-64694EN-2/01 p.27-29; G60, G65, G72.1 and G72.2: FANUC America training
/// p.126-127).
const FANUC_ONE_SHOT: Group = (
    Loses::Axes,
    &[
        40, 41, 50, 51, 54, 71, 80, 90, 100, 106, 110, 270, 280, 282, 290, 300, 302, 310, 318, 370,
        380, 390, 450, 460, 470, 480, 504, 505, 506, 514, 515, 516, 520, 530, 531, 532, 536, 600,
        650, 721, 722, 920, 921, 961, 962, 963, 964, 1070,
    ],
);
/// Group 00 of Haas has more codes (96-8210 p.351-354).
const HAAS_ONE_SHOT: Group = (
    Loses::Axes,
    &[
        40, 90, 100, 120, 130, 280, 290, 310, 350, 360, 370, 470, 520, 530, 600, 650, 700, 710,
        720, 920, 1000, 1010, 1030, 1070, 1360, 1500, 1740, 1840, 1870,
    ],
);
const CYCLES: &[i64] = &[
    730, 740, 760, 800, 810, 820, 830, 840, 842, 843, 850, 860, 870, 880, 890,
];
/// Scaling, mirror, rotation and polar coordinates of the controls that `transform_codes.rs` runs:
/// FANUC groups 11, 22, 16 and 17 (p.27-28, p.126), Haas 11 and 16, Centroid M and N.
const TRANSFORMS: &[Group] = &[
    (Loses::Axes, &[500, 510]),
    (Loses::Axes, &[501, 511]),
    (Loses::Axes, &[680, 690]),
    (Loses::Axes, &[150, 160]),
];

/// A one-shot code of Haas is in the block.
pub(crate) fn haas_one_shot(gs: &[i64]) -> bool {
    gs.iter().any(|g| HAAS_ONE_SHOT.1.contains(g))
}

/// The groups are those of LinuxCNC, and no two words of one may be in a block (Mach3: Using
/// Mach3Mill p.116 and p.118).
pub(crate) fn linuxcnc_groups(c: Control) -> bool {
    matches!(c, Control::LinuxCnc | Control::Tormach | Control::Mach3)
}

/// The G groups to check on a control. On Mazak, G90 and G91 may both be in a block (p.38), and
/// `mazak.rs` has its own check of two motion codes; only G80 beside a cycle is left to this one.
fn groups(c: Control, gs: &[i64]) -> Vec<Group> {
    let mut all = COMMON.to_vec();
    all.push(if c == Control::Mach3 {
        UNITS_MACH3
    } else {
        UNITS
    });
    match c {
        _ if linuxcnc_groups(c) => all.extend(FAMILY),
        Control::Haas => {
            all.extend(OTHERS);
            all.push(HAAS_ONE_SHOT);
        }
        Control::Fanuc => {
            all.extend(OTHERS);
            all.push(FANUC_ONE_SHOT);
        }
        Control::Mach4 => {
            all.extend(OTHERS);
            all.push(MACH4_ONE_SHOT);
        }
        Control::Mazak if gs.contains(&800) => all.push((Loses::Motion, CYCLES)),
        Control::Mazak => {}
        _ => {
            all.extend(OTHERS);
            all.push(CENTROID_ONE_SHOT);
        }
    }
    if c != Control::Mazak {
        all.push(DISTANCE);
    }
    if matches!(
        c,
        Control::LinuxCnc | Control::Tormach | Control::Mach3 | Control::Mach4
    ) {
        all.push(ARC_CENTRE);
    }
    if matches!(c, Control::Fanuc | Control::Haas | Control::Centroid) {
        all.extend(TRANSFORMS);
    }
    all
}

fn is_mach(c: Control) -> bool {
    matches!(c, Control::Mach3 | Control::Mach4)
}

/// The clash of `named` has its own check, which knows more of the pair:
/// - two different codes of G28, G30 and G53 (`cycle_block.rs`, #104);
/// - a start code of a transform and its cancel (`block_codes.rs`, #117);
/// - motion codes in a block with a G80 (`g80_clash` in `block_codes.rs`, #112). It lets a cycle
///   code after the G80 run on FANUC and Centroid, and one motion code after it, with a warning, on
///   Mach3 and Mach4. Left to this module, because that check says nothing of them: the G80 twice,
///   a G80 after a cycle code there, and two motion codes beside a G80 on Mach3 and Mach4.
fn decided_elsewhere(c: Control, gs: &[i64], named: &[i64], loses: Loses) -> bool {
    let differ = named.iter().any(|g| *g != named[0]);
    let all_in = |set: &[i64]| named.iter().all(|g| set.contains(g));
    if differ && (all_in(&[280, 300, 530]) || TRANSFORMS.iter().any(|t| all_in(t.1))) {
        return true;
    }
    if loses != Loses::Motion || !gs.contains(&800) || !gs.iter().any(|&g| g != 800 && moves(g)) {
        return false;
    }
    let mut own = gs.iter().copied().filter(|&g| g != 800 && moves(g));
    let (first, more) = (own.next(), own.next().is_some());
    let cycle_first = first.is_some_and(is_cycle) && gs.iter().rfind(|&&g| moves(g)) == Some(&800);
    match c {
        _ if is_mach(c) => !more && !cycle_first,
        Control::Fanuc | Control::Centroid => more || !cycle_first,
        _ => true,
    }
}

/// G0 to G3, G80 or a cycle.
fn moves(g: i64) -> bool {
    g == 800 || is_path(g) || is_cycle(g)
}

/// The codes of `all` in the group, when they clash: two words, or, on a control that runs the last
/// of them, two that differ (the same code twice is then that code).
pub(crate) fn clash(all: &[i64], group: &[i64], strict: bool) -> Vec<i64> {
    let named: Vec<i64> = all.iter().copied().filter(|n| group.contains(n)).collect();
    let differ = named.iter().any(|n| Some(n) != named.first());
    if differ || (strict && named.len() > 1) {
        named
    } else {
        Vec::new()
    }
}

pub(crate) fn names(letter: char, codes: &[i64]) -> String {
    let each: Vec<String> = codes
        .iter()
        .map(|n| format!("{letter}{}", fmt_code(*n)))
        .collect();
    each.join(t("modal_groups.and"))
}

/// A line as the tokenizer reads it, with the comments that only one control has written after a `;`.
/// On Centroid a line with `:` in its first column is a comment (p.194).
pub(crate) fn line_comments<'a>(d: &Dialect, line: &'a str) -> Cow<'a, str> {
    match line.strip_prefix(':') {
        Some(rest) if d.control == Control::Centroid => format!(";{rest}").into(),
        _ => plain_comments(d, line),
    }
}

/// The block has this M code as written: `M98.01` is not M98 (`Word::code` rounds it).
pub(crate) fn has_exact_m(b: &Block, m: i64) -> bool {
    (b.words.iter()).any(|w| w.code() == Some(('M', m)) && !is_inexact(w))
}

impl Interp<'_> {
    /// The block without the codes that cannot be run as written, each reported. Grbl and grblHAL
    /// refuse such a block whole (`grbl_block.rs`, `grblhal_block.rs`).
    pub(crate) fn codes_checked<'b>(&mut self, b: &'b Block) -> Cow<'b, Block> {
        if b.is_macro || b.is_percent || self.d.is_grbl_family() {
            return Cow::Borrowed(b);
        }
        let mut out = Cow::Borrowed(b);
        // `mazak_words.rs` has the same check for its closed list of codes.
        if self.d.control != Control::Mazak {
            self.drop_inexact(&mut out);
        }
        self.drop_clashes(&mut out);
        out
    }

    /// `Word::code` rounds to one decimal, so G1.04 would run as G1 and M30.01 as M30 (#103).
    fn drop_inexact(&mut self, b: &mut Cow<Block>) {
        while let Some(w) = inexact_code(b) {
            let (letter, raw) = (w.letter, w.raw.clone());
            let text = tr!("modal_groups.not_one_decimal_code", code = quote(&raw));
            self.once(b.line, Severity::Error, "code-not-interpreted", text);
            let b = b.to_mut();
            b.words.retain(|w| w.letter != letter || w.raw != raw);
            if letter == 'G' {
                self.lose(b, Loses::Motion);
            }
        }
    }

    /// Two codes of one modal group in the block: an error, and none of them is run (#100). LinuxCNC
    /// (p.920), PathPilot (KB 1100MX p.1), Mach3 (Using Mach3Mill p.116) and Haas (p.236) refuse the
    /// block. FANUC (FANUC America training p.115), Centroid (p.240) and Mach4 (p.10, not in group 00)
    /// run the last one, except that on FANUC G90 and G91 each hold for the words after them (p.115).
    fn drop_clashes(&mut self, b: &mut Cow<Block>) {
        let control = self.d.control;
        let strict = linuxcnc_groups(control) || control == Control::Haas;
        let gs: Vec<i64> = b.codes('G').map(|c| c.1).collect();
        for (loses, group) in groups(control, &gs) {
            let named = clash(&gs, group, strict);
            if named.is_empty() || decided_elsewhere(control, &gs, &named, loses) {
                continue;
            }
            // Mach4 p.10 leaves group 00 out of the rule that the last code is run.
            let open = control == Control::Mach4 && group == MACH4_ONE_SHOT.1;
            self.report_clash(b.line, &names('G', &named), open);
            let b = b.to_mut();
            let gone = |c| matches!(c, Some(('G', g)) if named.contains(&g));
            b.words.retain(|w| !gone(w.code()));
            self.lose(b, loses);
        }
        self.drop_cancelled_cycle(b);
        self.drop_m_clashes(b, strict);
    }

    /// G0 to G3 beside a cycle, on a control where they are two groups. On FANUC the cycle is then
    /// cancelled, in any order (B-64694EN-2/01 p.45, p.47, p.58, p.60); no fact says what the
    /// others do. `mazak.rs` and, for FANUC, `cycle_block.rs` have their own check, and a block with
    /// a G80 too is that of `block_codes.rs`, but on Mach3 and Mach4.
    fn drop_cancelled_cycle(&mut self, b: &mut Cow<Block>) {
        let c = self.d.control;
        let gs: Vec<i64> = b.codes('G').map(|c| c.1).collect();
        if matches!(c, Control::Mazak | Control::Fanuc) || (gs.contains(&800) && !is_mach(c)) {
            return;
        }
        let cycle = gs.iter().find(|&&g| g != 800 && CYCLES.contains(&g));
        let motion = gs.iter().find(|g| matches!(g, 0 | 10 | 20 | 30));
        let (Some(&cycle), Some(&motion)) = (cycle, motion) else {
            return;
        };
        let text = tr!(
            "modal_groups.motion_cancels_cycle",
            codes = names('G', &[motion, cycle])
        );
        self.issue(b.line, Severity::Error, "modal-group", text);
        let b = b.to_mut();
        let gone = |c| matches!(c, Some(('G', g)) if g == cycle || g == motion);
        b.words.retain(|w| !gone(w.code()));
        self.lose(b, Loses::Motion);
        // The data of the older cycle must not drill the next hole.
        self.st.cycle = CycleState::default();
    }

    /// `open`: no fact says what the control does with the block.
    pub(crate) fn report_clash(&mut self, line: usize, names: &str, open: bool) {
        let text = if open {
            tr!("modal_groups.one_group_not_known", names = names)
        } else {
            tr!("modal_groups.one_modal_group", names = names)
        };
        self.issue(line, Severity::Error, "modal-group", text);
    }

    /// Takes out of the block what cannot be known without the code that was dropped.
    fn lose(&mut self, b: &mut Block, loses: Loses) {
        if loses == Loses::Mode {
            return;
        }
        if loses == Loses::Motion {
            self.st.motion = Some(NOT_RUN);
        }
        self.drop_move(b);
        b.words
            .retain(|w| !matches!(w.code(), Some(('G', 280 | 300 | 530))));
    }

    /// A block with no word that is run; Grbl and grblHAL report it themselves (`report_words`).
    /// Text with no address letter is an error (#102): the line
    /// may be a move that lost its letter. A tape mark has a line of its own on LinuxCNC (p.908) and
    /// Haas (Workbook p.28); no fact of the other controls allows or forbids text after it.
    pub(crate) fn text_only(&mut self, b: &Block) {
        // `mazak.rs` has reported it.
        if b.is_percent || b.format_issues.is_empty() || self.d.control == Control::Mazak {
            return;
        }
        let hidden = |c: char| c.is_control() || c.is_whitespace() || c == '\u{feff}';
        let shown: String = b.format_issues.iter().map(|f| f.1.as_str()).collect();
        let shown = shown.trim_matches(hidden);
        let rest = shown.strip_prefix('%').unwrap_or(shown);
        let mark = rest.len() < shown.len();
        let alone = matches!(self.d.control, Control::LinuxCnc | Control::Haas);
        if self.colon_number(shown) {
            let text = tr!("modal_groups.colon_number_skipped", line = quote(&b.text));
            self.once(b.line, Severity::Warning, "word-format", text);
            return;
        }
        if !shown.is_empty() && !(mark && (rest.is_empty() || !alone)) {
            self.report_words(b);
            return;
        }
        let line = quote(&b.text);
        let text = if mark {
            tr!("modal_groups.tape_mark_skipped", line = line)
        } else {
            tr!("modal_groups.no_print_skipped", line = line)
        };
        self.once(b.line, Severity::Warning, "word-format", text);
    }

    /// `:1234` on FANUC before any unit or move, where the program number stands. It is reported that
    /// older controls write the number so, but no manual page read here says it: a warning.
    fn colon_number(&self, shown: &str) -> bool {
        let digits = |n: &str| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit());
        self.d.control == Control::Fanuc
            && self.st.units.is_none()
            && self.out.moves.is_empty()
            && shown.strip_prefix(':').is_some_and(digits)
    }
}
