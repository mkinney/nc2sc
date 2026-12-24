## #17 - Shank, holder and fixture collisions: checked when described, each hit an error

**Decided.**
- A line of the tool table may give the flute length, the shank diameter, the stick-out and the holder as cylinders (`src/body.rs`). The command line takes fixtures as boxes (`--fixture`, `src/fixture.rs`).
- Every hit is an error, so the run cannot pass: `shank-into-stock`, `holder-into-stock` (against the stock left at that moment) and `fixture-hit` (cutter, shank or holder, at feed or rapid). There is one finding for each program line, tool, part and thing hit, with the deepest point.
- The stock test is exact in time for each column: the shank and the holder are tested with the height that the column has before the cutter reaches it and after the cutter has left it. A holder that leads the cutter into a wall is found, and a drill that goes deeper than its flutes in its own hole is not a hit.
- Material higher than the flutes in the cutter's path is a hit also when the shank is thinner than the cutter: the flutes do not cut it, and the stock model (one height a column) would show it as cut.
- The same holds for a holder that is thinner than the cutter, and for a cut in many small moves: a column that the cutter takes with its outer 0.01 mm while it stands higher than the flutes is remembered with the heights between which material still stands, and it is a hit when a tool goes further in, or when a wider shank or holder goes there, also of a later tool, until flutes that are long enough cut it.
- When a cutter takes such remembered material later, that is a cut like any other, with the cutter's full radius: at rapid it is `rapid-into-stock`, with the spindle stopped `cut-spindle-off`. This holds also when the flutes take only a part of it and the rest stays above them. The total of removed material does not count it twice.
- A tool that goes straight up from such a graze is touching: it goes no further into the wall, and a rapid retract beside a deep wall is normal. Its flutes do cut what they reach on the way up; what stands above them stays remembered for the next move (#119, [118-false-errors.md](118-false-errors.md)).
- A shank or holder that is wider than the cutter is tested with its own radius less the 0.01 mm, also when it is wider by less than that.
- A column that is cut down to the stock bottom holds no material, so a part of the tool below the stock is no hit there, and a graze of it leaves nothing to remember.
- Nothing is assumed for a tool without these fields. When a holder, a flute length or a fixture is given, notes name each used tool that was not checked, so a pass is not taken for more than it is. A field that alone checks nothing (`shank=` without `flute=`, `stickout=` without `holder=`) is refused.
- The holder and the tool have no upper end. A side contact up to 0.01 mm (`collision::SIDE_MM`) and a depth up to 0.001 mm are touching.
- The JSON report gets three counts in `run`: `shank_into_stock`, `holder_into_stock` and `fixture_hits`. No field changes its meaning.

**Why.** Holder and vise hits are the costliest crashes on a mill. The 0.01 mm is needed because a shank as wide as its cutter runs along the wall that the cutter made, and arcs are cut as chords (0.002 mm); without it a correct deep wall fails.

**Dropped.**
- A usual holder or stick-out for tools that give none: a wrong guess passes a crash.
- A warning instead of a note for what was not checked: a user who describes one tool of many would get warnings on a good program.
- Testing the holder only at the end of each move: it misses a hit in the middle.
- Fixture fields on the web page and in the converter's options: the page takes the holder through its tool list; fixtures are for the command line for now.
- `nc-sim`'s collision code of CamCraftLabs, which the issue names for reuse: it was not looked at. The checks here need this crate's own stock heights.

**Cost to change.** The table fields and rule names are a format that users write and read. The tolerances are two constants. Fixtures of other shapes need a distance function that is convex along a straight move, or a split into boxes.
