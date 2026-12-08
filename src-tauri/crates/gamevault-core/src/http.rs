//! Minimal HTTP access for optional online features (artwork, metadata,
//! achievements). Everything goes through the [`Http`] trait so tests never
//! touch the network and the rest of the code never sees credentials in URLs.

use std::time::Duration;

/// A finished HTTP response (any status code).
#[derive(Debug, Clone, PartialEq)]
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Response {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// Network failure without technical details that could contain secrets.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum HttpError {
    #[error("network unavailable or request timed out")]
    Network,
    #[error("response too large")]
    TooLarge,
}

pub trait Http: Send + Sync {
    /// GET `url`, reading at most `max_bytes` of the body.
    fn get(&self, url: &str, max_bytes: u64) -> Result<Response, HttpError>;
}

/// Real client: blocking, short timeouts, no cookies, no redirects to other schemes.
pub struct NetHttp {
    agent: ureq::Agent,
}

impl NetHttp {
    pub fn new(version: &str) -> Self {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .http_status_as_error(false)
            .https_only(true)
            .user_agent(format!("GAMEVAULT/{version} (+desktop game launcher)"))
            .build()
            .into();
        Self { agent }
    }
}

impl Http for NetHttp {
    fn get(&self, url: &str, max_bytes: u64) -> Result<Response, HttpError> {
        let mut resp = self.agent.get(url).call().map_err(|e| {
            // Never log the URL: it may contain an API key.
            log::debug!("http request failed: {}", kind_of(&e));
            HttpError::Network
        })?;
        let status = resp.status().as_u16();
        let body = resp
            .body_mut()
            .with_config()
            .limit(max_bytes)
            .read_to_vec()
            .map_err(|e| match e {
                ureq::Error::BodyExceedsLimit(_) => HttpError::TooLarge,
                _ => HttpError::Network,
            })?;
        Ok(Response { status, body })
    }
}

fn kind_of(e: &ureq::Error) -> &'static str {
    match e {
        ureq::Error::Timeout(_) => "timeout",
        ureq::Error::Io(_) => "io",
        ureq::Error::HostNotFound => "host not found",
        ureq::Error::ConnectionFailed => "connection failed",
        ureq::Error::Tls(_) => "tls",
        _ => "other",
    }
}

#[cfg(test)]
pub mod mock {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    /// Serves canned responses by URL prefix and records every request.
    #[derive(Default)]
    pub struct MockHttp {
        pub routes: Mutex<Vec<(String, Response)>>,
        pub calls: Mutex<Vec<String>>,
        pub offline: bool,
    }

    impl MockHttp {
        pub fn route(&self, prefix: &str, status: u16, body: impl Into<Vec<u8>>) {
            self.routes.lock().unwrap().push((
                prefix.to_string(),
                Response {
                    status,
                    body: body.into(),
                },
            ));
        }

        pub fn calls_matching(&self, part: &str) -> usize {
            self.calls
                .lock()
                .unwrap()
                .iter()
                .filter(|c| c.contains(part))
                .count()
        }
    }

    impl Http for MockHttp {
        fn get(&self, url: &str, _max: u64) -> Result<Response, HttpError> {
            self.calls.lock().unwrap().push(url.to_string());
            if self.offline {
                return Err(HttpError::Network);
            }
            let routes = self.routes.lock().unwrap();
            // Longest matching prefix wins.
            let best: HashMap<usize, &Response> = routes
                .iter()
                .filter(|(p, _)| url.starts_with(p.as_str()))
                .map(|(p, r)| (p.len(), r))
                .collect();
            Ok(best
                .iter()
                .max_by_key(|(len, _)| **len)
                .map(|(_, r)| (*r).clone())
                .unwrap_or(Response {
                    status: 404,
                    body: Vec::new(),
                }))
        }
    }
}
