use super::*;

fn start(registry: &TaskRegistry, title: &str) -> TaskHandle {
    registry.start(TaskKind::Scan, title)
}

fn titles(registry: &TaskRegistry) -> Vec<String> {
    registry.list().into_iter().map(|task| task.title).collect()
}

#[test]
fn progress_is_visible_while_a_task_runs_and_after() {
    let registry = TaskRegistry::default();
    let task = start(&registry, "Scan");
    let info = registry.list().remove(0);
    assert_eq!((info.status, info.total), (TaskStatus::Running, None));
    assert!(info.cancellable && info.finished_at_ms.is_none());
    let progress = task.progress();
    progress.add_total(2);
    progress.add_total(1);
    progress.advance();
    progress.add_bytes(10);
    progress.set_detail("usb");
    let info = registry.list().remove(0);
    assert_eq!((info.completed, info.total), (1, Some(3)));
    assert_eq!(info.bytes_transferred, Some(10));
    task.settle(&Ok(()));
    let done = registry.list().remove(0);
    assert!(done.finished_at_ms.is_some() && !done.cancellable);
    assert_eq!(done.status, TaskStatus::Completed);
    assert_eq!((done.completed, done.detail.as_deref()), (1, Some("usb")));
    let json = serde_json::to_value(&done).unwrap();
    assert_eq!(
        (&json["kind"], &json["status"]),
        (&"scan".into(), &"completed".into())
    );
}

#[test]
fn no_task_is_left_running() {
    let registry = TaskRegistry::default();
    drop(start(&registry, "interrupted"));
    let cancelled = start(&registry, "cancelled");
    cancelled.progress().cancel();
    drop(cancelled);
    let error = DsotError::Aborted("no".into());
    start(&registry, "failed").settle::<()>(&Err(error));
    start(&registry, "forgotten").forget();
    let tasks = registry.list();
    let results: Vec<_> = tasks
        .iter()
        .map(|t| (t.status, t.error.is_some()))
        .collect();
    let expected = [
        (TaskStatus::Failed, true),
        (TaskStatus::Cancelled, false),
        (TaskStatus::Failed, true),
    ];
    assert_eq!(results, expected);
}

#[test]
fn only_running_tasks_can_be_cancelled() {
    let registry = TaskRegistry::default();
    let task = start(&registry, "Scan");
    assert!(registry.cancel(task.id) && task.progress().is_cancelled());
    let stopping = registry.list().remove(0);
    assert_eq!(
        (stopping.status, stopping.cancellable),
        (TaskStatus::Running, false)
    );
    let id = task.id;
    task.settle(&Ok(()));
    assert_eq!(registry.list()[0].status, TaskStatus::Cancelled);
    assert!(!registry.cancel(id) && !registry.cancel(99));
}

#[test]
fn the_latest_finished_tasks_are_kept() {
    let registry = TaskRegistry::default();
    let first = start(&registry, "first");
    let second = start(&registry, "second");
    for number in 0..25 {
        start(&registry, &number.to_string()).settle(&Ok(()));
    }
    let titles = titles(&registry);
    assert_eq!(titles[..4], ["second", "first", "24", "23"]);
    assert_eq!((titles.len(), titles[21].as_str()), (22, "5"));
    assert_eq!(registry.clear_finished(), 20);
    assert_eq!(registry.clear_finished(), 0);
    assert_eq!(registry.list().len(), 2);
    drop((first, second));
}
