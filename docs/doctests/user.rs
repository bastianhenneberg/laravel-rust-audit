// The application's user model the examples in the API documentation share, as the README's examples have it.
#[laravel::model::model]
#[derive(laravel::auth::Authenticatable)]
pub struct User {
    pub id: i64,
    #[auth(username)]
    pub name: String,
    pub email: String,
    #[serde(skip)]
    pub password: laravel::hash::PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<laravel::auth::RememberToken>,
    pub is_active: bool,
    pub is_super_admin: bool,
}
