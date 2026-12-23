//! The documents and pages behind the Okuma OSP reader (#8), for the report. Provenance: ncfacts
//! `okuma-osp-p300` and `okuma-osp-p200m` (page-checked claims), in our own words.

use crate::catalog::t;

const PROGRAMMING: &str =
    "Okuma OSP-P200M/P200MA/P20M Programming Manual, 5228-E-R9 (ME33-018-R10)";
const POCKETBOOK: &str = "Okuma OSP-P300M/P300S Operator's Pocketbook, ME30-004-R1";
const ALARMS: &str = "Okuma OSP-P300S/P300L Alarm & Error List, 5921-E (LE37-006-R1)";

/// Where the rules of this reader come from, for the report.
pub(crate) fn sources() -> Vec<String> {
    [
        (PROGRAMMING, t("okuma_sources.p_50_always_incremental_from")),
        (PROGRAMMING, t("okuma_sources.p_51_arc_alarm_when")),
        (ALARMS, t("okuma_sources.p_317_value_standard_parameter")),
        (POCKETBOOK, t("okuma_sources.p_76_tolerance_arc_standard")),
        (PROGRAMMING, t("okuma_sources.p_52_helix_less_turn")),
        (PROGRAMMING, t("okuma_sources.p_53_g4_needs_time")),
        (ALARMS, t("okuma_sources.p_313_time_g4_counted")),
        (PROGRAMMING, t("okuma_sources.p_56_g15_hn_selects")),
        (POCKETBOOK, t("okuma_sources.p_16_p_32_g56_hn")),
        (PROGRAMMING, t("okuma_sources.p_68_length_offset_h0")),
        (POCKETBOOK, t("okuma_sources.p_31_g20_g21_only")),
        (PROGRAMMING, t("okuma_sources.p_36_parameter_selects_g90")),
        (POCKETBOOK, t("okuma_sources.p_44_m3_m4_start")),
        (PROGRAMMING, t("okuma_sources.p_29_number_without_decimal")),
    ]
    .map(|(doc, what)| format!("{doc} {what}"))
    .to_vec()
}
