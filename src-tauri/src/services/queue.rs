//! Serialized installation queue.
//!
//! A single background worker processes pending items one at a time by
//! delegating to a [`QueueExecutor`] (normally the [`crate::services::InstallEngine`]).
//! The queue supports pause/resume, cancellation, retry, reordering, and
//! broadcasts progress/snapshot events through a `tokio::sync::broadcast`
//! channel that the Tauri layer forwards to the frontend.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::{broadcast, Notify};

use crate::error::{AppError, Result};
use crate::services::install::InstallEventCallback;
use crate::storage::Database;
use crate::types::{
    Activity, InstallProgressEvent, InstallResult, InstallState, InstallationPlan, PackageId,
    QueueEvent, QueueItemInfo, QueueItemState, QueueSnapshot, ReorderDirection,
};

/// Executes one queue item. Implemented by the install engine and by fakes in
/// tests.
#[async_trait]
pub trait QueueExecutor: Send + Sync {
    async fn execute(
        &self,
        item: &QueueItemInfo,
        progress: InstallEventCallback,
        cancel: Arc<AtomicBool>,
    ) -> Result<InstallResult>;
}

/// Manages the persistent installation queue and its worker loop.
pub struct QueueService {
    db: Arc<Database>,
    executor: Arc<dyn QueueExecutor>,
    events: broadcast::Sender<QueueEvent>,
    notify: Notify,
    paused: AtomicBool,
    running: Mutex<Option<String>>,
    cancels: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl QueueService {
    pub fn new(db: Arc<Database>, executor: Arc<dyn QueueExecutor>) -> Self {
        let (events, _) = broadcast::channel(512);
        Self {
            db,
            executor,
            events,
            notify: Notify::new(),
            paused: AtomicBool::new(false),
            running: Mutex::new(None),
            cancels: Mutex::new(HashMap::new()),
        }
    }

    /// Subscribe to queue progress and snapshot events.
    pub fn subscribe(&self) -> broadcast::Receiver<QueueEvent> {
        self.events.subscribe()
    }

    /// Spawn the worker loop on the current Tokio runtime.
    pub fn start(self: Arc<Self>) {
        tokio::spawn(async move {
            self.run().await;
        });
    }

    /// Worker loop body (exposed so the Tauri layer can spawn it through
    /// `tauri::async_runtime::spawn`).
    pub async fn run(self: Arc<Self>) {
        self.worker_loop().await;
    }

    /// Current queue state.
    pub fn snapshot(&self) -> Result<QueueSnapshot> {
        Ok(QueueSnapshot {
            items: self.db.list_queue_items()?,
            paused: self.paused.load(Ordering::SeqCst),
            running_item_id: self.running_snapshot(),
        })
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    pub fn running_item_id(&self) -> Option<String> {
        self.running_snapshot()
    }

    /// Enqueue every executable step of a plan (steps with action `Skip` are
    /// ignored). Items already pending/running for the same package are not
    /// duplicated.
    pub fn enqueue_plan(&self, plan: &InstallationPlan) -> Result<Vec<QueueItemInfo>> {
        let mut created = Vec::new();
        for step in &plan.steps {
            if step.action == crate::types::PlanAction::Skip {
                continue;
            }
            let version = step.version.clone().filter(|v| !v.is_empty());
            if let Some(item) = self.enqueue_internal(
                step.package_id.clone(),
                version,
                Some(plan.id.clone()),
                step.is_dependency,
            )? {
                created.push(item);
            }
        }
        if !created.is_empty() {
            self.emit_snapshot();
            self.notify.notify_waiters();
        }
        Ok(created)
    }

    /// Enqueue a single package (version `None` means the package default).
    /// Returns the existing item when the package is already queued.
    pub fn enqueue_package(
        &self,
        package_id: PackageId,
        version: Option<String>,
    ) -> Result<QueueItemInfo> {
        let version = version.filter(|v| !v.trim().is_empty());
        let existing = self.db.list_queue_items()?.into_iter().find(|item| {
            item.package_id == package_id
                && matches!(
                    item.state,
                    QueueItemState::Pending | QueueItemState::Running
                )
        });
        if let Some(item) = existing {
            return Ok(item);
        }
        let item = self
            .enqueue_internal(package_id, version, None, false)?
            .ok_or_else(|| AppError::Other("failed to enqueue package".into()))?;
        self.emit_snapshot();
        self.notify.notify_waiters();
        Ok(item)
    }

    fn enqueue_internal(
        &self,
        package_id: PackageId,
        version: Option<String>,
        plan_id: Option<String>,
        is_dependency: bool,
    ) -> Result<Option<QueueItemInfo>> {
        // Deduplicate against pending/running items for the same package.
        let duplicate = self.db.list_queue_items()?.into_iter().any(|item| {
            item.package_id == package_id
                && matches!(
                    item.state,
                    QueueItemState::Pending | QueueItemState::Running
                )
        });
        if duplicate {
            return Ok(None);
        }
        let now = chrono::Utc::now();
        let item = QueueItemInfo {
            id: uuid::Uuid::new_v4().to_string(),
            package_id,
            version,
            state: QueueItemState::Pending,
            position: self.db.next_queued_position()?,
            plan_id,
            is_dependency,
            error: None,
            attempts: 0,
            created_at: now,
            updated_at: now,
        };
        self.db.insert_queue_item(&item)?;
        Ok(Some(item))
    }

    /// Pause the worker after the current item finishes. Pending items stay
    /// queued until [`resume`](Self::resume) is called.
    pub fn pause(&self) -> Result<()> {
        self.paused.store(true, Ordering::SeqCst);
        self.emit_snapshot();
        Ok(())
    }

    pub fn resume(&self) -> Result<()> {
        self.paused.store(false, Ordering::SeqCst);
        self.emit_snapshot();
        self.notify.notify_waiters();
        Ok(())
    }

    /// Cancel a pending item immediately, or signal a running item to stop at
    /// the next safe point (download chunks, stage boundaries).
    pub fn cancel(&self, item_id: &str) -> Result<()> {
        let item = self.get_item(item_id)?;
        match item.state {
            QueueItemState::Pending => {
                self.db
                    .update_queue_item_state(item_id, QueueItemState::Cancelled, None, false)?;
                self.emit_snapshot();
                Ok(())
            }
            QueueItemState::Running => {
                if let Ok(cancels) = self.cancels.lock() {
                    if let Some(flag) = cancels.get(item_id) {
                        flag.store(true, Ordering::SeqCst);
                    }
                }
                Ok(())
            }
            other => Err(AppError::Validation(format!(
                "cannot cancel queue item in state '{}'",
                other.as_str()
            ))),
        }
    }

    /// Put a failed or cancelled item back into the queue.
    pub fn retry(&self, item_id: &str) -> Result<()> {
        let item = self.get_item(item_id)?;
        if !matches!(
            item.state,
            QueueItemState::Failed | QueueItemState::Cancelled
        ) {
            return Err(AppError::Validation(format!(
                "only failed or cancelled items can be retried (item is '{}')",
                item.state.as_str()
            )));
        }
        self.db
            .update_queue_item_state(item_id, QueueItemState::Pending, None, false)?;
        self.emit_snapshot();
        self.notify.notify_waiters();
        Ok(())
    }

    /// Remove a non-running item from the queue.
    pub fn remove(&self, item_id: &str) -> Result<()> {
        let item = self.get_item(item_id)?;
        if item.state == QueueItemState::Running {
            return Err(AppError::Validation(
                "cannot remove a running queue item; cancel it instead".into(),
            ));
        }
        self.db.delete_queue_item(item_id)?;
        self.emit_snapshot();
        Ok(())
    }

    /// Move a pending item one slot up or down among the pending items.
    pub fn reorder(&self, item_id: &str, direction: ReorderDirection) -> Result<()> {
        let items = self.db.list_queue_items()?;
        let Some(index) = items.iter().position(|i| i.id == item_id) else {
            return Err(AppError::NotFound(format!(
                "queue item '{item_id}' not found"
            )));
        };
        if items[index].state != QueueItemState::Pending {
            return Err(AppError::Validation(
                "only pending items can be reordered".into(),
            ));
        }
        let swap_index = match direction {
            ReorderDirection::Up => {
                if index == 0 {
                    return Ok(());
                }
                index - 1
            }
            ReorderDirection::Down => {
                if index + 1 >= items.len() {
                    return Ok(());
                }
                index + 1
            }
        };
        if items[swap_index].state != QueueItemState::Pending {
            return Err(AppError::Validation(
                "cannot reorder past a non-pending item".into(),
            ));
        }
        let a = items[index].position;
        let b = items[swap_index].position;
        self.db.update_queue_positions(&[
            (items[index].id.clone(), b),
            (items[swap_index].id.clone(), a),
        ])?;
        self.emit_snapshot();
        Ok(())
    }

    /// Delete completed, cancelled and failed items.
    pub fn clear_finished(&self) -> Result<usize> {
        let count = self.db.clear_finished_queue_items()?;
        self.emit_snapshot();
        Ok(count)
    }

    /// Re-queue every failed item.
    pub fn retry_all_failed(&self) -> Result<usize> {
        let failed: Vec<_> = self
            .db
            .list_queue_items()?
            .into_iter()
            .filter(|i| i.state == QueueItemState::Failed)
            .collect();
        for item in &failed {
            self.db
                .update_queue_item_state(&item.id, QueueItemState::Pending, None, false)?;
        }
        if !failed.is_empty() {
            self.emit_snapshot();
            self.notify.notify_waiters();
        }
        Ok(failed.len())
    }

    async fn worker_loop(self: Arc<Self>) {
        // Items interrupted by a previous shutdown are runnable again.
        if let Err(err) = self.db.reset_running_queue_items() {
            tracing::warn!("failed to reset running queue items: {err}");
        }
        loop {
            if self.paused.load(Ordering::SeqCst) {
                self.notify.notified().await;
                continue;
            }
            match self.db.next_pending_queue_item() {
                Ok(Some(item)) => {
                    self.process(item).await;
                }
                Ok(None) => {
                    // Woken by enqueue/resume, with a periodic fallback so an
                    // item inserted directly into the database is not missed.
                    let _ =
                        tokio::time::timeout(Duration::from_secs(2), self.notify.notified()).await;
                }
                Err(err) => {
                    tracing::error!("queue worker failed to read pending items: {err}");
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
        }
    }

    async fn process(self: &Arc<Self>, item: QueueItemInfo) {
        let cancel = Arc::new(AtomicBool::new(false));
        if let Ok(mut cancels) = self.cancels.lock() {
            cancels.insert(item.id.clone(), cancel.clone());
        }
        if let Ok(mut running) = self.running.lock() {
            *running = Some(item.id.clone());
        }
        if let Err(err) =
            self.db
                .update_queue_item_state(&item.id, QueueItemState::Running, None, true)
        {
            tracing::error!("failed to mark queue item {} running: {err}", item.id);
            if let Ok(mut running) = self.running.lock() {
                *running = None;
            }
            return;
        }
        self.emit_snapshot();

        let events = self.events.clone();
        let callback: InstallEventCallback = Arc::new(move |event: InstallProgressEvent| {
            let _ = events.send(QueueEvent::Progress { event });
        });

        let result = self.executor.execute(&item, callback, cancel).await;

        let (state, error) = match result {
            Ok(_) => (QueueItemState::Completed, None),
            Err(AppError::Cancelled) => (QueueItemState::Cancelled, None),
            Err(err) => (QueueItemState::Failed, Some(err.to_string())),
        };
        if let Err(err) = self
            .db
            .update_queue_item_state(&item.id, state, error.as_deref(), false)
        {
            tracing::error!("failed to persist final state for {}: {err}", item.id);
        }

        // Terminal progress event so listeners see the final state even when
        // the executor stopped early (cancellation, unexpected error).
        let terminal_state = match state {
            QueueItemState::Completed => None,
            QueueItemState::Cancelled => Some(InstallState::Cancelled),
            _ => Some(InstallState::Failed),
        };
        if let Some(install_state) = terminal_state {
            let _ = self.events.send(QueueEvent::Progress {
                event: InstallProgressEvent {
                    item_id: item.id.clone(),
                    package_id: item.package_id.to_string(),
                    version: item.version.clone(),
                    state: install_state,
                    progress: None,
                    message: error.clone(),
                    downloaded_bytes: None,
                    total_bytes: None,
                    timestamp: chrono::Utc::now(),
                },
            });
        }

        if state == QueueItemState::Failed {
            let _ = self.db.add_activity(&Activity {
                id: uuid::Uuid::new_v4().to_string(),
                kind: "error".into(),
                level: "error".into(),
                title: format!("Failed to install {}", item.package_id),
                message: error,
                package_id: Some(item.package_id.to_string()),
                created_at: chrono::Utc::now(),
            });
        }

        if let Ok(mut cancels) = self.cancels.lock() {
            cancels.remove(&item.id);
        }
        if let Ok(mut running) = self.running.lock() {
            *running = None;
        }
        self.emit_snapshot();
    }

    fn get_item(&self, item_id: &str) -> Result<QueueItemInfo> {
        self.db
            .get_queue_item(item_id)?
            .ok_or_else(|| AppError::NotFound(format!("queue item '{item_id}' not found")))
    }

    fn running_snapshot(&self) -> Option<String> {
        self.running.lock().ok().and_then(|guard| guard.clone())
    }

    fn emit_snapshot(&self) {
        if let Ok(snapshot) = self.snapshot() {
            let _ = self.events.send(QueueEvent::Snapshot { snapshot });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{InstallRequest, InstallationMethod, PlanAction, PlanStep};
    use std::sync::atomic::AtomicUsize;

    type Handler =
        Box<dyn Fn(&QueueItemInfo, Arc<AtomicBool>) -> Result<InstallResult> + Send + Sync>;

    struct FakeExecutor {
        handler: Handler,
        calls: AtomicUsize,
        gate: Option<Arc<Notify>>,
    }

    impl FakeExecutor {
        fn new<F>(handler: F) -> Self
        where
            F: Fn(&QueueItemInfo, Arc<AtomicBool>) -> Result<InstallResult> + Send + Sync + 'static,
        {
            Self {
                handler: Box::new(handler),
                calls: AtomicUsize::new(0),
                gate: None,
            }
        }
    }

    #[async_trait]
    impl QueueExecutor for FakeExecutor {
        async fn execute(
            &self,
            item: &QueueItemInfo,
            _progress: InstallEventCallback,
            cancel: Arc<AtomicBool>,
        ) -> Result<InstallResult> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if let Some(gate) = &self.gate {
                gate.notified().await;
            }
            (self.handler)(item, cancel)
        }
    }

    fn ok_result(item: &QueueItemInfo) -> Result<InstallResult> {
        Ok(InstallResult {
            package_id: item.package_id.clone(),
            version: item.version.clone().unwrap_or_else(|| "1.0.0".into()),
            method: InstallationMethod::Archive,
            install_dir: "/tmp/x".into(),
            success: true,
            verification: None,
            message: None,
            duration_ms: 1,
        })
    }

    fn pid(raw: &str) -> PackageId {
        PackageId::new(raw).unwrap()
    }

    async fn wait_for<F>(svc: &QueueService, mut predicate: F)
    where
        F: FnMut(&QueueSnapshot) -> bool,
    {
        for _ in 0..200 {
            let snap = svc.snapshot().unwrap();
            if predicate(&snap) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
        panic!(
            "timed out waiting for queue state: {:?}",
            svc.snapshot().unwrap()
        );
    }

    #[tokio::test]
    async fn processes_items_in_order_and_emits_events() {
        let db = Arc::new(Database::open_in_memory().unwrap());
        let executor = Arc::new(FakeExecutor::new(|item, _cancel| ok_result(item)));
        let svc = Arc::new(QueueService::new(db.clone(), executor.clone()));
        let mut rx = svc.subscribe();
        svc.clone().start();

        let a = svc
            .enqueue_package(pid("ripgrep"), Some("16.0.0".into()))
            .unwrap();
        let b = svc.enqueue_package(pid("fd"), None).unwrap();
        assert_eq!(a.state, QueueItemState::Pending);
        // Duplicate enqueue returns the existing pending item.
        let dup = svc
            .enqueue_package(pid("ripgrep"), Some("16.0.0".into()))
            .unwrap();
        assert_eq!(dup.id, a.id);

        wait_for(&svc, |snap| {
            snap.items
                .iter()
                .filter(|i| i.state == QueueItemState::Completed)
                .count()
                == 2
        })
        .await;
        assert_eq!(executor.calls.load(Ordering::SeqCst), 2);
        let snap = svc.snapshot().unwrap();
        assert_eq!(snap.items.len(), 2);
        assert!(snap.running_item_id.is_none());
        let first = snap.items.iter().find(|i| i.id == a.id).unwrap();
        assert_eq!(first.attempts, 1);
        assert_eq!(first.version.as_deref(), Some("16.0.0"));
        let second = snap.items.iter().find(|i| i.id == b.id).unwrap();
        assert_eq!(second.attempts, 1);

        // Events include snapshots and were delivered.
        let mut saw_snapshot = false;
        while let Ok(ev) = rx.try_recv() {
            if matches!(ev, QueueEvent::Snapshot { .. }) {
                saw_snapshot = true;
            }
        }
        assert!(saw_snapshot);
    }

    #[tokio::test]
    async fn failure_records_error_activity_and_retry_recovers() {
        let db = Arc::new(Database::open_in_memory().unwrap());
        let fail = Arc::new(AtomicBool::new(true));
        let fail2 = fail.clone();
        let executor = Arc::new(FakeExecutor::new(move |item, _cancel| {
            if fail2.load(Ordering::SeqCst) {
                Err(AppError::InstallationFailed("boom".into()))
            } else {
                ok_result(item)
            }
        }));
        let svc = Arc::new(QueueService::new(db.clone(), executor));
        svc.clone().start();
        let item = svc.enqueue_package(pid("bat"), None).unwrap();
        wait_for(&svc, |snap| {
            snap.items.iter().any(|i| i.state == QueueItemState::Failed)
        })
        .await;
        let failed = db.get_queue_item(&item.id).unwrap().unwrap();
        assert_eq!(failed.error.as_deref(), Some("Installation failed: boom"));
        let activities = db
            .list_activities(&crate::types::ActivityFilter::default())
            .unwrap();
        assert!(activities.iter().any(|a| a.kind == "error"));

        fail.store(false, Ordering::SeqCst);
        svc.retry(&item.id).unwrap();
        wait_for(&svc, |snap| {
            snap.items
                .iter()
                .any(|i| i.state == QueueItemState::Completed)
        })
        .await;
        let done = db.get_queue_item(&item.id).unwrap().unwrap();
        assert!(done.error.is_none());
        assert_eq!(done.attempts, 2);
        // Retrying a completed item is rejected.
        assert!(svc.retry(&item.id).is_err());
    }

    #[tokio::test]
    async fn pause_resume_and_cancel_pending() {
        let db = Arc::new(Database::open_in_memory().unwrap());
        let executor = Arc::new(FakeExecutor::new(|item, _cancel| ok_result(item)));
        let svc = Arc::new(QueueService::new(db.clone(), executor.clone()));
        svc.pause().unwrap();
        svc.clone().start();
        let a = svc.enqueue_package(pid("ripgrep"), None).unwrap();
        let b = svc.enqueue_package(pid("fd"), None).unwrap();
        tokio::time::sleep(Duration::from_millis(80)).await;
        assert_eq!(executor.calls.load(Ordering::SeqCst), 0);
        assert!(svc.snapshot().unwrap().paused);

        // Cancel the pending item b while paused; then resume.
        svc.cancel(&b.id).unwrap();
        svc.resume().unwrap();
        wait_for(&svc, |snap| {
            snap.items
                .iter()
                .any(|i| i.id == a.id && i.state == QueueItemState::Completed)
        })
        .await;
        let snap = svc.snapshot().unwrap();
        assert_eq!(executor.calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            snap.items.iter().find(|i| i.id == b.id).unwrap().state,
            QueueItemState::Cancelled
        );
        // Cancelling a finished item fails.
        assert!(svc.cancel(&a.id).is_err());
        // Retrying a cancelled item works.
        svc.retry(&b.id).unwrap();
        wait_for(&svc, |snap| {
            snap.items
                .iter()
                .filter(|i| i.state == QueueItemState::Completed)
                .count()
                == 2
        })
        .await;
    }

    #[tokio::test]
    async fn running_item_can_be_cancelled_via_flag() {
        let db = Arc::new(Database::open_in_memory().unwrap());
        let entered = Arc::new(Notify::new());
        let entered2 = entered.clone();
        struct SlowExecutor {
            entered: Arc<Notify>,
            calls: AtomicUsize,
        }
        #[async_trait]
        impl QueueExecutor for SlowExecutor {
            async fn execute(
                &self,
                item: &QueueItemInfo,
                _progress: InstallEventCallback,
                cancel: Arc<AtomicBool>,
            ) -> Result<InstallResult> {
                self.calls.fetch_add(1, Ordering::SeqCst);
                self.entered.notify_waiters();
                for _ in 0..200 {
                    if cancel.load(Ordering::SeqCst) {
                        return Err(AppError::Cancelled);
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                ok_result(item)
            }
        }
        let executor = Arc::new(SlowExecutor {
            entered: entered2,
            calls: AtomicUsize::new(0),
        });
        let svc = Arc::new(QueueService::new(db.clone(), executor.clone()));
        svc.clone().start();
        let item = svc.enqueue_package(pid("nodejs"), None).unwrap();
        tokio::time::timeout(Duration::from_secs(2), entered.notified())
            .await
            .unwrap();
        assert_eq!(
            svc.snapshot().unwrap().running_item_id.as_deref(),
            Some(item.id.as_str())
        );
        // Removing a running item is rejected.
        assert!(svc.remove(&item.id).is_err());
        svc.cancel(&item.id).unwrap();
        wait_for(&svc, |snap| {
            snap.items
                .iter()
                .any(|i| i.state == QueueItemState::Cancelled)
        })
        .await;
        assert!(svc.snapshot().unwrap().running_item_id.is_none());
        // Keep the compiler aware the shared notify is exercised.
        let _ = entered;
    }

    #[tokio::test]
    async fn reorder_remove_clear_and_enqueue_plan() {
        let db = Arc::new(Database::open_in_memory().unwrap());
        let executor = Arc::new(FakeExecutor::new(|item, _cancel| ok_result(item)));
        let svc = Arc::new(QueueService::new(db.clone(), executor));
        // Keep the worker paused so items stay pending.
        svc.pause().unwrap();

        let plan = InstallationPlan {
            id: "plan-1".into(),
            created_at: chrono::Utc::now(),
            requests: vec![],
            steps: vec![
                PlanStep {
                    order: 1,
                    package_id: pid("ripgrep"),
                    name: "ripgrep".into(),
                    version: Some("16.0.0".into()),
                    action: PlanAction::Install,
                    method: InstallationMethod::Archive,
                    is_dependency: true,
                    dependency_kind: None,
                    reason: None,
                    requires_admin: false,
                    requires_restart: false,
                    estimated_size_bytes: None,
                    environment_changes: vec![],
                    verification_checks: vec![],
                    warnings: vec![],
                    already_installed_version: None,
                },
                PlanStep {
                    order: 2,
                    package_id: pid("fd"),
                    name: "fd".into(),
                    version: None,
                    action: PlanAction::Skip,
                    method: InstallationMethod::Archive,
                    is_dependency: false,
                    dependency_kind: None,
                    reason: None,
                    requires_admin: false,
                    requires_restart: false,
                    estimated_size_bytes: None,
                    environment_changes: vec![],
                    verification_checks: vec![],
                    warnings: vec![],
                    already_installed_version: Some("10.5.2".into()),
                },
                PlanStep {
                    order: 3,
                    package_id: pid("bat"),
                    name: "bat".into(),
                    version: Some("0.27.0".into()),
                    action: PlanAction::Install,
                    method: InstallationMethod::Archive,
                    is_dependency: false,
                    dependency_kind: None,
                    reason: None,
                    requires_admin: false,
                    requires_restart: false,
                    estimated_size_bytes: None,
                    environment_changes: vec![],
                    verification_checks: vec![],
                    warnings: vec![],
                    already_installed_version: None,
                },
            ],
            warnings: vec![],
            errors: vec![],
            disk_free_bytes: None,
            total_estimated_size_bytes: 0,
            requires_admin: false,
            requires_restart: false,
        };
        let created = svc.enqueue_plan(&plan).unwrap();
        assert_eq!(created.len(), 2, "Skip steps are ignored");
        assert!(created[0].is_dependency);
        assert_eq!(created[0].plan_id.as_deref(), Some("plan-1"));
        let _ = InstallRequest {
            package_id: pid("x"),
            version: None,
        };

        // Swap bat up above ripgrep.
        svc.reorder(&created[1].id, ReorderDirection::Up).unwrap();
        let items = svc.snapshot().unwrap().items;
        assert_eq!(items[0].package_id.as_str(), "bat");
        assert_eq!(items[1].package_id.as_str(), "ripgrep");
        // Already at top: no-op.
        svc.reorder(&created[0].id, ReorderDirection::Up).unwrap();
        // Moving the last item down is also a no-op.
        svc.reorder(&created[0].id, ReorderDirection::Down).unwrap();
        let items = svc.snapshot().unwrap().items;
        assert_eq!(items[0].package_id.as_str(), "bat");
        assert_eq!(items[1].package_id.as_str(), "ripgrep");

        svc.remove(&created[0].id).unwrap();
        assert_eq!(svc.snapshot().unwrap().items.len(), 1);
        assert!(matches!(svc.remove("missing"), Err(AppError::NotFound(_))));

        // Clearing finished items keeps pending ones.
        assert_eq!(svc.clear_finished().unwrap(), 0);
        svc.resume().unwrap();
        // Worker is not started in this test, so nothing runs.
        assert_eq!(svc.snapshot().unwrap().items.len(), 1);
    }

    #[tokio::test]
    async fn retry_all_failed_requeues_everything() {
        let db = Arc::new(Database::open_in_memory().unwrap());
        let executor = Arc::new(FakeExecutor::new(|item, _cancel| ok_result(item)));
        let svc = Arc::new(QueueService::new(db.clone(), executor));
        svc.pause().unwrap();
        let a = svc.enqueue_package(pid("deno"), None).unwrap();
        let b = svc.enqueue_package(pid("bun"), None).unwrap();
        db.update_queue_item_state(&a.id, QueueItemState::Failed, Some("x"), false)
            .unwrap();
        db.update_queue_item_state(&b.id, QueueItemState::Failed, Some("y"), false)
            .unwrap();
        assert_eq!(svc.retry_all_failed().unwrap(), 2);
        let snap = svc.snapshot().unwrap();
        assert!(snap
            .items
            .iter()
            .all(|i| i.state == QueueItemState::Pending && i.error.is_none()));
        // Finished items can be cleared once they are cancelled/failed again.
        db.update_queue_item_state(&a.id, QueueItemState::Failed, Some("x"), false)
            .unwrap();
        assert_eq!(svc.clear_finished().unwrap(), 1);
    }
}
