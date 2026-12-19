//! Every test fixture file has a row in fixtures/PROVENANCE.md (clean room: source and licence).
//! Provenance: our own code.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// The files under `dir`, as paths relative to `root` with `/` separators.
fn files(root: &Path, dir: &Path, out: &mut BTreeSet<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(root, &path, out);
            continue;
        }
        let parts: Vec<_> = path
            .strip_prefix(root)
            .unwrap()
            .iter()
            .map(|p| p.to_string_lossy())
            .collect();
        let name = parts.join("/");
        // The list itself, and the file that macOS adds to folders.
        if name != "PROVENANCE.md" && !name.ends_with(".DS_Store") {
            out.insert(name);
        }
    }
}

/// The files that the table lists with both a source and a licence.
fn listed(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter_map(|line| {
            let cells: Vec<_> = line.split('|').map(str::trim).collect();
            match cells[..] {
                ["", file, source, licence, ""] if !source.is_empty() && !licence.is_empty() => {
                    file.strip_prefix('`')?
                        .strip_suffix('`')
                        .map(str::to_string)
                }
                _ => None,
            }
        })
        .collect()
}

#[test]
fn every_fixture_is_listed_in_provenance() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut present = BTreeSet::new();
    files(&root, &root, &mut present);
    let listed = listed(&fs::read_to_string(root.join("PROVENANCE.md")).unwrap());

    let unlisted: Vec<_> = present.difference(&listed).collect();
    assert!(
        unlisted.is_empty(),
        "fixtures without a row (source and licence) in tests/fixtures/PROVENANCE.md: {unlisted:?}"
    );
    let gone: Vec<_> = listed.difference(&present).collect();
    assert!(
        gone.is_empty(),
        "rows in PROVENANCE.md with no file: {gone:?}"
    );
}

#[test]
fn a_row_needs_a_source_and_a_licence() {
    let text = "| `a.nc` | ours | Apache-2.0 |\n| `b.nc` |  | Apache-2.0 |\n| `c.nc` | ours | |";
    assert_eq!(listed(text), BTreeSet::from(["a.nc".to_string()]));
}
