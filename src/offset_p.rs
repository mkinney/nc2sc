//! Centroid: which code of a block the P beside G54 may belong to (#112).
//! Provenance: ncfacts `centroid-cnc12`, in our own words, with the pages at each function; our own
//! code.

use nc_lint::token::Block;

use crate::catalog::{t, tr};
use crate::dialect::Control;
use crate::interp::Interp;
use crate::issue::Severity;

impl Interp<'_> {
    fn centroid(&self) -> bool {
        self.d.control == Control::Centroid
    }

    /// A canned cycle whose P may be a word of its own. On Centroid not G73 (its words are on p.258),
    /// G81 (no dwell, p.263) and G83 (its dwell is L, p.267).
    pub(crate) fn cycle_may_take_p(&self, g: i64) -> bool {
        let cycle = matches!(g, 730..=790 | 810..=890);
        cycle && !(self.centroid() && matches!(g, 730 | 810 | 830))
    }

    /// G64 on Centroid has a P of its own: preset 0 to 99 (p.254).
    pub(crate) fn smoothing(&self, b: &Block) -> bool {
        self.centroid() && b.has_code(('G', 640))
    }

    /// A good number of an offset is in doubt beside a G30, whose P is the number of its reference
    /// point and may be left out (p.247; FANUC D74F-0210-PB11/02.1 p.153), and beside any cycle code.
    pub(crate) fn p_in_doubt(&self, b: &Block) -> bool {
        b.codes('G')
            .any(|c| matches!(c.1, 300 | 730..=790 | 810..=890))
    }

    /// Another code of the block may take the P: a dwell, G8, a cycle, a smoothing or a call (the P of
    /// G65 is its macro: lathe manual, G and M code chapters, p.11).
    pub(crate) fn p_of_another(&self, b: &Block) -> bool {
        self.smoothing(b)
            || b.codes('G')
                .any(|c| matches!(c.1, 40 | 80 | 650) || self.cycle_may_take_p(c.1))
            || b.codes('M').any(|c| matches!(c.1, 970 | 980 | 1980))
    }

    /// The P can be the number of an extra work offset: 1 to 12 on Centroid (p.253).
    pub(crate) fn may_be_offset_number(&self, p: f64) -> bool {
        p >= 1.0 && p.fract() == 0.0 && !(self.centroid() && p > 12.0)
    }

    /// Centroid: a P that can be the number of G54, beside a G64, a G30, a dwell or a cycle code, or
    /// while a cycle that may take a P is in force (`kept`). No fact says which of them gets it, and
    /// beside G81 it may be meant as a dwell. With a travel to check it is an error already.
    pub(crate) fn warn_shared_p(&mut self, b: &Block, g: i64, kept: bool) {
        let smooth = self.smoothing(b);
        let no_p = b.codes('G').any(|c| matches!(c.1, 730 | 810 | 830));
        let home = b.has_code(('G', 300));
        // A dwell, whose P goes before its X (p.244), and a cycle that dwells (p.265, p.272).
        let time = b.has_code(('G', 40));
        let dwell = time || b.codes('G').any(|c| matches!(c.1, 760 | 820 | 890));
        let doubt = smooth || kept || no_p || home || dwell;
        if !self.centroid() || g != 540 || !doubt || self.reach.is_on() {
            return;
        }
        let mut ps = b.words.iter().filter(|w| w.letter == 'P');
        if !ps.any(|w| w.value.is_some_and(|p| self.may_be_offset_number(p))) {
            return;
        }
        let what = if smooth {
            t("block_codes.smoothing")
        } else if kept {
            t("block_codes.kept_cycle")
        } else if home {
            t("block_codes.home")
        } else if dwell {
            t("block_codes.dwell")
        } else {
            t("block_codes.own_cycle")
        };
        let text = tr!("block_codes.p_of_g54_or_other", what = what);
        self.issue(b.line, Severity::Warning, "work-offset", text);
    }
}
