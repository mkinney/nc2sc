//! The block skip of the Okuma OSP reader with a sequence name before the slash (`N1 /G0`) or a
//! switch number after it (`/2 G0`) (#114).
//! Provenance: the forms are from #114, which cites the Programming Manual 5228-E-R9 p.8 (PDF p.20,
//! ncfacts `okuma-osp-p200m`, `/`); our own code.

use nc_lint::token::{Block, tokenize};

/// Up to the slash, a sequence name `N<digits>` (or nothing); after it, one switch number 1 to 3
/// that is not the start of a longer number, or nothing. `None`: not a block skip of this kind.
fn parts(line: &str) -> Option<(&str, &str)> {
    let (before, after) = line.split_once('/')?;
    let name = before.trim();
    let digits = name.strip_prefix(['N', 'n']);
    if !name.is_empty()
        && !digits.is_some_and(|d| !d.is_empty() && d.bytes().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    let rest = match after.strip_prefix(['1', '2', '3']) {
        Some(rest) if rest.starts_with(|c: char| c.is_ascii_digit() || c == '.') => return None,
        Some(rest) => rest,
        None => after,
    };
    let plain = name.is_empty() && rest.len() == after.len();
    (!plain).then_some((name, rest))
}

/// The block, read again as `/N1 G0 X5.` when it has one of these forms: the form that the reader
/// takes with its `block-skip` warning.
pub(crate) fn plain(b: Block) -> Block {
    let Some((name, rest)) = parts(&b.text) else {
        return b;
    };
    let read = tokenize(&format!("/{name} {rest}")).into_iter().next();
    read.map_or(b.clone(), |block| Block {
        line: b.line,
        ..block
    })
}

#[cfg(test)]
mod tests {
    use super::parts;

    #[test]
    fn a_name_before_the_slash_and_one_switch_after_it() {
        assert_eq!(parts("N1 /G0 X5."), Some(("N1", "G0 X5.")));
        assert_eq!(parts("/2 G0"), Some(("", " G0")));
        assert_eq!(parts(" N10/3G0"), Some(("N10", "G0")));
        for no in [
            "/G0 X5.",
            "G0 X5.",
            "/4 G0",
            "/0 G0",
            "/12 G0",
            "/1.5 G0",
            "N1 G0 /X5.",
            "N /G0",
            "NLAP /G0",
            "(a/b) G0",
        ] {
            assert_eq!(parts(no), None, "{no}");
        }
    }
}
