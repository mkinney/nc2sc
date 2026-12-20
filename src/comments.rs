//! Tools from the program's own comments. A header often names the tools before G20/G21, so a
//! comment waits until the unit of the program is known. Provenance: our own code.

use std::collections::BTreeSet;

use nc_lint::token::Block;

use crate::dialect;
use crate::interp::{Interp, fmt_code};
use crate::issue::{Severity, Units};
use crate::tools;
use crate::words::has_axis;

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
        let text = comment.trim().to_string();
        if let Some((n, said)) = tools::read_comment(comment, u.scale()) {
            self.tool_comments
                .entry(n)
                .or_default()
                .push((line, text, said));
        } else if let Some(n) = named_tool(comment) {
            self.named.entry(n).or_default().push((line, text));
        }
    }

    /// A tapping code of the control that gcode-sim does not run (G33.1, G174, G184, G155, G164):
    /// an error, as any code that is not interpreted. Unless the facts make it one block only
    /// ([`dialect::one_block_tapping`]), it becomes the motion in force, as a canned cycle does, so
    /// the moves under it are not run as the motion before it, and [`Self::note_tapping`] sees them.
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

    /// Notes the tool of a block that taps, by one test for every code of
    /// [`dialect::tapping_codes`]: the codes of the block, and the interpreter's own motion in force
    /// when the block moves, after this block's codes have set it (a cycle kept from an earlier
    /// block, through a tool change too).
    pub(crate) fn note_tapping(&mut self, b: &Block, gs: &[i64]) {
        let codes = dialect::tapping_codes(self.d.control);
        let modal = self.st.motion.filter(|_| has_axis(b));
        let code = gs.iter().copied().chain(modal).find(|g| codes.contains(g));
        if let (Some(t), Some(g)) = (self.st.tool, code) {
            let first = (b.line, format!("G{}", fmt_code(g)));
            self.tapping.entry(t).or_insert(first);
        }
    }

    /// Gives each tool its shape from its comments, by one rule (#54): every tool comment of that
    /// number must say the same tool (the same kind, diameter and angle, see
    /// [`tools::Said::agrees`]). Then the tool is what they say, and an angle is assumed only when they
    /// all are the same plain drill ([`crate::plain_drill`]) and the tool does not tap. Any other
    /// comment that names the tool ([`named_tool`]) cannot be read, so it disagrees with a plain
    /// drill and nothing is assumed. Else the tool has no shape from its comments, and the run says
    /// why.
    pub(crate) fn settle_comment_tools(&mut self) {
        let mut named = std::mem::take(&mut self.named);
        for (n, mut seen) in std::mem::take(&mut self.tool_comments) {
            if let Some((_, _, tools::Said::NoAngle { .. })) = seen.first() {
                let other = named.remove(&n).unwrap_or_default();
                seen.extend(other.into_iter().map(|(l, t)| (l, t, tools::Said::Unread)));
                seen.sort_by_key(|(l, _, _)| *l);
            }
            let Some(&(line, _, first)) = seen.first() else {
                continue;
            };
            if seen.iter().any(|(_, _, s)| !s.agrees(&first)) {
                let mut texts = BTreeSet::new();
                let named: Vec<String> = (seen.iter())
                    .filter(|(_, text, _)| texts.insert(text.as_str()))
                    .map(|(l, text, _)| format!("line {l} `{text}`"))
                    .collect();
                let why = format!(
                    "T{n}: the program's comments do not all say the same tool (kind, diameter and angle): {}. None is used.",
                    named.join(", ")
                );
                self.out
                    .refused_tools
                    .insert(n, ("tool-comments-disagree", why));
                continue;
            }
            let Some(t) = first.tool(n, line, &self.o.assumed) else {
                continue;
            };
            if let (Some(kind), Some((l, g))) = (t.assumed, self.tapping.get(&n)) {
                let why = format!(
                    "T{n} is used in a tapping cycle ({g}, line {l}), and its comments name a {kind} without an angle: no angle is assumed for a tool that taps."
                );
                self.out
                    .refused_tools
                    .insert(n, ("assumed-angle-tapping", why));
                continue;
            }
            self.out.comment_tools.insert(n, t);
        }
    }
}

/// The tool number that a comment begins with, in any case and with any spacing or sign around
/// it: `( T8 ...)`, `(t08 ...)`, `(T 8 ...)`, `(TOOL 8 ...)`, `(T8: M6 tap)`. A number named later
/// (`(OPERATION: 13 Spot T231 - DRILL - G54)`, a post's operation header) is not. Used only to
/// refuse an assumed angle, so it may name more than a tool comment does.
pub(crate) fn named_tool(comment: &str) -> Option<u32> {
    let mut words = (comment.split(|c: char| !c.is_ascii_alphanumeric()))
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase);
    let first = words.next()?;
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let n = match first.strip_prefix('t') {
        Some(d) if digits(d) => d.to_string(),
        _ if first == "t" || first == "tool" => words.next().filter(|d| digits(d))?,
        _ => return None,
    };
    n.parse().ok()
}
