//! Terminal requests bypass generic observation/custody entirely.
use super::{Result, TerminalError, TerminalRetirement, wire::Secret};
use crate::{Client, Error, SessionRetirement, wire as codec};
use reqwest::{RequestBuilder, header::HeaderValue};
use serde::Deserialize;
use std::{fmt, net::IpAddr};
use zeroize::Zeroizing;

pub(super) struct Transport {
    http: reqwest::Client,
    endpoint: String,
    credential: HeaderValue,
    header: &'static str,
    actor: SessionRetirement,
    view: TerminalRetirement,
    runtime: tokio::runtime::Runtime,
}
impl fmt::Debug for Transport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[private terminal transport]")
    }
}
fn local(endpoint: &str) -> bool {
    let Some(origin) = endpoint.strip_suffix("/api/operator/v2") else {
        return false;
    };
    let Some((_, authority)) = origin.split_once("://") else {
        return false;
    };
    let host = if let Some(ipv6) = authority.strip_prefix('[') {
        ipv6.split(']').next().unwrap_or("")
    } else {
        authority.split(':').next().unwrap_or("")
    };
    host.eq_ignore_ascii_case("localhost")
        || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}
impl Transport {
    pub(super) fn new(client: &Client) -> Result<Self> {
        if !local(&client.endpoint) {
            return Err(Error::PermissionDenied.into());
        }
        if *client.retirement.0.borrow() {
            return Err(Error::Authentication.into());
        }
        Ok(Self {
            http: Client::http_client()?,
            endpoint: client.endpoint.clone(),
            credential: client.credential.clone(),
            header: client.credential_header,
            actor: client.retirement.clone(),
            view: TerminalRetirement(tokio::sync::watch::channel(false).0),
            runtime: tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|_| Error::Unavailable)?,
        })
    }
    pub(super) fn check_connection(&self, expected: &crate::Connection) -> Result<()> {
        let actual = self.run_decoded(
            self.request(reqwest::Method::GET, "/reconciliation-context", None)?,
            false,
            4096,
            |raw| Ok(crate::connection::decode_context(raw)?),
        )?;
        if expected.matches_context(&actual) {
            Ok(())
        } else {
            Err(TerminalError::Stale)
        }
    }
    pub(super) fn actor(&self) -> SessionRetirement {
        self.actor.clone()
    }
    pub(super) fn retirement(&self) -> TerminalRetirement {
        self.view.clone()
    }
    pub(super) fn current(&self) -> bool {
        !*self.actor.0.borrow() && !self.view.retired()
    }
    pub(super) fn actor_active(&self) -> bool {
        !*self.actor.0.borrow()
    }
    fn request(
        &self,
        method: reqwest::Method,
        path: &str,
        viewer: Option<&Secret>,
    ) -> Result<RequestBuilder> {
        let mut request = self
            .http
            .request(method, format!("{}{path}", self.endpoint));
        if !self.credential.is_empty() {
            request = request.header(self.header, self.credential.clone());
        }
        if let Some(token) = viewer {
            let mut header =
                HeaderValue::from_str(token.as_str()).map_err(|_| Error::InvalidResponse)?;
            header.set_sensitive(true);
            request = request.header("x-service-lasso-terminal-viewer", header);
        }
        Ok(request)
    }
    fn run<T: serde::de::DeserializeOwned>(
        &self,
        request: RequestBuilder,
        cleanup: bool,
    ) -> Result<T> {
        self.run_decoded(request, cleanup, 96 * 1024, |raw| {
            Ok(codec::envelope::<T>(raw)?.0)
        })
    }
    fn run_decoded<T>(
        &self,
        request: RequestBuilder,
        cleanup: bool,
        limit: usize,
        decode: fn(&[u8]) -> Result<T>,
    ) -> Result<T> {
        self.runtime.block_on(async {
            let deadline = if cleanup {
                std::time::Duration::from_secs(2)
            } else {
                crate::DEADLINE
            };
            tokio::time::timeout(deadline, self.exchange(request, cleanup, limit, decode))
                .await
                .map_err(|_| TerminalError::Core(Error::Timeout))?
        })
    }
    pub(super) fn get<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.run(self.request(reqwest::Method::GET, path, None)?, false)
    }
    pub(super) fn get_viewer<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        viewer: &Secret,
    ) -> Result<T> {
        self.run(
            self.request(reqwest::Method::GET, path, Some(viewer))?,
            false,
        )
    }
    pub(super) fn post<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.run(
            self.request(reqwest::Method::POST, path, None)?
                .header("content-type", "application/json")
                .body("{}"),
            false,
        )
    }
    pub(super) fn control<T: serde::de::DeserializeOwned, B: serde::Serialize>(
        &self,
        path: &str,
        viewer: &Secret,
        controller: Option<&Secret>,
        body: &B,
        cleanup: bool,
    ) -> Result<T> {
        struct PrivateBody(Zeroizing<Vec<u8>>);
        impl AsRef<[u8]> for PrivateBody {
            fn as_ref(&self) -> &[u8] {
                &self.0
            }
        }
        let raw = Zeroizing::new(serde_json::to_vec(body).map_err(|_| Error::InvalidResponse)?);
        let mut request = self.request(reqwest::Method::POST, path, Some(viewer))?;
        if let Some(token) = controller {
            let mut header =
                HeaderValue::from_str(token.as_str()).map_err(|_| Error::InvalidResponse)?;
            header.set_sensitive(true);
            request = request.header("x-service-lasso-terminal-controller", header);
        }
        self.run(
            request
                .header("content-type", "application/json")
                .body(bytes::Bytes::from_owner(PrivateBody(raw))),
            cleanup,
        )
    }
    pub(super) fn preview<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        viewer: &Secret,
    ) -> Result<T> {
        self.run(
            self.request(reqwest::Method::POST, path, Some(viewer))?
                .header("content-type", "application/json")
                .body("{}"),
            false,
        )
    }
    pub(super) fn detach<T: serde::de::DeserializeOwned>(
        &self,
        base: &str,
        viewer: &Secret,
    ) -> Result<T> {
        self.run(
            self.request(
                reqwest::Method::POST,
                &format!("{base}/detach"),
                Some(viewer),
            )?
            .header("content-type", "application/json")
            .body("{}"),
            true,
        )
    }
    async fn exchange<T>(
        &self,
        request: RequestBuilder,
        cleanup: bool,
        limit: usize,
        decode: fn(&[u8]) -> Result<T>,
    ) -> Result<T> {
        let mut actor = self.actor.0.subscribe();
        let mut view = self.view.0.subscribe();
        if !cleanup && *view.borrow() {
            return Err(TerminalError::Stale);
        }
        if *actor.borrow() {
            return Err(Error::Authentication.into());
        }
        let response = tokio::select! {
            biased;
            _ = actor.changed() => return Err(Error::Authentication.into()),
            _ = view.changed(), if !cleanup => return Err(TerminalError::Stale),
            response = request.send() => response,
        };
        let mut response = response.map_err(|error| {
            TerminalError::Core(if error.is_timeout() {
                Error::Timeout
            } else {
                Error::Unavailable
            })
        })?;
        let status = response.status().as_u16();
        let limit = if status == 200 { limit } else { 8192 };
        let mut raw = Zeroizing::new(Vec::new());
        loop {
            let chunk = tokio::select! {
                biased;
                _ = actor.changed() => return Err(Error::Authentication.into()),
            _ = view.changed(), if !cleanup => return Err(TerminalError::Stale),
                chunk = response.chunk() => chunk.map_err(|_| Error::InvalidResponse)?,
            };
            let Some(chunk) = chunk else {
                break;
            };
            if chunk.len() > limit - raw.len() {
                return Err(Error::InvalidResponse.into());
            }
            raw.extend_from_slice(&chunk);
        }
        if *actor.borrow() {
            return Err(Error::Authentication.into());
        }
        if !cleanup && *view.borrow() {
            return Err(TerminalError::Stale);
        }
        if status != 200 {
            let error = response_error(&raw, status);
            if matches!(error, TerminalError::Core(Error::Authentication)) {
                self.actor.retire();
            }
            return Err(error);
        }
        decode(&raw)
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ErrorEnvelope {
    contract_version: String,
    request_id: String,
    generated_at: String,
    #[serde(deserialize_with = "codec::object")]
    error: ErrorBody,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ErrorBody {
    code: String,
    message_key: String,
    retryability: String,
    field_errors: Vec<serde_json::Value>,
}
fn policy(code: &str, status: u16) -> Option<(&'static str, u16, &'static str)> {
    Some(match code {
        "invalid_request" => ("invalid_request", 400, "never"),
        "invalid_utf8" => ("invalid_utf8", 400, "never"),
        "duplicate_key" => ("duplicate_key", 400, "never"),
        "limit_exceeded" if status == 429 => ("limit_exceeded", 429, "read_retry"),
        "limit_exceeded" => ("limit_exceeded", 400, "never"),
        "unsupported_version" => ("unsupported_version", 400, "never"),
        "unsupported_capability" => ("unsupported_capability", 422, "never"),
        "unsupported_selector" => ("unsupported_selector", 422, "never"),
        "validation_failed" => ("validation_failed", 422, "new_preview"),
        "authentication_required" => ("authentication_required", 401, "never"),
        "permission_denied" => ("permission_denied", 403, "never"),
        "confirmation_required" => ("confirmation_required", 409, "new_preview"),
        "confirmation_expired" => ("confirmation_expired", 409, "new_preview"),
        "binding_stale" => ("binding_stale", 409, "new_preview"),
        "revision_conflict" => ("revision_conflict", 409, "new_preview"),
        "operation_conflict" => ("operation_conflict", 409, "never"),
        "operation_unknown" => ("operation_unknown", 503, "never"),
        "source_unavailable" => ("source_unavailable", 503, "read_retry"),
        "source_corrupt" => ("source_corrupt", 503, "read_retry"),
        "snapshot_expired" => ("snapshot_expired", 410, "read_retry"),
        "source_replaced" => ("source_replaced", 409, "read_retry"),
        "storage_unavailable" => ("storage_unavailable", 503, "read_retry"),
        "dependency_blocked" => ("dependency_blocked", 422, "new_preview"),
        "ownership_unknown" => ("ownership_unknown", 503, "never"),
        "not_found" => ("not_found", 404, "never"),
        "internal_error" => ("internal_error", 500, "never"),
        _ => return None,
    })
}
fn response_error(raw: &[u8], status: u16) -> TerminalError {
    let decode = || -> Option<TerminalError> {
        let codec::Object(value) =
            serde_json::from_slice::<codec::Object<ErrorEnvelope>>(raw).ok()?;
        if value.contract_version != "service-lasso-operator.v2"
            || !codec::id(&value.request_id)
            || codec::timestamp(&value.generated_at).is_err()
            || !value.error.field_errors.is_empty()
        {
            return None;
        }
        let (code, expected, retry) = policy(&value.error.code, status)?;
        if status != expected
            || value.error.retryability != retry
            || value.error.message_key != format!("operator.error.{code}")
        {
            return None;
        }
        Some(match code {
            "authentication_required" => Error::Authentication.into(),
            "permission_denied" => Error::PermissionDenied.into(),
            "binding_stale" | "revision_conflict" | "snapshot_expired" | "source_replaced" => {
                TerminalError::Stale
            }
            "confirmation_required" | "confirmation_expired" => TerminalError::Confirmation,
            _ => TerminalError::Denied(code),
        })
    };
    decode().unwrap_or_else(|| Error::InvalidResponse.into())
}

impl Drop for Transport {
    fn drop(&mut self) {
        self.view.retire();
    }
}
