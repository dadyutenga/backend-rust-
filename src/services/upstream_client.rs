use laravel::http::client::{Client, reqwest};
use laravel::prelude::*;

pub struct UpstreamClient {
    http: Client,
}

impl UpstreamClient {
    pub fn new() -> Self {
        Self {
            http: Client::new()
                .connect_timeout(5.seconds())
                .user_agent("Gateway/1.0")
                .configure_transport(|transport| transport.redirect(reqwest::redirect::Policy::none())),
        }
    }

    pub fn http(&self) -> &Client {
        &self.http
    }
}

impl Default for UpstreamClient {
    fn default() -> Self {
        Self::new()
    }
}
