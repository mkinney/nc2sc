//! Where the jumps of a program go: the blocks that its GOTOs name, and its DO and END pairs (#202).
//! Read once, before the first jump, so that a jump needs no search through the text.
//! Provenance: the claims of CamCraftLabs `fanuc-macro-b` (B-63944EN/02 p.456-462) and the ncfacts
//! claims of Haas (96-8210 p.337, p.341), in our own words; our own code.

use std::collections::HashMap;

use nc_lint::token::Block;

use crate::calls::{Cursor, each, label, read};
use crate::catalog::{t, tr};
use crate::dialect::Dialect;
use crate::flow::{Statement, hides_loop, statement};
use crate::macro_text::{after_comments, after_number};

/// Most GOTO lines, and most loops, that one program may have. A bound of the simulation (it keeps
/// the place of each), not a limit of a control.
const MAX_PLACES: usize = 10_000;

/// A DO and its END.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Loop {
    /// The line of the DO.
    pub start: Cursor,
    id: u32,
    /// The line of the END.
    pub end_line: usize,
    /// The line after the END.
    pub after: Cursor,
    /// The loop that it is in.
    outer: Option<usize>,
}

/// A block that a GOTO names.
#[derive(Debug, Default)]
struct Place {
    /// The first line with the number, and the loop that it is in.
    found: Option<(Cursor, Option<usize>)>,
    /// Lines with the number.
    count: usize,
    /// The number is not the first word of its line.
    odd: bool,
}

/// The jumps of a program. A program is known by the line of its `O` number, 0 when it has none:
/// two programs in one file may use the same block number.
#[derive(Debug, Default)]
pub(crate) struct FlowIndex {
    places: HashMap<(u64, usize), Place>,
    loops: Vec<Loop>,
    /// The loop of each DO line and of each END line.
    of_line: HashMap<usize, usize>,
    /// The loop that each GOTO line is in.
    sources: HashMap<usize, Option<usize>>,
}

impl FlowIndex {
    pub fn build(text: &str, d: &Dialect) -> Result<FlowIndex, String> {
        let mut index = FlowIndex::default();
        let mut open: Vec<usize> = Vec::new();
        let (mut scope, mut started, mut fault) = (0, false, None);
        each(text, d, |b, at| {
            if label(b).is_some() {
                scope = at.line;
                fault = index.not_closed(&open);
            } else if started && may_start_program(b) {
                fault = Some(tr!("flow_index.other_program", line = at.line));
            }
            started |= b.is_macro || !b.words.is_empty();
            if hides_loop(b, d) {
                fault = fault
                    .take()
                    .or_else(|| Some(tr!("flow_index.loop_not_read", line = at.line)));
            }
            if fault.is_none()
                && let Some(Ok(found)) = statement(b, d)
            {
                let after = read(text, at, d).map_or(at, |r| r.1);
                fault = index.add(found, at, after, scope, &mut open).err();
            }
            fault.is_none()
        });
        if let Some(fault) = fault.or_else(|| index.not_closed(&open)) {
            return Err(fault);
        }
        index.find_places(text, d);
        Ok(index)
    }

    /// The error of a DO with no END in its program.
    fn not_closed(&self, open: &[usize]) -> Option<String> {
        let first = self.loops.get(*open.first()?)?;
        Some(tr!(
            "flow_index.no_end",
            id = first.id,
            line = first.start.line
        ))
    }

    fn add(
        &mut self,
        found: Statement,
        at: Cursor,
        after: Cursor,
        scope: usize,
        open: &mut Vec<usize>,
    ) -> Result<(), String> {
        let outer = open.last().copied();
        match found {
            Statement::Goto(n) | Statement::IfGoto(_, n) => {
                self.places.entry((n, scope)).or_default();
                self.sources.insert(at.line, outer);
            }
            Statement::Do(_, id) => {
                if open.iter().any(|o| self.loops[*o].id == id) {
                    return Err(tr!("flow_index.same_number", id = id, line = at.line));
                }
                open.push(self.loops.len());
                self.of_line.insert(at.line, self.loops.len());
                self.loops.push(Loop {
                    start: at,
                    id,
                    end_line: at.line,
                    after,
                    outer,
                });
            }
            Statement::End(id) => {
                let last = outer.filter(|o| self.loops[*o].id == id);
                let Some(i) = last else {
                    return Err(tr!("flow_index.no_do", id = id, line = at.line));
                };
                open.pop();
                (self.loops[i].end_line, self.loops[i].after) = (at.line, after);
                self.of_line.insert(at.line, i);
            }
            Statement::IfThen(..) => {}
        }
        if self.sources.len().max(self.loops.len()) > MAX_PLACES {
            return Err(tr!("flow_index.too_many", most = MAX_PLACES));
        }
        Ok(())
    }

    /// The second time through the text: the lines with the numbers that the GOTOs name.
    fn find_places(&mut self, text: &str, d: &Dialect) {
        let (mut scope, mut inside) = (0, None);
        each(text, d, |b, at| {
            if label(b).is_some() {
                scope = at.line;
            }
            for (n, first) in numbers(b) {
                if let Some(place) = self.places.get_mut(&(n, scope)) {
                    place.count += 1;
                    place.odd |= !first;
                    place.found.get_or_insert((at, inside));
                }
            }
            // The DO line itself is outside of its loop, and the END line is in it.
            if let Some(i) = self.of_line.get(&at.line) {
                let l = &self.loops[*i];
                let starts = l.start.line == at.line;
                inside = if starts { Some(*i) } else { l.outer };
            }
            true
        });
    }

    /// The lines that a GOTO names.
    pub fn targets(&self) -> impl Iterator<Item = usize> + '_ {
        let found = self.places.values().filter_map(|p| p.found);
        found.map(|f| f.0.line)
    }

    /// The loop that starts or ends on this line.
    pub fn loop_at(&self, line: usize) -> Option<Loop> {
        self.of_line.get(&line).map(|i| self.loops[*i])
    }

    /// Where the GOTO on `line` goes, in the program with its `O` number on line `scope`.
    pub fn target(&self, n: u64, line: usize, scope: usize) -> Result<Cursor, String> {
        let place = self.places.get(&(n, scope));
        let Some((place, (at, inside))) = place.and_then(|p| Some((p, p.found?))) else {
            return Err(tr!("flow_index.no_block", n = n));
        };
        if place.count > 1 {
            return Err(tr!("flow_index.twice", n = n, count = place.count));
        }
        if place.odd {
            return Err(tr!("flow_index.not_first", n = n, line = at.line));
        }
        // A jump may leave a loop, and not enter one.
        let mut from = self.sources.get(&line).copied().flatten();
        while inside.is_some() && from != inside {
            let Some(i) = from else {
                return Err(t("flow_index.into_a_loop").into());
            };
            from = self.loops[i].outer;
        }
        Ok(at)
    }
}

/// The line may start another program, in a form that `label` does not read: `O2 IF [..] GOTO 5`,
/// `O2.`, `:2`, `<NAME>`. A GOTO must not go there, and no page at hand says how each is read.
fn may_start_program(b: &Block) -> bool {
    let mut text = b.text.trim_start();
    loop {
        let after = after_number(after_comments(text.trim_start_matches(['/', ' ', '\t'])));
        if after.len() == text.len() {
            break;
        }
        text = after;
    }
    text.starts_with(['O', 'o', ':', '<']) || (!b.is_macro && b.has('O'))
}

/// The N numbers of a line, and whether each is the first word, with no `/` or comment before it.
fn numbers(b: &Block) -> impl Iterator<Item = (u64, bool)> + '_ {
    let starts = b.text.trim_start().starts_with(['N', 'n']);
    let words = b.words.iter().enumerate();
    words
        .filter(|(_, w)| w.letter == 'N')
        .filter_map(move |(i, w)| {
            let v = w.value.filter(|v| *v >= 0.0 && v.fract() == 0.0)?;
            Some((v as u64, i == 0 && starts && !w.has_decimal))
        })
}
