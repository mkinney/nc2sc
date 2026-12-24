//! Reads a wire EDM program in two axes: when the wire is threaded, its offset, and the passes. A
//! wire that leans (taper, four axes) is an error, and so is each word that is not known.
//! Provenance: ncfacts claims (`data/ncfacts/sodick-edm.jsonl`), in our own words; the block format
//! is RS-274 (NIST RS274NGC v3, public).

use std::collections::BTreeSet;

use gcode_sim::catalog::{t, tr};
use gcode_sim::dialect::RadiusRule;
use gcode_sim::issue::{Issue, Severity, Units};
use nc_lint::token::{Block, tokenize};

use super::codes::Codes;
use super::drawn::drawn;
use super::plain::{Plain, plain};
use super::stops::Stop;
use super::{Options, Pass, Rapid, Wired, whole};
use crate::geom::P;
use crate::read::{Comp, Item, Read, Values};

mod block;
mod signs;

pub(super) struct Reader<'a> {
    w: &'a Codes,
    o: &'a Options,
    /// The kerf width for every pass (mm).
    kerf: Option<f64>,
    pub(super) rule: Option<RadiusRule>,
    pub(super) out: Read,
    pub(super) wired: Wired,
    pub(super) motion: Option<i64>,
    pub(super) absolute: Option<bool>,
    pub(super) pos: [Option<f64>; 2],
    pub(super) comp: Option<Comp>,
    comps: usize,
    register: Option<u32>,
    condition: Option<u32>,
    /// The wire is threaded; not known before the first T91 or T90.
    pub(super) wire: Option<bool>,
    pub(super) start: Option<P>,
    fresh: bool,
    threads: usize,
    chains: usize,
    /// The item that opened the pass that is not at its end yet.
    open: Option<usize>,
    /// The rapids since the start, while nothing says when the wire was threaded.
    pub(super) by_hand: Vec<Rapid>,
    /// A stop came after a cut with a wire that was threaded by hand, so the operator can cut it
    /// there. True when no setting switches the stop off.
    pub(super) hand: Option<bool>,
    /// The wire that cut last was threaded by hand.
    by_operator: bool,
    /// A stop came after a rapid with no T91: the wire can be threaded there.
    again: bool,
    /// FLAG2D1 and FLAG2D0 switch M01 on and off; else a setting of the control does.
    m01_stops: Option<bool>,
    /// G11 is on: the control leaves out each block with a `/`.
    skips: bool,
    said: BTreeSet<String>,
}

pub fn read(
    text: &str,
    w: &Codes,
    rule: Option<RadiusRule>,
    o: &Options,
    kerf: Option<f64>,
) -> (Read, Wired) {
    let mut r = Reader {
        w,
        o,
        kerf,
        rule,
        out: Read::default(),
        wired: Wired::default(),
        motion: None,
        absolute: None,
        pos: [None; 2],
        comp: None,
        comps: 0,
        register: None,
        condition: None,
        wire: None,
        start: None,
        fresh: true,
        threads: 0,
        chains: 0,
        open: None,
        by_hand: Vec::new(),
        hand: None,
        by_operator: false,
        again: false,
        m01_stops: None,
        skips: false,
        said: BTreeSet::new(),
    };
    let (mut last, mut ended) = (0, false);
    for (i, line) in text.lines().enumerate() {
        last = i + 1;
        r.signs(last, line);
        match plain(line) {
            Some(Plain::OptionalStop(on)) => r.m01_stops = Some(on),
            Some(Plain::Nothing | Plain::Register(_)) => {}
            None => {
                for b in tokenize(line) {
                    ended |= r.block(&Block { line: last, ..b });
                }
                if ended {
                    break;
                }
            }
        }
    }
    r.off(last);
    r.end_width();
    if !ended {
        let text = t("sheet.wire.read.no_end").into();
        r.issue(last, Severity::Warning, "no-end", text);
    }
    r.wired.drawn = drawn(&r.out.items);
    whole::mark(&r.out.items, &mut r.wired);
    (r.out, r.wired)
}

impl Reader<'_> {
    pub(super) fn issue(&mut self, line: usize, s: Severity, rule: &'static str, text: String) {
        self.out.issues.push(Issue {
            line,
            severity: s,
            rule,
            text,
        });
    }

    pub(super) fn error(&mut self, line: usize, rule: &'static str, text: impl Into<String>) {
        self.issue(line, Severity::Error, rule, text.into());
    }

    /// Says a thing at its first line only.
    pub(super) fn once(&mut self, line: usize, s: Severity, rule: &'static str, text: String) {
        if self.said.insert(format!("{rule}:{text}")) {
            self.issue(line, s, rule, text);
        }
    }

    pub(super) fn scale(&mut self, line: usize) -> f64 {
        if self.out.units.is_none() {
            self.out.units = self.o.units;
        }
        if self.out.units.is_none() {
            self.out.units = Some(Units::Mm);
            self.error(line, "no-units", t("sheet.wire.read.no_unit"));
        }
        self.out.units.map_or(1.0, Units::scale)
    }

    pub(super) fn word(&self, b: &Block, l: char) -> Option<f64> {
        b.word(l).and_then(|w| w.value)
    }

    /// The end of a pass.
    pub(super) fn off(&mut self, line: usize) {
        if self.open.take().is_some() {
            self.out.items.push(Item::Off { line });
        }
    }

    /// M00 or M01; `sure` when no setting of the control can switch it off.
    fn stop(&mut self, line: usize, sure: bool) {
        let inside = self.open.map(|_| self.wired.passes.len() - 1);
        if inside.is_some() {
            self.out.items.push(Item::Stop);
        }
        self.wired.stops.push(Stop { line, sure, inside });
        // The operator can thread the wire at the stop, and cut one that was threaded by hand.
        self.again |= !self.by_hand.is_empty();
        if sure {
            self.by_hand.retain(|r| r.kept);
        }
        self.by_hand.iter_mut().for_each(|r| r.perhaps = true);
        if self.by_operator {
            self.wire = None;
            self.hand = Some(sure || self.hand == Some(true));
        }
    }

    /// T91 or T90: the wire is not threaded by hand any more.
    pub(super) fn by_machine(&mut self) {
        let kept = self.by_hand.drain(..).filter(|r| r.kept);
        let kept = kept.map(|r| Rapid { perhaps: true, ..r });
        self.wired.rapids.extend(kept);
        self.hand = None;
        self.by_operator = false;
        self.again = false;
    }

    /// The next pass does not follow the one before it.
    pub(super) fn new_chain(&mut self, line: usize) {
        self.off(line);
        self.chains += 1;
    }

    /// The kerf width, and whether it comes from the offset alone.
    fn width(&self) -> (Option<f64>, bool) {
        let given = self.condition.and_then(|c| self.o.kerfs.get(&c).copied());
        match (given.or(self.kerf), self.comp) {
            (Some(k), _) => (Some(k), false),
            (None, Some(c)) if c.by != 0.0 => (Some(2.0 * c.by.abs()), true),
            _ => (None, false),
        }
    }

    /// A move with the power on begins at `at`: opens a pass when none is open.
    pub(super) fn cutting(&mut self, line: usize, at: P) {
        if self.open.is_some() {
            return;
        }
        match self.wire {
            Some(true) => {}
            Some(false) => {
                self.error(line, "no-wire", t("sheet.wire.read.cut_without_wire"));
                self.fresh = true;
                self.start = None;
            }
            None => {
                let text = t("sheet.wire.read.threaded_by_hand").into();
                self.once(line, Severity::Note, "threaded-by-hand", text);
                // No stop to thread it at: it was in the work before the first rapid.
                self.wired.rapids.append(&mut self.by_hand);
                if self.hand.take().is_some() && self.again {
                    self.threads += 1;
                    self.fresh = true;
                    self.start = None;
                }
                self.again = false;
                self.by_operator = true;
            }
        }
        self.wire = Some(true);
        if self.condition.is_none() {
            let text = t("sheet.wire.read.no_condition").into();
            self.once(line, Severity::Note, "no-condition", text);
        }
        let (kerf, derived) = self.width();
        self.open = Some(self.out.items.len());
        self.wired.passes.push(Pass {
            line,
            thread: self.threads,
            chain: self.chains,
            fresh: std::mem::take(&mut self.fresh),
            start: *self.start.get_or_insert(at),
            stops: self.wired.stops.len(),
            condition: self.condition,
            register: self.comp.and(self.register),
            offset: self.comp.map_or(0.0, |c| c.by.abs()),
            derived,
            open: None,
        });
        let mut values = Values::default();
        if let Some(c) = self.condition {
            values.set.insert("condition", f64::from(c));
        }
        self.out.items.push(Item::On {
            line,
            at: Some(at),
            // Without a width the pass takes nothing; `end_width` says so.
            kerf: Some(kerf.unwrap_or(0.0)),
            values,
        });
    }

    /// The offset came on in an open pass, after its lead-in: the pass has its width now.
    fn widen(&mut self) {
        let (width, derived) = self.width();
        let by = self.comp.map_or(0.0, |c| c.by.abs());
        let register = self.register;
        if let (Some(at), Some(p)) = (self.open, self.wired.passes.last_mut()) {
            p.offset = by;
            p.register = register;
            p.derived = derived;
            if let (Some(Item::On { kerf, .. }), Some(w)) = (self.out.items.get_mut(at), width) {
                *kerf = Some(w);
            }
        }
    }

    /// A pass that has no width is an error, said at the first one.
    fn end_width(&mut self) {
        let none = self.out.items.iter().find_map(|i| match i {
            Item::On { line, kerf, .. } if kerf.is_none_or(|k| k <= 0.0) => Some(*line),
            _ => None,
        });
        if let Some(line) = none {
            self.error(line, "no-kerf", t("sheet.wire.read.kerf_not_known"));
        }
    }

    fn lost(&mut self) {
        self.pos = [None; 2];
    }

    fn offset(&mut self, b: &Block, side: f64) {
        if self.comp.take().is_some() {
            let text = t("sheet.wire.read.offset_while_on");
            self.error(b.line, "wire-offset", text);
        }
        // A second offset in one run is a new pass: it has its own width.
        if self.wired.passes.last().is_some_and(|p| p.offset != 0.0) {
            self.off(b.line);
        }
        let h = self.word(b, 'H');
        if h.is_some_and(|h| h < 0.0) {
            self.error(
                b.line,
                "wire-offset",
                t("sheet.wire.read.negative_register"),
            );
            return;
        }
        let h = h.filter(|h| h.fract() == 0.0 && (0.0..1e6).contains(h));
        let Some(h) = h.map(|h| h as u32) else {
            self.error(b.line, "wire-offset", t("sheet.wire.read.offset_needs_h"));
            return;
        };
        let Some(value) = self.o.offsets.get(&h) else {
            let text = tr!(
                "sheet.wire.read.register_not_known",
                register = format!("H{h:03}")
            );
            self.once(b.line, Severity::Error, "wire-offset", text);
            return;
        };
        self.comps += 1;
        self.register = Some(h);
        self.comp = Some(Comp {
            by: side * value,
            id: self.comps,
        });
        self.widen();
    }

    fn offset_off(&mut self, b: &Block) {
        let line = self.motion == Some(1) && (b.has('X') || b.has('Y'));
        if self.comp.take().is_some() && !line {
            let text = tr!(
                "sheet.wire.read.offset_off_needs_line",
                rule = self.w.offset_off()
            );
            self.error(b.line, "wire-offset", text);
        }
    }
}
