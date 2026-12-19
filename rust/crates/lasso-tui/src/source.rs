use crate::options::Options;
use lasso_core::{Client, Error, Service};
use lasso_ui::Row;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::thread;

pub type Snapshot = Result<Vec<Row>, Error>;

fn project(s: Service) -> Row {
    Row {
        service_id: s.service_id,
        display_name: s.display_name,
        description: s.description,
        installed: s.installed,
        configured: s.configured,
        running: s.running,
        health_status: s.health_status,
        update_status: s.update_status,
        inbox_unread: s.inbox_unread,
        queue_pending: s.queue_pending,
        capability_ids: s.capability_ids,
    }
}

// Deliberately separate from the live branch. Never synthesize missing observations.
fn demo() -> Vec<Row> {
    [
        ("gateway", "Ingress proxy", "yes", "healthy"),
        ("api", "Application API", "yes", "healthy"),
        ("worker", "Background worker", "yes", "unhealthy"),
        ("postgres", "Application database", "yes", "healthy"),
        ("redis", "Shared cache", "yes", "unknown"),
        ("collector", "Telemetry collector", "no", "not_configured"),
    ]
    .into_iter()
    .map(|(id, name, running, health)| Row {
        service_id: id.into(),
        display_name: name.into(),
        description: format!("Example {name} in the offline Stack fixture."),
        installed: "yes".into(),
        configured: if running == "no" { "no" } else { "yes" }.into(),
        running: running.into(),
        health_status: health.into(),
        update_status: "not_checked".into(),
        inbox_unread: Some(u32::from(health == "unhealthy")),
        queue_pending: None,
        capability_ids: vec!["read_overview".into()],
    })
    .collect()
}

// The UI owns scheduling. The worker never touches the terminal and cannot
// start another read until the previous result is consumed.
pub struct Reader {
    request: SyncSender<()>,
    result: Receiver<Snapshot>,
    busy: bool,
}
impl Reader {
    pub fn start(o: &Options) -> Result<Self, &'static str> {
        let client = if o.demo {
            None
        } else {
            let token=std::env::var(&o.token_env).map_err(|_|"Missing local admin token. Set the selected environment variable or use --demo.")?;
            Some(
                Client::new(&o.api, &token)
                    .map_err(|_| "Invalid local API endpoint or token. See --help.")?,
            )
        };
        Self::spawn(move || match &client {
            Some(c) => c.services().map(|ss| ss.into_iter().map(project).collect()),
            None => Ok(demo()),
        })
    }
    fn spawn(read: impl Fn() -> Snapshot + Send + 'static) -> Result<Self, &'static str> {
        let (request, rx) = mpsc::sync_channel(1);
        let (tx, result) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("inventory".into())
            .spawn(move || {
                while rx.recv().is_ok() {
                    if tx.send(read()).is_err() {
                        break;
                    }
                }
            })
            .map_err(|_| "Cannot start inventory worker.")?;
        Ok(Self {
            request,
            result,
            busy: false,
        })
    }
    pub fn refresh(&mut self) -> Result<bool, &'static str> {
        if self.busy {
            return Ok(false);
        }
        self.request
            .try_send(())
            .map_err(|_| "Inventory worker unavailable.")?;
        self.busy = true;
        Ok(true)
    }
    pub fn poll(&mut self) -> Result<Option<Snapshot>, &'static str> {
        match self.result.try_recv() {
            Ok(snapshot) => {
                self.busy = false;
                Ok(Some(snapshot))
            }
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err("Inventory worker stopped."),
        }
    }
}
pub fn retain(err: Error) -> bool {
    matches!(err, Error::Unavailable | Error::Timeout)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refresh_is_serial_and_never_falls_back_to_demo() {
        let mut worker = Reader::spawn(|| Err(Error::Authentication)).unwrap();
        assert!(worker.refresh().unwrap());
        assert!(!worker.refresh().unwrap());
        assert!(matches!(
            worker
                .result
                .recv_timeout(std::time::Duration::from_secs(2)),
            Ok(Err(Error::Authentication))
        ));
        assert!(!retain(Error::Authentication));
        assert!(!retain(Error::PermissionDenied));
        assert!(!retain(Error::InvalidResponse));
        assert!(!retain(Error::Incomplete));
        assert!(retain(Error::Timeout));
    }
}
