//! Local Core operator projections and guarded lifecycle requests.
mod custody;
pub use custody::{SavedCustody, SavedCustodyError};
mod terminal;
pub use terminal::{
    TerminalCleanup, TerminalError, TerminalMetadata, TerminalOutput, TerminalRetirement,
    TerminalSession, TerminalSize, TerminalViewer,
};
mod certificates;
mod policy_reads;
mod resources;
pub use resources::*;
mod connection;
pub mod forms;
pub use connection::{Connection, connection_hint};
mod profiles;
pub use profiles::*;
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
use tokio::{runtime::Runtime as TokioRuntime, sync::watch};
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
            Self::Configuration => "Invalid Core target or authentication profile",
            Self::Authentication => "Core authentication required",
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

#[derive(Clone, Copy, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AuthMode {
    #[default]
    #[serde(alias = "")]
    LocalAdmin,
    OauthBearer,
}
/// Local cancellation only; no claim of issuer token revocation.
#[derive(Clone)]
pub struct SessionRetirement(watch::Sender<bool>);
impl SessionRetirement {
    pub(crate) fn same_session(&self, other: &Self) -> bool {
        self.0.same_channel(&other.0)
    }
    pub(crate) fn active(&self) -> bool {
        !*self.0.borrow()
    }
    pub fn retire(&self) {
        self.0.send_replace(true);
    }
}

/// Blocking interface for a dedicated worker thread. Holds credentials only in memory.
pub struct Client {
    http: reqwest::Client,
    endpoint: String,
    credential: HeaderValue,
    credential_header: &'static str,
    retirement: SessionRetirement,
    runtime: TokioRuntime,
}

impl Client {
    pub fn new(api: &str, token: &str) -> Result<Self, Error> {
        Self::local_address(api)?;
        Self::authenticated(api, token, AuthMode::LocalAdmin, &[])
    }
    /// Admission is checked before credential lookup by the profile resolver.
    pub fn validate_target(api: &str, mode: AuthMode, scopes: &[String]) -> Result<String, Error> {
        if api.len() > 4096
            || api
                .bytes()
                .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
        {
            return Err(Error::Configuration);
        }
        let url = reqwest::Url::parse(api).map_err(|_| Error::Configuration)?;
        if !matches!(url.scheme(), "http" | "https")
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || url.port_or_known_default().is_none()
        {
            return Err(Error::Configuration);
        }
        let authority = api
            .split_once("://")
            .ok_or(Error::Configuration)?
            .1
            .split('/')
            .next()
            .unwrap_or("");
        if authority.contains('@') || authority.contains('%') {
            return Err(Error::Configuration);
        }
        let host = if let Some(v) = authority.strip_prefix('[') {
            v.split(']').next().unwrap_or("")
        } else {
            authority.split(':').next().unwrap_or("")
        };
        let local = host.eq_ignore_ascii_case("localhost")
            || host
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback());
        if !local
            && (url.scheme() != "https"
                || mode != AuthMode::OauthBearer
                || !scopes.iter().any(|s| s == "service-lasso:read"))
        {
            return Err(Error::Configuration);
        }
        Ok(api.trim_end_matches('/').to_owned())
    }
    pub fn authenticated(
        api: &str,
        token: &str,
        mode: AuthMode,
        scopes: &[String],
    ) -> Result<Self, Error> {
        let target = Self::validate_target(api, mode, scopes)?;
        if token.is_empty() || token.len() > 8192 || !token.bytes().all(|c| c.is_ascii_graphic()) {
            return Err(Error::Authentication);
        }
        let value = if mode == AuthMode::OauthBearer {
            format!("Bearer {token}")
        } else {
            token.to_owned()
        };
        Self::build(
            &target,
            HeaderValue::from_str(&value).map_err(|_| Error::Authentication)?,
            mode,
        )
    }
    /// Use only the local actor already recognized by Core. Never retry a rejected token this way.
    pub fn local(api: &str) -> Result<Self, Error> {
        let addr = Self::local_address(api)?;
        Self::build(
            &format!("http://{addr}"),
            HeaderValue::from_static(""),
            AuthMode::LocalAdmin,
        )
    }
    pub fn retirement(&self) -> SessionRetirement {
        self.retirement.clone()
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

    // Each serial runtime owns a distinct pool. A cloned async Client would
    // retain sockets driven by another idle current-thread runtime.
    fn http_client() -> Result<reqwest::Client, Error> {
        reqwest::Client::builder()
            .no_proxy()
            .redirect(redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(3))
            .build()
            .map_err(|_| Error::Unavailable)
    }

    fn build(api: &str, mut credential: HeaderValue, mode: AuthMode) -> Result<Self, Error> {
        credential.set_sensitive(true);
        let http = Self::http_client()?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| Error::Unavailable)?;
        Ok(Self {
            http,
            endpoint: format!("{api}/api/operator/v2"),
            credential,
            credential_header: if mode == AuthMode::OauthBearer {
                "authorization"
            } else {
                "x-service-lasso-admin-token"
            },
            retirement: SessionRetirement(watch::channel(false).0),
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

    fn authorize(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if self.credential.is_empty() {
            request
        } else {
            request.header(self.credential_header, self.credential.clone())
        }
    }
    fn get(&self, path: &str) -> reqwest::RequestBuilder {
        self.authorize(self.http.get(format!("{}{path}", self.endpoint)))
    }

    async fn fetch(&self, request: reqwest::RequestBuilder) -> Result<Vec<u8>, Error> {
        self.fetch_status(request, false).await
    }

    async fn fetch_status(
        &self,
        request: reqwest::RequestBuilder,
        allow_accepted: bool,
    ) -> Result<Vec<u8>, Error> {
        self.fetch_reply(request, allow_accepted, false)
            .await?
            .ok_or(Error::InvalidResponse)
    }
    /// Only the explicit read-only compatibility caller can classify a bounded,
    /// closed invalid_request response as permission for one default GET.
    async fn fetch_reply(
        &self,
        request: reqwest::RequestBuilder,
        allow_accepted: bool,
        allow_invalid_request: bool,
    ) -> Result<Option<Vec<u8>>, Error> {
        let mut retirement = self.retirement.0.subscribe();
        if *retirement.borrow() {
            return Err(Error::Authentication);
        }
        let response = tokio::select! {
            biased;
            _ = retirement.changed() => return Err(Error::Authentication),
            response = request.send() => response,
        };
        let mut response = response.map_err(|e| {
            if e.is_timeout() {
                Error::Timeout
            } else {
                Error::Unavailable
            }
        })?;
        let invalid_request = allow_invalid_request && response.status() == StatusCode::BAD_REQUEST;
        match response.status() {
            StatusCode::BAD_REQUEST if invalid_request => {}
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
        loop {
            let next = tokio::select! {
                biased;
                _ = retirement.changed() => return Err(Error::Authentication),
                chunk = response.chunk() => chunk.map_err(|_| Error::InvalidResponse)?,
            };
            let Some(chunk) = next else {
                break;
            };
            let limit = if invalid_request { 8192 } else { MAX_BYTES };
            if chunk.len() > limit - body.len() {
                return Err(Error::InvalidResponse);
            }
            body.extend_from_slice(&chunk);
        }
        if invalid_request {
            #[derive(serde::Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Refusal {
                code: String,
                #[serde(default, rename = "error")]
                _error: Option<String>,
            }
            let refusal: Refusal =
                serde_json::from_slice(&body).map_err(|_| Error::InvalidResponse)?;
            return if refusal.code == "invalid_request" {
                Ok(None)
            } else {
                Err(Error::InvalidResponse)
            };
        }
        Ok(Some(body))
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
pub use lifecycle::{
    CancellationOutcome, CancellationReview, CancellationStatus, LifecycleAction, LifecycleError,
    LifecyclePlan, LifecycleReceipt, SavedLegacyObservation, SavedObservation, SavedOperation,
    SavedRecordError, SavedScope,
};

mod catalog;
pub use catalog::{CatalogPlan, RegisterInput};

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use custody::{
    NativeCustodyOwner, NativeOwnerError, NativePreparedRecord, NativePublicationEffect,
    NativeSavedRecord,
};

mod cleanup;
pub use cleanup::{CleanupBasis, SavedCleanup, SavedRetirementReview};

#[cfg(windows)]
pub use custody::{
    WindowsCustodyOwner, WindowsOwnerError, WindowsPreparedRecord, WindowsPublicationEffect,
    WindowsSavedRecord,
};
