//! Makes untrusted mail HTML safe to display (SECURITY.md §5).
//!
//! This is the first of two layers: the result is also rendered in a sandboxed
//! iframe without scripts and with its own restrictive CSP.

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use ammonia::{Builder, UrlRelative};

use super::css::{self, is_plain_colour};

/// CSS properties that cannot load resources, overlay the app, or run code.
const SAFE_STYLES: &[&str] = &[
    "color",
    "background-color",
    "font",
    "font-family",
    "font-size",
    "font-style",
    "font-weight",
    "line-height",
    "letter-spacing",
    "text-align",
    "text-decoration",
    "text-transform",
    "vertical-align",
    "white-space",
    "margin",
    "margin-top",
    "margin-right",
    "margin-bottom",
    "margin-left",
    "padding",
    "padding-top",
    "padding-right",
    "padding-bottom",
    "padding-left",
    "border",
    "border-top",
    "border-right",
    "border-bottom",
    "border-left",
    "border-radius",
    "border-collapse",
    "border-spacing",
    "width",
    "max-width",
    "min-width",
    "height",
    "display",
];

/// Further properties for mail that is not spam. Newsletters rely on them to
/// hide preview text. Spam stays without them, so that a sender cannot use
/// them to hide the written-out address of a link.
const HIDING_STYLES: &[&str] = &[
    "max-height",
    "min-height",
    "overflow",
    "opacity",
    "visibility",
];

/// Rewrites `background: <colour>` as `background-color`, which is allowed. The
/// shorthand itself is not, because it can load images.
fn colour_backgrounds(style: &str) -> String {
    style
        .split(';')
        .map(|declaration| {
            if let Some((name, value)) = declaration.split_once(':')
                && name.trim().eq_ignore_ascii_case("background")
            {
                let lower = value.trim().to_ascii_lowercase();
                let colour = lower.strip_suffix("!important").unwrap_or(&lower).trim();
                if is_plain_colour(colour) {
                    return format!("background-color:{}", value.trim());
                }
            }
            declaration.to_owned()
        })
        .collect::<Vec<_>>()
        .join(";")
}

#[derive(Debug, PartialEq, Eq)]
pub struct Sanitized {
    pub html: String,
    pub blocked_remote_images: u32,
}

/// The rules every mail body goes through.
fn builder() -> Builder<'static> {
    let mut builder = Builder::default();
    builder
        .add_tags(["font", "center", "u", "s"])
        .add_generic_attributes(["style", "align", "valign", "dir"])
        .add_tag_attributes(
            "table",
            ["width", "cellpadding", "cellspacing", "border", "bgcolor"],
        )
        .add_tag_attributes("td", ["width", "height", "bgcolor", "colspan", "rowspan"])
        .add_tag_attributes("th", ["width", "height", "bgcolor", "colspan", "rowspan"])
        .add_tag_attributes("tr", ["bgcolor"])
        .add_tag_attributes("font", ["color", "face", "size"])
        .add_tag_attributes("img", ["width", "height", "alt", "src"])
        .filter_style_properties(SAFE_STYLES.iter().copied().collect::<HashSet<_>>())
        .url_schemes(HashSet::from(["http", "https", "mailto", "data"]))
        // Relative URLs would resolve against the app itself.
        .url_relative(UrlRelative::Deny);
    builder
}

/// What an attribute of a mail body may keep. Blocked images are counted.
fn filter_attribute<'v>(
    element: &str,
    attribute: &str,
    value: &'v str,
    allow_remote_images: bool,
    blocked: &AtomicU32,
) -> Option<Cow<'v, str>> {
    let lower = value.trim().to_ascii_lowercase();
    match (element, attribute) {
        ("img", "src") => {
            if lower.starts_with("data:image/") && !lower.starts_with("data:image/svg") {
                Some(Cow::Borrowed(value))
            } else if lower.starts_with("https:") || lower.starts_with("http:") {
                // Plain http is never loaded, even after opting in.
                if allow_remote_images && lower.starts_with("https:") {
                    Some(Cow::Borrowed(value))
                } else {
                    blocked.fetch_add(1, Ordering::Relaxed);
                    None
                }
            } else {
                None
            }
        }
        // `data:` is only ever acceptable for images.
        (_, "href") if lower.starts_with("data:") => None,
        _ => Some(Cow::Borrowed(value)),
    }
}

pub fn html(input: &str, allow_remote_images: bool) -> Sanitized {
    let blocked = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&blocked);
    let properties: Vec<&str> = SAFE_STYLES.iter().chain(HIDING_STYLES).copied().collect();
    let body = builder()
        .link_rel(Some("noopener noreferrer"))
        .filter_style_properties(properties.iter().copied().collect())
        // For the rules of the message's own style sheet to match.
        .add_generic_attributes(["class"])
        .attribute_filter(move |element, attribute, value| {
            if attribute == "style" {
                return Some(Cow::Owned(colour_backgrounds(value)));
            }
            filter_attribute(element, attribute, value, allow_remote_images, &counter)
        })
        .clean(input)
        .to_string();
    // ammonia drops `<style>` blocks; what is safe in them is rebuilt here.
    let rules = css::stylesheet(input, &properties);
    let html = if rules.is_empty() {
        body
    } else {
        format!("<style>{rules}</style>{body}")
    };
    Sanitized {
        html,
        blocked_remote_images: blocked.load(Ordering::Relaxed),
    }
}

/// HTML of a message Gmail marked as spam: remote images are never loaded and
/// nothing can be clicked. Each link becomes plain text followed by its real
/// address.
pub fn spam_html(input: &str) -> Sanitized {
    let blocked = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&blocked);
    // First pass: normalize, leaving anchors as exactly `<a>` or `<a href="…">`
    // and no `<` inside any attribute, so the rewrite below can rely on it.
    let cleaned = builder()
        .link_rel(None)
        .attribute_filter(move |element, attribute, value| {
            if element == "a" {
                return (attribute == "href")
                    .then(|| real_address(value))
                    .flatten()
                    .map(Cow::Owned);
            }
            if value.contains(['<', '>']) {
                return None;
            }
            filter_attribute(element, attribute, value, false, &counter)
        })
        .clean(input)
        .to_string();
    // Last pass: whatever the rewrite produced, no anchor can survive this.
    let html = builder()
        .link_rel(None)
        .rm_tags(["a", "area", "map"])
        .add_allowed_classes("span", ["rl-link"])
        .add_allowed_classes("code", ["rl-link-address"])
        .clean(&spell_out_links(&cleaned))
        .to_string();
    Sanitized {
        html,
        blocked_remote_images: blocked.load(Ordering::Relaxed),
    }
}

/// The address a link really leads to, in ASCII: look-alike domain names show
/// as punycode and invisible or right-to-left characters are percent-encoded.
fn real_address(href: &str) -> Option<String> {
    let url = url::Url::parse(href.trim()).ok()?;
    matches!(url.scheme(), "http" | "https" | "mailto")
        .then(|| url.as_str().replace('<', "%3C").replace('>', "%3E"))
}

/// Writes each link's address after its text. Expects the output of the first
/// pass of [`spam_html`], where every `<` starts a tag.
fn spell_out_links(html: &str) -> String {
    const OPEN: &str = "<a href=\"";
    let mut out = String::with_capacity(html.len());
    let mut open: Vec<Option<&str>> = Vec::new();
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        if let Some((address, after)) = rest.strip_prefix(OPEN).and_then(|r| r.split_once("\">")) {
            open.push(Some(address));
            out.push_str("<span class=\"rl-link\">");
            rest = after;
        } else if let Some(after) = rest.strip_prefix("<a>") {
            open.push(None);
            out.push_str("<span>");
            rest = after;
        } else if let Some(after) = rest.strip_prefix("</a>") {
            out.push_str("</span>");
            if let Some(Some(address)) = open.pop() {
                // Still entity-escaped from the first pass, so safe as text.
                out.push_str(" <code class=\"rl-link-address\">");
                out.push_str(address);
                out.push_str("</code>");
            }
            rest = after;
        } else {
            out.push('<');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

/// Plain text shown as text: every character escaped, line breaks kept.
pub fn plain_text(input: &str) -> Sanitized {
    Sanitized {
        html: format!(
            "<div style=\"white-space:pre-wrap\">{}</div>",
            ammonia::clean_text(input)
        ),
        blocked_remote_images: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean(input: &str) -> String {
        html(input, false).html.to_ascii_lowercase()
    }

    #[test]
    fn removes_everything_that_can_execute_or_submit() {
        let hostile = [
            "<script>alert(1)</script>",
            "<img src=x onerror=alert(1)>",
            "<a href=\"javascript:alert(1)\">x</a>",
            "<a href=\" JaVaScRiPt:alert(1)\">x</a>",
            "<iframe src=\"https://evil.test\"></iframe>",
            "<object data=\"x\"></object><embed src=\"x\">",
            "<form action=\"https://evil.test\"><input name=p><button>go</button></form>",
            "<meta http-equiv=\"refresh\" content=\"0;url=https://evil.test\">",
            "<base href=\"https://evil.test/\"><link rel=stylesheet href=\"https://evil.test/a.css\">",
            "<svg onload=alert(1)><a href=\"javascript:1\">s</a></svg>",
            "<div onclick=\"alert(1)\">d</div>",
            "<a href=\"data:text/html,<script>alert(1)</script>\">d</a>",
            "<style>@import 'https://evil.test/x.css'; body{background:url(https://evil.test/p)}</style>",
        ];
        for input in hostile {
            let out = clean(input);
            for forbidden in [
                "<script",
                "onerror",
                "onload",
                "onclick",
                "javascript:",
                "<iframe",
                "<object",
                "<embed",
                "<form",
                "<input",
                "<button",
                "<meta",
                "<base",
                "<link",
                "@import",
                "data:text/html",
            ] {
                assert!(
                    !out.contains(forbidden),
                    "{forbidden} survived in {input} -> {out}"
                );
            }
        }
    }

    #[test]
    fn css_cannot_load_resources_or_cover_the_screen() {
        let out = clean(
            "<div style=\"color:red;background-image:url(https://t.test/p);background:url(//t.test/q);position:fixed;z-index:9\">x</div>",
        );
        assert!(out.contains("color:red"));
        for forbidden in ["url(", "t.test", "position", "z-index"] {
            assert!(!out.contains(forbidden), "{forbidden} in {out}");
        }
    }

    #[test]
    fn hidden_preview_text_stays_hidden() {
        let out = clean(
            "<div style=\"max-height:0;overflow:hidden;opacity:0;visibility:hidden\">preview</div>",
        );
        for kept in [
            "max-height:0",
            "overflow:hidden",
            "opacity:0",
            "visibility:hidden",
        ] {
            assert!(out.contains(kept), "{kept} missing in {out}");
        }
    }

    #[test]
    fn spam_cannot_use_the_hiding_properties() {
        let out = spam_html(
            "<div style=\"max-height:0;overflow:hidden;opacity:0;visibility:hidden;background:red\">x</div>",
        )
        .html;
        for removed in [
            "max-height",
            "overflow",
            "opacity",
            "visibility",
            "background",
        ] {
            assert!(!out.contains(removed), "{removed} in {out}");
        }
    }

    #[test]
    fn background_keeps_a_plain_colour_only() {
        for colour in [
            "#0a66c2",
            "#FFF",
            "white",
            "rgb(10, 102, 194)",
            "red !important",
        ] {
            let out = clean(&format!("<div style=\"background: {colour}\">x</div>"));
            assert!(out.contains("background-color:"), "{colour} -> {out}");
        }
        for hostile in [
            "url(https://t.test/p)",
            "#fff url(https://t.test/p)",
            r"u\72l(https://t.test/p)",
            "image-set('https://t.test/p' 1x)",
            "rgb(url(https://t.test/p))",
            "var(--x)",
        ] {
            let out = clean(&format!("<div style=\"background: {hostile}\">x</div>"));
            assert!(!out.contains("background"), "{hostile} -> {out}");
            assert!(!out.contains("t.test"), "{hostile} -> {out}");
        }
    }

    #[test]
    fn the_message_style_sheet_is_filtered_and_applied_by_class() {
        let out = html(
            "<head><style>.hide{display:none}a{background:url(https://t.test/p)}</style></head>             <div class=\"hide\">x</div>",
            true,
        )
        .html;
        assert!(
            out.starts_with("<style>.hide{display:none;}</style>"),
            "{out}"
        );
        assert!(out.contains("class=\"hide\""), "{out}");
        assert!(!out.contains("t.test"), "{out}");
    }

    #[test]
    fn spam_gets_no_style_sheet_and_no_classes() {
        let out = spam_html("<style>code{display:none}</style><div class=\"hide\">x</div>").html;
        assert!(!out.contains("<style"), "{out}");
        assert!(!out.contains("class="), "{out}");
    }

    #[test]
    fn remote_images_are_blocked_and_counted_by_default() {
        let input = "<img src=\"https://t.test/pixel.gif\"><img src=\"http://t.test/a.png\">\
                     <img src=\"//t.test/b.png\"><img srcset=\"https://t.test/c.png 2x\">";
        let out = html(input, false);
        assert_eq!(out.blocked_remote_images, 2);
        assert!(!out.html.contains("t.test"), "{}", out.html);
    }

    #[test]
    fn opting_in_loads_https_images_only() {
        let out = html(
            "<img src=\"https://i.test/a.png\"><img src=\"http://i.test/b.png\">",
            true,
        );
        assert!(out.html.contains("https://i.test/a.png"));
        assert!(!out.html.contains("http://i.test/b.png"));
        assert_eq!(out.blocked_remote_images, 1);
    }

    #[test]
    fn keeps_safe_inline_images_and_links() {
        let out = html(
            "<img src=\"data:image/png;base64,AAAA\"><a href=\"https://ok.test/\">ok</a><img src=\"data:image/svg+xml;base64,AA\">",
            false,
        );
        assert!(out.html.contains("data:image/png"));
        assert!(!out.html.contains("svg"));
        assert!(out.html.contains("href=\"https://ok.test/\""));
        assert!(out.html.contains("noopener"));
    }

    #[test]
    fn spam_links_become_text_followed_by_the_real_address() {
        let out = spam_html(
            "<p><a href=\"https://evil.test/login?a=1&b=2\" style=\"color:red\">https://bank.test</a></p>\
             <a href=\"mailto:x@evil.test\">write</a>",
        )
        .html;
        assert!(!out.contains("<a"), "{out}");
        assert!(!out.contains("href"), "{out}");
        assert!(
            out.contains(
                "<span class=\"rl-link\">https://bank.test</span> \
                 <code class=\"rl-link-address\">https://evil.test/login?a=1&amp;b=2</code>"
            ),
            "{out}"
        );
        assert!(out.contains(">mailto:x@evil.test</code>"), "{out}");
    }

    #[test]
    fn spam_addresses_cannot_disguise_themselves() {
        // A Cyrillic "а" in the domain and a right-to-left override in the path.
        let out = spam_html("<a href=\"https://p\u{430}ypal.test/\u{202e}gpj\">go</a>").html;
        assert!(out.contains("https://xn--"), "{out}");
        assert!(out.contains("%E2%80%AE"), "{out}");
        assert!(out.is_ascii(), "{out}");
    }

    #[test]
    fn nothing_in_spam_can_be_clicked() {
        let hostile = [
            "<a href=\"https://a.test/\"><table><tr><td><a href=\"https://b.test/\">x</a></td></tr></table></a>",
            "<img alt=\"</a><a href='https://c.test/'>\" src=\"data:image/png;base64,AAAA\">",
            "<div title='<a href=\"https://d.test/\">'>x</div>",
            "<a href='https://e.test/\"><a href=\"https://f.test/'>x</a>",
            "<map name=m><area href=\"https://g.test/\"></map><img usemap=\"#m\">",
            "<a href=\"javascript:alert(1)\">x</a><a href=\"/relative\">y</a><a>z</a>",
            "<a href=\"https://h.test/\">never closed",
        ];
        for input in hostile {
            let out = spam_html(input).html.to_ascii_lowercase();
            for forbidden in ["<a ", "<a>", "<area", "<map", " href=", "javascript:"] {
                assert!(!out.contains(forbidden), "{forbidden} in {input} -> {out}");
            }
        }
    }

    #[test]
    fn spam_never_loads_remote_images() {
        let out = spam_html(
            "<a href=\"https://a.test/\"><img src=\"https://t.test/p.gif\"></a><img src=\"data:image/png;base64,AAAA\">",
        );
        assert_eq!(out.blocked_remote_images, 1);
        assert!(!out.html.contains("t.test"), "{}", out.html);
        assert!(out.html.contains("data:image/png"), "{}", out.html);
    }

    #[test]
    fn senders_cannot_imitate_the_address_markup() {
        let out = spam_html("<code class=\"rl-link-address\">https://bank.test</code>").html;
        assert!(!out.contains("class="), "{out}");
    }

    #[test]
    fn plain_text_is_never_interpreted() {
        let out = plain_text("<script>x</script>\nline 2");
        assert!(!out.html.contains("<script>"));
        assert!(out.html.contains("line"));
        assert!(out.html.contains("pre-wrap"));
    }
}
