//! What the Okuma reader takes from a line before its words: the comments and the program name.
//! Provenance: ncfacts `okuma-osp-p300` and `okuma-osp-p200m` (as `okuma.rs`) and our own code.

/// The line without its `( )` comments; `None` when a comment is not closed.
pub(crate) fn without_comments(line: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = line;
    while let Some((before, after)) = rest.split_once('(') {
        out.push_str(before);
        out.push(' ');
        rest = after.split_once(')')?.1;
    }
    out.push_str(rest);
    Some(out)
}

/// `O` and 1 to 4 letters or digits, alone in its block.
pub(crate) fn is_program_name(line: &str) -> bool {
    line.strip_prefix(['O', 'o']).is_some_and(|name| {
        (1..=4).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_and_program_names() {
        assert_eq!(without_comments("G0 (a) X1").as_deref(), Some("G0   X1"));
        assert_eq!(without_comments("G0 (a X1"), None);
        for ok in ["O1000", "OABC", "o1"] {
            assert!(is_program_name(ok), "{ok}");
        }
        for no in ["O", "O12345", "O1 G0", "O1-2", "N1"] {
            assert!(!is_program_name(no), "{no}");
        }
    }
}
