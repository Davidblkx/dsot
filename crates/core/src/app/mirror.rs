//! Fills the storages that want a copy of everything, in the background.

use std::sync::{Arc, Weak};

use tokio::sync::broadcast::{Receiver, error::TryRecvError};
use tokio::sync::{Mutex, Notify, watch};
use tokio::task::JoinHandle;

use super::auto_sync::next_event;
use super::{App, Inner, aborted, optional};
use crate::error::{DsotError, Result};
use crate::files::{
    MirrorMonitor, MirrorPeer, MirrorReport, MirrorStatus, mirror_storages, mirror_targets,
    pending_mirror_count,
};
use crate::network::{DsotNode, NodeEvent};

#[derive(Default)]
pub(super) struct Mirror {
    monitor: MirrorMonitor,
    /// Held during a sweep, so that there is only one.
    sweeping: Mutex<()>,
    /// Asks for a sweep in the background.
    wanted: Arc<Notify>,
    /// Changes to end all sweeps that were asked for before.
    stop: watch::Sender<()>,
}

impl Mirror {
    /// There may be something new to mirror.
    pub(super) fn wake(&self) {
        self.wanted.notify_one();
    }

    /// End the running sweep, and start over with the current settings.
    pub(super) fn restart(&self) {
        self.stop.send_replace(());
        self.wake();
    }

    /// End the running sweep. There is no other while the result is held.
    pub(super) async fn pause(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.stop.send_replace(());
        self.sweeping.lock().await
    }
}

/// Ends by itself when the application or the node is gone.
struct AutoMirror {
    app: Weak<Inner>,
    events: Receiver<NodeEvent>,
    wanted: Arc<Notify>,
}

impl AutoMirror {
    async fn run(mut self) {
        while self.wait().await {
            // One sweep is enough for everything that happened until now.
            while !matches!(
                self.events.try_recv(),
                Err(TryRecvError::Empty | TryRecvError::Closed)
            ) {}
            let Some(app) = self.app.upgrade().map(App) else {
                return;
            };
            if app.state().storage.config().auto_mirrored().is_empty() {
                continue;
            }
            match app.sweep(None).await {
                Ok(report) if report.completed > 0 => log::info!(
                    "mirrored {} files ({} bytes)",
                    report.completed,
                    report.bytes_transferred
                ),
                Ok(_) => {}
                Err(error) => log::warn!("mirroring failed: {error}"),
            }
        }
    }

    /// Whether there may be something to do. `false` once the node is gone.
    async fn wait(&mut self) -> bool {
        loop {
            tokio::select! {
                () = self.wanted.notified() => return true,
                event = next_event(&mut self.events) => match event {
                    Some(NodeEvent::SyncCompleted { .. }) => return true,
                    Some(_) => {}
                    None => return false,
                },
            }
        }
    }
}

impl App {
    /// Start to mirror in the background.
    pub(super) fn auto_mirror(&self, node: &DsotNode) -> JoinHandle<()> {
        let task = AutoMirror {
            app: Arc::downgrade(&self.0),
            events: node.subscribe(),
            wanted: self.0.mirror.wanted.clone(),
        };
        tokio::spawn(task.run())
    }

    pub async fn mirror_status(&self) -> Result<MirrorStatus> {
        let storage = self.state().storage;
        let enabled = storage.config().auto_mirrored();
        let store = storage.store().clone();
        let count = store.with_async(move |store| {
            let library = store.library();
            let mut pending = 0;
            for name in &enabled {
                pending += pending_mirror_count(&library, &storage, name)?;
            }
            Ok((enabled, pending))
        });
        let (enabled_volumes, pending) = count.await?;
        Ok(MirrorStatus {
            enabled_volumes,
            pending,
            ..self.0.mirror.monitor.status()
        })
    }

    /// Copy everything that a managed storage lacks, or all storages with
    /// `auto_mirror`. Waits for a sweep that is already running. It is finished
    /// even if nobody waits for the result any more.
    pub async fn mirror_now(&self, volume: Option<String>) -> Result<MirrorReport> {
        let volume = optional(volume);
        let targets = mirror_targets(self.state().storage.config(), volume.as_deref())?;
        if targets.is_empty() {
            let message = "no storage has `auto_mirror` turned on; turn it on or name a storage";
            return Err(DsotError::InvalidInput(message.to_string()));
        }
        let app = self.clone();
        tokio::spawn(async move { app.sweep(volume).await })
            .await
            .map_err(aborted)?
    }

    async fn sweep(&self, volume: Option<String>) -> Result<MirrorReport> {
        let mirror = &self.0.mirror;
        let mut stop = mirror.stop.subscribe();
        let _sweeping = tokio::select! {
            guard = mirror.sweeping.lock() => guard,
            _ = stop.changed() => {
                return Ok(MirrorReport { stopped: true, ..Default::default() });
            }
        };
        let work = async {
            let storage = self.state().storage;
            let targets = mirror_targets(storage.config(), volume.as_deref())?;
            let peers = self.peer_files().await?;
            mirror_storages(&storage, peers, &targets, &mirror.monitor).await
        };
        tokio::select! {
            report = work => report,
            // Whatever is incomplete gets discarded and starts over next time.
            _ = stop.changed() => Ok(MirrorReport {
                stopped: true,
                ..mirror.monitor.report()
            }),
        }
    }

    /// The files of all paired devices, while connected to the network.
    pub(super) async fn peer_files(&self) -> Result<Vec<MirrorPeer>> {
        let Some(node) = self.node().await else {
            return Ok(Vec::new());
        };
        let devices = self.devices().await?.into_iter();
        let peers = devices.map(|device| {
            Ok(MirrorPeer {
                files: Arc::new(node.peer_backend(device.endpoint_addr()?)),
                name: device.name,
            })
        });
        peers.collect()
    }
}
