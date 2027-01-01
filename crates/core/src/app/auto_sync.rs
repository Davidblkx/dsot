//! Keeps the devices in sync without being asked, while the network is on.

mod schedule;

use std::sync::{Arc, Weak};
use std::time::Duration;

use tokio::sync::broadcast::{Receiver, error::RecvError};
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until};

use super::devices::ALL_DEVICES;
use super::{App, Inner, TaskKind};
use crate::error::Result;
use crate::network::{DsotNode, NetworkSyncReport, NodeEvent};
pub use schedule::AutoSyncSettings;
use schedule::Schedule;

/// Time for a new device to complete its first sync before the others are told
/// about it anyway.
const FIRST_SYNC_TIMEOUT: Duration = Duration::from_secs(30);

/// Ends by itself when the application or the node is gone.
struct AutoSync {
    app: Weak<Inner>,
    node: Weak<DsotNode>,
    events: Receiver<NodeEvent>,
    local_changes: Arc<Notify>,
    queue_changes: Arc<Notify>,
    settings: watch::Receiver<AutoSyncSettings>,
    schedule: Schedule,
    /// Devices that just paired with this one, and until when to wait for them.
    joining: Vec<(String, Instant)>,
}

enum Wakeup {
    Event(NodeEvent),
    LocalChange,
    QueueChange,
    Settings,
    Timer,
    Closed,
}

impl App {
    /// Start to sync in the background.
    pub(super) fn auto_sync(
        &self,
        node: &Arc<DsotNode>,
        local_changes: Arc<Notify>,
    ) -> JoinHandle<()> {
        let mut settings = self.0.auto_sync.subscribe();
        let current = *settings.borrow_and_update();
        let task = AutoSync {
            app: Arc::downgrade(&self.0),
            node: Arc::downgrade(node),
            events: node.subscribe(),
            local_changes,
            queue_changes: self.0.queue_changes.clone(),
            settings,
            schedule: Schedule::new(current, Instant::now()),
            joining: Vec::new(),
        };
        tokio::spawn(task.run())
    }
}

impl AutoSync {
    async fn run(mut self) {
        loop {
            match self.wait().await {
                Wakeup::Event(event) => self.on_event(event).await,
                Wakeup::LocalChange => self.schedule.changed(Instant::now()),
                Wakeup::QueueChange => self.schedule.queue_changed(Instant::now()),
                Wakeup::Settings => {
                    let settings = *self.settings.borrow_and_update();
                    self.schedule.configure(settings, Instant::now());
                }
                Wakeup::Timer => self.on_timer().await,
                Wakeup::Closed => return,
            }
        }
    }

    async fn wait(&mut self) -> Wakeup {
        let joining = self.joining.iter().map(|(_, until)| *until);
        let next = joining.chain(self.schedule.next()).min();
        let timer = async {
            match next {
                Some(next) => sleep_until(next).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            event = next_event(&mut self.events) => event.map_or(Wakeup::Closed, Wakeup::Event),
            () = self.local_changes.notified() => Wakeup::LocalChange,
            () = self.queue_changes.notified() => Wakeup::QueueChange,
            changed = self.settings.changed() => match changed {
                Ok(()) => Wakeup::Settings,
                Err(_) => Wakeup::Closed,
            },
            () = timer => Wakeup::Timer,
        }
    }

    /// A device that joins only talks to this one, which tells the others.
    async fn on_event(&mut self, event: NodeEvent) {
        match event {
            NodeEvent::Paired { device } => {
                let until = Instant::now() + FIRST_SYNC_TIMEOUT;
                self.joining.push((device.endpoint_id, until));
            }
            NodeEvent::SyncCompleted { peer, .. } => {
                let before = self.joining.len();
                self.joining.retain(|(joining, _)| *joining != peer);
                if self.joining.len() < before {
                    self.introduce(&peer).await;
                }
            }
            NodeEvent::SyncFailed { .. } | NodeEvent::PeerRejected { .. } => {}
        }
    }

    async fn on_timer(&mut self) {
        let now = Instant::now();
        let late = self.joining.iter().position(|(_, until)| *until <= now);
        if let Some(index) = late {
            let (peer, _) = self.joining.swap_remove(index);
            self.introduce(&peer).await;
        }
        if self.schedule.next().is_some_and(|next| next <= now) {
            self.sync().await;
        }
    }

    /// Sync with all devices but the new one.
    async fn introduce(&self, peer: &str) {
        let (Some(app), Some(node)) = (self.app.upgrade(), self.node.upgrade()) else {
            return;
        };
        let _syncing = app.syncing.lock().await;
        sync_all(&app, &node, Some(peer)).await;
    }

    async fn sync(&mut self) {
        let (Some(app), Some(node)) = (self.app.upgrade(), self.node.upgrade()) else {
            return;
        };
        let Ok(_syncing) = app.syncing.try_lock() else {
            self.schedule.busy(Instant::now());
            return;
        };
        sync_all(&app, &node, None).await;
        self.schedule.synced(Instant::now());
    }
}

async fn sync_all(app: &Inner, node: &DsotNode, except: Option<&str>) {
    let task = app.tasks.start(TaskKind::Sync, ALL_DEVICES);
    let result = node.sync_network_watched(except, task.progress()).await;
    report(&result);
    // This happens so often that only news are worth to be remembered.
    match &result {
        Ok(report) if !report.stopped && report.cells_sent + report.cells_received == 0 => {
            task.forget();
        }
        _ => task.settle_sync(&result),
    }
    app.mirror.wake();
}

/// `None` once the node is gone.
pub(super) async fn next_event(events: &mut Receiver<NodeEvent>) -> Option<NodeEvent> {
    loop {
        match events.recv().await {
            Ok(event) => return Some(event),
            Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => return None,
        }
    }
}

/// Devices are often offline, which is not worth a warning.
fn report(result: &Result<NetworkSyncReport>) {
    match result {
        Ok(report) if report.outcomes.is_empty() => {}
        Ok(report) => {
            log::info!(
                "synced with {} of {} devices: {} cells sent, {} received",
                report.peers_synced,
                report.outcomes.len(),
                report.cells_sent,
                report.cells_received
            );
            for outcome in &report.outcomes {
                if let Some(error) = &outcome.error {
                    log::debug!("cannot sync with {}: {error}", outcome.device.name);
                }
            }
        }
        Err(error) => log::warn!("automatic sync failed: {error}"),
    }
}
