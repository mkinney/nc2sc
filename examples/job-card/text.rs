//! Text from a program or a file name in a Markdown page: it is shown as it is written, and never
//! read as Markdown or HTML. Provenance: our own code, from the CommonMark specification 0.31.2
//! (backslash escapes, entities, code spans) and the GitHub Flavored Markdown specification (tables,
//! autolinks).

use gcode_sim::shown::shown;

/// `text` outside a code span: each character with a meaning in a line is escaped.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, c) in text.char_indices() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            // Also right after a backslash, where `\|` would end the cell.
            '|' => out.push_str("&#124;"),
            '\\' | '`' | '*' | '_' | '[' | ']' | '~' => out.extend(['\\', c]),
            // `http://` and `www.` are links also with no brackets.
            ':' if text[i..].starts_with("://") => out.push_str("\\:"),
            '.' if text[..i].to_ascii_lowercase().ends_with("www") => out.push_str("\\."),
            _ => out.push(c),
        }
    }
    out
}

/// `text` can stand between two backticks: nothing in it ends the code span or the table cell.
fn fits_code(text: &str) -> bool {
    !text.trim().is_empty() && !text.contains(['`', '|'])
}

/// A name as code, or as plain text where a code span cannot show it.
pub fn code(name: &str) -> String {
    let name = shown(name);
    if fits_code(&name) {
        format!("`{name}`")
    } else {
        plain(&name)
    }
}

/// A value in a line or a table cell. Our messages quote codes in backticks: those stay code. A
/// quoted text can hold backticks too, and then other parts are the code; whichever they are, each
/// part is shown as it is written.
pub fn md_text(text: &str) -> String {
    let text = shown(text);
    let parts: Vec<&str> = text.split('`').collect();
    let in_pairs = parts.len() % 2 == 1;
    if !in_pairs || !parts.iter().skip(1).step_by(2).all(|p| fits_code(p)) || text.contains("``") {
        return plain(&text);
    }
    let part = |(k, p): (usize, &&str)| match k % 2 {
        0 => plain(p),
        _ => format!("`{p}`"),
    };
    parts.iter().enumerate().map(part).collect()
}

/// A value of an HTML attribute in double quotes, in a Markdown table.
pub fn attribute(text: &str) -> String {
    let mut out = String::new();
    for c in shown(text).chars() {
        match c {
            '&' | '<' | '>' | '"' | '\'' | '|' | '`' | '\\' => {
                out.push_str(&format!("&#{};", u32::from(c)));
            }
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_keeps_its_code_and_all_else_is_text() {
        let ours = "line 3: `G1 X1.` has no F (see p.12), 3.5 mm - T1/T2";
        assert_eq!(md_text(ours), ours);
        assert_eq!(
            md_text("a|b <i> *x* [y](z) & _u_"),
            "a&#124;b &lt;i&gt; \\*x\\* \\[y\\](z) &amp; \\_u\\_"
        );
        assert_eq!(
            md_text("http://a.example WWW.a.example"),
            "http\\://a.example WWW\\.a.example"
        );
        assert_eq!(md_text("two\nlines"), "two\\\\x0alines");
    }

    #[test]
    fn a_backtick_or_a_bar_in_a_quoted_text_opens_nothing() {
        // The quoted text has one backtick of its own.
        assert_eq!(
            md_text("not read: `Q` ![x](y)`"),
            "not read: \\`Q\\` !\\[x\\](y)\\`"
        );
        // It has two: what stands outside a code span is escaped.
        assert_eq!(md_text("`Q` <b> `R`"), "`Q` &lt;b&gt; `R`");
        for text in ["`a|b`", "`a\\|b`", "``x``", "` `"] {
            let out = md_text(text);
            assert!(!out.contains('|') && !out.contains(" `"), "{text}: {out}");
            assert!(out.starts_with("\\`"), "{text}: {out}");
        }
    }

    #[test]
    fn a_name_is_code_or_text() {
        assert_eq!(code("part-4_a.nc"), "`part-4_a.nc`");
        assert_eq!(code("a`b|c.nc"), "a\\`b&#124;c.nc");
        assert_eq!(attribute("a\"b>|c"), "a&#34;b&#62;&#124;c");
    }
}
