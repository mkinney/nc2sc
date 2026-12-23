//! Each code of a table has a page-checked fact for its process in data/ncfacts.
//! Provenance: our own code.

use std::path::Path;

use nc_lint::token::parse_code;
use nc2sc_sheet::codes::Table;

#[test]
fn the_tormach_plasma_codes_have_facts() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/ncfacts/tormach-pathpilot.jsonl");
    let facts = ncfacts::load_file(&path).unwrap();
    let known: Vec<_> = facts
        .iter()
        .filter(|f| f.qualifier == "plasma")
        .filter_map(|f| parse_code(&f.subject).ok())
        .collect();
    for (code, act) in Table::by_name("tormach-plasma").unwrap().acts {
        assert!(known.contains(code), "{code:?} ({act:?}) has no fact");
    }
}
