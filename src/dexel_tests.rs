//! The tests of dexel.rs. Provenance: our own tests.

use super::*;

/// The short way out (#151) changes no cut: with any column top, the same columns are cut, and to
/// the same height, as by the full search.
#[test]
fn a_column_is_skipped_only_when_it_is_not_cut() {
    let table = "T1 ball 6\nT2 bull 8 r=1\nT3 drill 5 angle=118\nT4 chamfer 6 angle=90\nT5 flat 4";
    let (mut cut, mut skipped, mut state) = (0, 0, 1u32);
    // xorshift32 (Marsaglia's generator), from 0 to 1.
    let mut any = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        f64::from(state) / f64::from(u32::MAX)
    };
    for tool in crate::tools::parse_table(table).unwrap().values() {
        for _ in 0..20_000 {
            let v = [(); 7].map(|()| any());
            let q0 = [0.0, 0.0, v[0] * 4.0 - 2.0];
            let q1 = [v[1] * 6.0 - 3.0, v[2] * 6.0 - 3.0, v[3] * 4.0 - 2.0];
            let (x, y, old) = (v[4] * 10.0 - 5.0, v[5] * 10.0 - 5.0, v[6] * 6.0 - 2.0);
            let full = lowest(tool, q0, q1, x, y);
            let short = lowest_under(tool, q0, q1, (x, y), old);
            assert_eq!(full.is_some(), short.is_some());
            let cuts = |f: Option<f64>| f.filter(|f| *f < old - 1e-9);
            assert_eq!(cuts(full), cuts(short), "T{} {q0:?} {q1:?}", tool.number);
            cut += usize::from(cuts(full).is_some());
            skipped += usize::from(full != short);
        }
    }
    assert!(cut > 10_000 && skipped > 5_000, "{cut} {skipped}");
}
