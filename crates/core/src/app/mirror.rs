//! Fills the storages that want a copy of everything, in the background.

use std::sync::{Arc, Weak};

use tokio::sync::broadcast::{Receiver, error::TryRecvError};
use tokio::sync::{Mutex, Notify, watch};
use tokio::task::JoinHandle;

use super::auto_sync::next_event;
use super::tasks::TaskHandle;
use super::{App, Inner, TaskKind, aborted, optional};
use crate::error::{DsotError, Result};
use crate::files::{
    LocalStorage, MirrorMonitor, MirrorPeer, MirrorReport, MirrorStatus, mirror_storages,
    mirror_targets, pending_mirror_count,
};
use crate::network::{DsotNode, NodeEvent};

/// Title of filling all storages with `auto_mirror`.
const ALL_STORAGES: &str = "Mirror to storages";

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
            match app.sweep(None, None).await {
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
        let enabled_volumes = storage.config().auto_mirrored();
        let pending = count_pending(storage, enabled_volumes.clone()).await?;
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
        let title = match &volume {
            Some(name) => format!("Mirror to {name}"),
            None => ALL_STORAGES.to_string(),
        };
        let task = self.0.tasks.start(TaskKind::Mirror, title);
        let app = self.clone();
        tokio::spawn(async move { app.sweep(volume, Some(task)).await })
            .await
            .map_err(aborted)?
    }

    /// Without a task, one is started if there is something to do.
    async fn sweep(
        &self,
        volume: Option<String>,
        task: Option<TaskHandle>,
    ) -> Result<MirrorReport> {
        let is_background = task.is_none();
        let mirror = &self.0.mirror;
        let mut stop = mirror.stop.subscribe();
        let stopped = MirrorReport {
            stopped: true,
            ..Default::default()
        };
        let waiting = task.as_ref().map(|task| task.progress().clone());
        let waiting = waiting.unwrap_or_default();
        let _sweeping = tokio::select! {
            guard = mirror.sweeping.lock() => guard,
            _ = stop.changed() => return end(task, Ok(stopped)),
            () = waiting.cancelled() => return end(task, Ok(stopped)),
        };
        let storage = self.state().storage;
        let targets = mirror_targets(storage.config(), volume.as_deref())?;
        let pending = count_pending(storage.clone(), targets.clone()).await?;
        let start = || self.0.tasks.start(TaskKind::Mirror, ALL_STORAGES);
        let task = task.or_else(|| (pending > 0).then(start));
        let progress = task.as_ref().map(|task| task.progress().clone());
        let progress = progress.unwrap_or_default();
        progress.set_total(pending);
        mirror.monitor.report_to(progress.clone());
        let work = async {
            let peers = self.peer_files().await?;
            mirror_storages(&storage, peers, &targets, &mirror.monitor).await
        };
        // Whatever is incomplete gets discarded and starts over next time.
        tokio::select! {
            report = work => {
                // Devices can be offline for long, which is no news each time.
                let is_news = |r: &MirrorReport| r.completed > 0 || !r.errors.is_empty();
                if is_background && report.as_ref().is_ok_and(|report| !is_news(report)) {
                    if let Some(task) = task {
                        task.forget();
                    }
                    return report;
                }
                return end(task, report);
            }
            _ = stop.changed() => {}
            () = progress.cancelled() => {}
        }
        let report = MirrorReport {
            stopped: true,
            ..mirror.monitor.report()
        };
        end(task, Ok(report))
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

/// Files that these storages lack.
async fn count_pending(storage: LocalStorage, targets: Vec<String>) -> Result<usize> {
    let store = storage.store().clone();
    let count = store.with_async(move |store| {
        let library = store.library();
        let counts = targets.iter();
        let counts = counts.map(|name| pending_mirror_count(&library, &storage, name));
        counts.sum()
    });
    count.await
}

/// Settle the task of a sweep. One that was stopped was not cancelled by the
/// user, but still is incomplete.
fn end(task: Option<TaskHandle>, result: Result<MirrorReport>) -> Result<MirrorReport> {
    match (task, &result) {
        (Some(task), Ok(report)) if report.stopped => task.cancelled(),
        (
            Some(task),
            Ok(MirrorReport {
                completed: 0,
                errors,
                ..
            }),
        ) if !errors.is_empty() => {
            task.fail(errors[0].reason.clone());
        }
        (Some(task), _) => task.settle(&result),
        (None, _) => {}
    }
    result
}
