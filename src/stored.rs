//! What an entry keeps of the values it is given: long texts shortened, secrets removed at any depth, and no
//! characters that steer a terminal or turn text around.
//!
//! The names that mark a secret follow Rails' `filter_parameters` and the OWASP Logging Cheat Sheet's data to exclude,
//! in the list this author's packages share in laravel-rust-support. The same cheat sheet asks to remove
//! control characters, which `audit:list` would otherwise hand to the operator's terminal.

use laravel_rust_support::{REMOVED, SecretNames};
use serde_json::{Map, Value};

/// The longest text an entry keeps as it is, in characters.
const LONGEST_TEXT: usize = 1000;

/// The longest name an entry keeps, in characters: the columns hold 255.
const LONGEST_LABEL: usize = 255;

/// The longest text an entry keeps of whom an agent acts for and of its session, in characters, as its columns hold.
const LONGEST_AGENT: usize = 256;

/// A value as an entry keeps it: texts no longer than [`LONGEST_TEXT`] and without control characters but line breaks
/// and tabs, and in an object at any depth, the value of every field whose name marks a secret removed.
pub(crate) fn value(value: &Value, secret_names: &SecretNames) -> Value {
    match value {
        Value::String(text) => Value::String(cleaned(&shortened(text, LONGEST_TEXT), Keep::LineBreaks)),
        Value::Array(items) => Value::Array(items.iter().map(|item| self::value(item, secret_names)).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(name, value)| (cleaned(name, Keep::Nothing), field(name, value, secret_names)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// What the code said about an entry, kept as a [`value`] is.
pub(crate) fn context(context: &Map<String, Value>, secret_names: &SecretNames) -> Map<String, Value> {
    context
        .iter()
        .map(|(name, value)| (cleaned(name, Keep::Nothing), field(name, value, secret_names)))
        .collect()
}

fn field(name: &str, value: &Value, secret_names: &SecretNames) -> Value {
    if secret_names.is_secret(name) {
        Value::String(REMOVED.to_owned())
    } else {
        self::value(value, secret_names)
    }
}

/// A name as an entry keeps it, on one line: no longer than its column holds, without control characters.
pub(crate) fn label(name: &str) -> String {
    cleaned(&shortened(name, LONGEST_LABEL), Keep::Nothing)
}

/// Whom an agent acts for, or its session, as an entry keeps it: as a [`label`], in its own columns' length.
pub(crate) fn agent_label(name: &str) -> String {
    cleaned(&shortened(name, LONGEST_AGENT), Keep::Nothing)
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
            "session_id",
            "session",
            "signature",
            "idempotency_key",
        ] {
            assert!(laravel_rust_support::is_secret_name(secret), "{secret}");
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
            assert!(!laravel_rust_support::is_secret_name(open), "{open}");
        }
    }

    #[test]
    fn the_context_keeps_no_secret_and_no_long_text() {
        let kept = context(
            &json!({ "area": "crm", "token": "abc", "note": "x".repeat(1500), "bad\0name": "a\0b" })
                .as_object()
                .cloned()
                .unwrap(),
            &SecretNames::default(),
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
            &SecretNames::default(),
        );
        assert_eq!(
            Value::Object(kept),
            json!({ "config": { "password": REMOVED, "theme": "warm", "items": [{ "api_key": REMOVED, "n": 1 }] } })
        );
        assert_eq!(
            value(&json!({ "nested": { "api_key": "sk-new" } }), &SecretNames::default()),
            json!({ "nested": { "api_key": REMOVED } })
        );
    }

    #[test]
    fn control_characters_do_not_reach_a_terminal() {
        assert_eq!(label("Ada\u{1b}]0;owned\u{7}"), "Ada\u{FFFD}]0;owned\u{FFFD}");
        assert_eq!(label("evil\u{202E}gpj.exe"), "evil\u{FFFD}gpj.exe");
        assert_eq!(label("two\nlines"), "two\u{FFFD}lines");
        assert_eq!(
            value(&json!("line\nbreak\tand\u{9b}31m"), &SecretNames::default()),
            json!("line\nbreak\tand\u{FFFD}31m")
        );
    }

    #[test]
    fn values_and_labels_are_shortened_to_what_their_columns_hold() {
        assert_eq!(
            value(&json!(["y".repeat(1001)]), &SecretNames::default())[0]
                .as_str()
                .unwrap()
                .chars()
                .count(),
            1000
        );
        assert_eq!(value(&json!({ "a": 1 }), &SecretNames::default()), json!({ "a": 1 }));
        assert_eq!(label(&"ä".repeat(300)).chars().count(), LONGEST_LABEL);
        assert_eq!(label("Ada"), "Ada");
    }
}
