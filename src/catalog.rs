//! Every text that a user reads, by id, in the user's language (#33), on the lookup that the
//! CamCraftLabs plugins use (`findings::catalog`, CamCraftLabs#711). The crates `convert`, `sheet`
//! and `web` take their texts from here too. English (catalog/en.rs) is the only catalog so far; a
//! new language is one more file like it and one more line in [`CATALOGS`], and a text that it does
//! not have yet stays English.
//!
//! To add a text: one line in the fragment of its source file (`src/calls.rs` has
//! `src/catalog/en/calls.rs`), `("calls.some_words", "no program O{number}")`, and in the code
//! `tr!("calls.some_words", number = n)`, or `t("calls.some_words")` for a text with no placeholder
//! (`catalog::t` where a local variable is called `t`). A new source file has a new fragment, and
//! nothing else lists it. tests/catalog.rs says what is missing. Rule ids and JSON keys are not
//! texts; for a value that the report holds as a code, [`names`] has the word.
//! Provenance: our own code, in the form of CamCraftLabs `crates/mold/src/catalog.rs`.

use std::fmt::Display;
use std::sync::atomic::{AtomicUsize, Ordering};

use findings::catalog::{Catalogs, Entries, fill};

mod en;
pub mod names;
mod order;

pub const CATALOGS: Catalogs = Catalogs {
    english: en::ENTRIES,
    others: &[],
};

/// The user's language: 0 is English, `n` is the catalog `n - 1` of `CATALOGS.others`.
static LANGUAGE: AtomicUsize = AtomicUsize::new(0);

/// Takes the texts from now on from the catalog of `tag` (`de`, `de-CH`, or a locale such as
/// `de_CH.UTF-8`); a language without a catalog is English.
pub fn set_language(tag: &str) {
    LANGUAGE.store(pick(CATALOGS.others, tag), Ordering::Relaxed);
}

/// The tag of the catalog in use.
pub fn language() -> &'static str {
    let n = LANGUAGE.load(Ordering::Relaxed);
    n.checked_sub(1)
        .and_then(|k| CATALOGS.others.get(k))
        .map_or("en", |(tag, _)| *tag)
}

/// The language of the command line: `--lang <tag>`, else the locale of the environment.
pub fn from_command_line(args: &[String]) -> String {
    let given = args.iter().skip_while(|a| *a != "--lang").nth(1).cloned();
    let set = |name: &&str| std::env::var(name).ok().filter(|v| !v.is_empty());
    given
        .or_else(|| ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(set))
        .unwrap_or_default()
}

/// The number of the catalog of `tag` in `others`, from 1: its own, else the one of its first part
/// (`de` for `de-CH`), else 0 for English. The same choice as `Catalogs::text` makes.
fn pick(others: &[(&str, Entries)], tag: &str) -> usize {
    let tag = tag.split(['.', '@']).next().unwrap_or_default();
    let tag = tag.trim().to_ascii_lowercase().replace('_', "-");
    let first = tag.split('-').next().unwrap_or_default();
    [tag.as_str(), first]
        .iter()
        .find_map(|want| others.iter().position(|(have, _)| have == want))
        .map_or(0, |k| k + 1)
}

/// The text `id`, which has no placeholder.
pub fn t(id: &'static str) -> &'static str {
    CATALOGS.text(language(), id)
}

/// The text `id` with its `{name}` placeholders filled from `args`; [`tr`] is the short form.
pub fn tf(id: &'static str, args: &[(&str, &dyn Display)]) -> String {
    fill(t(id), args)
}

/// `tr!("arc.radii", by = f4(d))`: the text with its placeholders filled.
#[macro_export]
macro_rules! tr {
    ($id:expr $(, $name:ident = $value:expr)* $(,)?) => {
        $crate::catalog::tf($id, &[$((stringify!($name), &$value)),*])
    };
}
pub use crate::tr;

/// A number with one decimal.
pub fn f1(x: impl Display) -> String {
    format!("{x:.1}")
}

/// A number with two decimals.
pub fn f2(x: impl Display) -> String {
    format!("{x:.2}")
}

/// A number with three decimals.
pub fn f3(x: impl Display) -> String {
    format!("{x:.3}")
}

/// A number with four decimals.
pub fn f4(x: impl Display) -> String {
    format!("{x:.4}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_is_found_by_its_tag_or_its_first_part_else_english() {
        let others: &[(&str, Entries)] = &[("de", &[]), ("zh-cn", &[])];
        for (tag, want) in [
            ("de", 1),
            ("de-CH", 1),
            ("de_DE.UTF-8", 1),
            ("de_DE@euro", 1),
            ("zh_CN.UTF-8", 2),
            ("zh-TW", 0),
            ("en-GB", 0),
            ("C.UTF-8", 0),
            ("POSIX", 0),
            ("", 0),
        ] {
            assert_eq!(pick(others, tag), want, "{tag}");
        }
    }

    #[test]
    fn an_unknown_language_is_english() {
        set_language("xx");
        assert_eq!(language(), "en");
        let args = ["a.nc", "--lang", "de"].map(String::from);
        assert_eq!(from_command_line(&args), "de");
    }
}
