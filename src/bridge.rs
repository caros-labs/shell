//! Core communication runs away from the compositor thread; UI never blocks on IPC.
use caros_sdk::{AppId, AppStatus, ManagementClient};
use std::{path::PathBuf, sync::mpsc, time::Duration};

pub enum Command {
    Start(AppId),
    Stop(AppId),
}
#[derive(Clone, PartialEq, Eq)]
pub enum Update {
    Apps(Vec<AppStatus>),
    Error(String),
    Offline(String),
}
pub struct Bridge {
    pub commands: mpsc::Sender<Command>,
    pub updates: mpsc::Receiver<Update>,
    #[cfg(feature = "drm")]
    wakeup: std::sync::Arc<std::sync::Mutex<Option<smithay::reexports::calloop::ping::Ping>>>,
}
impl Bridge {
    #[cfg(feature = "drm")]
    pub fn set_wakeup(&self, ping: smithay::reexports::calloop::ping::Ping) {
        *self.wakeup.lock().unwrap() = Some(ping);
    }
    pub fn spawn() -> Self {
        let path = std::env::var_os("CAROS_CORE_SOCKET")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into()))
                    .join("caros/core.sock")
            });
        Self::connect(path)
    }

    pub fn connect(path: PathBuf) -> Self {
        let (commands, requests) = mpsc::channel();
        let (results, updates) = mpsc::channel();
        let wakeup = std::sync::Arc::new(std::sync::Mutex::new(None));
        let mut results = Updates {
            sender: results,
            previous: None,
            wakeup: wakeup.clone(),
        };
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("IPC runtime");
            loop {
                let result = runtime.block_on(ManagementClient::connect_with_timeout(
                    &path,
                    Duration::from_secs(2),
                ));
                match result {
                    Ok(client) => {
                        // Refresh immediately, then sleep on the command channel. A launch
                        // wakes this worker instead of waiting for the next status poll.
                        let mut first = true;
                        loop {
                            let command = if first {
                                first = false;
                                Err(mpsc::RecvTimeoutError::Timeout)
                            } else {
                                requests.recv_timeout(Duration::from_millis(150))
                            };
                            let action = match command {
                                Ok(Command::Start(id)) => {
                                    crate::timing::event("start_rpc_begin", id);
                                    let result = runtime.block_on(client.apps().start(id));
                                    crate::timing::event("start_rpc_end", id);
                                    result
                                }
                                Ok(Command::Stop(id)) => runtime.block_on(client.apps().stop(id)),
                                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                                Err(mpsc::RecvTimeoutError::Timeout) => Ok(()),
                            };
                            if let Err(error) = action {
                                let _ = results.send(Update::Error(error.to_string()));
                            }
                            match runtime.block_on(client.apps().list()) {
                                Ok(apps) => {
                                    if results.send(Update::Apps(apps)).is_err() {
                                        return;
                                    }
                                }
                                Err(error) => {
                                    let _ = results.send(Update::Offline(error.to_string()));
                                    break;
                                }
                            }
                        }
                    }
                    Err(error) => {
                        if results
                            .send(Update::Offline(format!("Core offline: {error}")))
                            .is_err()
                        {
                            return;
                        }
                    }
                }
                // Discard commands throughout the reconnect backoff.
                let deadline = std::time::Instant::now() + Duration::from_secs(1);
                loop {
                    match requests
                        .recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
                    {
                        Ok(_) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                        Err(mpsc::RecvTimeoutError::Timeout) => break,
                    }
                }
                while requests.try_recv().is_ok() {}
            }
        });
        Self {
            commands,
            updates,
            #[cfg(feature = "drm")]
            wakeup,
        }
    }
}

// Deduplicate unchanged status snapshots on the IPC worker, then wake the
// compositor only when the UI actually needs to consume an update.
struct Updates {
    sender: mpsc::Sender<Update>,
    previous: Option<Update>,
    wakeup: std::sync::Arc<std::sync::Mutex<Option<smithay::reexports::calloop::ping::Ping>>>,
}
impl Updates {
    fn send(&mut self, update: Update) -> Result<(), mpsc::SendError<Update>> {
        if self.previous.as_ref() == Some(&update) {
            return Ok(());
        }
        self.sender.send(update.clone())?;
        self.previous = Some(update);
        if let Some(ping) = self.wakeup.lock().unwrap().as_ref() {
            ping.ping();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unchanged_core_snapshots_do_not_keep_the_compositor_awake() {
        let (sender, receiver) = mpsc::channel();
        let mut updates = Updates {
            sender,
            previous: None,
            wakeup: Default::default(),
        };
        updates.send(Update::Apps(vec![])).unwrap();
        updates.send(Update::Apps(vec![])).unwrap();
        assert!(matches!(receiver.try_recv(), Ok(Update::Apps(_))));
        assert!(receiver.try_recv().is_err());
        updates.send(Update::Offline("offline".into())).unwrap();
        updates.send(Update::Apps(vec![])).unwrap();
        assert!(matches!(receiver.try_recv(), Ok(Update::Offline(_))));
        assert!(matches!(receiver.try_recv(), Ok(Update::Apps(_))));
    }
}
