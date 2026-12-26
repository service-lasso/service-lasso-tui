//! Catalog installation and released-service registration remain Core-owned.
//! Plans bind the public selection, admission revision and reconciliation identity.
use crate::{
    Availability, Client, Error, LifecycleAction, LifecycleError, LifecycleReceipt,
    connection::Context,
    lifecycle::{Submission, valid_result},
    wire::{self, id, object, rows, service_id, timestamp},
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::json;
type Result<T> = std::result::Result<T, LifecycleError>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegisterInput {
    pub repo: String,
    pub tag: String,
    pub expected_commit: String,
    pub expected_manifest_sha256: String,
}
fn atom(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
pub(crate) fn package(s: &str) -> bool {
    let s = s.strip_prefix('@').unwrap_or(s);
    s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric) && atom(s, 128)
}
fn repo(s: &str) -> bool {
    s.len() <= 200 && s.split('/').count() == 2 && s.split('/').all(|v| atom(v, 128))
}
fn hex(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn public(s: &str) -> bool {
    !s.is_empty() && s.len() <= 256 && !s.chars().any(char::is_control)
}
impl RegisterInput {
    fn valid(&self) -> bool {
        repo(&self.repo)
            && self.tag.len() <= 128
            && self
                .tag
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphanumeric)
            && self.tag.split('/').all(|s| atom(s, 128))
            && hex(&self.expected_commit, 40)
            && hex(&self.expected_manifest_sha256, 64)
    }
}
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Selection {
    package_id: String,
    version: String,
    asset_name: String,
    source: String,
    sha256: String,
    service_id: String,
    service_version: String,
}
impl Selection {
    fn valid(&self) -> bool {
        package(&self.package_id)
            && public(&self.version)
            && public(&self.asset_name)
            && repo(&self.source)
            && hex(&self.sha256, 64)
            && service_id(&self.service_id)
            && public(&self.service_version)
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct InstallGrant {
    action_id: String,
    expected_revision: String,
    #[serde(deserialize_with = "object")]
    selection: Selection,
    availability: Availability,
    confirmation_policy: String,
}
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Approved {
    repo: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RegisterGrant {
    availability: Availability,
    expected_revision: String,
    #[serde(deserialize_with = "rows")]
    allowlist: Vec<Approved>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Confirmation {
    required: bool,
    id: String,
    phrase_key: String,
    #[serde(default)]
    expires_at: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct InstallPreview {
    scope: String,
    action_id: String,
    plan_id: String,
    expected_revision: String,
    generation: String,
    #[serde(deserialize_with = "object")]
    selection: Selection,
    targets: Vec<String>,
    effects: Vec<String>,
    #[serde(deserialize_with = "object")]
    confirmation: Confirmation,
    expires_at: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RegisterSelection {
    repo: String,
    tag: String,
    expected_commit: String,
    expected_manifest_sha256: String,
    target_service_id: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RegisterPreview {
    plan_id: String,
    expected_revision: String,
    #[serde(deserialize_with = "object")]
    selection: RegisterSelection,
    #[serde(deserialize_with = "object")]
    confirmation: Confirmation,
    expires_at: String,
}
enum Admission {
    Install(Selection),
    Register(RegisterInput, Vec<Approved>),
}
pub struct CatalogPlan {
    endpoint: String,
    context: Context,
    route: String,
    revision: String,
    plan_id: String,
    target: String,
    confirmation: Confirmation,
    expires: String,
    admission: Admission,
    effects: Vec<String>,
    targets: Vec<String>,
}
impl std::fmt::Debug for CatalogPlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CatalogPlan")
            .field("action", &self.action())
            .finish_non_exhaustive()
    }
}
impl CatalogPlan {
    pub fn service_id(&self) -> &str {
        &self.target
    }
    pub fn action(&self) -> LifecycleAction {
        match self.admission {
            Admission::Install(_) => LifecycleAction::Install,
            Admission::Register(..) => LifecycleAction::Registration,
        }
    }
    pub fn targets(&self) -> &[String] {
        &self.targets
    }
    pub fn effects(&self) -> &[String] {
        &self.effects
    }
    pub fn phrase(&self) -> &str {
        &self.confirmation.phrase_key
    }
    pub fn expires_at(&self) -> &str {
        &self.expires
    }
    pub fn provenance(&self) -> Vec<String> {
        match &self.admission {
            Admission::Install(s) => vec![
                format!("{} · {} · {}", s.package_id, s.version, s.asset_name),
                format!("{} · SHA256 {}", s.source, s.sha256),
            ],
            Admission::Register(i, _) => vec![
                format!("{} · {}", i.repo, i.tag),
                format!("Commit {}", i.expected_commit),
                format!("Manifest SHA256 {}", i.expected_manifest_sha256),
            ],
        }
    }
    fn fresh(&self) -> Result<()> {
        if timestamp(&self.expires)? <= chrono::DateTime::<Utc>::from(std::time::SystemTime::now())
            || self
                .confirmation
                .expires_at
                .as_deref()
                .map(timestamp)
                .transpose()?
                .is_some_and(|t| t <= chrono::DateTime::<Utc>::from(std::time::SystemTime::now()))
        {
            Err(LifecycleError::Stale)
        } else {
            Ok(())
        }
    }
    fn validate(&self) -> Result<()> {
        let c = &self.confirmation;
        let nonce = c
            .phrase_key
            .strip_prefix("confirm service-install ")
            .ok_or(Error::InvalidResponse)?;
        if !id(&self.plan_id)
            || !id(&self.revision)
            || !service_id(&self.target)
            || !c.required
            || !id(&c.id)
            || !hex(nonce, 32)
            || c.expires_at
                .as_deref()
                .map(timestamp)
                .transpose()?
                .is_some_and(|t| t > timestamp(&self.expires).unwrap_or(t))
        {
            return Err(Error::InvalidResponse.into());
        }
        self.fresh()
    }
}
fn available(a: &Availability) -> Result<()> {
    if a.available {
        Ok(())
    } else {
        Err(LifecycleError::Denied(
            if a.reason_code.as_deref() == Some("permission_denied") {
                "permission denied"
            } else {
                "Core refused catalog preflight"
            },
        ))
    }
}
impl Client {
    fn catalog_post(&self, path: &str, body: serde_json::Value) -> reqwest::RequestBuilder {
        let r = self
            .http
            .post(format!("{}{path}", self.endpoint))
            .header("content-type", "application/json")
            .body(body.to_string());
        self.authorize(r)
    }
    async fn install_grant(&self, pkg: &str) -> Result<InstallGrant> {
        let g = wire::envelope::<InstallGrant>(
            &self
                .fetch(self.get(&format!("/catalog/{pkg}/install/availability")))
                .await?,
        )?
        .0;
        available(&g.availability)?;
        if g.action_id != "service_install"
            || g.confirmation_policy != "required"
            || !id(&g.expected_revision)
            || !g.selection.valid()
            || g.selection.package_id != pkg
        {
            return Err(Error::InvalidResponse.into());
        }
        Ok(g)
    }
    async fn register_grant(&self, input: &RegisterInput) -> Result<RegisterGrant> {
        let g = wire::envelope::<RegisterGrant>(
            &self.fetch(self.get("/register/availability")).await?,
        )?
        .0;
        available(&g.availability)?;
        let mut seen = std::collections::HashSet::new();
        if !id(&g.expected_revision)
            || g.allowlist.len() > 256
            || !g
                .allowlist
                .iter()
                .all(|a| repo(&a.repo) && seen.insert(&a.repo))
        {
            return Err(Error::InvalidResponse.into());
        }
        if !g.allowlist.iter().any(|a| a.repo == input.repo) {
            return Err(LifecycleError::Denied("repository is not approved"));
        }
        Ok(g)
    }
    pub fn catalog_preview(&self, pkg: &str) -> Result<CatalogPlan> {
        if !package(pkg) {
            return Err(Error::InvalidResponse.into());
        }
        self.runtime.block_on(async {
            tokio::time::timeout(std::time::Duration::from_secs(8), async {
                let context = self.reconciliation_context().await?;
                let g = self.install_grant(pkg).await?;
                let route = format!("/catalog/{pkg}/install");
                let p = wire::envelope::<InstallPreview>(
                    &self
                        .fetch(self.catalog_post(
                            &format!("{route}/preview"),
                            json!({"expectedRevision":g.expected_revision}),
                        ))
                        .await?,
                )?
                .0;
                if self.reconciliation_context().await? != context {
                    return Err(LifecycleError::Stale);
                }
                if p.scope != "catalog"
                    || p.action_id != "service_install"
                    || !id(&p.generation)
                    || p.expected_revision != g.expected_revision
                    || p.selection != g.selection
                    || p.targets != [p.selection.service_id.clone()]
                    || p.effects != ["catalog_install"]
                    || p.confirmation.expires_at.is_none()
                {
                    return Err(Error::InvalidResponse.into());
                }
                let plan = CatalogPlan {
                    endpoint: self.endpoint.clone(),
                    context,
                    route,
                    revision: g.expected_revision,
                    plan_id: p.plan_id,
                    target: p.selection.service_id.clone(),
                    confirmation: p.confirmation,
                    expires: p.expires_at,
                    admission: Admission::Install(p.selection),
                    effects: p.effects,
                    targets: p.targets,
                };
                plan.validate()?;
                Ok(plan)
            })
            .await
            .map_err(|_| LifecycleError::Core(Error::Timeout))?
        })
    }
    pub fn registration_preview(&self, input: RegisterInput) -> Result<CatalogPlan> {
        if !input.valid() {
            return Err(Error::InvalidResponse.into());
        }
        self.runtime.block_on(async { tokio::time::timeout(std::time::Duration::from_secs(8),async {
            let context=self.reconciliation_context().await?;let g=self.register_grant(&input).await?;
            let p=wire::envelope::<RegisterPreview>(&self.fetch(self.catalog_post("/register/preview",json!({"expectedRevision":g.expected_revision,"repo":input.repo,"tag":input.tag,"expectedCommit":input.expected_commit,"expectedManifestSha256":input.expected_manifest_sha256}))).await?)?.0;
            if self.reconciliation_context().await?!=context{return Err(LifecycleError::Stale)}
            let s=&p.selection;
            if p.expected_revision!=g.expected_revision||s.repo!=input.repo||s.tag!=input.tag||s.expected_commit!=input.expected_commit||s.expected_manifest_sha256!=input.expected_manifest_sha256||!service_id(&s.target_service_id)||p.confirmation.expires_at.is_some(){return Err(Error::InvalidResponse.into())}
            let plan=CatalogPlan{endpoint:self.endpoint.clone(),context,route:"/register".into(),revision:g.expected_revision,plan_id:p.plan_id,target:s.target_service_id.clone(),confirmation:p.confirmation,expires:p.expires_at,admission:Admission::Register(input,g.allowlist),effects:vec!["register released service".into()],targets:vec![s.target_service_id.clone()]};plan.validate()?;Ok(plan)
        }).await.map_err(|_|LifecycleError::Core(Error::Timeout))? })
    }
    pub fn catalog_execute(&self, plan: CatalogPlan, response: &str) -> Result<LifecycleReceipt> {
        if plan.endpoint != self.endpoint {
            return Err(LifecycleError::Stale);
        }
        if response != plan.phrase() {
            return Err(LifecycleError::Confirmation);
        }
        plan.fresh()?;
        let receipt=self.runtime.block_on(async { tokio::time::timeout(std::time::Duration::from_secs(8),async {
            if self.reconciliation_context().await?!=plan.context{return Err(LifecycleError::Stale)}
            match &plan.admission { Admission::Install(s)=>{let g=self.install_grant(&s.package_id).await?;if g.expected_revision!=plan.revision||g.selection!=*s{return Err(LifecycleError::Stale)}},Admission::Register(i,list)=>{let g=self.register_grant(i).await?;if g.expected_revision!=plan.revision||g.allowlist!=*list{return Err(LifecycleError::Stale)}} }
            if self.reconciliation_context().await?!=plan.context{return Err(LifecycleError::Stale)}plan.fresh()?;
            let mut key=[0;16];getrandom::fill(&mut key).map_err(|_|Error::Unavailable)?;
            let r=self.catalog_post(&format!("{}/execute",plan.route),json!({"planId":plan.plan_id,"expectedRevision":plan.revision,"confirmationId":plan.confirmation.id,"confirmationResponse":response,"idempotencyKey":format!("{:032x}",u128::from_le_bytes(key))}));
            let s=self.fetch_status(r,true).await.and_then(|raw|wire::envelope::<Submission>(&raw).map(|s|s.0)).map_err(|_|LifecycleError::Uncertain)?;
            if s.kind!="accepted"||!s.operation.valid(&plan.target,plan.action())||!valid_result(s.result.as_ref(),&s.operation,plan.action()){return Err(LifecycleError::Uncertain)}
            Ok(LifecycleReceipt{cancel_attempted:Default::default(),endpoint:plan.endpoint.clone(),context:plan.context.clone(),action:plan.action(),operation:s.operation,result:s.result,catalog_identity:match &plan.admission {Admission::Install(s)=>Some((s.package_id.clone(),s.service_version.clone())),_=>None},registration_repo:match &plan.admission {Admission::Register(i,_)=>Some(i.repo.clone()),_=>None},update_candidate:None,config_batch:None,config_readback:None,observed:vec![],postcondition_error:None})
        }).await.map_err(|_|LifecycleError::Uncertain)? })?;
        self.complete_receipt(receipt)
    }
}

#[cfg(test)]
mod auth_tests {
    use super::*;
    use crate::AuthMode;
    #[test]
    fn bearer_mode_applies_to_reads_catalog_and_lifecycle_writes() {
        let client = Client::authenticated(
            "http://127.0.0.1:17883",
            "private-bearer",
            AuthMode::OauthBearer,
            &[],
        )
        .unwrap();
        for request in [
            client.get("/services"),
            client.catalog_post("/catalog/install", serde_json::json!({})),
            client.lifecycle_post("fixture", "lifecycle-preview", serde_json::json!({})),
        ] {
            let request = request.build().unwrap();
            assert_eq!(request.headers()["authorization"], "Bearer private-bearer");
            assert!(request.headers()["authorization"].is_sensitive());
            assert!(
                !request
                    .headers()
                    .contains_key("x-service-lasso-admin-token")
            );
        }
    }
}
