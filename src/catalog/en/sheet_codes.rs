//! The English texts of `sheet/src/codes.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.codes.p_130_g15_finds_sheet", "{um10770} p.130: G15 finds the sheet and makes it Z zero"),
    ("sheet.codes.p_130_g16_pierces_starts", "{um10770} p.130: G16 pierces and starts the cut"),
    ("sheet.codes.p_148_m203_starts_torch", "{um10770} p.148: M203 starts the torch, M205 stops it"),
    ("sheet.codes.p_99_m200_looks_cutting", "{um10770} p.99: M200 looks the cutting values up; M207 to M211 set them"),
    ("sheet.codes.p_135_g41_1_g42_1_offset", "{um10770} p.135: G41.1 and G42.1 offset the path to its left or right by half of D"),
    ("sheet.codes.p_135_first_offset_move", "{um10770} p.135: the first offset move is at least the offset long"),
    ("sheet.codes.p_131_g28_g30_offset", "{um10770} p.131: G28 and G30 with the offset on are an alarm"),
    ("sheet.codes.unknown_control_use", "unknown control `{other}`; use one of: {names}"),
];
