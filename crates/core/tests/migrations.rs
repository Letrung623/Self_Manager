//! A database made by a build with other line endings in `migrations/` must still open.

use self_manager_core::db::{open_db, MIGRATOR};
use self_manager_core::platform::Platform;
use sha2::{Digest, Sha384};

async fn open(path: &std::path::Path) -> self_manager_core::error::AppResult<sqlx::SqlitePool> {
    let (plat, ..) = Platform::fake_windows();
    open_db(path, "PC", plat.clock.as_ref(), plat.random.as_ref()).await
}

#[tokio::test]
async fn opens_a_database_made_with_other_line_endings() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("selfmanager.db");
    for crlf in [true, false] {
        let pool = open(&path).await.unwrap();
        for m in MIGRATOR.iter() {
            let mut text = m.sql.as_str().replace("\r\n", "\n");
            if crlf {
                text = text.replace('\n', "\r\n");
            }
            sqlx::query("UPDATE _sqlx_migrations SET checksum = ? WHERE version = ?")
                .bind(Sha384::digest(text.as_bytes()).to_vec())
                .bind(m.version)
                .execute(&pool)
                .await
                .unwrap();
        }
        pool.close().await;
        open(&path).await.unwrap().close().await;
    }
}

#[tokio::test]
async fn refuses_a_migration_whose_text_changed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("selfmanager.db");
    let pool = open(&path).await.unwrap();
    sqlx::query("UPDATE _sqlx_migrations SET checksum = x'00' WHERE version = 1").execute(&pool).await.unwrap();
    pool.close().await;
    assert_eq!(open(&path).await.unwrap_err().details.reason, "migration_failed");
}
