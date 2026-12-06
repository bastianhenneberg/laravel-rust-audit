//! What an entry keeps of the values it is given: long texts shortened, and secrets out of its context.
//!
//! The names that mark a secret follow Rails' `filter_parameters` and the OWASP Logging Cheat Sheet's data to exclude,
//! as laravel-rust-mcp-access keeps them out of its log.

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

/// A column's value as an entry keeps it: texts no longer than [`LONGEST_TEXT`], without NUL.
pub(crate) fn value(value: &Value) -> Value {
    match value {
        Value::String(text) => Value::String(shortened(text, LONGEST_TEXT)),
        Value::Array(items) => Value::Array(items.iter().map(self::value).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(name, value)| (without_nul(name), self::value(value)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// What the code said about an entry, with the value of every field whose name marks a secret removed.
pub(crate) fn context(context: Map<String, Value>) -> Map<String, Value> {
    context
        .into_iter()
        .map(|(name, value)| {
            let kept = if is_secret(&name) {
                Value::String(REMOVED.to_owned())
            } else {
                self::value(&value)
            };
            (without_nul(&name), kept)
        })
        .collect()
}

/// A name as an entry keeps it: no longer than its column holds.
pub(crate) fn label(name: &str) -> String {
    shortened(name, LONGEST_LABEL)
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
        return without_nul(text);
    }
    let kept: String = text.chars().take(longest - 1).collect();

    without_nul(&format!("{kept}…"))
}

/// Postgres keeps no NUL in text or JSON and would refuse the whole entry, so the log shows it as the replacement
/// character.
fn without_nul(text: &str) -> String {
    text.replace('\0', "\u{FFFD}")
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
            json!({ "area": "crm", "token": "abc", "note": "x".repeat(1500), "bad\0name": "a\0b" })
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
