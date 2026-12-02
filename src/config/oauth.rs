use laravel::config::Section;

#[derive(Clone, Section)]
pub struct OAuth {
    #[env("OAUTH_ISSUER")]
    pub issuer: Option<String>,

    #[env("OAUTH_ACCESS_TOKEN_TTL", default = 3600)]
    pub access_token_ttl: i64,

    #[env("OAUTH_REFRESH_TOKEN_TTL", default = 2_592_000)]
    pub refresh_token_ttl: i64,

    #[env("OAUTH_AUTHORIZATION_CODE_TTL", default = 600)]
    pub authorization_code_ttl: i64,
}
