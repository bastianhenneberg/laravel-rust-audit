//! The TypeScript of what the pages are given, which `resources/js/vendor/audit/types.ts` must say.

use ts_rs::{Config, TS};

use crate::listing::Understood;
use crate::shown::{Choice, ShownChange, ShownEntry, ShownSubject};
use crate::{Actor, Batch};

/// The declarations, in the order `types.ts` gives them.
fn declarations() -> Vec<String> {
    // As laravel-rust-wayfinder writes them: JSON carries every integer as a number.
    let config = Config::new().with_large_int("number");
    vec![
        Actor::decl(&config),
        ShownChange::decl(&config),
        ShownSubject::decl(&config),
        Batch::decl(&config),
        ShownEntry::decl(&config),
        Understood::decl(&config),
        Choice::decl(&config),
    ]
}

/// A declaration without what only its look depends on: comments, `export`, white space, quotes, and whether
/// members end in `,` or `;`.
fn shape(typescript: &str) -> String {
    let mut without_comments = String::new();
    let mut rest = typescript;
    while let Some(start) = rest.find("/*") {
        without_comments.push_str(&rest[..start]);
        rest = rest[start..].split_once("*/").map_or("", |(_, after)| after);
    }
    without_comments.push_str(rest);

    without_comments
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join(" ")
        .replace("export ", "")
        .chars()
        .filter(|character| !character.is_whitespace() && !matches!(character, '"' | '\''))
        .map(|character| if character == ';' { ',' } else { character })
        .collect::<String>()
        .replace(",}", "}")
        .replace("=|", "=")
}

#[test]
fn the_page_types_say_what_the_server_sends() {
    let generated = shape(&declarations().join("\n"));
    let written = shape(include_str!("../resources/js/vendor/audit/types.ts"));

    assert_eq!(written, generated, "\n{}", declarations().join("\n"));
}
