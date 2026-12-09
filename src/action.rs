//! What an entry says happened, such as `updated` or an application's own `modules.switched`.

use std::fmt;

/// What happened to a record, as an entry stores it.
///
/// The log writes [`CREATED`](Action::CREATED), [`UPDATED`](Action::UPDATED) and [`DELETED`](Action::DELETED) for the
/// models it watches. An application declares its own actions as constants and hands them to
/// [`AuditServiceProvider::actions`](crate::AuditServiceProvider::actions), which checks them when the application
/// boots; writing an action nobody declared fails.
///
/// ```
/// use laravel_rust_audit::Action;
///
/// pub const MODULE_SWITCHED: Action = Action::new("modules.switched");
///
/// assert_eq!(MODULE_SWITCHED.name(), "modules.switched");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Action(&'static str);

impl Action {
    /// A model was created.
    pub const CREATED: Action = Action::new("created");
    /// Columns of a model changed.
    pub const UPDATED: Action = Action::new("updated");
    /// A model was deleted.
    pub const DELETED: Action = Action::new("deleted");
    /// Someone read a record whose reading the application wants on record, such as an export or a support view:
    /// written only by [`audit_read`](crate::audit_read).
    pub const READ: Action = Action::new("read");
    /// The audit log was switched on or off: the first entry after the gap, or the last before it.
    pub const SWITCHED: Action = Action::new("audit.switched");

    /// The actions the log writes itself.
    pub const BUILT_IN: &'static [Action] = &[
        Action::CREATED,
        Action::UPDATED,
        Action::DELETED,
        Action::READ,
        Action::SWITCHED,
    ];

    /// The longest name an entry stores.
    pub const LONGEST_NAME: usize = 64;

    /// An action named `name`: lower-case letters, digits and `_`, in parts joined by `.`, such as
    /// `modules.switched`. The name is checked when the application boots.
    #[must_use]
    pub const fn new(name: &'static str) -> Self {
        Self(name)
    }

    /// Its name, as an entry stores it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.0
    }

    /// Why the name can't be stored, if it can't.
    pub(crate) fn fault(self) -> Option<&'static str> {
        let name = self.0;
        if name.is_empty() || name.len() > Self::LONGEST_NAME {
            return Some("is empty or longer than 64 characters");
        }
        let well_formed = name.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        });

        (!well_formed).then_some("isn't lower-case letters, digits and `_` in parts joined by `.`")
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::Action;

    #[test]
    fn a_name_is_lower_case_parts_joined_by_dots() {
        for good in ["updated", "modules.switched", "mcp_access.area_2.closed"] {
            assert_eq!(Action::new(good).fault(), None, "{good}");
        }
        for bad in [
            "",
            "Updated",
            "modules..switched",
            ".switched",
            "switched.",
            "modules switched",
            "ä",
        ] {
            assert!(Action::new(bad).fault().is_some(), "{bad}");
        }
        let longest = "a".repeat(Action::LONGEST_NAME);
        let longest: &'static str = Box::leak(longest.into_boxed_str());
        assert_eq!(Action::new(longest).fault(), None);
        let too_long: &'static str = Box::leak(format!("{longest}a").into_boxed_str());
        assert!(Action::new(too_long).fault().is_some());
    }
}
