//! How much memory SolidCraft needs to bring the design up to its own format, so that the design stays
//! at half of what it allows (#151). A SolidCraft newer than the format that we write holds the whole
//! design as JSON values for this, and refuses one that takes more than 256 MiB, as it counts them:
//! 32 bytes for each place of a list, whose room doubles from 4, and 640 for the first and 96 for each
//! other key of an object, with the text of the keys. Text size says little: a point of the toolpath is
//! about 25 bytes of text and 160 of memory.
//! Provenance: our own code; the count is that of SolidCraft's `crates/doc/src/json_budget.rs`
//! (MIT OR Apache-2.0), the same in v0.68.0 and v0.71.0.

/// The most that SolidCraft takes (`MAX_VALUE_MEMORY_BYTES`).
pub const SOLIDCRAFT_BYTES: usize = 256 << 20;
/// The most that a design of ours takes: half of it.
pub const DESIGN_BYTES: usize = SOLIDCRAFT_BYTES / 2;
/// The most of it for the part's mesh. Because the room of a list doubles, the steps below this are
/// half as many triangles (48 MiB), and the step above is all of [`DESIGN_BYTES`] and more.
pub const PART_BYTES: usize = 96 << 20;
/// Kept for the rest: 500 operations with their sketches, groups and names, and the properties.
const OTHER_BYTES: usize = 8 << 20;

/// A list of `n` places, without what is in them.
fn list(n: usize) -> usize {
    match n {
        0 => 0,
        n => 32 * n.next_power_of_two().max(4),
    }
}

/// An object of `keys` keys (one or more) with `text` bytes of text in them.
fn object(keys: usize, text: usize) -> usize {
    640 + 96 * (keys - 1) + text
}

/// The mesh of the part.
pub fn part(points: usize, triangles: u64) -> usize {
    list(3 * points) + list(3 * triangles as usize)
}

/// What the toolpath may take beside a mesh of `part` bytes.
pub fn path(part: usize) -> usize {
    DESIGN_BYTES.saturating_sub(OTHER_BYTES + part)
}

/// A wire of `points` points (`toolpath.rs`): each point is there twice, a list of three numbers.
pub fn wire(points: usize) -> usize {
    let control = if points > 2 {
        96 + "control".len() + object(1, "degree".len())
    } else {
        0
    };
    // Its id is at most `w20000`.
    object(3, "idptsfit".len() + 6) + control + 2 * (list(points) + points * list(3))
}

/// The list of `n` wires of a sketch, without the wires.
pub fn wires(n: usize) -> usize {
    list(n)
}
