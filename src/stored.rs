//! What an entry keeps of the values it is given: long texts shortened, secrets removed at any depth, and no
//! characters that steer a terminal or turn text around.
//!
//! The names that mark a secret follow Rails' `filter_parameters` and the OWASP Logging Cheat Sheet's data to exclude,
//! as laravel-rust-mcp-access keeps them out of its log. The same cheat sheet asks to remove control characters, which
//! `audit:list` would otherwise hand to the operator's terminal.

use serde_json::{Map, Value};

/// The longest text an entry keeps as it is, in characters.
const LONGEST_TEXT: usize = 1000;

/// The longest name an entry keeps, in characters: the columns hold 255.
const LONGEST_LABEL: usize = 255;

/// What a secret's value becomes.
const REMOVED: &str = "[removed]";

/// Parts of a name that mark it as a secret wherever they appear, compared without regard to case.
const SECRET_PARTS: &[&str] = &[
    "passw",
    "passphrase",
    "secret",
    "token",
    "crypt",
    "credential",
    "authorization",
    "bearer",
    "cookie",
    "certificate",
];

/// Words that mark a name as a secret only as a whole word of it, so that `pinned` stays readable.
const SECRET_WORDS: &[&str] = &[
    "pwd", "apikey", "otp", "totp", "pin", "jwt", "salt", "ssn", "cvv", "cvc", "sid", "dsn", "mnemonic",
];

/// Last words that mark a name as a secret, as in `api_key` or `recovery_codes`, unless the word before is one of
/// [`NOT_SECRET_BEFORE`].
const SECRET_LAST_WORDS: &[&str] = &["key", "keys", "code", "codes"];

/// Words before a last word of [`SECRET_LAST_WORDS`] that name something nobody keeps secret, such as `primary_key`.
const NOT_SECRET_BEFORE: &[&str] = &[
    "primary",
    "foreign",
    "sort",
    "cache",
    "partition",
    "zip",
    "postal",
    "country",
    "status",
    "error",
    "language",
    "currency",
    "area",
    "response",
    "exit",
    "color",
];

/// A value as an entry keeps it: texts no longer than [`LONGEST_TEXT`] and without control characters but line breaks
/// and tabs, and in an object at any depth, the value of every field whose name marks a secret removed.
pub(crate) fn value(value: &Value) -> Value {
    match value {
        Value::String(text) => Value::String(cleaned(&shortened(text, LONGEST_TEXT), Keep::LineBreaks)),
        Value::Array(items) => Value::Array(items.iter().map(self::value).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(name, value)| (cleaned(name, Keep::Nothing), field(name, value)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// What the code said about an entry, kept as a [`value`] is.
pub(crate) fn context(context: &Map<String, Value>) -> Map<String, Value> {
    context
        .iter()
        .map(|(name, value)| (cleaned(name, Keep::Nothing), field(name, value)))
        .collect()
}

fn field(name: &str, value: &Value) -> Value {
    if is_secret(name) {
        Value::String(REMOVED.to_owned())
    } else {
        self::value(value)
    }
}

/// A name as an entry keeps it, on one line: no longer than its column holds, without control characters.
pub(crate) fn label(name: &str) -> String {
    cleaned(&shortened(name, LONGEST_LABEL), Keep::Nothing)
}

/// Whether a field named `name` holds a secret, so that only that it changed is kept.
pub(crate) fn is_secret(name: &str) -> bool {
    let lower = name.to_lowercase();
    if SECRET_PARTS.iter().any(|part| lower.contains(part)) {
        return true;
    }

    let words: Vec<String> = words(name).collect();
    if words.iter().any(|word| SECRET_WORDS.contains(&word.as_str())) {
        return true;
    }
    match words.as_slice() {
        [.., before, last] if SECRET_LAST_WORDS.contains(&last.as_str()) => {
            !NOT_SECRET_BEFORE.contains(&before.as_str())
        }
        [last] => SECRET_LAST_WORDS.contains(&last.as_str()),
        _ => false,
    }
}

/// The words of a name, in lower case: split at anything but letters and digits, and where a capital follows a small
/// letter, as in `oneTimeCode`.
fn words(name: &str) -> impl Iterator<Item = String> {
    let mut words: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut previous_lower = false;
    for character in name.chars() {
        let starts_word = !character.is_alphanumeric() || (character.is_uppercase() && previous_lower);
        if starts_word && !current.is_empty() {
            words.push(std::mem::take(&mut current));
        }
        if character.is_alphanumeric() {
            current.extend(character.to_lowercase());
        }
        previous_lower = character.is_lowercase();
    }
    words.push(current);

    words.into_iter().filter(|word| !word.is_empty())
}

fn shortened(text: &str, longest: usize) -> String {
    let length = text.chars().count();
    if length <= longest {
        return text.to_owned();
    }
    let kept: String = text.chars().take(longest - 1).collect();

    format!("{kept}…")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Keep {
    LineBreaks,
    Nothing,
}

/// The text with each control character shown as the replacement character: C0 and C1, which steer a terminal (NUL
/// would also make Postgres refuse the whole entry), and the marks that turn the direction of text around, which
/// make a name read as another.
fn cleaned(text: &str, keep: Keep) -> String {
    text.chars()
        .map(|character| {
            let kept = keep == Keep::LineBreaks && matches!(character, '\n' | '\t');
            if !kept && (character.is_control() || is_direction_mark(character)) {
                '\u{FFFD}'
            } else {
                character
            }
        })
        .collect()
}

fn is_direction_mark(character: char) -> bool {
    matches!(character, '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn secret_names_are_found_by_part_word_and_last_word() {
        for secret in [
            "password",
            "new_password",
            "clientSecret",
            "api_token",
            "otp",
            "oneTimePin",
            "api_key",
            "privateKey",
            "recovery_codes",
            "code",
        ] {
            assert!(is_secret(secret), "{secret}");
        }
        for open in [
            "name",
            "email",
            "pinned",
            "primary_key",
            "zip_code",
            "status_code",
            "area",
            "enabled",
        ] {
            assert!(!is_secret(open), "{open}");
        }
    }

    #[test]
    fn the_context_keeps_no_secret_and_no_long_text() {
        let kept = context(
            &json!({ "area": "crm", "token": "abc", "note": "x".repeat(1500), "bad\0name": "a\0b" })
                .as_object()
                .cloned()
                .unwrap(),
        );

        assert_eq!(kept["area"], "crm");
        assert_eq!(kept["token"], REMOVED);
        assert_eq!(kept["note"].as_str().unwrap().chars().count(), LONGEST_TEXT);
        assert!(kept["note"].as_str().unwrap().ends_with('…'));
        assert_eq!(kept["bad\u{FFFD}name"], "a\u{FFFD}b");
    }

    #[test]
    fn secrets_are_removed_at_any_depth() {
        let kept = context(
            &json!({ "config": { "password": "hunter2", "theme": "warm", "items": [{ "api_key": "sk-1", "n": 1 }] } })
                .as_object()
                .cloned()
                .unwrap(),
        );
        assert_eq!(
            Value::Object(kept),
            json!({ "config": { "password": REMOVED, "theme": "warm", "items": [{ "api_key": REMOVED, "n": 1 }] } })
        );
        assert_eq!(
            value(&json!({ "nested": { "api_key": "sk-new" } })),
            json!({ "nested": { "api_key": REMOVED } })
        );
    }

    #[test]
    fn control_characters_do_not_reach_a_terminal() {
        assert_eq!(label("Ada\u{1b}]0;owned\u{7}"), "Ada\u{FFFD}]0;owned\u{FFFD}");
        assert_eq!(label("evil\u{202E}gpj.exe"), "evil\u{FFFD}gpj.exe");
        assert_eq!(label("two\nlines"), "two\u{FFFD}lines");
        assert_eq!(
            value(&json!("line\nbreak\tand\u{9b}31m")),
            json!("line\nbreak\tand\u{FFFD}31m")
        );
    }

    #[test]
    fn values_and_labels_are_shortened_to_what_their_columns_hold() {
        assert_eq!(
            value(&json!(["y".repeat(1001)]))[0].as_str().unwrap().chars().count(),
            1000
        );
        assert_eq!(value(&json!({ "a": 1 })), json!({ "a": 1 }));
        assert_eq!(label(&"ä".repeat(300)).chars().count(), LONGEST_LABEL);
        assert_eq!(label("Ada"), "Ada");
    }
}
