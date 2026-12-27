//! Explicit generated-fixture consumer. No ambient/default Core target or token.
use lasso_core::{Client, forms::ConfigReadback};
use serde_json::json;
use std::{
    env,
    error::Error,
    time::{Duration, Instant},
};
fn retained(r: &lasso_core::LifecycleReceipt) -> serde_json::Value {
    json!({"operationId":r.operation_id(),"status":r.status(),"phase":r.phase(),"sourceObservationFailed":r.postcondition_error().is_some()})
}
fn follow_fixture_receipt(
    client: &Client,
    mut receipt: lasso_core::LifecycleReceipt,
    label: &str,
) -> Result<lasso_core::LifecycleReceipt, Box<dyn Error>> {
    let root = receipt.operation_id().to_owned();
    let end = Instant::now() + Duration::from_secs(30);
    while !receipt.terminal() {
        if Instant::now() >= end {
            println!(
                "{}",
                json!({"probe":label,"qualified":false,"retained":retained(&receipt)})
            );
            return Err(std::io::Error::other("known fixture operation did not settle").into());
        }
        std::thread::sleep(Duration::from_millis(30));
        receipt = match client.operation(&receipt) {
            Ok(r) => r,
            Err(e) => {
                println!(
                    "{}",
                    json!({"probe":label,"qualified":false,"retained":retained(&receipt)})
                );
                return Err(e.into());
            }
        };
    }
    if receipt.operation_id() != root
        || receipt.status() != "succeeded"
        || receipt.postcondition_error().is_some()
    {
        println!(
            "{}",
            json!({"probe":label,"qualified":false,"retained":retained(&receipt)})
        );
        return Err(
            std::io::Error::other("known fixture operation or source observation differs").into(),
        );
    }
    let read = match client.operation(&receipt) {
        Ok(r) => r,
        Err(e) => {
            println!(
                "{}",
                json!({"probe":label,"qualified":false,"retained":retained(&receipt)})
            );
            return Err(e.into());
        }
    };
    if read.operation_id() != root
        || read.status() != "succeeded"
        || read.postcondition_error().is_some()
    {
        println!(
            "{}",
            json!({"probe":label,"qualified":false,"retained":retained(&read)})
        );
        return Err(std::io::Error::other("original fixture receipt read differs").into());
    }
    Ok(read)
}
fn run() -> Result<(), Box<dyn Error>> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["cancel-action", service] => {
            let client = Client::new(
                &env::var("CANCEL_TEST_ORIGIN")?,
                &env::var("CANCEL_TEST_ADMIN_TOKEN")?,
            )?;
            client.connect()?;
            let form = client.action_form(service)?;
            let plan = client.declared_action_preview(form.select("hold", None, None)?)?;
            let phrase = plan.phrase().to_owned();
            let mut receipt = client.execute(plan, &phrase)?;
            let root = receipt.operation_id().to_owned();
            let proof = (|| -> Result<(), Box<dyn Error>> {
                let end = Instant::now() + Duration::from_secs(10);
                while !receipt.can_request_cancellation() && !receipt.terminal() {
                    if Instant::now() >= end {
                        return Err(
                            std::io::Error::other("cancellation capability not published").into(),
                        );
                    }
                    std::thread::sleep(Duration::from_millis(30));
                    receipt = client.operation(&receipt)?;
                }
                let review = client.cancellation_review(&receipt)?;
                let outcome = client.request_cancellation(review)?;
                if outcome.status() != lasso_core::CancellationStatus::Requested {
                    return Err(std::io::Error::other(
                        "cancellation was not acknowledged as requested",
                    )
                    .into());
                }
                receipt = outcome.into_receipt();
                if !receipt.cancellation_attempted() || client.cancellation_review(&receipt).is_ok()
                {
                    return Err(std::io::Error::other("cancellation attempt was not fenced").into());
                }
                let end = Instant::now() + Duration::from_secs(30);
                while !receipt.terminal() {
                    if Instant::now() >= end {
                        return Err(std::io::Error::other(
                            "original cancellation root did not settle",
                        )
                        .into());
                    }
                    std::thread::sleep(Duration::from_millis(30));
                    receipt = client.operation(&receipt)?;
                }
                receipt = client.operation(&receipt)?;
                if receipt.operation_id() != root || receipt.status() != "cancelled" {
                    return Err(std::io::Error::other("original cancellation root differs").into());
                }
                Ok(())
            })();
            if let Err(error) = proof {
                println!(
                    "{}",
                    json!({"cancellation":false,"retained":retained(&receipt)})
                );
                return Err(error);
            }
            println!(
                "{}",
                json!({"cancellation":true,"receipt":retained(&receipt),"sameRootRead":true,"singleAttemptFenced":true,"processTeardownIndependentlyVerified":false})
            );
        }
        ["doctor-execute", service] => {
            let client = Client::new(
                &env::var("FLEET_TEST_ORIGIN")?,
                &env::var("FLEET_TEST_ADMIN_TOKEN")?,
            )?;
            client.connect()?;
            let before = client.recovery(service, None)?;
            let plan = client.preview(service, lasso_core::LifecycleAction::RecoveryDoctor)?;
            let phrase = plan.phrase().to_owned();
            let receipt = match client.execute(plan, &phrase) {
                Ok(r) => r,
                Err(e) => {
                    println!(
                        "{}",
                        json!({"doctor":false,"dispatchOutcomeUnresolved":matches!(e,lasso_core::LifecycleError::Uncertain)})
                    );
                    return Err(e.into());
                }
            };
            let receipt = follow_fixture_receipt(&client, receipt, "doctor")?;
            let after = match client.recovery(service, None) {
                Ok(v) => v,
                Err(e) => {
                    println!("{}", json!({"doctor":false,"retained":retained(&receipt)}));
                    return Err(e.into());
                }
            };
            println!(
                "{}",
                json!({"doctor":true,"serviceId":service,"sameRootRead":true,
                "receipt":retained(&receipt),"historyRowsBefore":before.history().rows.len(),
                "historyRowsAfter":after.history().rows.len(),"historyCorrelatedToOperation":false,
                "effectsIndependentlyVerified":false,"defaultCancellationAvailable":false})
            );
        }
        ["explorer", collection] => {
            use lasso_core::Collection;
            let kind = match *collection {
                "installed" => Collection::Installed,
                "network" => Collection::Network,
                "routes" => Collection::Routes,
                "security" => Collection::Security,
                "mcp" => Collection::Mcp,
                "broker" => Collection::Broker,
                _ => return Err(std::io::Error::other("unsupported Explorer collection").into()),
            };
            let client = Client::new(
                &env::var("FLEET_TEST_ORIGIN")?,
                &env::var("FLEET_TEST_ADMIN_TOKEN")?,
            )?;
            client.connect()?;
            let rows = client.records(kind)?;
            let rows = rows
                .iter()
                .map(|r| {
                    json!({
                        "id":r.id,"serviceId":r.service,"name":r.name,"state":r.state,
                        "summary":r.summary,"fields":r.fields
                    })
                })
                .collect::<Vec<_>>();
            println!(
                "{}",
                json!({"explorer":collection,"count":rows.len(),"rows":rows,
                "projectionOnly":true,"effectsVerified":false})
            );
        }
        ["catalog-install"] => {
            let origin = env::var("CATALOG_TEST_ORIGIN")?;
            let client = Client::new(&origin, &env::var("CATALOG_TEST_ADMIN_TOKEN")?)?;
            let observer = Client::new(&origin, &env::var("CATALOG_TEST_OBSERVER_TOKEN")?)?;
            observer.connect()?;
            let package = env::var("CATALOG_TEST_PACKAGE")?;
            if !matches!(
                observer.catalog_preview(&package),
                Err(lasso_core::LifecycleError::Denied("permission denied")
                    | lasso_core::LifecycleError::Core(lasso_core::Error::PermissionDenied))
            ) {
                return Err(
                    std::io::Error::other("Observer catalog permission refusal missing").into(),
                );
            }
            let plan = client.catalog_preview(&package)?;
            let service = plan.service_id().to_owned();
            let phrase = plan.phrase().to_owned();
            let receipt = match client.catalog_execute(plan, &phrase) {
                Ok(r) => r,
                Err(e) => {
                    println!(
                        "{}",
                        json!({"catalogInstall":false,"dispatchOutcomeUnresolved":matches!(e,lasso_core::LifecycleError::Uncertain)})
                    );
                    return Err(e.into());
                }
            };
            let receipt = follow_fixture_receipt(&client, receipt, "catalog-install")?;
            if !receipt
                .postconditions()
                .iter()
                .any(|p| p.starts_with("Core catalog readback"))
            {
                println!(
                    "{}",
                    json!({"catalogInstall":false,"retained":retained(&receipt)})
                );
                return Err(std::io::Error::other("catalog projection readback missing").into());
            }
            println!(
                "{}",
                json!({"catalogInstall":true,"serviceId":service,"observerRefused":true,"catalogProjectionVerified":true,"artifactBytesIndependentlyVerified":false,"runtimeLaunchVerified":false,"sameRootRead":true,"receipt":retained(&receipt)})
            );
        }
        ["registration"] => {
            let origin = env::var("REGISTRATION_TEST_ORIGIN")?;
            let client = Client::new(&origin, &env::var("REGISTRATION_TEST_ADMIN_TOKEN")?)?;
            let observer = Client::new(&origin, &env::var("REGISTRATION_TEST_OBSERVER_TOKEN")?)?;
            observer.connect()?;
            let input = lasso_core::RegisterInput {
                repo: env::var("REGISTRATION_TEST_REPO")?,
                tag: env::var("REGISTRATION_TEST_TAG")?,
                expected_commit: env::var("REGISTRATION_TEST_EXPECTED_COMMIT")?,
                expected_manifest_sha256: env::var("REGISTRATION_TEST_EXPECTED_MANIFEST_SHA256")?,
            };
            if !matches!(
                observer.registration_preview(input.clone()),
                Err(lasso_core::LifecycleError::Denied("permission denied")
                    | lasso_core::LifecycleError::Core(lasso_core::Error::PermissionDenied))
            ) {
                return Err(std::io::Error::other(
                    "Observer registration permission refusal missing",
                )
                .into());
            }
            let plan = client.registration_preview(input)?;
            let service = plan.service_id().to_owned();
            let phrase = plan.phrase().to_owned();
            let receipt = match client.catalog_execute(plan, &phrase) {
                Ok(r) => r,
                Err(e) => {
                    println!(
                        "{}",
                        json!({"registration":false,"dispatchOutcomeUnresolved":matches!(e,lasso_core::LifecycleError::Uncertain)})
                    );
                    return Err(e.into());
                }
            };
            let receipt = follow_fixture_receipt(&client, receipt, "registration")?;
            if !receipt
                .postconditions()
                .iter()
                .any(|p| p.starts_with("Core registration readback"))
            {
                println!(
                    "{}",
                    json!({"registration":false,"retained":retained(&receipt)})
                );
                return Err(std::io::Error::other("registered-row projection missing").into());
            }
            println!(
                "{}",
                json!({"registration":true,"serviceId":service,"observerRefused":true,"registeredRowVerified":true,"runtimeInstallationImplied":false,"repositoryIndependentlyReadBack":false,"sameRootRead":true,"receipt":retained(&receipt)})
            );
        }
        ["updates"] => {
            use lasso_core::{Collection, LifecycleAction as Action, LifecycleReceipt};
            let origin = env::var("UPDATE_TEST_ORIGIN")?;
            let client = Client::new(&origin, &env::var("UPDATE_TEST_ADMIN_TOKEN")?)?;
            let observer = Client::new(&origin, &env::var("UPDATE_TEST_OBSERVER_TOKEN")?)?;
            let service = "pinned";
            observer.connect()?;
            let installed = |version: &str| -> Result<bool, lasso_core::Error> {
                Ok(client.records(Collection::Installed)?.iter().any(|r| {
                    r.service.as_deref() == Some(service)
                        && r.fields.iter().any(|(k, v)| k == "installed" && v == "yes")
                        && r.fields
                            .iter()
                            .any(|(k, v)| k == "installedVersion" && v == version)
                }))
            };
            if !installed("v1")? {
                return Err(std::io::Error::other(
                    "owned update fixture must start installed at v1",
                )
                .into());
            }
            let capture = |r: &LifecycleReceipt| json!({"operationId":r.operation_id(),"status":r.status(),"phase":r.phase(),"sourceObservationFailed":r.postcondition_error().is_some()});
            let mut receipts = vec![];
            for action in [
                Action::UpdateCheck,
                Action::UpdateDownload,
                Action::UpdateInstall,
            ] {
                if !matches!(
                    observer.preview(service, action),
                    Err(lasso_core::LifecycleError::Denied("permission denied")
                        | lasso_core::LifecycleError::Core(lasso_core::Error::PermissionDenied))
                ) {
                    println!("{}", json!({"updates":false,"receipts":receipts}));
                    return Err(std::io::Error::other(
                        "Observer update permission refusal missing",
                    )
                    .into());
                }
                let plan = match client.preview(service, action) {
                    Ok(p) => p,
                    Err(e) => {
                        println!("{}", json!({"updates":false,"receipts":receipts}));
                        return Err(e.into());
                    }
                };
                let phrase = plan.phrase().to_owned();
                let mut receipt = match client.execute(plan, &phrase) {
                    Ok(r) => r,
                    Err(e) => {
                        println!(
                            "{}",
                            json!({"updates":false,"receipts":receipts,"dispatchOutcomeUnresolved":matches!(e,lasso_core::LifecycleError::Uncertain)})
                        );
                        return Err(e.into());
                    }
                };
                let root = receipt.operation_id().to_owned();
                let end = Instant::now() + Duration::from_secs(30);
                while !receipt.terminal() {
                    if Instant::now() >= end {
                        println!(
                            "{}",
                            json!({"updates":false,"receipts":receipts,"retained":capture(&receipt)})
                        );
                        return Err(
                            std::io::Error::other("known update operation did not settle").into(),
                        );
                    }
                    std::thread::sleep(Duration::from_millis(30));
                    receipt = match client.operation(&receipt) {
                        Ok(r) => r,
                        Err(e) => {
                            println!(
                                "{}",
                                json!({"updates":false,"receipts":receipts,"retained":capture(&receipt)})
                            );
                            return Err(e.into());
                        }
                    };
                }
                receipts.push(json!({"actionId":match action{Action::UpdateCheck=>"update_check",Action::UpdateDownload=>"update_download",Action::UpdateInstall=>"update_install",_=>unreachable!()},"receipt":capture(&receipt)}));
                if receipt.operation_id() != root
                    || receipt.status() != "succeeded"
                    || receipt.postcondition_error().is_some()
                {
                    println!(
                        "{}",
                        json!({"updates":false,"receipts":receipts,"retained":capture(&receipt)})
                    );
                    return Err(std::io::Error::other(
                        "known update result or source observation differs",
                    )
                    .into());
                }
                let reread = match client.operation(&receipt) {
                    Ok(r) => r,
                    Err(e) => {
                        println!(
                            "{}",
                            json!({"updates":false,"receipts":receipts,"retained":capture(&receipt)})
                        );
                        return Err(e.into());
                    }
                };
                if reread.operation_id() != root
                    || reread.status() != "succeeded"
                    || reread.postcondition_error().is_some()
                {
                    println!(
                        "{}",
                        json!({"updates":false,"receipts":receipts,"retained":capture(&reread)})
                    );
                    return Err(
                        std::io::Error::other("original update receipt read differs").into(),
                    );
                }
            }
            let final_installed = match installed("v2") {
                Ok(v) => v,
                Err(e) => {
                    println!("{}", json!({"updates":false,"receipts":receipts}));
                    return Err(e.into());
                }
            };
            if !final_installed {
                println!("{}", json!({"updates":false,"receipts":receipts}));
                return Err(std::io::Error::other("installed v2 source readback missing").into());
            }
            println!(
                "{}",
                json!({"updates":true,"initialInstalledVersion":"v1","installedVersion":"v2","observerRefused":true,"downloadArtifactIndependentlyVerified":false,"sameRootReads":true,"receipts":receipts})
            );
        }
        ["fleet-execute"] => {
            use lasso_core::forms::{FleetAction, FleetReadback};
            let origin = env::var("FLEET_TEST_ORIGIN")?;
            let client = Client::new(&origin, &env::var("FLEET_TEST_ADMIN_TOKEN")?)?;
            let observer = Client::new(&origin, &env::var("FLEET_TEST_OBSERVER_TOKEN")?)?;
            let denied = observer.fleet_source(true)?;
            if denied.select(FleetAction::StartAll).is_ok() {
                return Err(std::io::Error::other("Observer fleet selection admitted").into());
            }
            let mut actions = vec![];
            for action in [
                FleetAction::StartAll,
                FleetAction::Reload,
                FleetAction::SetAutostart(true),
                FleetAction::SetAutostart(false),
                FleetAction::StopAll,
            ] {
                let source = client.fleet_source(true)?;
                let plan = client.fleet_preview(source.select(action)?)?;
                let phrase = plan.phrase().to_owned();
                let targets = plan.targets().to_vec();
                let mut receipt = client.fleet_execute(plan, &phrase)?;
                let end = Instant::now() + Duration::from_secs(20);
                while !receipt.terminal() {
                    if Instant::now() >= end {
                        return Err(std::io::Error::other("Fleet operation did not settle").into());
                    }
                    std::thread::sleep(Duration::from_millis(30));
                    receipt = client.fleet_operation(&receipt)?;
                }
                if receipt.status() != "succeeded"
                    || receipt.targets() != targets
                    || receipt.readback()
                        != if action == FleetAction::Reload {
                            FleetReadback::NotObservable
                        } else {
                            FleetReadback::Verified
                        }
                {
                    return Err(std::io::Error::other(
                        "Fleet outcome or independent postcondition differs",
                    )
                    .into());
                }
                let id = receipt.operation_id().to_owned();
                receipt = client.fleet_operation(&receipt)?;
                if receipt.operation_id() != id {
                    return Err(std::io::Error::other("Fleet operation root changed").into());
                }
                actions.push(action.id());
            }
            if client
                .fleet_source(true)?
                .select(FleetAction::Reload)
                .is_ok()
            {
                return Err(
                    std::io::Error::other("empty runtime reload advertised available").into(),
                );
            }
            println!(
                "{}",
                json!({"fleetExecute":true,"actions":actions,"observerRefused":true,"orderedTargets":true,"scalarVerified":true,"reloadScalarUnverified":true,"emptyReloadUnavailable":true,"receiptRead":true})
            );
        }
        ["fleet"] => {
            let client = Client::new(
                &env::var("FLEET_TEST_ORIGIN")?,
                &env::var("FLEET_TEST_ADMIN_TOKEN")?,
            )?;
            let basic = client.fleet_availability_projection(false)?;
            let extended = client.fleet_availability_projection(true)?;
            let recovery = client.recovery("api", None)?;
            println!(
                "{}",
                json!({"defaultActions":basic.capabilities().count(),"extendedActions":extended.capabilities().count(),"extended":extended.is_extended(),"startup":extended.startup(),"recoveryService":recovery.service_id(),"doctorAvailable":recovery.doctor_availability().available,"historyRows":recovery.history().rows.len()})
            );
        }
        ["queue-plan"] => {
            use lasso_core::forms::{QueueFilter, QueueReadback};
            let origin = env::var("QUEUE_TEST_ORIGIN")?;
            let client = Client::new(&origin, &env::var("QUEUE_TEST_ADMIN_TOKEN")?)?;
            let source = client.queue(Some("demo"), QueueFilter::Open)?;
            let id = source
                .rows()
                .iter()
                .find(|r| r.kind() == "blocked_start")
                .ok_or_else(|| std::io::Error::other("blocked Queue row missing"))?
                .id()
                .to_owned();
            let plan = client.queue_plan_preview(source.select_plan(&id)?)?;
            let phrase = plan.phrase().to_owned();
            if plan.effects() != ["start_runtime", "acknowledge_queue"] {
                return Err(std::io::Error::other("Queue plan effects differ").into());
            }
            let mut receipt = client.queue_plan_execute(plan, &phrase)?;
            let end = Instant::now() + Duration::from_secs(10);
            while !receipt.terminal() {
                if Instant::now() >= end {
                    return Err(std::io::Error::other("Queue plan did not settle").into());
                }
                std::thread::sleep(Duration::from_millis(30));
                receipt = client.queue_plan_operation(&receipt)?;
            }
            if receipt.status() != "succeeded"
                || receipt.readback() != QueueReadback::Verified
                || receipt.runtime_verified() != Some(true)
            {
                return Err(
                    std::io::Error::other("Queue plan source postconditions unverified").into(),
                );
            }
            let operation = receipt.operation_id().to_owned();
            receipt = client.queue_plan_operation(&receipt)?;
            if receipt.operation_id() != operation || receipt.status() != "succeeded" {
                return Err(std::io::Error::other("Queue receipt root changed").into());
            }
            println!(
                "{}",
                json!({"queuePlan":true,"status":receipt.status(),"queueAcknowledged":true,"runtimeVerified":true,"receiptRead":true})
            );
        }
        ["queue-reviews"] => {
            use lasso_core::forms::{QueueChange, QueueFilter, QueueReadback};
            let origin = env::var("QUEUE_TEST_ORIGIN")?;
            let client = Client::new(&origin, &env::var("QUEUE_TEST_ADMIN_TOKEN")?)?;
            let observer = Client::new(&origin, &env::var("QUEUE_TEST_OBSERVER_TOKEN")?)?;
            let source = client.queue(Some("demo"), QueueFilter::All)?;
            let count = source.rows().len();
            if count < 26 {
                return Err(std::io::Error::other("Queue paging missing").into());
            }
            let id = source
                .rows()
                .iter()
                .find(|r| r.kind() == "manual")
                .ok_or_else(|| std::io::Error::other("manual Queue row missing"))?
                .id()
                .to_owned();
            let denied = observer.queue(Some("demo"), QueueFilter::All)?;
            if denied.select(&id, QueueChange::Acknowledge).is_ok() {
                return Err(std::io::Error::other("Observer Queue edit admitted").into());
            }
            let until = (chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
                + chrono::Duration::minutes(5))
            .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
            let plan = client.queue_preview(source.select(&id, QueueChange::Defer(until))?)?;
            let receipt = client.queue_execute(plan)?;
            if receipt.readback() != QueueReadback::Verified || receipt.status() != "deferred" {
                return Err(std::io::Error::other("Queue defer readback unverified").into());
            }
            let source = client.queue(Some("demo"), QueueFilter::Deferred)?;
            let plan = client.queue_preview(source.select(&id, QueueChange::Acknowledge)?)?;
            let receipt = client.queue_execute(plan)?;
            if receipt.readback() != QueueReadback::Verified || receipt.status() != "acknowledged" {
                return Err(std::io::Error::other("Queue acknowledge readback unverified").into());
            }
            println!(
                "{}",
                json!({"queueReviews":true,"rows":count,"defer":true,"acknowledge":true,"observerRefused":true,"verified":true})
            );
        }
        ["inbox"] => {
            use lasso_core::forms::{InboxChange, InboxFilter, ReviewReadback, Visibility};
            let origin = env::var("INBOX_TEST_ORIGIN")?;
            let client = Client::new(&origin, &env::var("INBOX_TEST_ADMIN_TOKEN")?)?;
            let observer = Client::new(&origin, &env::var("INBOX_TEST_OBSERVER_TOKEN")?)?;
            let read = observer.inbox(Some("demo"), InboxFilter::All)?;
            let id = read
                .rows()
                .first()
                .ok_or_else(|| std::io::Error::other("missing real Inbox row"))?
                .id()
                .to_owned();
            if read.select(&id, InboxChange::MarkRead).is_ok() {
                return Err(std::io::Error::other("observer Inbox selection admitted").into());
            }
            let original = client.inbox(Some("demo"), InboxFilter::All)?;
            let count = original.rows().len();
            if count < 26 {
                return Err(std::io::Error::other("Inbox pagination not exercised").into());
            }
            for (filter, change) in [
                (InboxFilter::All, InboxChange::MarkRead),
                (
                    InboxFilter::All,
                    InboxChange::Visibility(Visibility::Hidden),
                ),
                (
                    InboxFilter::Hidden,
                    InboxChange::Visibility(Visibility::Visible),
                ),
            ] {
                let source = client.inbox(Some("demo"), filter)?;
                let plan = client.inbox_preview(source.select(&id, change)?)?;
                let receipt = client.inbox_execute(plan)?;
                if receipt.readback() != ReviewReadback::Verified {
                    return Err(std::io::Error::other("Inbox mutation readback unverified").into());
                }
            }
            let fresh = client.inbox(Some("demo"), InboxFilter::All)?;
            let row = fresh
                .rows()
                .iter()
                .find(|r| r.id() == id)
                .ok_or_else(|| std::io::Error::other("Inbox row lost"))?;
            if row.status() != "read"
                || row.visibility() != "visible"
                || fresh.rows().len() != count
            {
                return Err(std::io::Error::other("Inbox final projection differs").into());
            }
            println!(
                "{}",
                json!({"inbox":true,"rows":count,"markRead":true,"hide":true,"unhide":true,"observerRefused":true,"verified":true})
            );
        }
        ["metadata"] => {
            use lasso_core::forms::{MetaReadback, Position};
            let origin = env::var("META_TEST_ORIGIN")?;
            let client = Client::new(&origin, &env::var("META_TEST_ADMIN_TOKEN")?)?;
            let observer = Client::new(&origin, &env::var("META_TEST_OBSERVER_TOKEN")?)?;
            let service = "demo";
            let denied = observer.service_meta(service)?;
            if observer
                .meta_preview(denied.edit(Some(true), None)?)
                .is_ok()
            {
                return Err(std::io::Error::other("observer metadata preview not refused").into());
            }
            let source = client.service_meta(service)?;
            let plan = client.meta_preview(source.edit(Some(true), None)?)?;
            let receipt = client.meta_execute(plan)?;
            if receipt.readback() != MetaReadback::Verified {
                return Err(std::io::Error::other("favorite readback unverified").into());
            }
            let source = client.service_meta(service)?;
            let plan =
                client.meta_preview(source.edit(None, Some(Some(Position::new(4, -7)?)))?)?;
            let receipt = client.meta_execute(plan)?;
            if receipt.readback() != MetaReadback::Verified
                || receipt.metadata().favorite() != Some(true)
                || receipt.metadata().position().map(Position::coordinates) != Some((4, -7))
            {
                return Err(std::io::Error::other("layout readback unverified").into());
            }
            println!(
                "{}",
                json!({"metadata":true,"favorite":true,"layout":[4,-7],"observerRefused":true,"verified":true})
            );
        }
        ["removal"] => {
            let origin = env::var("CONFIG_TEST_ORIGIN")?;
            let service = env::var("CONFIG_TEST_SERVICE")?;
            let observer = Client::new(&origin, &env::var("CONFIG_TEST_OBSERVER_TOKEN")?)?;
            let denied = observer.removal_form(&service)?;
            if denied.availability().available || denied.select().is_ok() {
                return Err(std::io::Error::other("observer removal not refused").into());
            }
            let client = Client::new(&origin, &env::var("CONFIG_TEST_ADMIN_TOKEN")?)?;
            let form = client.removal_form(&service)?;
            let plan = client.removal_preview(form.select()?)?;
            let phrase = plan.phrase().to_owned();
            let mut receipt = client.execute(plan, &phrase)?;
            let end = Instant::now() + Duration::from_secs(10);
            while !receipt.terminal() {
                if Instant::now() >= end {
                    return Err(std::io::Error::other("removal fixture did not settle").into());
                }
                std::thread::sleep(Duration::from_millis(30));
                receipt = client.operation(&receipt)?;
            }
            if receipt.status() != "succeeded"
                || client.services()?.iter().any(|s| s.service_id == service)
            {
                return Err(
                    std::io::Error::other("removal inventory postcondition missing").into(),
                );
            }
            println!(
                "{}",
                json!({"action":"service_remove_retain_data","status":receipt.status(),"observerRefused":true,"inventoryAbsent":true})
            );
        }
        [mode @ ("selected-action" | "selected-setup")] => {
            let client = Client::new(
                &env::var("SELECTED_TEST_ORIGIN")?,
                &env::var("SELECTED_TEST_ADMIN_TOKEN")?,
            )?;
            let service = env::var("SELECTED_TEST_SERVICE")?;
            let name = env::var("SELECTED_TEST_NAME")?;
            let plan = if *mode == "selected-action" {
                let f = client.action_form(&service)?;
                client.declared_action_preview(f.select(&name, None, None)?)?
            } else {
                let f = client.setup_form(&service)?;
                client.setup_step_preview(f.select(&name, false, false)?)?
            };
            let phrase = plan.phrase().to_owned();
            let mut receipt = client.execute(plan, &phrase)?;
            let end = Instant::now() + Duration::from_secs(10);
            while !receipt.terminal() {
                if Instant::now() >= end {
                    return Err(
                        std::io::Error::other("selected fixture operation did not settle").into(),
                    );
                }
                std::thread::sleep(Duration::from_millis(30));
                receipt = client.operation(&receipt)?;
            }
            println!(
                "{}",
                json!({"mode":mode,"status":receipt.status(),"phase":receipt.phase()})
            );
        }
        ["history-restore"] => {
            let client = Client::new(
                &env::var("CONFIG_TEST_ORIGIN")?,
                &env::var("CONFIG_TEST_ADMIN_TOKEN")?,
            )?;
            let service = env::var("CONFIG_TEST_SERVICE")?;
            let _fresh_form = client.config_form(&service)?;
            let backups = client.config_backups(&service, None)?;
            if backups.next_cursor().is_some() || backups.revisions().len() != 2 {
                return Err(
                    std::io::Error::other("expected exactly two owned fixture backups").into(),
                );
            }
            let selected = backups.revisions().last().unwrap();
            let diff = client.config_diff(&service, &selected.revision_id)?;
            if diff.current_hash() != backups.current_hash()
                || diff.backup_hash() != selected.previous_hash
            {
                return Err(std::io::Error::other("fixture diff identity mismatch").into());
            }
            let drift = client.config_drift(&service)?;
            let plan = client.config_restore_preview(&service, &selected.revision_id)?;
            let phrase = plan.phrase().to_owned();
            let mut receipt = client.config_restore_execute(plan, &phrase)?;
            let end = Instant::now() + Duration::from_secs(10);
            while !receipt.terminal() {
                if Instant::now() >= end {
                    return Err(
                        std::io::Error::other("fixture restore did not become terminal").into(),
                    );
                }
                std::thread::sleep(Duration::from_millis(30));
                receipt = client.config_restore_operation(&receipt)?;
            }
            if receipt.status() != "succeeded" || receipt.hash_verified() != Some(true) {
                return Err(std::io::Error::other("fixture restore hash not verified").into());
            }
            println!(
                "{}",
                json!({"action":"config_restore","status":receipt.status(),"hashVerified":true,"backupRows":backups.revisions().len(),"driftFiles":drift.files.len()})
            );
        }
        ["config-patch"] => {
            let client = Client::new(
                &env::var("CONFIG_TEST_ORIGIN")?,
                &env::var("CONFIG_TEST_ADMIN_TOKEN")?,
            )?;
            let service = env::var("CONFIG_TEST_SERVICE")?;
            let form = client.config_form(&service)?;
            let batch = form
                .parse_batch(br#"[{"op":"set","selector":"monitoring.enabled","value":true}]"#)?;
            let plan = client.config_preview(batch)?;
            let phrase = plan.phrase().to_owned();
            let mut receipt = client.execute(plan, &phrase)?;
            let end = Instant::now() + Duration::from_secs(10);
            while !receipt.terminal() {
                if Instant::now() >= end {
                    return Err(
                        std::io::Error::other("fixture operation did not become terminal").into(),
                    );
                }
                std::thread::sleep(Duration::from_millis(30));
                receipt = client.operation(&receipt)?;
            }
            if receipt.status() != "succeeded"
                || receipt.config_readback() != Some(ConfigReadback::VerifiedScalar)
            {
                return Err(
                    std::io::Error::other("fixture scalar postcondition not verified").into(),
                );
            }
            println!(
                "{}",
                json!({"action":"config_patch","status":receipt.status(),"scalarVerified":true})
            );
        }
        _ => {
            return Err(std::io::Error::other(
                "expected explicit fixture probe: fleet, config-patch or history-restore",
            )
            .into());
        }
    }
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1)
    }
}
