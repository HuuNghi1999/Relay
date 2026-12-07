//! Makes untrusted mail HTML safe to display (SECURITY.md §5).
//!
//! This is the first of two layers: the result is also rendered in a sandboxed
//! iframe without scripts and with its own restrictive CSP.

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use ammonia::{Builder, UrlRelative};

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

#[derive(Debug, PartialEq, Eq)]
pub struct Sanitized {
    pub html: String,
    pub blocked_remote_images: u32,
}

pub fn html(input: &str, allow_remote_images: bool) -> Sanitized {
    let blocked = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&blocked);
    let html = {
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
            .url_relative(UrlRelative::Deny)
            .link_rel(Some("noopener noreferrer"))
            .attribute_filter(move |element, attribute, value| {
                let lower = value.trim().to_ascii_lowercase();
                match (element, attribute) {
                    ("img", "src") => {
                        if lower.starts_with("data:image/") && !lower.starts_with("data:image/svg")
                        {
                            Some(Cow::Borrowed(value))
                        } else if lower.starts_with("https:") || lower.starts_with("http:") {
                            // Plain http is never loaded, even after opting in.
                            if allow_remote_images && lower.starts_with("https:") {
                                Some(Cow::Borrowed(value))
                            } else {
                                counter.fetch_add(1, Ordering::Relaxed);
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
            });
        builder.clean(input).to_string()
    };
    Sanitized {
        html,
        blocked_remote_images: blocked.load(Ordering::Relaxed),
    }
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
    fn plain_text_is_never_interpreted() {
        let out = plain_text("<script>x</script>\nline 2");
        assert!(!out.html.contains("<script>"));
        assert!(out.html.contains("line"));
        assert!(out.html.contains("pre-wrap"));
    }
}
