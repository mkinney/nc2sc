//! What one cut does to the pieces of the sheet. Provenance: our own code.

/// What one cut does to the pieces.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Effect {
    /// The cut parts pieces from each other.
    pub parts: bool,
    /// The pieces (roots of the last state) that this cut is the last to let go.
    pub frees: Vec<u32>,
    /// It cuts in a piece that was loose already.
    pub in_loose: bool,
    /// After it let a part go, it cuts on in that part.
    pub in_own: bool,
    /// It lets a piece go that hangs on nothing, also when a later cut goes through that piece.
    pub drops: bool,
    /// How far it cuts with its full width in a piece that was loose before it (mm).
    pub into_loose: f64,
    /// After it let a part go, and after a stop at which that part was loose, it cuts on in it.
    pub in_own_held: bool,
    /// The steps that cut on in a part that it let go: where each one begins (mm), its points, and
    /// whether a stop came before.
    pub own: Vec<(f64, u32, bool)>,
    /// Where a piece comes free, as the way along the path (mm), with its root in the last state;
    /// no root when a later cut goes through the piece.
    pub releases: Vec<(f64, Option<u32>)>,
    /// The stretches of the path (mm) that cut with the full width in what hangs on the edge.
    pub solid: Vec<[f64; 2]>,
    /// The stretches that cut with the full width in a piece that hangs on nothing, and that no stop
    /// has looked at.
    pub inside: Vec<[f64; 2]>,
    /// It takes away no material.
    pub nothing: bool,
}
