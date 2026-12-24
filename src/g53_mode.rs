//! G53 in G91 (#167), and a G53 to a height that is not machine zero (#169).
//! Provenance: #167. On Mazak G53 in G91 is an incremental move (H740PB0041E p.303, `mazak.rs`). The
//! pages opened for the others say nothing of G91: LinuxCNC p.954, NIST RS274NGC v3 p.29, Mach3Mill
//! p.127, Mach4 p.45, Centroid p.252, Haas 96-8210 p.392, Grbl wiki p.5, grblHAL p.11.

use nc_lint::token::Block;

use crate::catalog::{t, tr};
use crate::comments::quote;
use crate::cycles::CycleState;
use crate::dialect::Control;
use crate::interp::Interp;
use crate::issue::Severity;
use crate::words::has_axis;

impl Interp<'_> {
    /// True: the block has G53 in G91 on a control where nothing says that it goes to the machine
    /// position. It is an error, and the tool is left where it was: not above the stock.
    pub(crate) fn g53_in_g91(&mut self, b: &Block, g: i64) -> bool {
        if g != 530 || self.st.absolute || !has_axis(b) || self.d.control == Control::Mazak {
            return false;
        }
        if self.d.is_grbl_family() {
            let text = t("g53_mode.g91_grbl");
            self.once(b.line, Severity::Warning, "machine-move", text.into());
            return false;
        }
        let text = tr!("g53_mode.g91", control = self.d.name);
        self.issue(b.line, Severity::Error, "machine-move", text);
        self.st.cycle = CycleState::default();
        true
    }

    /// A machine Z other than zero: how high that is over the part is not in the program.
    pub(crate) fn g53_height(&mut self, b: &Block) {
        let Some(z) = b.word('Z').filter(|w| w.value.is_some_and(|v| v != 0.0)) else {
            return;
        };
        let text = tr!("g53_mode.height", word = quote(&z.raw));
        self.once(b.line, Severity::Warning, "machine-height", text);
    }
}
