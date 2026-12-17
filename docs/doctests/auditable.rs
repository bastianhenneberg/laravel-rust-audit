// The log records nothing of the user here; an example that shows `Auditable` writes its own.
impl laravel_rust_audit::Auditable for User {
    fn audit_label(&self) -> String {
        self.name.clone()
    }

    fn audited() -> laravel_rust_audit::Audited<Self> {
        laravel_rust_audit::Audited::columns()
    }
}
