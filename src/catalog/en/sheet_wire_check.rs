//! The English texts of `sheet/src/wire/check.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.wire.check.rapid_in_work", "a rapid with the wire threaded goes {way} mm through solid material: the wire breaks; cut it with T90 first"),
    ("sheet.wire.check.rapid_perhaps_in_work", "a rapid with the wire threaded goes {way} mm over a place that no pass has cut: if the workpiece is there, the wire breaks (give --sheet)"),
    ("sheet.wire.check.rapid_by_hand", "no T91, and a rapid goes {way} mm over a place that no pass has cut, with only an M01 to cut or to thread the wire by hand: with M01 switched off the wire is in the work and breaks; use M00, or T90 and T91"),
    ("sheet.wire.check.start_on_edge", "the wire is threaded at X{x} Y{y}, on the edge of what is cut: its start hole cuts into the part"),
    ("sheet.wire.check.start_holes", "the workpiece needs a start hole at each of these places: {places}"),
    ("sheet.wire.check.leaves_work", "pass {n} goes round a piece and leaves the workpiece on the way: the piece is cut off by the edge"),
    ("sheet.wire.check.takes_nothing", "pass {n} takes nothing away: off the workpiece, or where it was cut before"),
    ("sheet.wire.check.leaves_tab", "pass {n} leaves {piece} on a tab; pass {later} cuts it free"),
    ("sheet.wire.check.does_not_close", "pass {n} does not close: its end is {gap} mm from its path and the kerf is {kerf} mm wide, and no later pass cuts the rest, so nothing comes free"),
    ("sheet.wire.check.open_cut", "pass {n} is an open cut: nothing comes free"),
    ("sheet.wire.check.cut_in_two", "pass {n} cuts the workpiece in two and both pieces reach its edge: which one is clamped is not known, so what drops is not checked"),
    ("sheet.wire.check.goes_on_in_part", "pass {n} lets a part go and then cuts on in it with no stop: it has dropped or moved"),
    ("sheet.wire.check.goes_on_after_stop", "pass {n} lets a part go and, after a stop, cuts on in it: right only when the operator fixes it in its place at the stop"),
    ("sheet.wire.check.second_lap", "pass {n} goes on for {way} mm along {piece} after it let it go, with no stop: it has dropped or moved; leave a tab, and cut it last"),
    ("sheet.wire.check.second_lap_after_stop", "pass {n} goes on for {way} mm along {piece} after it let it go: right only when the operator fixes it in its place at the stop before that"),
    ("sheet.wire.check.overlap", "pass {n} goes {way} mm past the place where {piece} comes free"),
    ("sheet.wire.check.after_drop", "pass {n} cuts along {piece}, which pass {by} already let go: it has dropped or moved; leave a tab, and cut it last"),
    ("sheet.wire.check.after_drop_and_stop", "pass {n} cuts along {piece}, which pass {by} already let go: right only when the operator fixes it in its place at the stop between them"),
    ("sheet.wire.check.starts_in_loose", "pass {n} starts in a piece that an earlier pass already let go"),
    ("sheet.wire.check.cuts_loose", "pass {n} cuts {way} mm into a loose piece that an earlier pass let go, with no stop (M00 or M01) between them to take it out: it has dropped or moved"),
    ("sheet.wire.check.cuts_own_slug", "pass {n} lets a piece go and then cuts {way} mm into it, with no stop (M00 or M01) between them to take it out: it has dropped or moved"),
    ("sheet.wire.check.optional_stop", "a piece is loose here, and only M01 stops to take it out or to fix it: the control passes M01 when its optional stop is off; use M00, or FLAG2D1 where the control has it"),
    ("sheet.wire.check.no_stop", "a piece drops in pass {passes}, and the wire cuts on with no stop (M00 or M01) to take it out: a loose piece can short or break the wire"),
    ("sheet.wire.check.wrong_side", "pass {n}: the start hole is on one side of the path and G41 or G42 puts the wire on the other: the offset is on the wrong side, or the hole is in the part"),
    ("sheet.wire.check.ends_in_part", "pass {n} ends in the part: its last move cuts into it"),
    ("sheet.wire.check.slit_in_part", "pass {n} cuts a slit of {way} mm into {piece}, which is what you keep: a lead goes the wrong way or too far, or the wire goes on to the next place with no T90"),
    ("sheet.wire.check.no_offset", "no G41 or G42 in pass {passes}: the path is taken as the middle of the wire; right when the CAM moved the path (say so with --offset-path), else each edge is half a kerf off"),
    ("sheet.wire.check.skim_order", "pass {n} has an offset of {offset} mm, more than the {before} mm of the pass before it: it takes nothing off, so the passes are in the wrong order or the registers are mixed up"),
    ("sheet.wire.check.width_from_offset", "no kerf width given: taken as twice the offset (the wire's radius and its gap); with an offset that holds only the wear, or stock for a later pass, give --kerf"),
    ("sheet.wire.check.wider_than_offset", "pass {n}: half of the kerf ({kerf} mm) is more than the offset ({offset} mm), so the wire cuts {into} mm past the programmed edge: check --kerf and --offset"),
    ("sheet.wire.check.one_width", "passes with different conditions have the same kerf width here: the edge of a skim is off by half of the difference; give --kerf C001=...,C002=..."),
];
