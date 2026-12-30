//! The findings of a run in bounded memory: every one is counted, and of each rule the first ones by
//! severity and line are kept, which are the ones that the report lists.
//! Provenance: our own code.

use std::collections::BTreeMap;
use std::ops::Deref;

use crate::catalog::tr;
use crate::issue::{Issue, Severity};
use crate::plunges::{ToolPlunges, microns};
use crate::shown::shown;

/// Of a rule with more findings than this, only the first [`KEPT`] are kept.
pub(crate) const MOST: usize = 2000;
/// At least as many as any report lists of one rule ([`crate::LIST_MAX`]).
pub(crate) const KEPT: usize = 1000;
const _: () = assert!(KEPT >= crate::LIST_MAX && KEPT < MOST);

/// After this many errors of the interpreter, or different messages that are said once, the program
/// is not read further. It fails by then, whatever the rest is, so no good program is refused.
pub const MAX_ERRORS: usize = 1_000_000;

/// The errors that say that the run ended before the program did. A short list shows them first.
pub const STOPS: &[&str] = &[
    "too-large",
    "too-many-moves",
    "too-many-findings",
    "too-much-work",
];

/// A list of findings, in the order in which they were found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Findings {
    list: Vec<Issue>,
    /// How many of each rule are in `list`.
    held: BTreeMap<&'static str, usize>,
    /// How many of each rule and severity were counted and not kept.
    dropped: BTreeMap<(&'static str, Severity), usize>,
    errors: usize,
    /// How deep the findings are that a short list takes by depth, by line and text (mm).
    depths: BTreeMap<(usize, String), f64>,
}

impl Findings {
    pub fn push(&mut self, mut issue: Issue) {
        // A message quotes the program: nothing of it may act on the screen of the reader.
        if issue.text.contains(crate::shown::hides) {
            issue.text = shown(&issue.text);
        }
        self.errors += usize::from(issue.severity == Severity::Error);
        let rule = issue.rule;
        self.list.push(issue);
        let held = self.held.entry(rule).or_insert(0);
        *held += 1;
        if *held > MOST {
            *held = KEPT;
            self.thin(rule);
        }
    }

    /// [`Findings::push`], from its parts.
    pub(crate) fn add(
        &mut self,
        rule: &'static str,
        severity: Severity,
        line: usize,
        text: String,
    ) {
        self.push(Issue {
            line,
            severity,
            rule,
            text,
        });
    }

    /// [`Findings::add`] of a finding that a short list takes by its depth and not by its line.
    pub(crate) fn add_deep(
        &mut self,
        rule: &'static str,
        severity: Severity,
        line: usize,
        text: String,
        depth: f64,
    ) {
        self.depths.insert((line, text.clone()), depth);
        self.add(rule, severity, line, text);
    }

    /// `n` more of a rule were found, and are not kept.
    pub(crate) fn not_listed(&mut self, rule: &'static str, severity: Severity, n: usize) {
        if n > 0 {
            *self.dropped.entry((rule, severity)).or_insert(0) += n;
        }
    }

    /// Keeps the first [`KEPT`] findings of `rule` by severity and line; of equal ones, the first found.
    fn thin(&mut self, rule: &'static str) {
        let of_rule = self.list.iter().enumerate().filter(|(_, i)| i.rule == rule);
        let mut order: Vec<_> = of_rule.map(|(k, i)| (i.severity, i.line, k)).collect();
        order.sort_unstable();
        let mut gone = vec![false; self.list.len()];
        for (severity, _, k) in order.drain(KEPT..) {
            gone[k] = true;
            *self.dropped.entry((rule, severity)).or_insert(0) += 1;
        }
        let mut gone = gone.into_iter();
        self.list.retain(|_| gone.next() != Some(true));
    }

    /// Adds what another part of the run found, after these.
    pub fn append(&mut self, other: Findings) {
        for (key, n) in other.dropped {
            *self.dropped.entry(key).or_insert(0) += n;
            self.errors += if key.1 == Severity::Error { n } else { 0 };
        }
        self.depths.extend(other.depths);
        self.extend(other.list);
    }

    /// Adds `tail` to the text of each finding.
    pub(crate) fn mark(&mut self, tail: &str) {
        self.list.iter_mut().for_each(|i| i.text += tail);
        let depths = std::mem::take(&mut self.depths).into_iter();
        self.depths = depths.map(|((l, t), d)| ((l, t + tail), d)).collect();
    }

    /// Every finding of a severity, also those that are not kept.
    pub fn count(&self, severity: Severity) -> usize {
        let listed = self.list.iter().filter(|i| i.severity == severity).count();
        let dropped = self.dropped.iter().filter(|(k, _)| k.1 == severity);
        listed + dropped.map(|(_, n)| n).sum::<usize>()
    }

    /// Every finding of a rule, also those that are not kept.
    pub fn count_of(&self, rule: &str) -> usize {
        let dropped = self.dropped.iter().filter(|(k, _)| k.0 == rule);
        self.held.get(rule).unwrap_or(&0) + dropped.map(|(_, n)| n).sum::<usize>()
    }

    /// How many of a rule were counted and are not kept.
    pub fn not_kept(&self, rule: &str) -> usize {
        self.count_of(rule) - self.held.get(rule).unwrap_or(&0)
    }

    pub(crate) fn errors(&self) -> usize {
        self.errors
    }

    /// By severity, then line; of equal ones, the first found first.
    pub fn sort(&mut self) {
        self.list.sort_by_key(|i| (i.severity, i.line));
    }

    /// A short list has the deepest findings of this rule, not the first ones.
    pub fn is_by_depth(&self, rule: &str) -> bool {
        let mut own = self.list.iter().filter(|i| i.rule == rule);
        own.any(|i| self.depth(i).is_some())
    }

    fn depth(&self, i: &Issue) -> Option<f64> {
        if self.depths.is_empty() {
            return None;
        }
        self.depths.get(&(i.line, i.text.clone())).copied()
    }

    /// The first `most` of each rule, or the deepest where a finding has a depth, and the rules of
    /// which there are more, with their full count.
    pub fn first(&self, most: usize) -> (Vec<&Issue>, Vec<(&'static str, usize)>) {
        let mut seen: BTreeMap<&'static str, usize> = BTreeMap::new();
        let mut out = Vec::new();
        let mut deep = Vec::new();
        for (k, i) in self.list.iter().enumerate() {
            let n = seen.entry(i.rule).or_insert(0);
            *n += 1;
            if let Some(depth) = self.depth(i) {
                deep.push((-microns(depth), i.line, k));
            } else if *n <= most {
                out.push(k);
            }
        }
        deep.sort_unstable();
        out.extend(deep.into_iter().take(most).map(|d| d.2));
        out.sort_unstable();
        let out = out.into_iter().map(|k| &self.list[k]).collect();
        let full = seen.into_keys().map(|rule| (rule, self.count_of(rule)));
        (out, full.filter(|(_, n)| *n > most).collect())
    }
}

/// The list of a report: at most [`crate::LIST_MAX`] of each rule, with a note of the full count where
/// there are more. Of the plunges it then has a note for each tool too.
pub(crate) fn listed(issues: &Findings, plunges: &[ToolPlunges]) -> Vec<Issue> {
    let max = crate::LIST_MAX;
    let (first, more) = issues.first(max);
    let mut out: Vec<Issue> = first.into_iter().cloned().collect();
    for (rule, n) in more {
        let deepest = issues.is_by_depth(rule);
        let text = if deepest {
            tr!("found.deepest_listed", count = n, list_max = max)
        } else {
            tr!("found.first_listed", count = n, list_max = max)
        };
        let note = |text: String| Issue {
            line: 0,
            severity: Severity::Note,
            rule,
            text,
        };
        out.push(note(text));
        if deepest {
            let tools = plunges.iter().take(max);
            out.extend(tools.map(|t| note(t.issue().text)));
        }
    }
    out
}

/// The findings that are kept.
impl Deref for Findings {
    type Target = [Issue];

    fn deref(&self) -> &[Issue] {
        &self.list
    }
}

impl Extend<Issue> for Findings {
    fn extend<T: IntoIterator<Item = Issue>>(&mut self, issues: T) {
        issues.into_iter().for_each(|i| self.push(i));
    }
}

impl From<Vec<Issue>> for Findings {
    fn from(issues: Vec<Issue>) -> Findings {
        let mut all = Findings::default();
        all.extend(issues);
        all
    }
}

impl IntoIterator for Findings {
    type Item = Issue;
    type IntoIter = std::vec::IntoIter<Issue>;

    fn into_iter(self) -> Self::IntoIter {
        self.list.into_iter()
    }
}

impl crate::interp::Interp<'_> {
    /// Ends the reading of a program that has more findings than [`MAX_ERRORS`]: each is one run of
    /// one line, so a subprogram that is called often can make any number of them.
    pub(crate) fn stop_after(&mut self, line: usize, max: usize) {
        if !self.full && (self.out.issues.errors() >= max || self.said.len() >= max) {
            self.full = true;
            let text = tr!("found.too_many", line = line, max = max);
            self.out.issues.push(Issue {
                line,
                severity: Severity::Error,
                rule: "too-many-findings",
                text,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn issue(line: usize, severity: Severity, rule: &'static str) -> Issue {
        Issue {
            line,
            severity,
            rule,
            text: format!("{rule} {line}"),
        }
    }

    /// What a list with no bound gives: sorted, and the first `most` of each rule.
    fn plain(mut all: Vec<Issue>, most: usize) -> Vec<Issue> {
        all.sort_by_key(|i| (i.severity, i.line));
        let mut seen = BTreeMap::new();
        all.retain(|i| {
            let n = seen.entry(i.rule).or_insert(0);
            *n += 1;
            *n <= most
        });
        all
    }

    #[test]
    fn a_long_list_shows_and_counts_what_an_unbounded_one_does() {
        // Lines go up and down, as in subprograms, and one rule has two severities.
        let made = |n: usize| -> Vec<Issue> {
            let of = |k: usize| match k % 5 {
                0 => issue(k * 7919 % 1009, Severity::Warning, "a"),
                1 | 2 => issue(k * 104_729 % 977, Severity::Error, "a"),
                3 => issue(k, Severity::Note, "b"),
                _ => issue(k, Severity::Warning, "c"),
            };
            (0..n).map(of).collect()
        };
        for n in [10, 3000, 60_000] {
            let all = made(n);
            let (left, right) = all.split_at(n / 3);
            let mut f = Findings::from(left.to_vec());
            f.append(Findings::from(right.to_vec()));
            f.sort();
            assert!(f.len() <= 3 * MOST, "{}", f.len());
            for s in [Severity::Error, Severity::Warning, Severity::Note] {
                assert_eq!(f.count(s), all.iter().filter(|i| i.severity == s).count());
            }
            assert_eq!(f.errors(), f.count(Severity::Error));
            let (first, more) = f.first(50);
            let first: Vec<Issue> = first.into_iter().cloned().collect();
            assert_eq!(first, plain(all.clone(), 50));
            for (rule, n) in more {
                assert_eq!(n, all.iter().filter(|i| i.rule == rule).count());
            }
        }
    }

    #[test]
    fn a_marked_list_still_gives_the_deepest_ones() {
        let mut f = Findings::default();
        for (line, depth) in [(1, 0.5), (2, 3.0), (3, 1.0), (4, 2.0)] {
            f.add_deep("a", Severity::Error, line, format!("cut {line}"), depth);
        }
        f.mark(" (in first.nc)");
        assert!(f.is_by_depth("a"));
        let mut all = Findings::default();
        all.append(f);
        let (first, more) = all.first(2);
        let texts: Vec<&str> = first.iter().map(|i| i.text.as_str()).collect();
        assert_eq!(texts, ["cut 2 (in first.nc)", "cut 4 (in first.nc)"]);
        assert_eq!(more, [("a", 4)]);
    }

    #[test]
    fn a_program_with_too_many_errors_is_not_read_further() {
        use crate::dialect::Dialect;
        use crate::interp::{Options, interpret};
        // 200 calls of 999 calls of four blocks with two errors each: 1.6 million errors.
        let text = "O1\nG21 G90\nM98 P2000002\nM30\nO2\nM98 P9990003\nM99\nO3\nX\nX\nX\nX\nM99\n";
        let p = interpret(
            text,
            &Dialect::by_name("fanuc").unwrap(),
            &Options::default(),
        );
        let errors = p.issues.count(Severity::Error);
        assert!((MAX_ERRORS..MAX_ERRORS + 10).contains(&errors), "{errors}");
        assert_eq!(p.issues.count_of("too-many-findings"), 1);
        assert!(p.issues.len() < 20_000, "{}", p.issues.len());
    }
}
