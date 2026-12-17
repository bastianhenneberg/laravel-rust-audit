// Everyone may read the log here; an example that shows `AuditViewer` writes its own.
impl laravel_rust_audit::AuditViewer for User {
    async fn may_read_audit(&self) -> laravel::Result<bool> {
        Ok(true)
    }
}
