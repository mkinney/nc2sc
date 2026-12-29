//! The steep feed plunges of a run (#208). A program can have hundreds that only start a cut and one
//! that breaks the tool, so a short list has the deepest ones, not the first, and each tool has a
//! line of its own. Provenance: our own checks.

use std::collections::BTreeMap;

use crate::catalog::tr;
use crate::found::{Findings, KEPT, MOST};
use crate::issue::{Issue, Severity};

pub(crate) const RULE: &str = "feed-plunge";

/// The plunges of one tool.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolPlunges {
    pub tool: u32,
    pub count: usize,
    /// The most metal that one of them goes through (mm), and its line: of equal ones, the first.
    pub deepest_mm: f64,
    pub line: usize,
    what: String,
}

impl ToolPlunges {
    /// Adds `tail` to the text, as `Findings::mark` does.
    pub(crate) fn mark(&mut self, tail: &str) {
        self.what += tail;
    }

    /// One finding for all of them.
    pub fn issue(&self) -> Issue {
        let text = match self.count {
            1 => one(&self.what),
            n => tr!(
                "plunges.of_tool",
                count = n,
                tool = self.tool,
                line = self.line,
                what = self.what
            ),
        };
        Issue {
            line: self.line,
            severity: Severity::Warning,
            rule: RULE,
            text,
        }
    }
}

fn one(what: &str) -> String {
    tr!("sim.feed_plunge_steeper_degrees", what = what)
}

/// Plunges are as deep as each other when they look so in a text: to 0.001 mm.
pub(crate) fn microns(depth: f64) -> i64 {
    (depth * 1000.0).round() as i64
}

/// The plunges while the run goes on.
#[derive(Debug, Default)]
pub(crate) struct Plunges {
    /// The depth, the line and the text of each one that is kept.
    list: Vec<(f64, usize, String)>,
    not_kept: usize,
    tools: BTreeMap<u32, ToolPlunges>,
}

impl Plunges {
    /// A plunge of `tool` through `depth` mm of metal; `what` says what it does.
    pub fn add(&mut self, tool: u32, line: usize, depth: f64, what: String) {
        let of = self.tools.entry(tool).or_insert_with(|| ToolPlunges {
            tool,
            count: 0,
            deepest_mm: depth,
            line,
            what: what.clone(),
        });
        of.count += 1;
        if (microns(depth), of.line) > (microns(of.deepest_mm), line) {
            (of.deepest_mm, of.line, of.what) = (depth, line, what.clone());
        }
        self.list.push((depth, line, what));
        if self.list.len() > MOST {
            let deepest = |p: &(f64, usize, String)| (-microns(p.0), p.1);
            self.list.sort_by_key(deepest);
            self.not_kept += self.list.len() - KEPT;
            self.list.truncate(KEPT);
        }
    }

    /// The findings, and the tools by number.
    pub fn finish(self) -> (Findings, Vec<ToolPlunges>) {
        let mut found = Findings::default();
        for (depth, line, what) in self.list {
            found.add_deep(RULE, Severity::Warning, line, one(&what), depth);
        }
        found.not_listed(RULE, Severity::Warning, self.not_kept);
        (found, self.tools.into_values().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_deepest_plunges_are_kept_and_each_tool_has_its_own() {
        let mut p = Plunges::default();
        for line in 1..=5000 {
            let depth = if line % 1000 == 999 { 5.0 } else { 0.1 };
            p.add(1 + (line % 2) as u32, line, depth, format!("cut {line}"));
        }
        p.add(3, 6000, 4.0, "cut 6000".into());
        let (mut found, tools) = p.finish();
        found.sort();
        assert_eq!(found.count(Severity::Warning), 5001);
        assert_eq!(found.count_of(RULE), 5001);
        assert!(found.len() <= MOST);
        let lines = |most: usize| -> Vec<usize> {
            let (first, more) = found.first(most);
            assert_eq!(more, [(RULE, 5001)]);
            first.iter().map(|i| i.line).collect()
        };
        assert_eq!(lines(5), [999, 1999, 2999, 3999, 4999]);
        // Then the next deepest, and of equal ones the first; the list stays by line.
        assert_eq!(lines(8), [1, 2, 999, 1999, 2999, 3999, 4999, 6000]);
        let all: Vec<_> = (tools.iter())
            .map(|t| (t.tool, t.count, t.deepest_mm, t.line))
            .collect();
        assert_eq!(
            all,
            [(1, 2500, 0.1, 2), (2, 2500, 5.0, 999), (3, 1, 4.0, 6000)]
        );
        assert!(tools[1].issue().text.contains("2500"));
        assert_eq!(tools[2].issue().text, one("cut 6000"));
    }
}
