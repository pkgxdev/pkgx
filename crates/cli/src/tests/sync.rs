use libpkgx::config::Config;
use libpkgx::sync;
use rusqlite::Connection;
use std::sync::Mutex;
use tempfile::TempDir;

// serialize tests that mutate PKGX_PANTRY_DIR
static ENV_MUTEX: Mutex<()> = Mutex::new(());

fn test_config(pantry_dir: &std::path::Path, db_file: &std::path::Path) -> Config {
    Config {
        pantry_dir: pantry_dir.to_path_buf(),
        pantry_db_file: db_file.to_path_buf(),
        dist_url: "http://localhost:0".to_string(),
        pkgx_dir: pantry_dir.to_path_buf(),
    }
}

#[tokio::test]
async fn test_update_with_pantry_dir_rebuilds_db_when_projects_exists() {
    let _lock = ENV_MUTEX.lock().unwrap();
    let tmp = TempDir::new().unwrap();
    let pantry_dir = tmp.path().join("pantry");
    std::fs::create_dir_all(pantry_dir.join("projects")).unwrap();
    let db_file = tmp.path().join("pantry.2.db");

    let config = test_config(&pantry_dir, &db_file);
    let mut conn = Connection::open(&db_file).unwrap();

    std::env::set_var("PKGX_PANTRY_DIR", &pantry_dir);
    let result = sync::update(&config, &mut conn).await;
    std::env::remove_var("PKGX_PANTRY_DIR");

    assert!(
        result.is_ok(),
        "update should succeed when projects/ exists"
    );
}

#[tokio::test]
async fn test_update_with_pantry_dir_errors_when_projects_missing() {
    let _lock = ENV_MUTEX.lock().unwrap();
    let tmp = TempDir::new().unwrap();
    let pantry_dir = tmp.path().join("pantry");
    std::fs::create_dir_all(&pantry_dir).unwrap();
    let db_file = tmp.path().join("pantry.2.db");

    let config = test_config(&pantry_dir, &db_file);
    let mut conn = Connection::open(&db_file).unwrap();

    std::env::set_var("PKGX_PANTRY_DIR", &pantry_dir);
    let result = sync::update(&config, &mut conn).await;
    std::env::remove_var("PKGX_PANTRY_DIR");

    assert!(
        result.is_err(),
        "update should fail when projects/ is missing"
    );
    let err = result.unwrap_err().to_string();
    assert!(
        err.contains("missing projects/"),
        "error should mention missing projects/, got: {err}"
    );
}

// `dist_url` is unreachable, so an error means a download was attempted
#[tokio::test]
async fn test_sync_flag_downloads_over_an_existing_pantry() {
    let _lock = ENV_MUTEX.lock().unwrap();
    std::env::remove_var("PKGX_PANTRY_DIR");
    let tmp = TempDir::new().unwrap();
    let pantry_dir = tmp.path().join("pantry");
    std::fs::create_dir_all(pantry_dir.join("projects")).unwrap();
    let db_file = tmp.path().join("pantry.2.db");

    let config = test_config(&pantry_dir, &db_file);
    let mut conn = Connection::open(&db_file).unwrap();

    // without the flag an existing pantry is only indexed
    assert!(crate::sync_if_needed(false, &config, &mut conn)
        .await
        .is_ok());
    assert!(crate::sync_if_needed(true, &config, &mut conn)
        .await
        .is_err());
}

#[tokio::test]
async fn test_failed_implicit_sync_still_reports_command_not_found() {
    let _lock = ENV_MUTEX.lock().unwrap();
    std::env::remove_var("PKGX_PANTRY_DIR");
    let tmp = TempDir::new().unwrap();
    let pantry_dir = tmp.path().join("pantry");
    std::fs::create_dir_all(pantry_dir.join("projects")).unwrap();
    let db_file = tmp.path().join("pantry.2.db");

    let config = test_config(&pantry_dir, &db_file);
    let mut conn = Connection::open(&db_file).unwrap();
    sync::ensure(&config, &mut conn).await.unwrap();

    let err = crate::resolve::resolve(
        &mut ["no-such-command".to_string()],
        &[],
        true,
        &config,
        &mut conn,
        false,
        &mut crate::spinner::Spinner::new(false, true),
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(err.contains("cmd not found"), "got: {err}");
}
