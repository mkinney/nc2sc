//! The English texts of `sheet/src/tongue.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.tongue.left_behind", "cut {n} leaves metal in a notch of the part round it: the piece between X{x0} Y{y0} and X{x1} Y{y1} (mm) stays on the sheet, held by the {gap} mm at X{x} Y{y} where the path does not close. A piece that you want does not come out: close the cut. If this is a tab on purpose, give its width with --tabs <mm>. If it is scrap that may stay, say so for this place with --may-stay {px},{py}"),
    ("sheet.tongue.at_mouth", "cut {n} parts a piece and leaves metal in a notch of it: what is between X{x0} Y{y0} and X{x1} Y{y1} (mm) stays on the sheet, held by the {gap} mm at X{x} Y{y} where the path comes back near itself. That is right for the scrap in an open notch, when a lead or an overcut ends there. It is wrong for a piece that you want: close the cut. If this is a tab on purpose, give its width with --tabs <mm>"),
    ("sheet.tongue.may_stay", "cut {n} is an open cut: the metal between X{x0} Y{y0} and X{x1} Y{y1} (mm) stays on the sheet, held by the {gap} mm at X{x} Y{y} where the path does not close. --may-stay says that it may; a piece that you want does not come out"),
    ("sheet.tongue.place_unused", "--may-stay {x},{y}: no cut leaves metal in a notch of a part there, so the option changes nothing. Its place is in mm, in the program's coordinates, and in the metal that stays, not in a kerf"),
];
