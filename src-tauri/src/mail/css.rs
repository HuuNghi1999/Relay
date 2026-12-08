//! Keeps the harmless part of a message's `<style>` blocks (SECURITY.md §5).
//!
//! Nothing from the input is passed through as it is: the result is rebuilt from
//! selectors, media queries and declarations that each match a narrow character
//! set. There is no way to spell `url()`, `@import`, an escape or a closing tag
//! in it. Anything unrecognised is dropped.

/// Style sheets beyond this are cut off.
const MAX_CSS_BYTES: usize = 256 * 1024;

/// Functions a value may call. None of them can load anything.
const SAFE_FUNCTIONS: &[&str] = &["rgb", "rgba", "hsl", "hsla", "calc"];

/// A colour and nothing else: no images, no `url()`, no escapes.
pub(super) fn is_plain_colour(value: &str) -> bool {
    if let Some(hex) = value.strip_prefix('#') {
        return matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit());
    }
    let function = ["rgb(", "rgba(", "hsl(", "hsla("]
        .iter()
        .find_map(|name| value.strip_prefix(name))
        .and_then(|rest| rest.strip_suffix(')'));
    match function {
        Some(args) => args
            .chars()
            .all(|c| c.is_ascii_digit() || " ,.%/".contains(c)),
        None => !value.is_empty() && value.bytes().all(|b| b.is_ascii_alphabetic()),
    }
}

/// The filtered rules of every `<style>` block in `html`, keeping only the
/// `properties` listed. Empty when nothing survives.
pub(super) fn stylesheet(html: &str, properties: &[&str]) -> String {
    let source = without_comments(&style_blocks(html));
    let mut out = String::new();
    rules(&source, properties, true, &mut out);
    out
}

/// The text of the `<style>` elements. A false match only yields text that the
/// filter then has to accept, so this needs no HTML parser.
fn style_blocks(html: &str) -> String {
    // Same byte offsets as `html`.
    let lower = html.to_ascii_lowercase();
    let mut css = String::new();
    let mut from = 0;
    while let Some(tag) = lower[from..].find("<style") {
        let Some(open) = lower[from + tag..].find('>') else {
            break;
        };
        let start = from + tag + open + 1;
        let end = lower[start..]
            .find("</style")
            .map_or(html.len(), |i| start + i);
        let room = MAX_CSS_BYTES.saturating_sub(css.len());
        let mut take = (end - start).min(room);
        while !html.is_char_boundary(start + take) {
            take -= 1;
        }
        css.push_str(&html[start..start + take]);
        css.push('\n');
        from = end;
    }
    css
}

fn without_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        out.push(' ');
        rest = match rest[start + 2..].find("*/") {
            Some(end) => &rest[start + 2 + end + 2..],
            None => "",
        };
    }
    out.push_str(rest);
    // Old mail wraps its rules in HTML comment markers.
    out.replace("<!--", " ").replace("-->", " ")
}

/// Position of the first of `wanted` that is outside quotes and nested braces.
fn find_outside(css: &str, wanted: &[char]) -> Option<usize> {
    let mut quote = None;
    let mut depth = 0usize;
    for (i, c) in css.char_indices() {
        match (quote, c) {
            (Some(q), _) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, _) if depth == 0 && wanted.contains(&c) => return Some(i),
            (None, '{') => depth += 1,
            (None, '}') => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    None
}

fn rules(css: &str, properties: &[&str], media_allowed: bool, out: &mut String) {
    let mut rest = css;
    while let Some(at) = find_outside(rest, &['{', ';']) {
        let prelude = rest[..at].trim();
        if rest.as_bytes()[at] == b';' {
            // A statement such as `@import` or `@charset`.
            rest = &rest[at + 1..];
            continue;
        }
        let after = &rest[at + 1..];
        let Some(close) = find_outside(after, &['}']) else {
            break;
        };
        let body = &after[..close];
        rest = &after[close + 1..];

        if let Some(query) = prelude.strip_prefix("@media") {
            if media_allowed && is_media_query(query) {
                let mut inner = String::new();
                rules(body, properties, false, &mut inner);
                if !inner.is_empty() {
                    out.push_str(&format!("@media {}{{{inner}}}", query.trim()));
                }
            }
        } else if is_selector(prelude) {
            let kept = declarations(body, properties);
            if !kept.is_empty() {
                out.push_str(&format!("{prelude}{{{kept}}}"));
            }
        }
    }
}

fn balanced_quotes(text: &str) -> bool {
    text.matches('"').count().is_multiple_of(2) && text.matches('\'').count().is_multiple_of(2)
}

fn is_media_query(query: &str) -> bool {
    !query.trim().is_empty()
        // The frame is always light, so dark rules would hide text.
        && !query.to_ascii_lowercase().contains("prefers-color-scheme")
        && query
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c.is_ascii_whitespace() || "():,-.".contains(c))
}

fn is_selector(selector: &str) -> bool {
    !selector.is_empty()
        && balanced_quotes(selector)
        && selector.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || c.is_ascii_whitespace()
                || "_-.#,>+~*:=[]()^$|\"'".contains(c)
        })
}

fn is_value(value: &str) -> bool {
    let allowed = !value.is_empty()
        && balanced_quotes(value)
        && value.chars().all(|c| {
            c.is_ascii_alphanumeric() || c.is_ascii_whitespace() || "#%.,-+_!/()\"'".contains(c)
        });
    // Every `(` must belong to a function on the list.
    allowed
        && value.match_indices('(').all(|(at, _)| {
            let name = value[..at]
                .rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                .next()
                .unwrap_or_default();
            SAFE_FUNCTIONS.iter().any(|f| name.eq_ignore_ascii_case(f))
        })
}

fn declarations(body: &str, properties: &[&str]) -> String {
    body.split(';')
        .filter_map(|declaration| {
            let (name, value) = declaration.split_once(':')?;
            let mut name = name.trim().to_ascii_lowercase();
            let value = value.trim();
            // The shorthand can load images; a plain colour is rewritten.
            if name == "background" {
                let lower = value.to_ascii_lowercase();
                let colour = lower.strip_suffix("!important").unwrap_or(&lower).trim();
                if !is_plain_colour(colour) {
                    return None;
                }
                name = "background-color".to_owned();
            }
            (properties.contains(&name.as_str()) && is_value(value))
                .then(|| format!("{name}:{value};"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROPERTIES: &[&str] = &[
        "color",
        "background-color",
        "display",
        "width",
        "font",
        "font-family",
    ];

    fn filter(css: &str) -> String {
        stylesheet(
            &format!("<style type=\"text/css\">{css}</style>"),
            PROPERTIES,
        )
    }

    #[test]
    fn keeps_class_rules_and_media_queries() {
        let out = filter(
            "/* note */ <!-- .a, td > .b:hover { color: #fff !important; background: #0a66c2 } \
             @media only screen and (max-width: 600px) { .m { display:none !important; width:calc(100% - 10px) } } \
             p { font: 14px/1.5 'Segoe UI', Arial } -->",
        );
        assert_eq!(
            out,
            ".a, td > .b:hover{color:#fff !important;background-color:#0a66c2;}\
             @media only screen and (max-width: 600px){.m{display:none !important;width:calc(100% - 10px);}}\
             p{font:14px/1.5 'Segoe UI', Arial;}"
        );
    }

    #[test]
    fn nothing_can_load_a_resource_or_leave_the_element() {
        let hostile = [
            "@import 'https://t.test/a.css';",
            "@import url(https://t.test/a.css);",
            "@font-face { font-family: x; src: url(https://t.test/f) }",
            "a { background: url(https://t.test/p) }",
            "a { background-color: url(https://t.test/p) }",
            r"a { color: u\72l(https://t.test/p) }",
            r"@\69mport 'https://t.test/a.css';",
            "a { width: image-set('https://t.test/p' 1x) }",
            "a { width: expression(alert(1)) }",
            "a { font-family: '</style><img src=https://t.test/p>' }",
            "a[x='</style><script>'] { color: red }",
            "@media screen { @import 'https://t.test/a.css'; a { background: url(//t.test/q) } }",
            "@media screen { @media print { a { color: red } } }",
            "a { content: 'x'; behavior: url(x.htc); position: fixed }",
            "a { color: red",
        ];
        for css in hostile {
            let out = filter(css).to_ascii_lowercase();
            for forbidden in [
                "t.test",
                "@import",
                "url",
                "<",
                "\\",
                "expression",
                "position",
            ] {
                assert!(!out.contains(forbidden), "{forbidden} in {css} -> {out}");
            }
        }
    }

    #[test]
    fn a_brace_inside_a_string_does_not_end_the_rule() {
        let out = filter("a { content: '}'; color: red } b { color: blue }");
        assert_eq!(out, "a{color:red;}b{color:blue;}");
    }

    #[test]
    fn dark_mode_rules_are_dropped() {
        assert_eq!(
            filter("@media (prefers-color-scheme: dark) { p { color: #fff } }"),
            ""
        );
    }

    #[test]
    fn reads_every_block_and_survives_broken_input() {
        let out = stylesheet(
            "<STYLE>a{color:red}</STYLE><p>x</p><style>b{color:blue}",
            PROPERTIES,
        );
        assert_eq!(out, "a{color:red;}b{color:blue;}");
        for broken in [
            "<style",
            "<style>",
            "<style>{{{{",
            "<style>/*",
            "<style>é{é:é}",
        ] {
            assert_eq!(stylesheet(broken, PROPERTIES), "");
        }
    }
}
