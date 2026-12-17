//! Who may read the log, and the words it shows them.

use laravel::auth::Authenticatable;

use crate::{Auditable, Subject};

/// The application's user, whom the log asks whether they may read it, and in whose language it names actions, kinds
/// of records and columns.
///
/// ```no_run
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/auditable.rs"));
/// # enum Permission { AuditView }
/// # impl User { async fn has_permission(&self, _: Permission) -> laravel::Result<bool> { Ok(true) } }
/// # mod laravel_rust_localization { pub fn trans(key: &str) -> String { key.to_owned() } }
/// use laravel_rust_audit::{AuditTerm, AuditViewer};
///
/// impl AuditViewer for User {
///     async fn may_read_audit(&self) -> laravel::Result<bool> {
///         self.has_permission(Permission::AuditView).await
///     }
///
///     fn translate(&self, term: AuditTerm<'_>) -> String {
///         let key = term.key();
///         match laravel_rust_localization::trans(&key) {
///             missing if missing == key => term.english(),
///             translated => translated,
///         }
///     }
/// }
/// # fn main() {}
/// ```
pub trait AuditViewer: Auditable + Authenticatable<Id = i64> {
    /// Whether they may read the log. Asked first on every page, function and tool, so that losing it takes effect at
    /// once; to someone who may not, the log isn't there.
    fn may_read_audit(&self) -> impl Future<Output = laravel::Result<bool>> + Send;

    /// The accounts and records whose entries they don't see, such as accounts the application hides from everyone
    /// but themselves: an entry about one of them, or one an account among them made, is left out of every list and
    /// page of the log for them, as if it weren't there. Asked once on each of them; none unless the application says.
    /// The log's MCP tools leave it out too, together with what `AuditHolder::hidden_through` names for their token.
    ///
    /// ```no_run
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/auditable.rs"));
    /// # use laravel::prelude::*;
    /// # use laravel_rust_audit::Subject;
    /// # impl laravel_rust_audit::AuditViewer for User {
    /// #     async fn may_read_audit(&self) -> laravel::Result<bool> { Ok(true) }
    /// fn hidden_in_audit(&self) -> impl Future<Output = laravel::Result<Vec<Subject>>> + Send {
    ///     async move {
    ///         let hidden = User::query().filter(User::is_super_admin.eq(true) & User::id.ne(self.id)).get().await?;
    ///         Ok(hidden.iter().map(Subject::of).collect())
    ///     }
    /// }
    /// # }
    /// # fn main() {}
    /// ```
    fn hidden_in_audit(&self) -> impl Future<Output = laravel::Result<Vec<Subject>>> + Send {
        std::future::ready(Ok(Vec::new()))
    }

    /// A word of the log in their language: translate [`AuditTerm::key`], or keep [`AuditTerm::english`].
    fn translate(&self, term: AuditTerm<'_>) -> String {
        term.english()
    }
}

/// A word an entry shows that only the application knows how to say: what happened, to what kind of record, which
/// column, a value stored as a key, and what an entry notes besides its changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AuditTerm<'a> {
    /// What happened, by its [`Action`](crate::Action) name, such as `updated` or `modules.switched`.
    Action(&'a str),
    /// A kind of record, such as `user`.
    Kind(&'a str),
    /// What an MCP tool of the log does, by the tool's name, such as `audit_entries_list`.
    Tool(&'a str),
    /// A column of a kind of record, such as `email` of a `user`.
    Field {
        /// The kind of record.
        kind: &'a str,
        /// The column.
        field: &'a str,
    },
    /// A text value of a column, or one text of a list, such as `read_only`: an application that stores a key, not
    /// words, has it said in the reader's language when it is shown. Kept as it is by default, as names are.
    Value {
        /// The kind of record.
        kind: &'a str,
        /// The column.
        field: &'a str,
        /// The value as stored.
        value: &'a str,
    },
    /// The name of something an entry notes besides its changes, through [`with`](crate::PendingEntry::with), such
    /// as `token_id`.
    Context(&'a str),
}

impl AuditTerm<'_> {
    /// The key to translate it under: `audit.actions.<action>`, `audit.kinds.<kind>`, `audit.mcp.<tool>`,
    /// `audit.fields.<kind>.<field>`, `audit.values.<kind>.<field>.<value>` or `audit.context.<name>`.
    #[must_use]
    pub fn key(self) -> String {
        match self {
            AuditTerm::Action(action) => format!("audit.actions.{action}"),
            AuditTerm::Kind(kind) => format!("audit.kinds.{kind}"),
            AuditTerm::Tool(tool) => format!("audit.mcp.{tool}"),
            AuditTerm::Field { kind, field } => format!("audit.fields.{kind}.{field}"),
            AuditTerm::Value { kind, field, value } => format!("audit.values.{kind}.{field}.{value}"),
            AuditTerm::Context(name) => format!("audit.context.{name}"),
        }
    }

    /// In English: the log's own actions and tools in words, a value as it is stored, anything else its name with
    /// spaces, such as `Is super admin` for `is_super_admin`.
    #[must_use]
    pub fn english(self) -> String {
        match self {
            AuditTerm::Action("created") => "Created".to_owned(),
            AuditTerm::Action("updated") => "Updated".to_owned(),
            AuditTerm::Action("deleted") => "Deleted".to_owned(),
            AuditTerm::Action("read") => "Read".to_owned(),
            AuditTerm::Action("audit.switched") => "Audit log switched".to_owned(),
            AuditTerm::Tool("audit_entries_list") => {
                "The audit log: who changed what on which record and when, newest \
                first, 50 to a page. Narrow it to one record (`subject`, as `kind:key` such as `user:5`), to what one \
                account did (`actor`, as `kind:id`, or `guest`, `console`, `schedule` or `system`), to an action, to one change of \
                many records (`batch`), or to days. `next` is the `cursor` of the following page."
                    .to_owned()
            }
            AuditTerm::Tool("audit_entry_show") => {
                "One entry of the audit log, with the old and new value of every column it recorded.".to_owned()
            }
            AuditTerm::Value { value, .. } => value.to_owned(),
            AuditTerm::Action(name)
            | AuditTerm::Kind(name)
            | AuditTerm::Tool(name)
            | AuditTerm::Context(name)
            | AuditTerm::Field { field: name, .. } => spelled_out(name),
        }
    }
}

fn spelled_out(name: &str) -> String {
    let spaced = name.replace(['_', '.'], " ");
    let mut characters = spaced.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}

/// Goes on when `viewer` may read the log; `404` otherwise, as if it weren't there.
pub(crate) async fn allowed(viewer: &impl AuditViewer) -> laravel::Result<()> {
    laravel::abort_unless(viewer.may_read_audit().await?, 404)
}

#[cfg(test)]
mod tests {
    use super::AuditTerm;

    #[test]
    fn terms_have_keys_and_english() {
        assert_eq!(
            AuditTerm::Action("modules.switched").key(),
            "audit.actions.modules.switched"
        );
        assert_eq!(AuditTerm::Action("modules.switched").english(), "Modules switched");
        assert_eq!(AuditTerm::Action("updated").english(), "Updated");
        assert_eq!(AuditTerm::Kind("service_account").key(), "audit.kinds.service_account");
        assert_eq!(AuditTerm::Kind("service_account").english(), "Service account");
        let field = AuditTerm::Field {
            kind: "user",
            field: "is_super_admin",
        };
        assert_eq!(field.key(), "audit.fields.user.is_super_admin");
        assert_eq!(field.english(), "Is super admin");
        let value = AuditTerm::Value {
            kind: "role",
            field: "permissions",
            value: "crm.contacts_view",
        };
        assert_eq!(value.key(), "audit.values.role.permissions.crm.contacts_view");
        assert_eq!(value.english(), "crm.contacts_view");
        assert_eq!(AuditTerm::Context("batch_id").key(), "audit.context.batch_id");
        assert_eq!(AuditTerm::Context("batch_id").english(), "Batch id");
    }
}
