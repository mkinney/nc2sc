//! Tools from the program's own comments. A header often names the tools before G20/G21, so a
//! comment waits until the unit of the program is known. Provenance: our own code.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use nc_lint::token::Block;

use crate::dialect;
use crate::interp::{Interp, fmt_code};
use crate::issue::{Severity, Units};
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

/// Notes a comment under each tool number it holds ([`tool_numbers`]): as what it says for its
/// own tool when it is a tool comment, else as a comment that is not understood, unless it is an
/// operation header of that tool ([`plain_drill::header`]). Its text is kept once and shared by
/// each number, so a comment that holds many tools (`(tap T0 T1 ... T2999)`) costs memory in
/// proportion to its length, not to its length times its numbers (the review of 1feda37).
fn note_comment(
    said: &mut ToolComments,
    named: &mut Named,
    line: usize,
    comment: &str,
    scale: f64,
) {
    let numbers = tool_numbers(comment);
    if numbers.is_empty() {
        return;
    }
    let text: Rc<str> = Rc::from(comment.trim());
    let own = tools::read_comment(comment, scale).map(|(n, s)| {
        said.entry(n).or_default().push((line, Rc::clone(&text), s));
        n
    });
    let understood = own.or_else(|| plain_drill::header(comment));
    for n in numbers.into_iter().filter(|&n| Some(n) != understood) {
        named.entry(n).or_default().push((line, Rc::clone(&text)));
    }
}

impl Interp<'_> {
    /// Sets the program unit and reads the tool comments that waited for it.
    pub(crate) fn set_units(&mut self, u: Units) {
        self.st.units = Some(u);
        for (line, comment) in std::mem::take(&mut self.waiting) {
            self.comment_tool(line, &comment, u);
        }
    }

    /// Reads the tool comments of a block, or keeps them until the unit is known.
    pub(crate) fn read_comments(&mut self, b: &Block) {
        let mut rest = b.text.as_str();
        while let Some(open) = rest.find('(') {
            let Some(close) = rest[open..].find(')') else {
                break;
            };
            let comment = &rest[open..open + close + 1];
            match self.st.units {
                Some(u) => self.comment_tool(b.line, comment, u),
                None => self.waiting.push((b.line, comment.to_string())),
            }
            rest = &rest[open + close + 1..];
        }
    }

    fn comment_tool(&mut self, line: usize, comment: &str, u: Units) {
        let (said, named) = (&mut self.tool_comments, &mut self.named);
        note_comment(said, named, line, comment, u.scale());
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
    /// or a code of [`dialect::tapping_codes`] puts the tool in `cycled`; a tapping code also in
    /// `tapping`, with its first line and code.
    pub(crate) fn note_cycle(&mut self, b: &Block, gs: &[i64]) {
        let Some(t) = self.st.tool else {
            return;
        };
        let taps = dialect::tapping_codes(self.d.control);
        let modal = self.st.motion.filter(|_| has_axis(b));
        for g in gs.iter().copied().chain(modal) {
            if taps.contains(&g) {
                let first = (b.line, format!("G{}", fmt_code(g)));
                self.tapping.entry(t).or_insert(first);
                self.cycled.insert(t);
            } else if matches!(g, 730 | 740 | 760 | 810..=890) {
                self.cycled.insert(t);
            }
        }
    }

    /// Gives each tool its shape from its comments, by one rule (#54). An angle is assumed only
    /// when every comment that holds the tool's number is understood as the same plain drill
    /// ([`plain_drill`]: a tool comment of the grammar, or an operation header), and the tool
    /// does not tap. The checks, each reported, both when both hold:
    /// - a tool that taps and has a plain drill comment that would take an assumed angle is
    ///   `assumed-angle-tapping`, whatever its other comments say;
    /// - the tool comments must all say the same tool (kind, diameter and angle, see
    ///   [`Said::agrees`]); beside a plain drill comment, a comment that holds the number and is
    ///   not understood counts as one that cannot be read: `tool-comments-disagree`.
    ///
    /// Else the tool is what its comments say, or has no shape, as on main.
    pub(crate) fn settle_comment_tools(&mut self) {
        let mut named = std::mem::take(&mut self.named);
        for (n, mut seen) in std::mem::take(&mut self.tool_comments) {
            let plain = |s: &Said| matches!(s, Said::NoAngle { .. });
            let assumable = (seen.iter())
                .filter(|(_, _, s)| plain(s))
                .find_map(|(l, _, s)| s.tool(n, *l, &self.o.assumed));
            if seen.iter().any(|(_, _, s)| plain(s)) {
                let other = named.remove(&n).unwrap_or_default();
                seen.extend(other.into_iter().map(|(l, t)| (l, t, Said::Unread)));
                seen.sort_by_key(|(l, _, _)| *l);
            }
            let Some(&(line, _, first)) = seen.first() else {
                continue;
            };
            let mut findings = Vec::new();
            let tapping = assumable.and_then(|t| Some((t.assumed?, self.tapping.get(&n)?)));
            if let Some((kind, (l, g))) = tapping {
                findings.push((
                    "assumed-angle-tapping",
                    format!(
                        "T{n} is used in a tapping cycle ({g}, line {l}), and its comments name a {kind} without an angle: no angle is assumed for a tool that taps."
                    ),
                ));
            }
            if seen.iter().any(|(_, _, s)| !s.agrees(&first)) {
                let mut texts = BTreeSet::new();
                let quoted: Vec<String> = (seen.iter())
                    .filter(|(_, text, _)| texts.insert(&**text))
                    .map(|(l, text, _)| format!("line {l} `{}`", quote(text)))
                    .collect();
                findings.push((
                    "tool-comments-disagree",
                    format!(
                        "T{n}: the program's comments do not all say the same tool (kind, diameter and angle): {}. None is used.",
                        quoted.join(", ")
                    ),
                ));
            }
            if !findings.is_empty() {
                let in_cycle = self.cycled.contains(&n);
                let refused = Refused { findings, in_cycle };
                self.out.refused_tools.insert(n, refused);
            } else if let Some(t) = first.tool(n, line, &self.o.assumed) {
                self.out.comment_tools.insert(n, t);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{Named, QUOTE_CHARS, ToolComments, note_comment, quote};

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
        let (mut said, mut named): (ToolComments, Named) = (BTreeMap::new(), BTreeMap::new());
        note_comment(&mut said, &mut named, 7, &comment, 1.0);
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
