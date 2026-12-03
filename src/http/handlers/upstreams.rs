use laravel::http::Method;
use laravel::http::client::Error as ClientError;
use laravel::prelude::*;
use url::Url;

use crate::config::gateway::Gateway;
use crate::http::middleware::{Principal, insufficient_scope, reject};
use crate::services::upstream_client::UpstreamClient;

const FORWARDED_REQUEST_HEADERS: [&str; 6] = [
    "accept",
    "accept-language",
    "content-type",
    "if-match",
    "if-none-match",
    "idempotency-key",
];

const RETURNED_RESPONSE_HEADERS: [&str; 5] = ["content-type", "cache-control", "etag", "retry-after", "location"];

pub async fn forward(
    principal: Principal,
    upstream: Inject<UpstreamClient>,
    Params((service, path)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    proxy(&principal, &upstream, &service, &path, &request).await
}

pub async fn forward_root(
    principal: Principal,
    upstream: Inject<UpstreamClient>,
    Params(service): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    proxy(&principal, &upstream, &service, "", &request).await
}

async fn proxy(
    principal: &Principal,
    upstream: &UpstreamClient,
    service: &str,
    path: &str,
    request: &Request,
) -> laravel::Result<Response> {
    let config = laravel::config();
    let gateway = config.section::<Gateway>();

    let Some(base) = gateway.upstream(service) else {
        return Ok(reject(
            StatusCode::NOT_FOUND,
            "unknown_service",
            "No upstream is registered for this service.",
            None,
        ));
    };

    let is_read = matches!(*request.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    let required = format!("{service}:{}", if is_read { "read" } else { "write" });

    if !principal.has_scope(service) && !principal.has_scope(&required) {
        return Ok(insufficient_scope(&required));
    }

    let Some(url) = upstream_url(base, path, request) else {
        return Ok(reject(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "The request path is not allowed.",
            None,
        ));
    };

    let mut forwarded = upstream.http().request(request.method().clone(), url);

    for name in FORWARDED_REQUEST_HEADERS {
        if let Some(value) = request.header(name) {
            forwarded = forwarded.header(name, value);
        }
    }

    forwarded = forwarded
        .header("x-gateway-client-id", &principal.client.client_id)
        .header("x-gateway-scopes", principal.token.scopes.join(" "))
        .timeout(gateway.upstream_timeout.seconds());

    if let Some(id) = request.id() {
        forwarded = forwarded.header("x-request-id", id);
    }

    if let Some(user) = &principal.user {
        forwarded = forwarded.header("x-gateway-user-id", user.id.to_string());
    }

    if !is_read && let Some(body) = request.content().filter(|body| !body.is_empty()) {
        let content_type = request.header("content-type").unwrap_or("application/octet-stream");

        forwarded = forwarded.body(body.to_vec(), content_type);
    }

    let upstream_response = match forwarded.await {
        Ok(response) => response,
        Err(ClientError::Connection(error)) if error.is_timeout() => {
            return Ok(reject(
                StatusCode::GATEWAY_TIMEOUT,
                "upstream_timeout",
                "The upstream service timed out.",
                None,
            ));
        }
        Err(error) => {
            tracing::warn!(%error, service, "upstream request failed");

            return Ok(reject(
                StatusCode::BAD_GATEWAY,
                "bad_gateway",
                "The upstream service could not be reached.",
                None,
            ));
        }
    };

    let mut response = (upstream_response.status(), upstream_response.bytes().to_vec()).into_response();

    for name in RETURNED_RESPONSE_HEADERS {
        if let Some(value) = upstream_response.header(name) {
            response = response.with_header(name, value);
        }
    }

    Ok(response)
}

fn upstream_url(base: &str, path: &str, request: &Request) -> Option<String> {
    let mut url = Url::parse(base).ok()?;

    let segments: Vec<&str> = path.split('/').filter(|segment| !segment.is_empty()).collect();

    let is_safe = segments
        .iter()
        .all(|segment| !matches!(*segment, "." | "..") && !segment.chars().any(|c| c.is_control() || c == '\\'));

    if !is_safe {
        return None;
    }

    url.path_segments_mut().ok()?.pop_if_empty().extend(segments);

    url.set_query(Url::parse(&request.full_url()).ok()?.query());

    Some(url.into())
}
