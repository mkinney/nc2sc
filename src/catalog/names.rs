//! The words for the values that the reports hold as codes: the JSON report keeps the code
//! (`error`, `spot drill`), a text shows the word of the user's language (#33).
//! Provenance: our own code.

use nc_lint::token::FormatIssue;

use super::{t, tr};
use crate::issue::{Severity, Units};
use crate::tools::Shape;

pub fn severity(s: Severity) -> &'static str {
    match s {
        Severity::Error => t("catalog.names.error"),
        Severity::Warning => t("catalog.names.warning"),
        Severity::Note => t("catalog.names.note"),
    }
}

pub fn units(u: Units) -> &'static str {
    match u {
        Units::Mm => t("catalog.names.mm"),
        Units::Inch => t("catalog.names.inch"),
    }
}

/// The kind of a tool with an assumed angle ([`crate::tools::Tool::assumed`]).
pub fn drill(kind: &str) -> &'static str {
    match kind {
        "spot drill" => t("catalog.names.spot_drill"),
        _ => t("catalog.names.drill"),
    }
}

/// The part of a tool ([`crate::body::Part::what`]).
pub fn part(what: &str) -> &'static str {
    match what {
        "shank" => t("catalog.names.shank"),
        "holder" => t("catalog.names.holder"),
        "nose" => t("catalog.names.nose"),
        _ => t("catalog.names.cutter"),
    }
}

/// The shape of a tool with its size.
pub fn shape(s: Shape) -> String {
    let size = |x: f64| format!("{x:?}");
    match s {
        Shape::Flat => t("catalog.names.flat").into(),
        Shape::Ball => t("catalog.names.ball").into(),
        Shape::Bull(r) => tr!("catalog.names.bull", radius = size(r)),
        Shape::Drill(a) => tr!("catalog.names.drill_shape", angle = size(a)),
        Shape::Chamfer(a, 0.0) => tr!("catalog.names.chamfer", angle = size(a)),
        Shape::Chamfer(a, tip) => {
            tr!(
                "catalog.names.chamfer_tip",
                angle = size(a),
                tip = size(tip)
            )
        }
        Shape::Tap(p) => tr!("catalog.names.tap", pitch = size(p)),
        Shape::ThreadMill(p) => tr!("catalog.names.thread_mill", pitch = size(p)),
    }
}

pub fn format_issue(what: FormatIssue) -> &'static str {
    match what {
        FormatIssue::NoNumber => t("catalog.names.no_number"),
        FormatIssue::TwoDecimalPoints => t("catalog.names.two_decimal_points"),
        FormatIssue::NoAddress => t("catalog.names.no_address"),
    }
}
