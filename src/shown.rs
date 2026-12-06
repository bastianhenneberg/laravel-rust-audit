//! Entries in the reader's words, as the pages and the MCP tools show them.

use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::settings::Settings;
use crate::viewer::{AuditTerm, AuditViewer};
use crate::{Actor, AuditEntry};

/// An entry in the reader's words, as the pages and the MCP tools show it.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "AuditShownEntry"))]
pub(crate) struct ShownEntry {
    id: i64,
    #[cfg_attr(feature = "typescript", ts(as = "String"))]
    occurred_at: Timestamp,
    action: String,
    action_label: String,
    subject: ShownSubject,
    actor: Actor,
    /// The actor as `kind:id`, for the `actor` filter; none for a guest or the system.
    actor_reference: Option<String>,
    changes: Vec<ShownChange>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional, type = "Record<string, unknown>"))]
    context: Option<Map<String, Value>>,
    request_id: Option<String>,
    ip: Option<String>,
    /// Where the entry is shown on its own; none outside a page.
    href: Option<String>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "AuditShownSubject"))]
pub(crate) struct ShownSubject {
    kind: String,
    kind_label: String,
    key: String,
    label: String,
    /// As `kind:key`, for the `subject` filter.
    reference: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "AuditShownChange"))]
pub(crate) struct ShownChange {
    field: String,
    label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional, type = "unknown"))]
    old: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional, type = "unknown"))]
    new: Option<Value>,
    masked: bool,
}

impl ShownEntry {
    /// `entry` in `viewer`'s words, with where it is shown on its own, if anywhere.
    pub(crate) fn of<U: AuditViewer>(viewer: &U, entry: AuditEntry, href: Option<String>) -> Self {
        let kind = entry.subject.kind.clone();
        Self {
            id: entry.id,
            occurred_at: entry.occurred_at,
            action_label: viewer.translate(AuditTerm::Action(&entry.action)),
            action: entry.action,
            subject: ShownSubject {
                kind_label: viewer.translate(AuditTerm::Kind(&kind)),
                reference: entry.subject.reference(),
                kind: entry.subject.kind,
                key: entry.subject.key,
                label: entry.subject.label,
            },
            actor_reference: entry.actor.reference(),
            actor: entry.actor,
            changes: entry
                .changes
                .into_iter()
                .map(|change| ShownChange {
                    label: viewer.translate(AuditTerm::Field {
                        kind: &kind,
                        field: &change.field,
                    }),
                    field: change.field,
                    old: change.old,
                    new: change.new,
                    masked: change.masked,
                })
                .collect(),
            context: (!entry.context.is_empty()).then_some(entry.context),
            request_id: entry.request_id,
            ip: entry.ip,
            href,
        }
    }
}

/// An action to filter by, in the reader's words.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "AuditChoice"))]
pub(crate) struct Choice {
    value: &'static str,
    label: String,
}

/// Every action the log may hold, in the reader's words, sorted by them.
pub(crate) async fn actions(viewer: &impl AuditViewer) -> laravel::Result<Vec<Choice>> {
    let settings = laravel::resolve::<Settings>().await?;
    let mut choices: Vec<Choice> = settings
        .actions
        .iter()
        .map(|action| Choice {
            value: action.name(),
            label: viewer.translate(AuditTerm::Action(action.name())),
        })
        .collect();
    choices.sort_by(|a, b| a.label.cmp(&b.label));
    Ok(choices)
}
