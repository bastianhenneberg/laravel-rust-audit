//! What the application chose when it added the log.

use std::collections::BTreeSet;
use std::time::Duration;

use laravel_rust_support::SecretNames;

use crate::Action;

/// The shortest time the log keeps an entry: a shorter one would amount to no log.
pub(crate) const SHORTEST_KEEP_DAYS: u64 = 30;

const DAY: u64 = 24 * 60 * 60;

/// The service the log's parts share.
#[derive(Clone, Debug)]
pub(crate) struct Settings {
    pub(crate) keep_for: Duration,
    pub(crate) prune_at: String,
    pub(crate) keeps_ip: bool,
    pub(crate) actions: BTreeSet<Action>,
    pub(crate) secret_names: SecretNames,
    pub(crate) requires_transaction: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            keep_for: Duration::from_secs(365 * DAY),
            prune_at: "03:23".to_owned(),
            keeps_ip: true,
            actions: Action::BUILT_IN.iter().copied().collect(),
            secret_names: SecretNames::default(),
            requires_transaction: false,
        }
    }
}

impl Settings {
    /// Whether an entry may be written as `action`.
    pub(crate) fn knows(&self, action: Action) -> bool {
        self.actions.contains(&action)
    }

    /// The first thing wrong with the choices, which keeps the application from starting.
    pub(crate) fn fault(&self, declared: &[Action], watched: &[&'static str]) -> Option<String> {
        if self.keep_for < Duration::from_secs(SHORTEST_KEEP_DAYS * DAY) {
            return Some(format!(
                "laravel-rust-audit keeps entries for at least {SHORTEST_KEEP_DAYS} days; `keep_for` asks for less"
            ));
        }
        let mut seen = BTreeSet::new();
        for action in declared {
            if let Some(fault) = action.fault() {
                return Some(format!("the audit action `{action}` {fault}"));
            }
            if Action::BUILT_IN.contains(action) {
                return Some(format!("the audit action `{action}` is one of the log's own"));
            }
            if !seen.insert(*action) {
                return Some(format!("the audit action `{action}` is declared twice"));
            }
        }
        let mut kinds = BTreeSet::new();
        for kind in watched {
            if let Some(fault) = crate::entry::kind_fault(kind) {
                return Some(format!("the audited model `{kind}` {fault}"));
            }
            if !kinds.insert(*kind) {
                return Some(format!("the model `{kind}` is audited twice"));
            }
        }
        None
    }
}
