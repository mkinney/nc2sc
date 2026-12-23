//! What the report says of a transform that starts (`transform_codes.rs`). Provenance: our own code.

use nc_lint::token::Block;

use crate::catalog::{f3, f4, t, tr};
use crate::interp::{Interp, fmt_code};
use crate::transform::Kind;

impl Interp<'_> {
    /// Says in the report what is applied.
    pub(crate) fn tell(&mut self, b: &Block, g: i64) {
        let what = match self.st.transform.kind {
            Kind::Off => return,
            Kind::Rotate { centre, sin, cos } => tr!(
                "transform_tell.path_turned_degrees_about",
                angle = f3(sin.atan2(cos).to_degrees()),
                x = f4(centre[0]),
                y = f4(centre[1])
            ),
            Kind::Scale { centre, by, .. } => tr!(
                "transform_tell.path_scaled_mirror_about",
                by = format_args!("{:?}", by),
                centre = format_args!("{:?}", centre)
            ),
            Kind::Polar { .. } => t("transform_tell.radius_from_work_zero").into(),
        };
        let text = format!("G{}: {what}", fmt_code(g));
        self.note_once(b.line, "transform", text);
    }
}
