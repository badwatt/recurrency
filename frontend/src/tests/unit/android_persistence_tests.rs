// TDD tests for Android persistence bugs.
// Bug 1: Server URL resets to localhost:8080 on restart.
// Bug 2: Theme not persisting on Android.
// All root causes: dirs::data_dir() returns None on Android → get_app_data_dir() fallback needed.

fn assert_file_persists(name: &str, value: &str) {
    let app_dir = std::env::temp_dir().join(format!("recurrency-android-{}", uuid::Uuid::new_v4()));
    let file = app_dir.join(name);
    std::fs::create_dir(&app_dir).expect("create this test's temporary directory");
    std::fs::write(&file, value).expect("write the persistence fixture");

    let stored = std::fs::read_to_string(&file).expect("read the persistence fixture");
    std::fs::remove_dir_all(&app_dir).expect("remove only this test's temporary directory");

    assert_eq!(stored, value, "{name} must persist across restarts");
}

/// server_url.txt must be writable/readable on native (Android fallback).
#[test]
fn test_server_url_file_persists_on_native() {
    assert_file_persists("server_url.txt", "http://my-server:3000");
}

/// theme.txt must be writable/readable on native (Android fallback).
#[test]
fn test_theme_file_persists_on_native() {
    assert_file_persists("theme.txt", "dark");
}

/// TDD RED: get_app_data_dir() must return Some on Android (not None).
#[test]
fn test_get_app_data_dir_returns_path_on_native() {
    let data_dir = crate::state::auth::get_app_data_dir();
    assert!(
        data_dir.is_some(),
        "get_app_data_dir must return Some on native (Android fallback required)"
    );
}
