//! Turns Gmail message payloads into readable pieces. All input is untrusted:
//! every function must tolerate malformed data without panicking.

use base64::Engine;
use base64::engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD};
use encoding_rs::{Encoding, UTF_8};

use crate::gmail::model::Part;

const MAX_DEPTH: usize = 20;
/// Larger bodies are cut off rather than rendered.
const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub name: String,
    pub email: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    pub filename: String,
    pub mime_type: String,
    pub size: u64,
    /// For a separate request, when the content is not in the message.
    pub attachment_id: Option<String>,
    /// URL-safe base64 of a small attachment held in the message itself.
    pub inline: Option<String>,
}

#[derive(Debug, Default)]
pub struct Content {
    pub html: Option<String>,
    pub text: Option<String>,
    pub attachments: Vec<Attachment>,
}

/// Case-insensitive header lookup, with RFC 2047 words decoded.
pub fn header(part: &Part, name: &str) -> Option<String> {
    part.headers
        .iter()
        .find(|h| h.name.eq_ignore_ascii_case(name))
        .map(|h| decode_words(&h.value))
}

/// Decodes `=?charset?B|Q?...?=` sequences; anything malformed is kept as is.
pub fn decode_words(input: &str) -> String {
    let mut out = String::new();
    let mut rest = input;
    let mut previous_was_word = false;
    while let Some(start) = rest.find("=?") {
        let (before, candidate) = rest.split_at(start);
        match decode_one(candidate) {
            Some((decoded, used)) => {
                // Whitespace between two encoded words is not part of the text.
                if !(previous_was_word && before.trim().is_empty()) {
                    out.push_str(before);
                }
                out.push_str(&decoded);
                rest = &candidate[used..];
                previous_was_word = true;
            }
            None => {
                out.push_str(before);
                out.push_str("=?");
                rest = &candidate[2..];
                previous_was_word = false;
            }
        }
    }
    out.push_str(rest);
    out
}

fn decode_one(word: &str) -> Option<(String, usize)> {
    let inner = word.strip_prefix("=?")?;
    let (charset, inner_rest) = inner.split_once('?')?;
    let (encoding, payload_rest) = inner_rest.split_once('?')?;
    let end = payload_rest.find("?=")?;
    let payload = &payload_rest[..end];
    let used = 2 + charset.len() + 1 + encoding.len() + 1 + end + 2;
    let bytes = match encoding {
        "B" | "b" => STANDARD_NO_PAD.decode(payload.trim_end_matches('=')).ok()?,
        "Q" | "q" => decode_q(payload),
        _ => return None,
    };
    // A charset may carry a language suffix ("utf-8*en").
    let label = charset.split('*').next().unwrap_or(charset);
    let encoding = Encoding::for_label(label.as_bytes()).unwrap_or(UTF_8);
    Some((encoding.decode(&bytes).0.into_owned(), used))
}

fn decode_q(payload: &str) -> Vec<u8> {
    let bytes = payload.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'_' => out.push(b' '),
            b'=' => {
                let hex = bytes
                    .get(i + 1..i + 3)
                    .and_then(|h| std::str::from_utf8(h).ok())
                    .and_then(|h| u8::from_str_radix(h, 16).ok());
                match hex {
                    Some(byte) => {
                        out.push(byte);
                        i += 2;
                    }
                    None => out.push(b'='),
                }
            }
            other => out.push(other),
        }
        i += 1;
    }
    out
}

/// Splits an address list, respecting quoted display names.
pub fn addresses(value: &str) -> Vec<Address> {
    let mut items = Vec::new();
    let mut current = String::new();
    let (mut quoted, mut angled) = (false, false);
    for c in value.chars() {
        match c {
            '"' => quoted = !quoted,
            '<' if !quoted => angled = true,
            '>' if !quoted => angled = false,
            ',' if !quoted && !angled => {
                items.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(c);
    }
    items.push(current);
    items.iter().filter_map(|item| address(item)).collect()
}

fn address(item: &str) -> Option<Address> {
    let item = item.trim();
    if item.is_empty() {
        return None;
    }
    // The last <...> is the real address; a display name may contain others.
    if let Some(open) = item.rfind('<')
        && let Some(close) = item[open..].find('>')
    {
        let email = item[open + 1..open + close].trim().to_owned();
        let name = item[..open].trim().trim_matches('"').trim().to_owned();
        return Some(Address { name, email });
    }
    Some(Address {
        name: String::new(),
        email: item.to_owned(),
    })
}

fn body_text(part: &Part) -> Option<String> {
    let data = part.body.data.as_deref()?;
    let mut bytes = URL_SAFE_NO_PAD.decode(data.trim_end_matches('=')).ok()?;
    bytes.truncate(MAX_BODY_BYTES);
    let charset = header(part, "Content-Type").and_then(|v| {
        v.split(';')
            .filter_map(|p| p.trim().split_once('='))
            .find(|(k, _)| k.eq_ignore_ascii_case("charset"))
            .map(|(_, v)| v.trim_matches('"').to_owned())
    });
    let encoding = charset
        .and_then(|c| Encoding::for_label(c.as_bytes()))
        .unwrap_or(UTF_8);
    Some(encoding.decode(&bytes).0.into_owned())
}

/// Walks the MIME tree: first HTML and plain bodies, plus attachment metadata.
pub fn content(payload: &Part) -> Content {
    let mut out = Content::default();
    walk(payload, &mut out, 0);
    out
}

fn walk(part: &Part, out: &mut Content, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    if !part.filename.is_empty() {
        out.attachments.push(Attachment {
            filename: decode_words(&part.filename),
            mime_type: part.mime_type.clone(),
            size: part.body.size,
            attachment_id: part.body.attachment_id.clone(),
            inline: part.body.data.clone(),
        });
        return;
    }
    match part.mime_type.to_ascii_lowercase().as_str() {
        "text/html" if out.html.is_none() => out.html = body_text(part),
        "text/plain" if out.text.is_none() => out.text = body_text(part),
        _ => {}
    }
    for child in &part.parts {
        walk(child, out, depth + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gmail::model::{Body, Header};

    fn leaf(mime: &str, content_type: &str, bytes: &[u8]) -> Part {
        Part {
            mime_type: mime.into(),
            headers: vec![Header {
                name: "Content-Type".into(),
                value: content_type.into(),
            }],
            body: Body {
                size: bytes.len() as u64,
                data: Some(URL_SAFE_NO_PAD.encode(bytes)),
                ..Body::default()
            },
            ..Part::default()
        }
    }

    #[test]
    fn decodes_encoded_words_including_vietnamese() {
        // "Chào bạn" in UTF-8, base64.
        assert_eq!(decode_words("=?UTF-8?B?Q2jDoG8gYuG6oW4=?="), "Chào bạn");
        assert_eq!(
            decode_words("=?utf-8?Q?Ch=C3=A0o_b=E1=BA=A1n?="),
            "Chào bạn"
        );
        assert_eq!(
            decode_words("Re: =?utf-8?Q?a?= =?utf-8?Q?b?= end"),
            "Re: ab end"
        );
    }

    #[test]
    fn leaves_malformed_encoded_words_alone() {
        for input in [
            "=?",
            "=?utf-8?X?abc?=",
            "a =? b",
            "=?utf-8?B?!!!?=",
            "plain",
        ] {
            assert_eq!(decode_words(input), input);
        }
    }

    #[test]
    fn parses_address_lists_with_quoted_commas() {
        let list = addresses(r#""Doe, Jane" <jane@example.test>, bob@example.test"#);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "Doe, Jane");
        assert_eq!(list[0].email, "jane@example.test");
        assert_eq!(list[1].email, "bob@example.test");
    }

    #[test]
    fn a_spoofed_address_in_the_display_name_does_not_win() {
        let list = addresses("\"ceo@bank.test <ceo@bank.test>\" <attacker@evil.test>");
        assert_eq!(list[0].email, "attacker@evil.test");
    }

    #[test]
    fn walks_a_multipart_message() {
        let mut file = leaf("application/pdf", "application/pdf", b"%PDF");
        file.filename = "bill.pdf".into();
        let root = Part {
            mime_type: "multipart/mixed".into(),
            parts: vec![
                Part {
                    mime_type: "multipart/alternative".into(),
                    parts: vec![
                        leaf(
                            "text/plain",
                            "text/plain; charset=utf-8",
                            "xin chào".as_bytes(),
                        ),
                        leaf("text/html", "text/html; charset=utf-8", b"<p>hi</p>"),
                    ],
                    ..Part::default()
                },
                file,
            ],
            ..Part::default()
        };
        let c = content(&root);
        assert_eq!(c.text.as_deref(), Some("xin chào"));
        assert_eq!(c.html.as_deref(), Some("<p>hi</p>"));
        assert_eq!(c.attachments[0].filename, "bill.pdf");
    }

    #[test]
    fn respects_the_declared_charset() {
        let part = leaf(
            "text/plain",
            "text/plain; charset=\"iso-8859-1\"",
            &[0x63, 0x61, 0x66, 0xE9],
        );
        assert_eq!(content(&part).text.as_deref(), Some("café"));
    }

    #[test]
    fn deeply_nested_or_broken_input_does_not_panic() {
        let mut part = leaf("text/plain", "", b"x");
        for _ in 0..200 {
            part = Part {
                mime_type: "multipart/mixed".into(),
                parts: vec![part],
                ..Part::default()
            };
        }
        assert!(content(&part).text.is_none());
        let broken = Part {
            mime_type: "text/plain".into(),
            body: Body {
                size: 1,
                data: Some("***".into()),
                ..Body::default()
            },
            ..Part::default()
        };
        assert!(content(&broken).text.is_none());
    }
}
