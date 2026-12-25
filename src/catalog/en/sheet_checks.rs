//! The English texts of `sheet/src/checks.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.checks.cut_pierce_no_move", "cut {n} is a pierce with no move: taken as a mark, it cuts no edge"),
    ("sheet.checks.cut_piece_earlier_cuts", "cut {n} is in a piece that earlier cuts already let go: it may have moved or dropped; cut it before the outline around it"),
    ("sheet.checks.cut_lets_part_go", "cut {n} lets a part go and then cuts on in it with no stop: it may have moved or dropped; cut the outline around it last. A right contour can get this error too, when it does not close exactly at the end of its lead-in, when it has a corner within eight kerfs of that place, when more than the last move of the lead-in runs within two kerfs of it, or when the lead-in has a corner and then a flat, straight piece: a steeper lead-in avoids it. With G41 or G42 the path of the kerf's middle must close there, not only the program: a lead-out square to the side can prevent that, and one that goes on along the side or curves away does not"),
    ("sheet.checks.closed_path_off_sheet", "is a closed path off the sheet: it cuts no piece"),
    ("sheet.checks.closed_path_leaves_sheet", "is a closed path that leaves the sheet: the piece is cut off by the sheet's edge"),
    ("sheet.checks.cut_what", "cut {n} {what}"),
    ("sheet.checks.cut_removes_nothing_off", "cut {n} removes nothing: it is off the sheet or on earlier cuts"),
    ("sheet.checks.cut_does_not_close", "cut {n} does not close: its end is {gap} mm from its path and the kerf is {kerf} mm wide, so the piece stays on the sheet. If this is a tab on purpose, give its width with --tabs <mm>"),
    ("sheet.checks.cut_path_does_not_close", "cut {n} does not close: its path comes back to {gap} mm from itself and the kerf is {kerf} mm wide, so the piece stays on the sheet. If this is a tab on purpose, give its width with --tabs <mm>"),
    ("sheet.checks.cut_parts_piece_inside_stays", "cut {n} parts a piece, but its path also comes back to {gap} mm from itself and the kerf is {kerf} mm wide, so what is inside of it stays on the sheet. If this is a tab on purpose, give its width with --tabs <mm>"),
    ("sheet.checks.cut_does_not_close_inside_stays", "cut {n} does not close: its path comes back to {gap} mm from itself and the kerf is {kerf} mm wide, so what is inside of it stays on the sheet. If this is a tab on purpose, give its width with --tabs <mm>"),
    ("sheet.checks.cut_open_cut_parts", "cut {n} is an open cut: it parts no piece from the sheet"),
    ("sheet.checks.cut_leaves_scrap", "cut {n} leaves the metal round X{x} Y{y} on the sheet, held by the {gap} mm where its path does not close: --may-stay lets it stay. That is right for scrap; a piece that you want does not come out"),
    ("sheet.checks.notch_piece_stays", "cut {n} does not close: it leaves metal behind in a notch, from X{x_min} Y{y_min} to X{x_max} Y{y_max}. Its path comes back to {gap} mm from itself at X{x} Y{y} and the kerf is {kerf} mm wide, so that metal stays on the sheet. If you want this piece, close the cut. If it is scrap that may stay, name a place in it with --may-stay <x>,<y>. If this is a tab on purpose, give its width with --tabs <mm>"),
    ("sheet.judge.may_stay_unused", "--may-stay {x},{y}: no cut leaves scrap in a notch of a part there, so the option does nothing. The place must be in the metal that stays, not in a kerf"),
    ("sheet.checks.cut_parts_doubt", "cut {n} parts a piece, but its path also comes back to {gap} mm from itself, and what is inside of it there stays on the sheet. That is right for a slot, a spiral or a wide opening, and wrong for a piece that you want"),
    ("sheet.checks.cut_side_missing", "cut {n} is an open cut: only a lead comes back to its path, the outline round the rest does not close, and no piece comes out. A side can be missing"),
    ("sheet.checks.cut_pierces_lead_part", "cut {n} pierces in {pierce}: the lead-in is on the part's side of the edge"),
    ("sheet.checks.cut_pierces_edge", "cut {n} pierces on the edge of {pierce}"),
    ("sheet.checks.cut_pierces_less_half", "cut {n} pierces less than half a kerf from the edge of {near_pierce}: a pierce hole is wider than the kerf"),
    ("sheet.checks.cut_ends_lead_out", "cut {n} ends in {end}: the lead-out cuts the part"),
    ("sheet.checks.cut_g41_g42_puts", "cut {n}: G41 or G42 puts the kerf on the part, not on the scrap: the part loses the kerf's width"),
    ("sheet.checks.no_kerf_offset_g41", "no kerf offset (G41 or G42) in {any}cuts {cuts}{more}: the path is taken as the middle of the kerf, so each edge is half a kerf from it; right when the CAM moved the path (say so with --offset-path), else the parts are too small and their holes too large"),
    ("sheet.checks.any_cut", "any cut: "),
    ("sheet.checks.leads_cross_gap", "cut {n} stops {gap} mm before its start, but its leads cross in front of that gap: there is no tab, and the piece comes out with a bump"),
    ("sheet.checks.cut_starts_edge_m3", "cut {n} starts on the edge of {pierce} with M3 and no lead-in: the beam has its full power while the head speeds up, which can scorch the edge"),
    ("sheet.checks.cut_through_part", "cut {n} goes {way} mm through a part, with the part on both sides: a slot on purpose, or a move to the next contour with the beam on (no G0)"),
];
