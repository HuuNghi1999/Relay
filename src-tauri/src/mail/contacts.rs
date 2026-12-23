//! Who to suggest while an address is typed: the people in the account's own
//! mail. Kept in memory only and never logged.

use std::collections::{HashMap, HashSet};

use super::{compose, parse};
use crate::gmail::model::Message;

/// Most addresses offered for one account.
pub const MAX_CONTACTS: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contact {
    pub name: String,
    pub email: String,
}

#[derive(Default)]
struct Seen {
    name: String,
    /// When the name was last taken from a message.
    named_at: i64,
    written_to: u32,
    last: i64,
}

/// People written to come first, the most often first; then everyone else,
/// the most recent first. `own` is left out, as are addresses nobody answers.
pub fn rank<'a>(messages: impl IntoIterator<Item = &'a Message>, own: &str) -> Vec<Contact> {
    let own = own.to_lowercase();
    let mut ids = HashSet::new();
    let mut people: HashMap<String, Seen> = HashMap::new();
    for message in messages {
        let has = |label: &str| message.label_ids.iter().any(|l| l == label);
        if has("SPAM") || has("TRASH") || !ids.insert(message.id.as_str()) {
            continue;
        }
        let at = message.internal_date.parse().unwrap_or(0);
        let sent = has("SENT");
        for header in ["From", "To", "Cc", "Bcc"] {
            let Some(value) = parse::header(&message.payload, header) else {
                continue;
            };
            for address in parse::addresses(&value) {
                let key = address.email.to_lowercase();
                if key == own || !compose::valid_email(&address.email) || unanswered(&key) {
                    continue;
                }
                let person = people.entry(key).or_default();
                if sent && header != "From" {
                    person.written_to += 1;
                }
                person.last = person.last.max(at);
                if !address.name.is_empty() && (person.name.is_empty() || at >= person.named_at) {
                    person.name = address.name;
                    person.named_at = at;
                }
            }
        }
    }
    let mut ordered: Vec<(String, Seen)> = people.into_iter().collect();
    ordered.sort_by(|(a_email, a), (b_email, b)| {
        (b.written_to, b.last)
            .cmp(&(a.written_to, a.last))
            .then_with(|| a_email.cmp(b_email))
    });
    ordered
        .into_iter()
        .take(MAX_CONTACTS)
        .map(|(email, seen)| Contact {
            name: seen.name,
            email,
        })
        .collect()
}

fn unanswered(email: &str) -> bool {
    let local = email.split('@').next().unwrap_or_default();
    let plain: String = local.chars().filter(char::is_ascii_alphanumeric).collect();
    plain.contains("noreply") || plain.contains("donotreply")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gmail::model::{Header, Part};

    fn message(id: &str, date: i64, labels: &[&str], headers: &[(&str, &str)]) -> Message {
        Message {
            id: id.into(),
            label_ids: labels.iter().map(|l| (*l).to_owned()).collect(),
            internal_date: date.to_string(),
            payload: Part {
                headers: headers
                    .iter()
                    .map(|(name, value)| Header {
                        name: (*name).into(),
                        value: (*value).into(),
                    })
                    .collect(),
                ..Part::default()
            },
            ..Message::default()
        }
    }

    fn emails(found: &[Contact]) -> Vec<&str> {
        found.iter().map(|c| c.email.as_str()).collect()
    }

    #[test]
    fn people_written_to_come_before_people_who_only_wrote() {
        let mail = [
            message("1", 50, &["INBOX"], &[("From", "New <new@x.test>")]),
            message("2", 10, &["SENT"], &[("To", "Once <once@x.test>")]),
            message("3", 20, &["SENT"], &[("To", "often@x.test")]),
            message("4", 30, &["SENT"], &[("Cc", "Often <OFTEN@x.test>")]),
        ];
        let found = rank(&mail, "me@x.test");
        assert_eq!(
            emails(&found),
            ["often@x.test", "once@x.test", "new@x.test"]
        );
        assert_eq!(found[0].name, "Often", "a later message supplies the name");
    }

    #[test]
    fn yourself_unanswerable_addresses_junk_and_repeats_are_left_out() {
        let sent = message(
            "1",
            1,
            &["SENT"],
            &[
                ("From", "ME@x.test"),
                (
                    "To",
                    "no-reply@x.test, donotreply@x.test, not an address, a@x.test",
                ),
            ],
        );
        let again = message("1", 1, &["SENT"], &[("To", "b@x.test")]);
        let spam = message("2", 2, &["SPAM"], &[("From", "spam@x.test")]);
        let found = rank([&sent, &again, &spam], "me@x.test");
        assert_eq!(emails(&found), ["a@x.test"]);
    }
}
