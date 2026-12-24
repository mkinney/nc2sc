//! One block of a wire EDM program: its codes, its words, and what they do in which order.
//! Provenance: ncfacts claims (`data/ncfacts/sodick-edm.jsonl`), in our own words; the block format
//! is RS-274 (NIST RS274NGC v3, public).

use gcode_sim::catalog::{t, tr};
use gcode_sim::issue::Severity;
use nc_lint::token::{Block, Code, Word};

use super::super::codes::{Act, group, work_offset};
use super::Reader;

impl Reader<'_> {
    /// The wire leans: said once, since every later move would say it again.
    fn leans(&mut self, line: usize, what: &str) {
        if self.said.insert("taper".into()) {
            let text = tr!("sheet.wire.read.block.wire_leans", what = what);
            self.error(line, "taper", text);
        }
    }

    /// Reads one block; true at the end of the program.
    pub(super) fn block(&mut self, b: &Block) -> bool {
        if b.is_percent {
            return false;
        }
        for (_, raw) in &b.format_issues {
            let raw: String = raw.chars().take(40).collect();
            self.error(b.line, "bad-word", tr!("sheet.read.cannot_read", raw = raw));
        }
        if b.is_macro {
            self.error(
                b.line,
                "not-interpreted",
                t("sheet.wire.read.block.not_words"),
            );
            self.lost();
            return false;
        }
        let code = |l: char| matches!(l, 'G' | 'M' | 'T');
        let twice =
            b.words.iter().enumerate().find(|(i, w)| {
                !code(w.letter) && b.words[..*i].iter().any(|v| v.letter == w.letter)
            });
        if let Some((_, w)) = twice {
            let text = tr!("sheet.read.two_words_block", letter = w.letter);
            self.error(b.line, "bad-word", text);
        }
        let part = b
            .words
            .iter()
            .find(|w| code(w.letter) && w.value.is_some_and(|v| v.fract() != 0.0));
        if let Some(w) = part {
            let raw: String = w.raw.chars().take(40).collect();
            let text = tr!("sheet.read.not_code_known_block", raw = raw);
            self.error(b.line, "not-interpreted", text);
            self.lost();
            return false;
        }
        let Some(acts) = self.acts(b) else {
            self.lost();
            return false;
        };
        self.run(b, &acts)
    }

    /// What the codes of a block do; `None` when the block cannot be read.
    fn acts(&mut self, b: &Block) -> Option<Vec<(Code, Act)>> {
        let mut acts: Vec<(Code, Act)> = Vec::new();
        let codes: Vec<Code> = ['G', 'M', 'T'].iter().flat_map(|l| b.codes(*l)).collect();
        let mut whole = true;
        for c in codes {
            let name = format!("{}{:02}", c.0, c.1 / 10);
            let act = match self.w.act(c) {
                Some(a) => a,
                None if work_offset(c) => {
                    let first = self.out.offsets.is_empty();
                    if first && (self.moved() || self.pos.iter().any(Option::is_some)) {
                        // What came before it is in the system that was on at the control.
                        let text = tr!("sheet.wire.read.block.offset_comes_late", code = name);
                        self.error(b.line, "work-offsets", text);
                    }
                    if self.out.offsets.insert(name) && self.out.offsets.len() == 2 {
                        let text = t("sheet.read.second_work_offset_where");
                        self.error(b.line, "work-offsets", text);
                    }
                    continue;
                }
                None if self.w.nothing_elsewhere(c) => {
                    let text = tr!("sheet.wire.read.block.other_control", code = name);
                    self.once(b.line, Severity::Warning, "other-control", text);
                    continue;
                }
                None => {
                    let unit = matches!(c, ('G', 200 | 210));
                    let text = if unit {
                        tr!("sheet.wire.read.block.unit_is_a_setting", code = name)
                    } else {
                        tr!("sheet.wire.read.block.code_not_read", code = name)
                    };
                    self.error(b.line, "not-interpreted", text);
                    // A G code can give the axis words another meaning.
                    whole &= c.0 != 'G' || unit;
                    continue;
                }
            };
            let same = |o: &&(Code, Act)| group(act) != 0 && group(o.1) == group(act);
            if let Some((o, _)) = acts.iter().find(same) {
                let first = format!("{}{:02}", o.0, o.1 / 10);
                let both = tr!(
                    "sheet.read.groups.both_in_one_block",
                    first = first,
                    second = name
                );
                let text = tr!("sheet.wire.read.block.one_group", both = both);
                self.error(b.line, "modal-group", text);
                whole = false;
            }
            acts.push((c, act));
        }
        whole.then_some(acts)
    }

    fn run(&mut self, b: &Block, acts: &[(Code, Act)]) -> bool {
        let has = |f: fn(&Act) -> bool| acts.iter().any(|(_, a)| f(a));
        let axes = b.has('X') || b.has('Y');
        let dwell = has(|a| *a == Act::Dwell);
        let places = has(|a| *a == Act::SetPosition);
        if has(|a| matches!(a, Act::Thread | Act::CutWire)) && axes {
            self.error(
                b.line,
                "order-not-known",
                t("sheet.wire.read.block.wire_beside_move"),
            );
            self.lost();
            return false;
        }
        // Units and G90 or G91 first: the other words of the block are in them.
        for (c, a) in acts {
            match *a {
                Act::Units(u) => {
                    if self.o.units.is_some_and(|o| o != u) {
                        self.error(
                            b.line,
                            "no-units",
                            t("sheet.wire.read.block.unit_not_the_option"),
                        );
                    }
                    self.out.units = Some(u);
                }
                Act::Absolute(on) => self.absolute = Some(on),
                Act::Motion => self.motion = Some(c.1 / 10),
                _ => {}
            }
        }
        if let Some(c) = self.word(b, 'C') {
            let c = (c.fract() == 0.0 && (0.0..1e6).contains(&c)).then_some(c as u32);
            if c.is_none() {
                self.error(
                    b.line,
                    "bad-word",
                    t("sheet.wire.read.block.condition_number"),
                );
            } else if c != self.condition {
                self.off(b.line);
                self.condition = c;
            }
        }
        for (c, a) in acts {
            match *a {
                Act::Offset(side) => self.offset(b, side),
                Act::OffsetOff => self.offset_off(b),
                Act::FourAxis => self.leans(b.line, &format!("G{}", c.1 / 10)),
                Act::Lean if self.word(b, 'A') != Some(0.0) => {
                    self.leans(b.line, &format!("G{}", c.1 / 10));
                }
                _ => {}
            }
        }
        self.unread(b, acts, dwell, places);
        self.points(b, dwell);
        for l in ['U', 'V'] {
            if b.word(l).is_some_and(|w| w.value != Some(0.0)) {
                self.leans(b.line, &l.to_string());
            }
        }
        if places {
            self.place(b);
        } else if !dwell && (axes || b.has('I') || b.has('J')) {
            self.moves(b);
        }
        let mut done = false;
        for (_, a) in acts {
            match a {
                Act::Thread | Act::CutWire => {
                    self.new_chain(b.line);
                    self.wire = Some(*a == Act::Thread);
                    self.by_machine();
                    self.threads += 1;
                    self.fresh = true;
                    self.start = self.here();
                }
                Act::Stop => self.stop(b.line, true),
                Act::OptionalStop if self.m01_stops != Some(false) => {
                    self.stop(b.line, self.m01_stops.is_some());
                }
                Act::End => done = true,
                _ => {}
            }
        }
        if done {
            self.off(b.line);
        }
        done
    }

    /// A length with no decimal point. The Mark 25 takes it, and `Z35000` is 3.5 in its smallest
    /// unit (facts `decimal-point`, p.65, and `Z`, p.59); no fact gives the rule of the LN2W. Whole
    /// units are taken here, so the path may not be the one of the machine: an error.
    fn points(&mut self, b: &Block, dwell: bool) {
        let bare = |w: &&Word| {
            matches!(w.letter, 'X' | 'Y' | 'I' | 'J')
                && !w.has_decimal
                && w.value.is_some_and(|v| v != 0.0)
        };
        let bad: Vec<&str> = b
            .words
            .iter()
            .filter(bare)
            .map(|w| w.raw.as_str())
            .collect();
        if !dwell && !bad.is_empty() {
            let words: String = bad.join(" ").chars().take(40).collect();
            let text = tr!("sheet.wire.read.block.no_decimal_point", words = words);
            self.error(b.line, "no-decimal-point", text);
        }
    }

    /// Each word that no code of the block takes is an error.
    fn unread(&mut self, b: &Block, acts: &[(Code, Act)], dwell: bool, places: bool) {
        let arc = self.motion.is_some_and(|m| m >= 2) && !dwell && !places;
        let has = |f: fn(&Act) -> bool| acts.iter().any(|(_, a)| f(a));
        for w in &b.words {
            let read = match w.letter {
                'G' | 'M' | 'T' | 'N' | 'O' | 'X' | 'C' => true,
                // A dwell takes the time in X and no word of another axis.
                'Y' | 'U' | 'V' | 'Z' => !dwell,
                'I' | 'J' => arc,
                'H' => has(|a| matches!(a, Act::Offset(_))),
                'A' => has(|a| *a == Act::Lean),
                _ => false,
            };
            if !read {
                let text = if w.letter == 'R' {
                    t("sheet.wire.read.block.corner_rounding").to_string()
                } else {
                    tr!(
                        "sheet.read.words.word_not_interpreted_block",
                        letter = w.letter
                    )
                };
                self.error(b.line, "not-interpreted", text);
            }
        }
    }
}
