// The user as the holder of MCP tokens, with the application's areas; an example that shows `AuditHolder` writes its
// own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Administration,
    Notes,
}

impl laravel_rust_mcp_access::McpArea for Area {
    const ALL: &'static [Self] = &[Area::Administration, Area::Notes];

    fn ability(self) -> laravel_rust_api_tokens::Ability {
        use laravel_rust_api_tokens::{Ability, text};

        match self {
            Area::Administration => Ability::new("administration", text!("Administration")),
            Area::Notes => Ability::new("notes", text!("Notes")),
        }
    }
}

impl laravel_rust_api_tokens::HasApiTokens for User {
    type Key = i64;

    async fn find_token_holder(_: &str, _: i64) -> laravel::Result<Option<Self>> {
        Ok(None)
    }

    fn token_holder_id(&self) -> i64 {
        self.id
    }

    async fn may_use_tokens(&self) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn may_grant(&self, _: &laravel_rust_api_tokens::Ability) -> laravel::Result<bool> {
        Ok(true)
    }
}

impl laravel_rust_mcp_access::McpHolder for User {
    type Area = Area;

    fn holder_name(&self) -> String {
        self.name.clone()
    }

    async fn may_use_mcp(&self) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn may_reach(&self, _: Area, _: laravel_rust_mcp_access::Reach<'_>) -> laravel::Result<bool> {
        Ok(true)
    }
}
