//! The daily copies must survive what loses the database, and never be replaced by an empty one.

use self_manager_core::db::{daily_copy, open_db};
use self_manager_core::platform::Platform;
use self_manager_core::service::CoreService;
use std::path::Path;
use std::sync::Arc;

async fn service(path: &Path) -> CoreService {
    let (plat, ..) = Platform::fake_windows();
    CoreService::open(path, "PC", Arc::new(plat)).await.unwrap()
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    v.sort();
    v
}

#[tokio::test]
async fn a_copy_opens_with_the_data_of_that_day() {
    let dir = tempfile::tempdir().unwrap();
    let copies = dir.path().join("copies");
    let svc = service(&dir.path().join("selfmanager.db")).await;
    svc.small_task_create("first").await.unwrap();
    assert!(daily_copy(&svc.pool, &copies, "2026-12-24", false).await.unwrap());

    svc.small_task_create("second").await.unwrap();
    assert!(!daily_copy(&svc.pool, &copies, "2026-12-24", false).await.unwrap(), "one copy a day");
    let copy = copies.join("selfmanager-2026-12-24.db");
    assert_eq!(service(&copy).await.small_task_list().await.unwrap().total, 1);

    // Just before an update today's copy is made again.
    let again = dir.path().join("again");
    daily_copy(&svc.pool, &again, "2026-12-24", false).await.unwrap();
    svc.small_task_create("third").await.unwrap();
    assert!(daily_copy(&svc.pool, &again, "2026-12-24", true).await.unwrap());
    assert_eq!(service(&again.join("selfmanager-2026-12-24.db")).await.small_task_list().await.unwrap().total, 3);
}

#[tokio::test]
async fn keeps_the_newest_seven_and_nothing_of_an_empty_database() {
    let dir = tempfile::tempdir().unwrap();
    let copies = dir.path().join("copies");
    let svc = service(&dir.path().join("selfmanager.db")).await;
    svc.small_task_create("x").await.unwrap();
    for day in 10..20 {
        daily_copy(&svc.pool, &copies, &format!("2026-12-{day}"), false).await.unwrap();
    }
    let kept: Vec<_> = (13..20).map(|d| format!("selfmanager-2026-12-{d}.db")).collect();
    assert_eq!(names(&copies), kept);

    let (plat, ..) = Platform::fake_windows();
    let empty = open_db(&dir.path().join("lost.db"), "PC", plat.clock.as_ref(), plat.random.as_ref()).await.unwrap();
    assert!(!daily_copy(&empty, &copies, "2026-12-25", true).await.unwrap());
    assert_eq!(names(&copies), kept);
}
