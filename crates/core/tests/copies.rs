use self_manager_core::copies::{
    adopt, finish_restore, offer, remove_old_format, save, save_before_upgrade, stage_restore, DataCopy,
};
use self_manager_core::error::AppResult;
use self_manager_core::platform::Platform;
use self_manager_core::service::CoreService;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct Pc {
    root: tempfile::TempDir,
}

impl Pc {
    fn new() -> Self {
        Self { root: tempfile::tempdir().unwrap() }
    }
    fn db(&self) -> PathBuf {
        self.root.path().join("app/selfmanager.db")
    }
    fn copies(&self) -> PathBuf {
        self.root.path().join("home/.self-manager/data")
    }
    async fn start(&self) -> CoreService {
        finish_restore(&self.db());
        save_before_upgrade(&self.db(), &self.copies(), "2026-12-25").await.unwrap();
        service(&self.db()).await
    }
    async fn save(&self, svc: &CoreService, day: &str) -> bool {
        save(&svc.pool, &self.copies(), day).await.unwrap()
    }
    async fn restore(&self, svc: CoreService, name: &str) -> AppResult<CoreService> {
        stage_restore(&svc, &self.copies(), &self.db(), name).await?;
        svc.pool.close().await;
        Ok(self.start().await)
    }
    async fn offered(&self, svc: &CoreService) -> Option<DataCopy> {
        offer(&svc.pool, &self.copies()).await.unwrap()
    }
    fn lose_everything(&self) {
        std::fs::remove_dir_all(self.root.path().join("app")).unwrap();
    }
}

async fn service(path: &Path) -> CoreService {
    let (plat, ..) = Platform::fake_windows();
    CoreService::open(path, "PC", Arc::new(plat)).await.unwrap()
}

async fn add(svc: &CoreService, n: usize) {
    for i in 0..n {
        svc.task_create(&format!("task {i}")).await.unwrap();
    }
}

async fn tasks(svc: &CoreService) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM task WHERE deleted_at IS NULL").fetch_one(&svc.pool).await.unwrap()
}

async fn number(svc: &CoreService, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&svc.pool).await.unwrap()
}

fn files(dir: &Path) -> Vec<String> {
    let mut v: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    v.sort();
    v
}

#[tokio::test]
async fn keeps_the_newest_three_days_with_todays_up_to_date() {
    let pc = Pc::new();
    let svc = pc.start().await;
    assert!(!pc.save(&svc, "2026-12-20").await, "an empty database is not copied");
    add(&svc, 1).await;
    for day in 20..25 {
        assert!(pc.save(&svc, &format!("2026-12-{day}")).await);
    }
    add(&svc, 1).await;
    pc.save(&svc, "2026-12-24").await;

    assert_eq!(files(&pc.copies()), ["selfmanager-2026-12-22.db", "selfmanager-2026-12-23.db", "selfmanager-2026-12-24.db"]);
    svc.pool.close().await;
    pc.lose_everything();
    let copy = pc.offered(&pc.start().await).await.unwrap();
    assert_eq!((copy.name.as_str(), copy.tasks), ("2026-12-24", 2));
    assert_eq!(files(&pc.copies()).len(), 3, "looking leaves nothing behind");
}

#[tokio::test]
async fn a_lost_database_is_offered_back_and_returns_whole() {
    let pc = Pc::new();
    let svc = pc.start().await;
    add(&svc, 12).await;
    pc.save(&svc, "2026-12-24").await;
    assert_eq!(pc.offered(&svc).await, None, "nothing to offer while the data is there");
    assert!(pc.restore(svc, "2026-12-24").await.is_err(), "data in the app is never replaced");
    let svc = pc.start().await;
    let counter = "SELECT CAST(value AS INTEGER) FROM app_meta WHERE key = 'change_counter'";
    let before = number(&svc, counter).await;
    svc.pool.close().await;
    pc.lose_everything();

    let empty = pc.start().await;
    assert!(!pc.save(&empty, "2026-12-24").await, "the good copy of the same day stays");
    assert_eq!(pc.offered(&empty).await.unwrap().name, "2026-12-24");

    let back = pc.restore(empty, "2026-12-24").await.unwrap();
    assert_eq!(tasks(&back).await, 12);
    assert!(number(&back, counter).await > before + 1000, "paired devices must not skip changes made from here on");
    assert_eq!(files(&pc.copies()), ["selfmanager-2026-12-24.db"]);
    assert_eq!(files(&pc.root.path().join("app")).iter().filter(|f| f.contains("restore")).count(), 0);
}

#[tokio::test]
async fn a_new_user_is_asked_nothing() {
    let pc = Pc::new();
    let svc = pc.start().await;
    assert_eq!(pc.offered(&svc).await, None);
    std::fs::create_dir_all(pc.copies()).unwrap();
    assert_eq!(pc.offered(&svc).await, None, "an empty folder is no copy");
    std::fs::write(pc.copies().join("selfmanager-2026-12-22.db"), b"not a database").unwrap();
    assert_eq!(pc.offered(&svc).await, None, "nor is a file that does not open");
}

#[tokio::test]
async fn using_the_app_after_a_loss_never_pushes_the_full_copy_out() {
    let pc = Pc::new();
    let svc = pc.start().await;
    add(&svc, 30).await;
    pc.save(&svc, "2026-12-19").await;
    pc.save(&svc, "2026-12-20").await;
    svc.pool.close().await;
    pc.lose_everything();

    let fresh = pc.start().await;
    add(&fresh, 2).await;
    assert!(!pc.save(&fresh, "2026-12-20").await, "today's fuller copy is not replaced");
    for day in 21..28 {
        pc.save(&fresh, &format!("2026-12-{day}")).await;
    }
    assert_eq!(
        files(&pc.copies()),
        ["selfmanager-2026-12-20.db", "selfmanager-2026-12-25.db", "selfmanager-2026-12-26.db", "selfmanager-2026-12-27.db"]
    );
}

#[tokio::test]
async fn deleting_many_tasks_by_hand_is_not_taken_for_a_loss() {
    let pc = Pc::new();
    let svc = pc.start().await;
    add(&svc, 20).await;
    pc.save(&svc, "2026-12-24").await;
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM task").fetch_all(&svc.pool).await.unwrap();
    for id in ids {
        svc.task_delete(&id).await.unwrap();
    }
    assert!(pc.save(&svc, "2026-12-24").await);
}

#[tokio::test]
async fn a_damaged_or_unknown_copy_changes_nothing() {
    let pc = Pc::new();
    let svc = pc.start().await;
    std::fs::create_dir_all(pc.copies()).unwrap();
    std::fs::write(pc.copies().join("selfmanager-2026-12-22.db"), b"not a database").unwrap();
    for name in ["2026-12-22", "2026-12-01", "../../app/selfmanager"] {
        assert!(stage_restore(&svc, &pc.copies(), &pc.db(), name).await.is_err(), "{name}");
    }
    svc.pool.close().await;
    assert_eq!(files(&pc.root.path().join("app")), ["selfmanager.db"]);
}

#[tokio::test]
async fn a_copy_is_made_before_an_upgrade_or_the_upgrade_stops() {
    let pc = Pc::new();
    let svc = pc.start().await;
    add(&svc, 2).await;
    svc.pool.close().await;
    an_ordinary_start_makes_no_copy(&pc).await;

    let svc = service(&pc.db()).await;
    sqlx::query("DELETE FROM _sqlx_migrations WHERE version = (SELECT MAX(version) FROM _sqlx_migrations)")
        .execute(&svc.pool)
        .await
        .unwrap();
    svc.pool.close().await;
    let blocked = pc.root.path().join("blocked");
    std::fs::write(&blocked, b"a file where the folder should be").unwrap();
    assert!(save_before_upgrade(&pc.db(), &blocked, "2026-12-25").await.is_err());
    save_before_upgrade(&pc.db(), &pc.copies(), "2026-12-25").await.unwrap();
    assert_eq!(files(&pc.copies()), ["selfmanager-2026-12-25.db"]);
}

async fn an_ordinary_start_makes_no_copy(pc: &Pc) {
    pc.start().await.pool.close().await;
    assert!(!pc.copies().exists(), "an ordinary start is no upgrade");
}

#[tokio::test]
async fn copies_of_older_versions_move_and_their_leftovers_go() {
    let pc = Pc::new();
    let svc = pc.start().await;
    let old = pc.root.path().join("Self Manager Backups");
    let bak = pc.root.path().join("app/selfmanager.bak-5");
    std::fs::write(&bak, b"x").unwrap();
    remove_old_format(&svc.pool, &pc.db()).await.unwrap();
    assert!(bak.exists(), "kept while the app has no data");

    add(&svc, 1).await;
    save(&svc.pool, &old, "2026-12-24").await.unwrap();
    adopt(&old, &pc.copies());
    assert!(!old.exists());
    assert_eq!(files(&pc.copies()), ["selfmanager-2026-12-24.db"]);
    remove_old_format(&svc.pool, &pc.db()).await.unwrap();
    assert!(!bak.exists());
}

#[tokio::test]
async fn notes_alone_are_offered_back_and_copies_from_before_notes_still_open() {
    let pc = Pc::new();
    let svc = pc.start().await;
    let note = svc.note_create("Mua sắm", "sữa").await.unwrap();
    svc.note_set_color(&note.id, Some("sea")).await.unwrap();
    assert!(pc.save(&svc, "2026-12-24").await);
    svc.pool.close().await;
    pc.lose_everything();
    let svc = pc.start().await;
    assert_eq!(pc.offered(&svc).await.unwrap().notes, 1);
    let svc = pc.restore(svc, "2026-12-24").await.unwrap();
    assert_eq!(svc.note_get(&note.id).await.unwrap().color.as_deref(), Some("sea"));

    add(&svc, 1).await;
    sqlx::query("DROP TABLE note").execute(&svc.pool).await.unwrap();
    assert!(pc.save(&svc, "2026-12-25").await);
}
