//! Tools from the program's own comments. A header often names the tools before G20/G21, so a
//! comment waits until the unit of the program is known. Provenance: our own code.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use nc_lint::token::Block;

use crate::dialect;
use crate::interp::{Interp, fmt_code};
use crate::issue::{Severity, Units};
use crate::main_tapping::{self, MainReading};
use crate::plain_drill;
use crate::tool_names::tool_numbers;
use crate::tools::{self, Said};
use crate::words::has_axis;

/// What each tool comment says (line, text, reading), by tool number (#54).
pub(crate) type ToolComments = BTreeMap<u32, Vec<(usize, Rc<str>, Said)>>;
/// Other comments (line, text) that hold a tool number and are not understood as a drill of that
/// tool ([`plain_drill`]), by tool number (#54).
pub(crate) type Named = BTreeMap<u32, Vec<(usize, Rc<str>)>>;

/// Why a tool gets no shape from its comments (#54).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Refused {
    /// Each rule that holds, with its reason: `assumed-angle-tapping`, `tool-comments-disagree`.
    pub findings: Vec<(&'static str, String)>,
    /// The tool is in a canned cycle or a tapping code, so it is reported with no moves too.
    pub in_cycle: bool,
}

/// Most characters of a comment that a message quotes (#54, the review of 1967730).
pub const QUOTE_CHARS: usize = 80;

/// A comment as a message quotes it: its first [`QUOTE_CHARS`] characters, and `...` when it is
/// longer, so a message never copies a whole long comment.
pub fn quote(text: &str) -> String {
    match text.char_indices().nth(QUOTE_CHARS) {
        Some((cut, _)) => format!("{}...", &text[..cut]),
        None => text.to_string(),
    }
}

/// The kind of a comment, as the lexer (`nc_lint::token`) skips it: `(` to the next `)`, an
/// unclosed `(` to the end of the line, or `;` (outside brackets) to the end of the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Paren,
    Open,
    Semicolon,
}

/// Every comment of a line, of each kind that the lexer knows ([`Kind`]), in one place (#54, the
/// review of 7526efb). The lexer skips the same text on every control, so every control reads all
/// kinds: LinuxCNC (LinuxCNC Documentation 2.9.7 p.925), PathPilot (Tormach KB, Programming -
/// 1100MX p.4) and Centroid (CNC12 mill manual p.237) document `;` comments; on any other control
/// the text after `;` is not run either, and reading it can only assume less. A `(...)` after a
/// `;` is also read as a bracketed comment, as main read it; the `;` comment is still the whole
/// text to the end of the line, so no word or number is joined or lost (the review of ad5d9b5).
pub fn of_line(text: &str) -> Vec<(Kind, String)> {
    let mut out = Vec::new();
    let mut semi = None;
    let mut rest = text;
    while let Some(at) = rest.find(|c| c == '(' || (c == ';' && semi.is_none())) {
        rest = &rest[at..];
        if let Some(after) = rest.strip_prefix(';') {
            semi = Some((Kind::Semicolon, rest.to_string()));
            rest = after;
        } else if let Some(close) = rest.find(')') {
            out.push((Kind::Paren, rest[..=close].to_string()));
            rest = &rest[close + 1..];
        } else {
            if semi.is_none() {
                out.push((Kind::Open, rest.to_string()));
            }
            break;
        }
    }
    out.extend(semi);
    out
}

/// The comments read so far (#54): by the reader of #62, and by main's ([`MainReading`]).
#[derive(Debug, Default)]
pub(crate) struct Reading {
    pub said: ToolComments,
    pub named: Named,
    pub main: MainReading,
}

/// Notes a comment under each tool number it holds ([`tool_numbers`]): as what it says for its
/// own tool when it is a bracketed tool comment, else as a comment that is not understood, unless
/// it is an operation header of that tool ([`plain_drill::header`]). A comment of another kind
/// ([`Kind`]) is never understood: the allow list has bracketed forms only. Its text is kept once
/// and shared by each number, so a comment that holds many tools (`(tap T0 T1 ... T2999)`) costs
/// memory in proportion to its length, not to its length times its numbers (the review of
/// 1feda37).
fn note_comment(r: &mut Reading, line: usize, kind: Kind, comment: &str, scale: f64) {
    let numbers = tool_numbers(comment);
    if numbers.is_empty() {
        return;
    }
    let text: Rc<str> = Rc::from(comment.trim());
    let understood = match kind {
        Kind::Paren => tools::read_comment(comment, scale)
            .map(|(n, s)| {
                r.said
                    .entry(n)
                    .or_default()
                    .push((line, Rc::clone(&text), s));
                n
            })
            .or_else(|| plain_drill::header(comment)),
        Kind::Open | Kind::Semicolon => None,
    };
    for n in numbers.into_iter().filter(|&n| Some(n) != understood) {
        r.named.entry(n).or_default().push((line, Rc::clone(&text)));
    }
}

/// The message for a tool whose comments do not agree (#54). When all that can be read say the same
/// tool, they do not disagree: the message names the comments that are not understood (#66).
fn disagreement(n: u32, seen: &[(usize, Rc<str>, Said)]) -> String {
    let quoted = |keep: &dyn Fn(&Said) -> bool| {
        let mut texts = BTreeSet::new();
        let list: Vec<String> = (seen.iter())
            .filter(|(_, text, s)| keep(s) && texts.insert(&**text))
            .map(|(l, text, _)| format!("line {l} `{}`", quote(text)))
            .collect();
        list.join(", ")
    };
    let read = |s: &Said| *s != Said::Unread;
    let mut tools = seen.iter().map(|(_, _, s)| s).filter(|s| read(s));
    let first = tools.next();
    if first.is_some_and(|f| tools.all(|s| s.agrees(f))) {
        format!(
            "T{n}: gcode-sim cannot tell what tool this comment means: {}. So it does not use what it can read: {}.",
            quoted(&|s| !read(s)),
            quoted(&read)
        )
    } else {
        format!(
            "T{n}: the program's comments do not all say the same tool (kind, diameter and angle): {}. None is used.",
            quoted(&|_| true)
        )
    }
}

impl Interp<'_> {
    /// Sets the program unit and reads the comments of the blocks that waited for it.
    pub(crate) fn set_units(&mut self, u: Units) {
        self.st.units = Some(u);
        for (line, text) in std::mem::take(&mut self.waiting) {
            self.read_line(line, &text, u);
        }
    }

    /// Reads the comments of a block, or keeps the block until the unit is known.
    pub(crate) fn read_comments(&mut self, b: &Block) {
        match self.st.units {
            Some(u) => self.read_line(b.line, &b.text, u),
            None if b.text.contains(['(', ';']) => self.waiting.push((b.line, b.text.clone())),
            None => {}
        }
    }

    /// Each comment of a line, by both readers: main's ([`main_tapping`]) and the one of #62.
    fn read_line(&mut self, line: usize, text: &str, u: Units) {
        let r = &mut self.comments;
        for comment in main_tapping::main_comments(text) {
            r.main.note(line, comment, u.scale());
        }
        for (kind, comment) in of_line(text) {
            note_comment(r, line, kind, &comment, u.scale());
        }
    }

    /// A tapping code of the control that gcode-sim does not run (G33.1, G174, G184, G155, G164):
    /// an error, as any code that is not interpreted. Unless the facts make it one block only
    /// ([`dialect::one_block_tapping`]), it becomes the motion in force, as a canned cycle does, so
    /// the moves under it are not run as the motion before it, and [`Self::note_cycle`] sees them.
    pub(crate) fn tapping_not_run(&mut self, line: usize, g: i64) {
        let text = format!(
            "G{} is not interpreted by gcode-sim: it may move the tool",
            fmt_code(g)
        );
        self.once(line, Severity::Error, "code-not-interpreted", text);
        if !dialect::one_block_tapping(self.d.control).contains(&g) {
            self.st.motion = Some(g);
        }
    }

    /// Notes the tool of a block in a cycle, by one test for every code: the codes of the block,
    /// and the interpreter's own motion in force when the block moves, after this block's codes
    /// have set it (a cycle kept from an earlier block, through a tool change too). A canned cycle
    /// or a code of [`dialect::tapping_codes`] puts the tool in `cycled_tools`, also when the block
    /// moves nothing (`G84` alone: [`crate::sim::run`] reports it, #63), and `None` when no tool
    /// is loaded; a tapping code also in `tapping`, with its first line and code. A block with
    /// only R counts: FANUC drills on it (B-64694EN-2/01 p.48), and on any control counting it can
    /// only report more. The X of a dwell ([`Self::x_is_dwell_time`]) is a time and does not count;
    /// Y, Z or R in that block still does.
    pub(crate) fn note_cycle(&mut self, b: &Block, gs: &[i64]) {
        let t = self.st.tool;
        let taps = dialect::tapping_codes(self.d.control);
        let moves = if self.x_is_dwell_time(b) {
            b.has('Y') || b.has('Z')
        } else {
            has_axis(b)
        };
        let modal = self.st.motion.filter(|_| moves || b.has('R'));
        for g in gs.iter().copied().chain(modal) {
            if taps.contains(&g) {
                if let Some(t) = t {
                    let first = (b.line, format!("G{}", fmt_code(g)));
                    self.tapping.entry(t).or_insert(first);
                }
                self.out.cycled_tools.insert(t);
            } else if matches!(g, 730 | 740 | 760 | 810..=890) {
                self.out.cycled_tools.insert(t);
            }
        }
    }

    /// Gives each tool its shape from its comments, by one rule (#54). First, main's own decision
    /// ([`main_tapping`], without its clause that all comments agree): a tool that main refused as `assumed-angle-tapping` is
    /// refused so here, whatever the reader of #62 makes of its comments. Then an angle is assumed
    /// only when every comment that holds the tool's number is understood as the same plain drill
    /// ([`plain_drill`]: a tool comment of the grammar, or an operation header), and the tool does
    /// not tap. The checks, each reported, both when both hold:
    /// - a tool that taps and that main refused, or that has a plain drill comment that would take
    ///   an assumed angle, is `assumed-angle-tapping`, whatever its other comments say;
    /// - the tool comments must all say the same tool (kind, diameter and angle, see
    ///   [`Said::agrees`]); beside a plain drill comment, a comment that holds the number and is
    ///   not understood counts as one that cannot be read: `tool-comments-disagree`. When every
    ///   comment that can be read says the same tool, the message names those that cannot (#66).
    ///
    /// Else the tool is what its comments say, or has no shape, as on main.
    pub(crate) fn settle_comment_tools(&mut self) {
        let Reading {
            said,
            mut named,
            main,
        } = std::mem::take(&mut self.comments);
        let main_taps = main.tapping(&self.o.assumed, &self.tapping);
        let mut all: BTreeMap<u32, Vec<_>> = said;
        for &n in main_taps.keys() {
            all.entry(n).or_default();
        }
        for (n, mut seen) in all {
            let plain = |s: &Said| matches!(s, Said::NoAngle { .. });
            let assumable = (seen.iter())
                .filter(|(_, _, s)| plain(s))
                .find_map(|(l, _, s)| s.tool(n, *l, &self.o.assumed));
            if seen.iter().any(|(_, _, s)| plain(s)) {
                let other = named.remove(&n).unwrap_or_default();
                seen.extend(other.into_iter().map(|(l, t)| (l, t, Said::Unread)));
                seen.sort_by_key(|(l, _, _)| *l);
            }
            let mut findings = Vec::new();
            let kind = main_taps.get(&n).copied();
            let tapping = kind.or_else(|| assumable.and_then(|t| t.assumed));
            if let (Some(kind), Some((l, g))) = (tapping, self.tapping.get(&n)) {
                findings.push((
                    "assumed-angle-tapping",
                    format!(
                        "T{n} is used in a tapping cycle ({g}, line {l}), and its comments name a {kind} without an angle: no angle is assumed for a tool that taps."
                    ),
                ));
            }
            let first = seen.first().map(|&(line, _, s)| (line, s));
            if let Some((_, first)) = first
                && seen.iter().any(|(_, _, s)| !s.agrees(&first))
            {
                findings.push(("tool-comments-disagree", disagreement(n, &seen)));
            }
            if !findings.is_empty() {
                let in_cycle = self.out.cycled_tools.contains(&Some(n));
                let refused = Refused { findings, in_cycle };
                self.out.refused_tools.insert(n, refused);
            } else if let Some((line, first)) = first
                && let Some(t) = first.tool(n, line, &self.o.assumed)
            {
                self.out.comment_tools.insert(n, t);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{Kind, QUOTE_CHARS, Reading, note_comment, of_line, quote};

    #[test]
    fn a_line_has_each_kind_of_comment_that_the_lexer_skips() {
        let kinds = |t: &str| of_line(t);
        let k = |kind, s: &str| (kind, s.to_string());
        assert_eq!(
            kinds("G0 X1 (a) Y2 (b)"),
            [k(Kind::Paren, "(a)"), k(Kind::Paren, "(b)")]
        );
        assert_eq!(
            kinds("G0 X1 ; T8 M6 tap"),
            [k(Kind::Semicolon, "; T8 M6 tap")]
        );
        assert_eq!(
            kinds("(a ; b) ; c"),
            [k(Kind::Paren, "(a ; b)"), k(Kind::Semicolon, "; c")]
        );
        assert_eq!(
            kinds("; T8 (x) tap"),
            [k(Kind::Paren, "(x)"), k(Kind::Semicolon, "; T8 (x) tap")]
        );
        assert_eq!(kinds("G0 (T8 M6 tap"), [k(Kind::Open, "(T8 M6 tap")]);
        assert_eq!(kinds("; (T8 tap"), [k(Kind::Semicolon, "; (T8 tap")]);
        assert!(kinds("G0 X1").is_empty());
    }

    #[test]
    fn a_quote_is_cut_on_a_character_boundary() {
        assert_eq!(quote("(T8 drill - DRILL D6)"), "(T8 drill - DRILL D6)");
        let long = "é".repeat(200);
        let q = quote(&long);
        assert_eq!(q, format!("{}...", "é".repeat(QUOTE_CHARS)));
        assert_eq!(quote(&"x".repeat(QUOTE_CHARS)), "x".repeat(QUOTE_CHARS));
    }

    #[test]
    fn a_comment_that_names_many_tools_is_kept_once() {
        // The review of 1feda37, finding 4: the text was copied for each of its 3000 numbers.
        let numbers: Vec<String> = (0..3000).map(|n| format!("T{n}")).collect();
        let comment = format!("(tap {})", numbers.join(" "));
        let mut r = Reading::default();
        note_comment(&mut r, 7, Kind::Paren, &comment, 1.0);
        let (said, named) = (r.said, r.named);
        assert!(said.is_empty());
        assert_eq!(named.len(), 3000);
        assert!(named.values().all(|v| v.len() == 1 && v[0].0 == 7));
        // The text stored, counted once for each place in memory that holds it.
        let mut stored = BTreeMap::new();
        for (_, text) in named.values().flatten() {
            stored.insert(text.as_ptr(), text.len());
        }
        assert_eq!(stored.len(), 1);
        assert_eq!(stored.values().sum::<usize>(), comment.len());
    }
}
