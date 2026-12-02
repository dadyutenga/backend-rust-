use laravel::db::Json;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::Enum;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::support::tokens;

pub const FACTORY_SECRET: &str = "factory-client-secret";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum GrantType {
    AuthorizationCode,
    ClientCredentials,
    RefreshToken,
}

#[model]
pub struct OauthClient {
    pub id: i64,
    pub client_id: String,
    pub name: String,
    #[serde(skip)]
    pub secret_hash: Option<String>,
    pub redirect_uris: Json<Vec<String>>,
    pub grant_types: Json<Vec<GrantType>>,
    pub scopes: Json<Vec<String>>,
    pub rate_limit_per_minute: Option<i32>,
    pub user_id: Option<i64>,
    pub revoked_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl OauthClient {
    pub fn is_confidential(&self) -> bool {
        self.secret_hash.is_some()
    }

    pub fn is_revoked(&self) -> bool {
        self.revoked_at.is_some()
    }

    pub fn allows_grant(&self, grant: GrantType) -> bool {
        self.grant_types.contains(&grant)
    }

    pub fn allows_redirect(&self, uri: &str) -> bool {
        self.redirect_uris.iter().any(|allowed| allowed == uri)
    }

    pub fn allows_scopes(&self, requested: &[String]) -> bool {
        requested.iter().all(|scope| self.scopes.contains(scope))
    }

    pub fn secret_matches(&self, secret: &str) -> bool {
        self.secret_hash
            .as_deref()
            .is_some_and(|stored| tokens::matches(secret, stored))
    }
}

#[factory(OauthClient)]
pub struct OauthClientFactory;

impl OauthClientFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<OauthClient> {
        create!(OauthClient {
            client_id: laravel::str::uuid().to_string(),
            name: fake.company(),
            secret_hash: Some(tokens::digest(FACTORY_SECRET)),
            redirect_uris: Json(vec!["https://app.example.com/callback".to_owned()]),
            grant_types: Json(vec![
                GrantType::AuthorizationCode,
                GrantType::ClientCredentials,
                GrantType::RefreshToken,
            ]),
            scopes: Json(vec!["read".to_owned(), "write".to_owned()]),
        })
    }

    pub fn public(self) -> Self {
        self.state(|client, _| client.secret_hash(None::<String>))
    }
}
