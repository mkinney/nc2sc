//! The file names of the pages: safe in a link, and never the same for two programs of one list
//! (#175). Provenance: our own code; the hash is FNV-1a (public domain, 32 bits).

use std::collections::BTreeSet;
use std::ffi::OsStr;

/// The name of the index page.
pub const INDEX: &str = "index";

/// `stem` in the characters `A-Z a-z 0-9 . _ -`. A name that needs a change gets a number made from
/// all of its bytes, so that two of them (`é`, `è`, or names that are not UTF-8) stay apart.
pub fn slug(stem: &OsStr) -> String {
    let fits = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    let text = stem.to_string_lossy();
    if !text.is_empty() && text.chars().all(fits) {
        return text.into_owned();
    }
    let kept: String = text
        .chars()
        .map(|c| if fits(c) { c } else { '-' })
        .collect();
    let hash = stem.as_encoded_bytes().iter().fold(0x811c_9dc5, |h, b| {
        (h ^ u32::from(*b)).wrapping_mul(0x0100_0193)
    });
    format!("{kept}-{hash:08x}")
}

/// A name for each program of a list, in its order: the second `part` is `part-2`. Capitals make no
/// difference, because some systems keep `Part.md` and `part.md` in one file.
pub fn apart(stems: &[&OsStr]) -> Vec<String> {
    let slugs: Vec<String> = stems.iter().map(|s| slug(s)).collect();
    // A program that is itself called `part-2` keeps its name.
    let own: BTreeSet<String> = slugs.iter().map(|s| s.to_lowercase()).collect();
    let mut taken = BTreeSet::from([INDEX.to_string()]);
    let mut out = Vec::new();
    for s in slugs {
        let mut name = s.clone();
        let mut n = 1;
        while taken.contains(&name.to_lowercase()) || (n > 1 && own.contains(&name.to_lowercase()))
        {
            n += 1;
            name = format!("{s}-{n}");
        }
        taken.insert(name.to_lowercase());
        out.push(name);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_keeps_or_gets_safe_characters() {
        assert_eq!(slug(OsStr::new("first-part_2.a")), "first-part_2.a");
        let (a, b) = (slug(OsStr::new("é")), slug(OsStr::new("è")));
        assert!(a.starts_with("--") && a != b, "{a} {b}");
        let link = slug(OsStr::new("a](b) \"c"));
        let fits = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
        assert!(link.chars().all(fits), "{link}");
    }

    #[test]
    fn equal_names_of_a_list_are_told_apart() {
        let stems = ["part", "part", "Part", "part-2", "index", "other"];
        let names = apart(&stems.map(OsStr::new));
        assert_eq!(
            names,
            ["part", "part-3", "Part-4", "part-2", "index-2", "other"]
        );
    }
}
