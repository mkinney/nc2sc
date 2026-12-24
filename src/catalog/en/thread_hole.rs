//! The English texts of `src/thread_hole.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("thread_hole.meets_metal_up_deep", "T{tool} meets metal up to {depth} mm deep at X{x} Y{y} Z{z} (mm)"),
    ("thread_hole.grid_too_coarse_see", "the {cell} mm grid is too coarse to see the hole under T{number}: use a finer one"),
    ("thread_hole.tap_meets_no_metal", "the tap meets no metal, so it cuts no thread: the hole is too large, or it is not over the stock"),
    ("thread_hole.thread_not_wholly_inside", "the thread is not wholly inside the stock"),
    ("thread_hole.no_hole_under_tap", "there is no hole under the tap"),
    ("thread_hole.hole_goes_tap_too", "the hole goes to Z{z}, and the tap to Z{bottom}: it is too shallow"),
    ("thread_hole.hole_not_cut_thread", "the hole is not cut to the thread's minor diameter ({minor} mm) down to Z{bottom}: metal is left up to Z{left}. Drill it larger or deeper"),
];
