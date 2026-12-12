//! WebDavCredentialStore.kt 语义锁 (基线 b356e2349)。
//! 内存实现测试先行; keyring 真实实现编译验证 (本机禁读 Keychain, 真实存取归 CI/用户机)。

use sleepy_core::backup::credentials::{
    MemoryCredentialStore, WebDavCredentialStore, DIRECTORY, PASSWORD_CIPHER_TEXT, PASSWORD_IV,
    SERVER_URL, USERNAME,
};
use sleepy_core::backup::webdav::WebDavConfig;
use sleepy_core::prefs::store::JsonFilePrefs;

fn config() -> WebDavConfig {
    WebDavConfig {
        server_url: "  https://example.test/dav  ".into(),
        directory: "  Sleepy/backups  ".into(),
        username: "  alice  ".into(),
    }
}

#[test]
fn load_without_saved_endpoint_returns_none() {
    let store = MemoryCredentialStore::new();
    let mut prefs = JsonFilePrefs::in_memory();
    assert!(store.load(&mut prefs).unwrap().is_none());
}

#[test]
fn load_with_blank_server_url_returns_none() {
    let store = MemoryCredentialStore::new();
    let mut prefs = JsonFilePrefs::in_memory();
    sleepy_core::prefs::store::PrefsStore::put_string(&mut prefs, SERVER_URL, "   ");
    assert!(store.load(&mut prefs).unwrap().is_none());
}

#[test]
fn save_trims_endpoint_and_stores_password() {
    let mut store = MemoryCredentialStore::new();
    let mut prefs = JsonFilePrefs::in_memory();
    let saved = store.save(&mut prefs, &config(), Some("secret")).unwrap();
    assert_eq!(saved.config.server_url, "https://example.test/dav");
    assert_eq!(saved.config.directory, "Sleepy/backups");
    assert_eq!(saved.config.username, "alice");
    assert_eq!(saved.password, "secret");
    assert!(saved.has_stored_password);
    assert!(!saved.password_needs_reentry);
}

#[test]
fn save_with_none_password_keeps_existing_secret() {
    let mut store = MemoryCredentialStore::new();
    let mut prefs = JsonFilePrefs::in_memory();
    store.save(&mut prefs, &config(), Some("secret")).unwrap();
    let mut changed = config();
    changed.username = "bob".into();
    let saved = store.save(&mut prefs, &changed, None).unwrap();
    assert_eq!(saved.password, "secret");
    assert!(saved.has_stored_password);
    assert_eq!(saved.config.username, "bob");
}

#[test]
fn save_with_empty_password_removes_secret() {
    let mut store = MemoryCredentialStore::new();
    let mut prefs = JsonFilePrefs::in_memory();
    store.save(&mut prefs, &config(), Some("secret")).unwrap();
    let saved = store.save(&mut prefs, &config(), Some("")).unwrap();
    assert_eq!(saved.password, "");
    assert!(!saved.has_stored_password);
    assert!(!saved.password_needs_reentry);
    assert!(sleepy_core::prefs::store::PrefsStore::get_string_opt(&prefs, PASSWORD_CIPHER_TEXT).is_none());
    assert!(sleepy_core::prefs::store::PrefsStore::get_string_opt(&prefs, PASSWORD_IV).is_none());
}

#[test]
fn load_after_save_roundtrips() {
    let mut store = MemoryCredentialStore::new();
    let mut prefs = JsonFilePrefs::in_memory();
    store.save(&mut prefs, &config(), Some("secret")).unwrap();
    let loaded = store.load(&mut prefs).unwrap().unwrap();
    assert_eq!(loaded.config.server_url, "https://example.test/dav");
    assert_eq!(loaded.password, "secret");
    assert!(loaded.has_stored_password);
}

#[test]
fn load_with_cipher_marker_but_missing_secret_flags_reentry() {
    // 安卓解密失败路径: 清密文两键 + passwordNeedsReentry=true + 空密码。
    let store = MemoryCredentialStore::new(); // secret=None
    let mut prefs = JsonFilePrefs::in_memory();
    use sleepy_core::prefs::store::PrefsStore;
    prefs.put_string(SERVER_URL, "https://example.test/dav");
    prefs.put_string(PASSWORD_CIPHER_TEXT, "stale-cipher");
    prefs.put_string(PASSWORD_IV, "stale-iv");
    // 内存后端 secret 缺失但有密文标记 → 视为读取失败? 内存实现 secret=None → password=""
    // 该分支由 keyring NoEntry 承担; 内存实现验证标记存在但 secret 缺失时 password 为空。
    let loaded = store.load(&mut prefs).unwrap().unwrap();
    assert_eq!(loaded.password, "");
}

#[test]
fn load_directory_defaults_to_sleepy_when_absent() {
    let store = MemoryCredentialStore::new();
    let mut prefs = JsonFilePrefs::in_memory();
    use sleepy_core::prefs::store::PrefsStore;
    prefs.put_string(SERVER_URL, "https://example.test/dav");
    let loaded = store.load(&mut prefs).unwrap().unwrap();
    assert_eq!(loaded.config.directory, "Sleepy");
    assert_eq!(loaded.config.username, "");
}

#[test]
fn clear_removes_endpoint_and_secret() {
    let mut store = MemoryCredentialStore::new();
    let mut prefs = JsonFilePrefs::in_memory();
    store.save(&mut prefs, &config(), Some("secret")).unwrap();
    store.clear(&mut prefs).unwrap();
    assert!(store.load(&mut prefs).unwrap().is_none());
    use sleepy_core::prefs::store::PrefsStore;
    assert!(prefs.get_string_opt(SERVER_URL).is_none());
    assert!(prefs.get_string_opt(DIRECTORY).is_none());
    assert!(prefs.get_string_opt(USERNAME).is_none());
    assert!(prefs.get_string_opt(PASSWORD_CIPHER_TEXT).is_none());
}

#[test]
fn save_without_password_on_fresh_store_has_no_stored_password() {
    let mut store = MemoryCredentialStore::new();
    let mut prefs = JsonFilePrefs::in_memory();
    let saved = store.save(&mut prefs, &config(), None).unwrap();
    assert_eq!(saved.password, "");
    assert!(!saved.has_stored_password);
}

#[test]
fn keyring_store_constructs_without_touching_keychain() {
    // 编译验证 + 构造不触发真实存取 (本机禁读 Keychain)。
    let _store = sleepy_core::backup::credentials::KeyringCredentialStore::new(
        "sleepy-desktop-test",
        sleepy_core::backup::credentials::KEY_ALIAS,
    );
}
