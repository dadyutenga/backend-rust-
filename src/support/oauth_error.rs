use laravel::prelude::*;
use serde_json::json;

#[derive(Debug)]
pub struct OAuthError {
    status: StatusCode,
    code: &'static str,
    description: String,
}

impl OAuthError {
    pub fn new(code: &'static str, description: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            code,
            description: description.into(),
        }
    }

    pub fn invalid_request(description: impl Into<String>) -> Self {
        Self::new("invalid_request", description)
    }

    pub fn invalid_client() -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            ..Self::new("invalid_client", "Client authentication failed.")
        }
    }

    pub fn invalid_grant(description: impl Into<String>) -> Self {
        Self::new("invalid_grant", description)
    }

    pub fn invalid_scope() -> Self {
        Self::new(
            "invalid_scope",
            "The requested scope is invalid, unknown, or exceeds what the client may request.",
        )
    }

    pub fn unauthorized_client(description: impl Into<String>) -> Self {
        Self::new("unauthorized_client", description)
    }

    pub fn unsupported_grant_type() -> Self {
        Self::new("unsupported_grant_type", "The grant type is not supported.")
    }

    pub fn code(&self) -> &'static str {
        self.code
    }

    pub fn description(&self) -> &str {
        &self.description
    }
}

impl From<laravel::Error> for OAuthError {
    fn from(error: laravel::Error) -> Self {
        tracing::error!(%error, "OAuth request failed");

        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            ..Self::new(
                "server_error",
                "The authorization server encountered an unexpected condition.",
            )
        }
    }
}

impl IntoResponse for OAuthError {
    fn into_response(self) -> Response {
        let body = Json(json!({
            "error": self.code,
            "error_description": self.description,
        }));

        let response = (self.status, body)
            .into_response()
            .with_header("cache-control", "no-store")
            .with_header("pragma", "no-cache");

        if self.status == StatusCode::UNAUTHORIZED {
            return response.with_header("www-authenticate", "Basic realm=\"oauth\"");
        }

        response
    }
}
