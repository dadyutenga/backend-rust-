use laravel::config::Section;

#[derive(Clone, Section)]
pub struct Gateway {
    /// Upstream services as `name=https://host` pairs, such as `billing=https://billing.internal`.
    #[env("GATEWAY_UPSTREAMS", separator = ",")]
    pub upstreams: Vec<String>,

    #[env("GATEWAY_RATE_LIMIT_PER_MINUTE", default = 60)]
    pub default_rate_limit_per_minute: u32,

    #[env("GATEWAY_UPSTREAM_TIMEOUT", default = 10)]
    pub upstream_timeout: i64,

    #[env("LOG_RETENTION_DAYS", default = 90)]
    pub log_retention_days: i64,
}

impl Gateway {
    pub fn upstream(&self, service: &str) -> Option<&str> {
        self.upstreams.iter().find_map(|entry| {
            let (name, url) = entry.split_once('=')?;

            (name.trim() == service).then(|| url.trim().trim_end_matches('/'))
        })
    }
}
