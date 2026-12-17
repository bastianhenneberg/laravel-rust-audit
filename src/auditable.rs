//! A model the log watches, and the columns of it that count.

use laravel::model::{Changes, Column, Model};
use serde::Serialize;
use serde_json::Value;

/// A model whose changes the audit log records, once it is handed to
/// [`AuditServiceProvider::audit`](crate::AuditServiceProvider::audit).
///
/// The log names the model by its morph name (`#[model(morph = "..")]`, by default the struct's name in snake case,
/// such as `user`) and its key, and shows [`audit_label`](Auditable::audit_label), the name it had then, so an entry
/// stays readable after the record is gone.
///
/// ```no_run
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
/// use laravel_rust_audit::{Auditable, Audited};
///
/// impl Auditable for User {
///     fn audit_label(&self) -> String {
///         self.name.clone()
///     }
///
///     fn audited() -> Audited<Self> {
///         Audited::columns()
///             .column(User::name)
///             .column(User::email)
///             .column(User::is_super_admin)
///             .masked(User::password)
///     }
/// }
/// # fn main() {}
/// ```
pub trait Auditable: Model {
    /// The name the log shows for the record, such as a user's name.
    fn audit_label(&self) -> String;

    /// The columns whose changes the log records. A column that isn't named here is never recorded, so a column added
    /// later stays out of the log until someone names it.
    fn audited() -> Audited<Self>;
}

/// The columns of a model the log records: some with their values, some only as changed.
///
/// Columns are named by the model's typed columns (`User::email`), so a misspelled column doesn't compile. A column
/// with its values must hold a type that serializes; a secret such as the framework's `PasswordHash` doesn't, and goes
/// in with [`masked`](Audited::masked), which records that it changed and never what it holds.
pub struct Audited<M> {
    columns: Vec<AuditedColumn<M>>,
}

impl<M: Model> Audited<M> {
    /// No columns yet.
    #[must_use]
    pub fn columns() -> Self {
        Self { columns: Vec::new() }
    }

    /// Record `column` with its old and new values.
    #[must_use]
    pub fn column<T: Serialize + 'static>(mut self, column: Column<M, T>) -> Self {
        self.columns.push(AuditedColumn {
            name: column.name(),
            values: Some(Box::new(column)),
        });
        self
    }

    /// Record only that `column` changed, never its values, such as for a password.
    #[must_use]
    pub fn masked<T: 'static>(mut self, column: Column<M, T>) -> Self {
        self.columns.push(AuditedColumn {
            name: column.name(),
            values: None,
        });
        self
    }

    /// The names of the recorded columns, in the order they were named, such as for a test that every one has a
    /// label in each language.
    #[must_use]
    pub fn names(&self) -> Vec<&'static str> {
        self.columns.iter().map(|column| column.name).collect()
    }

    /// The columns recorded with their values: one whose name marks a secret, such as `two_factor_secret`, belongs in
    /// [`masked`](Audited::masked).
    pub(crate) fn with_values(&self) -> impl Iterator<Item = &'static str> {
        self.columns
            .iter()
            .filter(|column| column.values.is_some())
            .map(|column| column.name)
    }

    /// Every recorded column of `model` as it is now, as a create stores it: `new` with its value, or masked.
    pub(crate) fn created(&self, model: &M) -> Vec<(&'static str, Recorded)> {
        self.columns
            .iter()
            .map(|column| {
                let recorded = match &column.values {
                    Some(values) => Recorded::Set {
                        old: None,
                        new: Some(values.now(model)),
                    },
                    None => Recorded::Masked,
                };
                (column.name, recorded)
            })
            .collect()
    }

    /// Every recorded column of `model` as it was, as a delete leaves it: `old` with its value, or masked.
    pub(crate) fn deleted(&self, model: &M) -> Vec<(&'static str, Recorded)> {
        self.columns
            .iter()
            .map(|column| {
                let recorded = match &column.values {
                    Some(values) => Recorded::Set {
                        old: Some(values.now(model)),
                        new: None,
                    },
                    None => Recorded::Masked,
                };
                (column.name, recorded)
            })
            .collect()
    }

    /// The columns recorded with their values that differ between `before` and `after`. Masked ones can't be compared.
    pub(crate) fn compared(&self, before: &M, after: &M) -> Vec<(&'static str, Recorded)> {
        self.columns
            .iter()
            .filter_map(|column| {
                let values = column.values.as_ref()?;
                let (old, new) = (values.now(before), values.now(after));
                (old != new).then_some((
                    column.name,
                    Recorded::Set {
                        old: Some(old),
                        new: Some(new),
                    },
                ))
            })
            .collect()
    }

    /// The recorded columns among `changes`, with their old and new values, or masked.
    pub(crate) fn updated(&self, model: &M, changes: &Changes<M>) -> Vec<(&'static str, Recorded)> {
        self.columns
            .iter()
            .filter(|column| changes.columns().any(|changed| changed == column.name))
            .map(|column| {
                let recorded = match &column.values {
                    Some(values) => Recorded::Set {
                        old: Some(values.before(changes)),
                        new: Some(values.now(model)),
                    },
                    None => Recorded::Masked,
                };
                (column.name, recorded)
            })
            .collect()
    }
}

impl<M> std::fmt::Debug for Audited<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.columns.iter().map(|column| match column.values {
                Some(_) => column.name.to_owned(),
                None => format!("{} (masked)", column.name),
            }))
            .finish()
    }
}

/// One column's part of an entry.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Recorded {
    /// Its value before and after; `None` where there was none, before a create or after a delete.
    Set { old: Option<Value>, new: Option<Value> },
    /// It changed; its values stay out of the log.
    Masked,
}

struct AuditedColumn<M> {
    name: &'static str,
    /// How to read its values; none for a masked column.
    values: Option<Box<dyn Values<M>>>,
}

trait Values<M>: Send + Sync {
    fn now(&self, model: &M) -> Value;
    fn before(&self, changes: &Changes<M>) -> Value;
}

impl<M: Model, T: Serialize + 'static> Values<M> for Column<M, T> {
    fn now(&self, model: &M) -> Value {
        as_json(self.name(), self.get(model))
    }

    fn before(&self, changes: &Changes<M>) -> Value {
        as_json(self.name(), changes.old(*self))
    }
}

/// The value as JSON; `null` for one that doesn't serialize, such as a map with keys other than text.
fn as_json(column: &str, value: &impl Serialize) -> Value {
    serde_json::to_value(value).unwrap_or_else(|error| {
        tracing::warn!(column, %error, "the audit log can't store the column's value as JSON, and stores null");
        Value::Null
    })
}
