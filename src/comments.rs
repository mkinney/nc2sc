//! Tools from the program's own comments. A header often names the tools before G20/G21, so a
//! comment waits until the unit of the program is known. Provenance: our own code.

use std::collections::BTreeSet;

use nc_lint::token::Block;

use crate::interp::Interp;
use crate::issue::Units;
use crate::tools;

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
        if let Some((n, said)) = tools::read_comment(comment, u.scale()) {
            let seen = self.tool_comments.entry(n).or_default();
            seen.push((line, comment.trim().to_string(), said));
        }
    }

    /// Gives each tool its shape from its comments, by one rule (#54): every tool comment of that
    /// number must say the same tool (the same kind, diameter and angle). Then the tool is what
    /// they say, and an assumed angle is used only when they all name a drill or a spot drill with
    /// no angle (see [`tools::Said::NoAngle`]). When any two differ, the tool has no shape from
    /// its comments, and the run names the comments that differ.
    pub(crate) fn settle_comment_tools(&mut self) {
        for (n, seen) in std::mem::take(&mut self.tool_comments) {
            let Some((line, _, first)) = seen.first() else {
                continue;
            };
            if seen.iter().all(|(_, _, s)| s.same(first)) {
                if let Some(t) = first.tool(n, *line, &self.o.assumed) {
                    self.out.comment_tools.insert(n, t);
                }
                continue;
            }
            let mut texts = BTreeSet::new();
            let named: Vec<String> = (seen.iter())
                .filter(|(_, text, _)| texts.insert(text.as_str()))
                .map(|(l, text, _)| format!("line {l} `{text}`"))
                .collect();
            self.out.comment_conflicts.insert(n, named.join(", "));
        }
    }
}
