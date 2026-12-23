//! Writing mail: the outgoing message, and what a reply or forward starts with.
//!
//! Everything taken from received mail is untrusted. Nothing may add a header
//! line of its own: values with line breaks or control characters are refused
//! or stripped.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::filename::safe_file_name;
use super::parse::{self, Address};
use super::staged::Staged;
use crate::error::AppError;
use crate::gmail::model::Message;

/// Bytes of text per encoded word, which keeps header lines short enough.
const WORD_BYTES: usize = 45;
const MAX_RECIPIENTS: usize = 100;
const MAX_SUBJECT_CHARS: usize = 998;
const MAX_BODY_BYTES: usize = 1024 * 1024;
/// A quoted original beyond this is cut off.
const MAX_QUOTE_CHARS: usize = 100_000;
const MAX_REFERENCES: usize = 20;

/// A checked message, ready to be written out.
#[derive(Debug)]
pub struct Outgoing {
    pub from: Address,
    pub to: Vec<Address>,
    pub cc: Vec<Address>,
    pub bcc: Vec<Address>,
    pub subject: String,
    pub body: String,
}

/// What ties a reply to the message it answers.
#[derive(Debug, Clone, Default)]
pub struct Threading {
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
}

fn invalid(reason: &'static str) -> AppError {
    AppError::InvalidInput(reason)
}

pub(super) fn valid_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    let plain = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| !c.is_whitespace() && !c.is_control() && !"<>()[],;:\\\"@".contains(c))
    };
    email.len() <= 254 && plain(local) && plain(domain) && domain.contains('.')
}

/// Reads a typed recipient field. Every entry must be a usable address.
pub fn recipients(field: &str) -> Result<Vec<Address>, AppError> {
    if field.chars().any(|c| c.is_control() && c != '\t') {
        return Err(invalid("A recipient contains a line break."));
    }
    // People also separate addresses with semicolons.
    let list = parse::addresses(&field.replace(';', ","));
    if list.iter().any(|a| !valid_email(&a.email)) {
        return Err(invalid("Check the recipient addresses."));
    }
    Ok(list)
}

pub fn outgoing(
    from: Address,
    to: &str,
    cc: &str,
    bcc: &str,
    subject: &str,
    body: &str,
) -> Result<Outgoing, AppError> {
    let (to, cc, bcc) = (recipients(to)?, recipients(cc)?, recipients(bcc)?);
    let count = to.len() + cc.len() + bcc.len();
    if count == 0 {
        return Err(invalid("Add at least one recipient."));
    }
    if count > MAX_RECIPIENTS {
        return Err(invalid("Too many recipients."));
    }
    if subject.chars().any(char::is_control) || subject.chars().count() > MAX_SUBJECT_CHARS {
        return Err(invalid("The subject is too long or contains a line break."));
    }
    if body.len() > MAX_BODY_BYTES {
        return Err(invalid("The message is too long."));
    }
    Ok(Outgoing {
        from,
        to,
        cc,
        bcc,
        subject: subject.to_owned(),
        body: body.to_owned(),
    })
}

/// A message still being written: nothing has to be complete yet. Recipients
/// that are not yet usable addresses are left out.
pub fn draft(
    from: Address,
    to: &str,
    cc: &str,
    bcc: &str,
    subject: &str,
    body: &str,
) -> Result<Outgoing, AppError> {
    if body.len() > MAX_BODY_BYTES {
        return Err(invalid("The message is too long."));
    }
    let usable = |field: &str| -> Vec<Address> {
        parse::addresses(&one_line(field).replace(';', ","))
            .into_iter()
            .filter(|a| valid_email(&a.email))
            .take(MAX_RECIPIENTS)
            .collect()
    };
    Ok(Outgoing {
        from,
        to: usable(to),
        cc: usable(cc),
        bcc: usable(bcc),
        subject: one_line(subject).chars().take(MAX_SUBJECT_CHARS).collect(),
        body: body.to_owned(),
    })
}

/// RFC 2047 for anything that is not plain ASCII.
fn header_text(text: &str) -> String {
    if text.is_ascii() && !text.contains("=?") {
        return text.to_owned();
    }
    let mut words = Vec::new();
    let mut chunk = String::new();
    for c in text.chars() {
        if chunk.len() + c.len_utf8() > WORD_BYTES {
            words.push(std::mem::take(&mut chunk));
        }
        chunk.push(c);
    }
    words.push(chunk);
    words
        .iter()
        .map(|w| format!("=?UTF-8?B?{}?=", STANDARD.encode(w)))
        .collect::<Vec<_>>()
        .join("\r\n ")
}

fn mailbox(address: &Address) -> String {
    let name: String = address.name.chars().filter(|c| !c.is_control()).collect();
    if name.is_empty() {
        return address.email.clone();
    }
    let name = if !name.is_ascii() {
        header_text(&name)
    } else {
        format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""))
    };
    format!("{name} <{}>", address.email)
}

fn mailbox_list(list: &[Address]) -> String {
    list.iter().map(mailbox).collect::<Vec<_>>().join(",\r\n ")
}

/// The RFC 5322 message. `message_id` is without angle brackets.
pub fn mime(
    message: &Outgoing,
    message_id: &str,
    threading: &Threading,
    files: &[Staged],
) -> String {
    let mut out = format!("From: {}\r\n", mailbox(&message.from));
    for (name, list) in [
        ("To", &message.to),
        ("Cc", &message.cc),
        // Gmail delivers to these and removes the line.
        ("Bcc", &message.bcc),
    ] {
        if !list.is_empty() {
            out.push_str(&format!("{name}: {}\r\n", mailbox_list(list)));
        }
    }
    out.push_str(&format!("Subject: {}\r\n", header_text(&message.subject)));
    out.push_str(&format!("Message-ID: <{message_id}>\r\n"));
    if let Some(parent) = &threading.in_reply_to {
        out.push_str(&format!("In-Reply-To: {parent}\r\n"));
    }
    if !threading.references.is_empty() {
        out.push_str(&format!(
            "References: {}\r\n",
            threading.references.join("\r\n ")
        ));
    }
    let text = "Content-Type: text/plain; charset=\"UTF-8\"\r\n\
                Content-Transfer-Encoding: base64\r\n\r\n";
    let body = message.body.replace("\r\n", "\n").replace('\n', "\r\n");
    if files.is_empty() {
        out.push_str("MIME-Version: 1.0\r\n");
        out.push_str(text);
        push_base64(&mut out, body.as_bytes());
        return out;
    }
    // Base64 lines never contain a hyphen, so this cannot appear in a part.
    let boundary = format!("relay-{}", message_id.replace('@', "-"));
    out.push_str(&format!(
        "MIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"{boundary}\"\r\n\r\n"
    ));
    out.push_str(&format!("--{boundary}\r\n{text}"));
    push_base64(&mut out, body.as_bytes());
    for file in files {
        let name = safe_file_name(&file.name);
        out.push_str(&format!(
            "--{boundary}\r\nContent-Type: {}\r\nContent-Disposition: attachment; \
             filename=\"{}\"; filename*=UTF-8''{}\r\nContent-Transfer-Encoding: base64\r\n\r\n",
            file.mime,
            ascii_name(&name),
            percent(&name),
        ));
        push_base64(&mut out, &file.bytes);
    }
    out.push_str(&format!("--{boundary}--\r\n"));
    out
}

/// Base64 in lines of 76, each ended by a line break.
fn push_base64(out: &mut String, bytes: &[u8]) {
    let encoded = STANDARD.encode(bytes);
    // Base64 is ASCII, so any byte offset is a character boundary.
    let mut rest = encoded.as_str();
    while !rest.is_empty() {
        let (line, next) = rest.split_at(rest.len().min(76));
        out.push_str(line);
        out.push_str("\r\n");
        rest = next;
    }
}

/// The plain fallback for clients that ignore `filename*`.
fn ascii_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_graphic() && !"\"\\".contains(c) || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// RFC 8187 percent-encoding.
fn percent(name: &str) -> String {
    name.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// `<...>` identifiers from an untrusted header; anything else is ignored.
fn message_ids(value: &str) -> Vec<String> {
    value
        .split('<')
        .skip(1)
        .filter_map(|part| part.split_once('>').map(|(id, _)| id))
        .filter(|id| !id.is_empty() && id.len() <= 250 && id.chars().all(|c| c.is_ascii_graphic()))
        .map(|id| format!("<{id}>"))
        .collect()
}

/// The headers a saved draft already carries.
pub fn draft_threading(draft: &Message) -> Threading {
    let value = |name: &str| parse::header(&draft.payload, name).unwrap_or_default();
    Threading {
        in_reply_to: message_ids(&value("In-Reply-To")).into_iter().next(),
        references: message_ids(&value("References")),
    }
}

/// A saved draft as the compose window shows it.
#[derive(Debug, PartialEq, Eq)]
pub struct Reopened {
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
    /// It has HTML, which saving from here would drop.
    pub formatted: bool,
}

pub fn reopen(draft: &Message) -> Reopened {
    let header = |name: &str| parse::header(&draft.payload, name).unwrap_or_default();
    let list = |name: &str| {
        parse::addresses(&header(name))
            .iter()
            .map(typed)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let content = parse::content(&draft.payload);
    let formatted = content.html.is_some();
    let body = match (content.text, content.html) {
        (Some(text), _) => text.replace("\r\n", "\n"),
        (None, Some(html)) => html_to_text(&html),
        (None, None) => String::new(),
    };
    Reopened {
        to: list("To"),
        cc: list("Cc"),
        bcc: list("Bcc"),
        subject: one_line(&header("Subject")),
        body,
        formatted,
    }
}

pub fn threading(original: &Message) -> Threading {
    let value = |name: &str| parse::header(&original.payload, name).unwrap_or_default();
    let parent = message_ids(&value("Message-ID")).into_iter().next();
    let mut references = message_ids(&value("References"));
    references.extend(parent.clone());
    let skip = references.len().saturating_sub(MAX_REFERENCES);
    references.drain(..skip);
    Threading {
        in_reply_to: parent,
        references,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Reply,
    ReplyAll,
    Forward,
}

/// What the compose window starts with.
#[derive(Debug, PartialEq, Eq)]
pub struct Prefill {
    pub to: String,
    pub cc: String,
    pub subject: String,
    pub body: String,
}

/// An address as it is typed into a recipient field.
fn typed(address: &Address) -> String {
    let name: String = address
        .name
        .chars()
        .filter(|c| !c.is_control() && !"\"<>".contains(*c))
        .collect();
    if name.is_empty() {
        address.email.clone()
    } else if name.contains([',', ';', '@']) {
        format!("\"{name}\" <{}>", address.email)
    } else {
        format!("{name} <{}>", address.email)
    }
}

/// Adds usable addresses not already seen, comparing without letter case.
fn gather(into: &mut Vec<Address>, from: Vec<Address>, seen: &mut Vec<String>) {
    for address in from {
        let key = address.email.to_lowercase();
        if valid_email(&address.email) && !seen.contains(&key) {
            seen.push(key);
            into.push(address);
        }
    }
}

fn one_line(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}

fn prefixed(prefix: &str, subject: &str) -> String {
    let already = subject
        .get(..prefix.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(prefix));
    if already {
        subject.to_owned()
    } else {
        format!("{prefix} {subject}")
    }
}

/// The words of an HTML body, with a line break where a block ends.
pub(super) fn html_to_text(html: &str) -> String {
    let mut marked = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        marked.push_str(&rest[..start]);
        rest = &rest[start..];
        let name: String = rest[1..]
            .chars()
            .take_while(|c| *c == '/' || c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase();
        if matches!(
            name.as_str(),
            "br" | "br/" | "/p" | "/div" | "/tr" | "/li" | "/h1" | "/h2" | "/h3" | "/h4"
        ) {
            marked.push('\n');
        }
        marked.push('<');
        rest = &rest[1..];
    }
    marked.push_str(rest);

    let text = ammonia::Builder::default()
        .tags(std::collections::HashSet::new())
        .clean(&marked)
        .to_string()
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&amp;", "&");

    // Layout tables leave long runs of blank lines.
    let mut out = String::new();
    let mut blank = true;
    for line in text.lines().map(str::trim) {
        if line.is_empty() && blank {
            continue;
        }
        blank = line.is_empty();
        out.push_str(line);
        out.push('\n');
    }
    out.trim_end().to_owned()
}

fn original_text(original: &Message) -> String {
    let content = parse::content(&original.payload);
    let text = match (content.text, content.html) {
        (Some(text), _) => text.replace("\r\n", "\n"),
        (None, Some(html)) => html_to_text(&html),
        (None, None) => String::new(),
    };
    text.trim_end().chars().take(MAX_QUOTE_CHARS).collect()
}

/// `own` is the address of the account that holds the conversation.
pub fn prefill(original: &Message, mode: Mode, own: &str) -> Prefill {
    let header = |name: &str| parse::header(&original.payload, name).unwrap_or_default();
    let list = |name: &str| parse::addresses(&header(name));
    let from = list("From");
    let subject = one_line(&header("Subject"));
    let date = one_line(&header("Date"));
    let who = from.first().map(typed).unwrap_or_default();
    let text = original_text(original);

    if mode == Mode::Forward {
        let to = list("To").iter().map(typed).collect::<Vec<_>>().join(", ");
        return Prefill {
            to: String::new(),
            cc: String::new(),
            subject: prefixed("Fwd:", &subject),
            body: format!(
                "\n\n---------- Forwarded message ----------\nFrom: {who}\nDate: {date}\n\
                 Subject: {subject}\nTo: {to}\n\n{text}"
            ),
        };
    }

    let mine = |a: &Address| a.email.eq_ignore_ascii_case(own);
    // Replying to your own message continues with the people it went to.
    let primary = if from.iter().any(mine) {
        list("To")
    } else {
        let reply_to = list("Reply-To");
        if reply_to.is_empty() { from } else { reply_to }
    };
    let mut seen = vec![own.to_lowercase()];
    let (mut to, mut cc) = (Vec::new(), Vec::new());
    gather(&mut to, primary, &mut seen);
    if mode == Mode::ReplyAll {
        gather(&mut to, list("To"), &mut seen);
        gather(&mut cc, list("Cc"), &mut seen);
    }
    // A note to yourself still needs a recipient.
    if to.is_empty() && cc.is_empty() {
        to.push(Address {
            name: String::new(),
            email: own.to_owned(),
        });
    }
    let join = |list: &[Address]| list.iter().map(typed).collect::<Vec<_>>().join(", ");
    let quoted: String = text
        .lines()
        .map(|line| format!("> {line}\n"))
        .collect::<String>()
        .trim_end()
        .to_owned();
    Prefill {
        to: join(&to),
        cc: join(&cc),
        subject: prefixed("Re:", &subject),
        body: format!("\n\nOn {date}, {who} wrote:\n{quoted}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gmail::model::{Body, Header, Part};
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;

    #[test]
    fn files_make_a_multipart_message_with_safe_names() {
        let message = outgoing(me(), "a@example.test", "", "", "S", "Body").unwrap();
        let files = [Staged::new(
            "Hóa \"đơn\"\r\nBcc: x@y.z.pdf",
            "application/pdf",
            b"abc".to_vec(),
        )];
        let id = "id.relay@example.test";
        let out = mime(&message, id, &Threading::default(), &files);
        let boundary = "relay-id.relay-example.test";
        assert!(out.contains(&format!("multipart/mixed; boundary=\"{boundary}\"")));
        assert!(out.trim_end().ends_with(&format!("--{boundary}--")));
        assert!(out.contains("Content-Type: application/pdf"));
        assert!(out.contains("YWJj"));
        // The name cannot start a header of its own.
        assert!(!out.contains("\r\nBcc:"));
        assert!(!out.contains("\nBcc:"));
        assert!(out.contains("filename*=UTF-8''"));
        assert_eq!(out.matches(&format!("--{boundary}\r\n")).count(), 2);
    }

    #[test]
    fn without_files_the_message_stays_plain_text() {
        let message = outgoing(me(), "a@example.test", "", "", "S", "Body").unwrap();
        let out = mime(
            &message,
            "id.relay@example.test",
            &Threading::default(),
            &[],
        );
        assert!(!out.contains("multipart"));
    }

    fn me() -> Address {
        Address {
            name: "Nghị".into(),
            email: "me@example.test".into(),
        }
    }

    fn original(headers: &[(&str, &str)], mime_type: &str, body: &str) -> Message {
        Message {
            payload: Part {
                mime_type: mime_type.into(),
                headers: headers
                    .iter()
                    .map(|(name, value)| Header {
                        name: (*name).into(),
                        value: (*value).into(),
                    })
                    .collect(),
                body: Body {
                    size: body.len() as u64,
                    data: Some(URL_SAFE_NO_PAD.encode(body)),
                    ..Body::default()
                },
                ..Part::default()
            },
            ..Message::default()
        }
    }

    #[test]
    fn writes_a_utf8_message_that_reads_back() {
        let message = outgoing(
            me(),
            "Doe, Jane <jane@example.test>"
                .replace("Doe, Jane", "\"Doe, Jane\"")
                .as_str(),
            "",
            "hidden@example.test",
            "Chào bạn, đây là một tiêu đề khá dài để phải xuống dòng trong thư",
            "Dòng một\nDòng hai",
        )
        .unwrap();
        let out = mime(
            &message,
            "abc.relay@example.test",
            &Threading::default(),
            &[],
        );
        let (head, body) = out.split_once("\r\n\r\n").unwrap();
        assert!(
            head.contains("To: \"Doe, Jane\" <jane@example.test>\r\n"),
            "{head}"
        );
        assert!(head.contains("Bcc: hidden@example.test\r\n"), "{head}");
        assert!(
            head.contains("Message-ID: <abc.relay@example.test>"),
            "{head}"
        );
        assert!(head.lines().all(|l| l.len() <= 90), "{head}");
        assert!(head.is_ascii(), "{head}");
        let subject = head.split("Subject: ").nth(1).unwrap();
        let subject = subject.split("\r\nMessage-ID").next().unwrap();
        assert_eq!(
            parse::decode_words(&subject.replace("\r\n", "")),
            "Chào bạn, đây là một tiêu đề khá dài để phải xuống dòng trong thư"
        );
        let text = STANDARD.decode(body.replace("\r\n", "")).unwrap();
        assert_eq!(String::from_utf8(text).unwrap(), "Dòng một\r\nDòng hai");
    }

    #[test]
    fn refuses_header_injection_and_bad_recipients() {
        let build = |to: &str, subject: &str| outgoing(me(), to, "", "", subject, "x");
        assert!(build("a@example.test", "ok").is_ok());
        assert!(build("a@example.test\r\nBcc: x@evil.test", "ok").is_err());
        assert!(build("a@example.test", "hi\r\nBcc: x@evil.test").is_err());
        for bad in [
            "",
            "not-an-address",
            "a@b",
            "a b@example.test",
            "a@@example.test",
        ] {
            assert!(build(bad, "ok").is_err(), "{bad}");
        }
        assert_eq!(recipients("a@x.test; b@x.test").unwrap().len(), 2);
    }

    #[test]
    fn a_reply_goes_to_the_sender_and_reply_all_adds_the_others_once() {
        let message = original(
            &[
                ("From", "Alice <alice@example.test>"),
                ("To", "me@example.test, Bob <bob@example.test>"),
                (
                    "Cc",
                    "ME@example.test, bob@example.test, carol@example.test",
                ),
                ("Subject", "Plan"),
                ("Date", "Tue, 8 Dec 2026 10:00:00 +0700"),
            ],
            "text/plain",
            "line one\nline two",
        );
        let reply = prefill(&message, Mode::Reply, "me@example.test");
        assert_eq!(reply.to, "Alice <alice@example.test>");
        assert_eq!(reply.cc, "");
        assert_eq!(reply.subject, "Re: Plan");
        assert!(
            reply.body.ends_with("wrote:\n> line one\n> line two"),
            "{}",
            reply.body
        );

        let all = prefill(&message, Mode::ReplyAll, "me@example.test");
        assert_eq!(all.to, "Alice <alice@example.test>, Bob <bob@example.test>");
        assert_eq!(all.cc, "carol@example.test");
    }

    #[test]
    fn replying_to_your_own_message_goes_to_its_recipients() {
        let message = original(
            &[
                ("From", "me@example.test"),
                ("To", "bob@example.test"),
                ("Subject", "re: Plan"),
            ],
            "text/plain",
            "x",
        );
        let reply = prefill(&message, Mode::Reply, "me@example.test");
        assert_eq!(reply.to, "bob@example.test");
        assert_eq!(reply.subject, "re: Plan");
    }

    #[test]
    fn a_forward_quotes_html_as_text_without_its_scripts() {
        let message = original(
            &[("From", "a@example.test"), ("Subject", "News")],
            "text/html",
            "<style>p{}</style><p>Hello &amp; welcome</p><script>bad()</script><div>Bye</div>",
        );
        let forward = prefill(&message, Mode::Forward, "me@example.test");
        assert_eq!(forward.to, "");
        assert_eq!(forward.subject, "Fwd: News");
        assert!(
            forward.body.ends_with("Hello & welcome\nBye"),
            "{}",
            forward.body
        );
        assert!(!forward.body.contains("bad()"), "{}", forward.body);
    }

    #[test]
    fn threading_keeps_only_well_formed_identifiers() {
        let message = original(
            &[
                ("Message-ID", "<c@x.test>"),
                ("References", "<a@x.test> junk <b b@x.test>\r\n <b@x.test>"),
            ],
            "text/plain",
            "x",
        );
        let threading = threading(&message);
        assert_eq!(threading.in_reply_to.as_deref(), Some("<c@x.test>"));
        assert_eq!(
            threading.references,
            ["<a@x.test>", "<b@x.test>", "<c@x.test>"]
        );
    }
}
