//! Local Core operator projections and guarded lifecycle requests.
mod certificates;
mod policy_reads;
mod resources;
pub use resources::*;
mod connection;
pub mod forms;
pub use connection::{Connection, connection_hint};
mod detail;
mod graph;
mod observations;
pub use detail::*;
pub use graph::*;
pub use observations::*;
mod explorer;
mod wire;
pub use explorer::{Collection, Record};

use reqwest::{StatusCode, header::HeaderValue, redirect};
use std::{collections::HashSet, fmt, net::SocketAddr, time::Duration};
use tokio::runtime::Runtime as TokioRuntime;
pub use wire::Service;

const MAX_PAGES: usize = 128;
const MAX_BYTES: usize = 262_144;
const DEADLINE: Duration = Duration::from_secs(8);

/// Closed failure categories prevent transport details and server text reaching the terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Configuration,
    Authentication,
    PermissionDenied,
    Unavailable,
    Timeout,
    Unsupported,
    InvalidResponse,
    Incomplete,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Configuration => "Use an HTTP loopback address with an explicit port",
            Self::Authentication => "Local Core authentication required",
            Self::PermissionDenied => "Core denied inventory access",
            Self::Unavailable => "Core inventory unavailable",
            Self::Timeout => "Core inventory request timed out",
            Self::Unsupported => "Core operator/v2 inventory unsupported",
            Self::InvalidResponse => "Invalid Core inventory response",
            Self::Incomplete => "Incomplete or expired Core snapshot",
        })
    }
}
impl std::error::Error for Error {}

/// Blocking interface for a dedicated worker thread. Holds credentials only in memory.
pub struct Client {
    http: reqwest::Client,
    endpoint: String,
    credential: HeaderValue,
    runtime: TokioRuntime,
}

impl Client {
    pub fn new(api: &str, token: &str) -> Result<Self, Error> {
        if token.is_empty() || token.len() > 8192 || !token.bytes().all(|c| c.is_ascii_graphic()) {
            return Err(Error::Authentication);
        }
        Self::build(
            api,
            HeaderValue::from_str(token).map_err(|_| Error::Authentication)?,
        )
    }

    /// Use only the local actor already recognized by Core. Never retry a rejected token this way.
    pub fn local(api: &str) -> Result<Self, Error> {
        Self::build(api, HeaderValue::from_static(""))
    }

    pub fn local_address(api: &str) -> Result<SocketAddr, Error> {
        // Parse a socket, then reconstruct the URL. Never let URL normalization,
        // redirects, DNS or a process-wide HTTP proxy choose the token recipient.
        api.strip_prefix("http://")
            .filter(|s| !s.contains('%'))
            .and_then(|s| s.strip_suffix('/').unwrap_or(s).parse::<SocketAddr>().ok())
            .filter(|a| a.ip().is_loopback() && a.port() != 0)
            .ok_or(Error::Configuration)
    }

    fn build(api: &str, mut credential: HeaderValue) -> Result<Self, Error> {
        let addr = Self::local_address(api)?;
        credential.set_sensitive(true);
        let http = reqwest::Client::builder()
            .no_proxy()
            .redirect(redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(3))
            .build()
            .map_err(|_| Error::Unavailable)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| Error::Unavailable)?;
        Ok(Self {
            http,
            endpoint: format!("http://{addr}/api/operator/v2"),
            credential,
            runtime,
        })
    }

    /// Fetch all pages in runtime order. A failed continuation never exposes a prefix.
    pub fn services(&self) -> Result<Vec<Service>, Error> {
        self.bounded(self.inventory())
    }

    fn bounded<T>(&self, read: impl Future<Output = Result<T, Error>>) -> Result<T, Error> {
        self.runtime.block_on(async {
            tokio::time::timeout(DEADLINE, read)
                .await
                .map_err(|_| Error::Timeout)?
        })
    }

    fn get(&self, path: &str) -> reqwest::RequestBuilder {
        let request = self.http.get(format!("{}{path}", self.endpoint));
        if self.credential.is_empty() {
            request
        } else {
            request.header("x-service-lasso-admin-token", self.credential.clone())
        }
    }

    async fn fetch(&self, request: reqwest::RequestBuilder) -> Result<Vec<u8>, Error> {
        self.fetch_status(request, false).await
    }

    async fn fetch_status(
        &self,
        request: reqwest::RequestBuilder,
        allow_accepted: bool,
    ) -> Result<Vec<u8>, Error> {
        let mut response = request.send().await.map_err(|e| {
            if e.is_timeout() {
                Error::Timeout
            } else {
                Error::Unavailable
            }
        })?;
        match response.status() {
            StatusCode::OK => {}
            StatusCode::ACCEPTED if allow_accepted => {}
            StatusCode::UNAUTHORIZED => return Err(Error::Authentication),
            StatusCode::FORBIDDEN => return Err(Error::PermissionDenied),
            StatusCode::NOT_FOUND | StatusCode::NOT_IMPLEMENTED => {
                return Err(Error::Unsupported);
            }
            StatusCode::CONFLICT | StatusCode::GONE => return Err(Error::Incomplete),
            s if s.is_server_error() || s == StatusCode::TOO_MANY_REQUESTS => {
                return Err(Error::Unavailable);
            }
            _ => return Err(Error::InvalidResponse),
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| Error::InvalidResponse)? {
            if chunk.len() > MAX_BYTES - body.len() {
                return Err(Error::InvalidResponse);
            }
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }

    async fn inventory(&self) -> Result<Vec<Service>, Error> {
        let mut rows = Vec::new();
        let mut cursors = HashSet::new();
        let mut services = HashSet::new();
        let mut cursor: Option<String> = None;
        let mut binding = None;
        for _ in 0..MAX_PAGES {
            let mut request = self
                .get("/services")
                .query(&[("filter", "all"), ("limit", "25")]);
            if let Some(ref next) = cursor {
                request = request.query(&[("cursor", next)]);
            }
            let body = self.fetch(request).await?;
            let page = wire::decode(&body)?;
            // Older Core builds ignore limit, return the first 100 records and do
            // not mark truncation. Never report this ambiguous cap as complete.
            if page.rows.len() > 25
                && (cursor.is_some() || page.next_cursor.is_some() || page.rows.len() >= 100)
            {
                return Err(Error::Incomplete);
            }
            let identity = (page.snapshot_id, page.source_revision, page.expires_at);
            if binding.get_or_insert_with(|| identity.clone()) != &identity {
                return Err(Error::Incomplete);
            }
            for row in page.rows {
                if !services.insert(row.service_id.clone()) {
                    return Err(Error::Incomplete);
                }
                rows.push(row);
            }
            let Some(next) = page.next_cursor else {
                return Ok(rows);
            };
            if !cursors.insert(next.clone()) {
                return Err(Error::Incomplete);
            }
            cursor = Some(next);
        }
        Err(Error::Incomplete)
    }
}

mod lifecycle;
pub use lifecycle::{LifecycleAction, LifecycleError, LifecyclePlan, LifecycleReceipt};

mod catalog;
pub use catalog::{CatalogPlan, RegisterInput};
