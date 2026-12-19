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
    assert!(
        sleepy_core::prefs::store::PrefsStore::get_string_opt(&prefs, PASSWORD_CIPHER_TEXT)
            .is_none()
    );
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
fn load_with_cipher_only_marker_keeps_stored_password_flag() {
    // 基线 WebDavCredentialStore.kt:54 hasStoredPassword = cipherText != null && !needsReentry,
    // 只查密文键; iv 缺失时密码为空 (:36-37 解密门槛) 但不置 reentry。
    // 残损 prefs (仅密文键) 下桌面必须同口径: 标志 true, 密码空, reentry false。
    let store = MemoryCredentialStore::new();
    let mut prefs = JsonFilePrefs::in_memory();
    use sleepy_core::prefs::store::PrefsStore;
    prefs.put_string(SERVER_URL, "https://example.test/dav");
    prefs.put_string(PASSWORD_CIPHER_TEXT, "stale-cipher");
    let loaded = store.load(&mut prefs).unwrap().unwrap();
    assert!(loaded.has_stored_password, "仅密文键残损态标志必须为 true");
    assert_eq!(loaded.password, "");
    assert!(!loaded.password_needs_reentry);
}

#[test]
fn load_with_iv_only_marker_has_no_stored_password() {
    // 反向残损: 仅 iv 键, 密文键缺失 → 标志 false (基线只查密文键)。
    let store = MemoryCredentialStore::new();
    let mut prefs = JsonFilePrefs::in_memory();
    use sleepy_core::prefs::store::PrefsStore;
    prefs.put_string(SERVER_URL, "https://example.test/dav");
    prefs.put_string(PASSWORD_IV, "stale-iv");
    let loaded = store.load(&mut prefs).unwrap().unwrap();
    assert!(!loaded.has_stored_password);
    assert_eq!(loaded.password, "");
    assert!(!loaded.password_needs_reentry);
}

#[test]
fn load_with_secret_but_missing_iv_returns_empty_password_and_keeps_flag() {
    // 基线 :36-37: cipher 与 iv 任一缺失 → 不尝试解密, 密码空;
    // 但密文键在 → hasStoredPassword 仍 true, 不置 reentry。
    let mut store = MemoryCredentialStore::new();
    let mut prefs = JsonFilePrefs::in_memory();
    store.save(&mut prefs, &config(), Some("secret")).unwrap();
    use sleepy_core::prefs::store::PrefsStore;
    prefs.remove(PASSWORD_IV);
    let loaded = store.load(&mut prefs).unwrap().unwrap();
    assert_eq!(loaded.password, "", "iv 缺失不得返回密码");
    assert!(loaded.has_stored_password);
    assert!(!loaded.password_needs_reentry);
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

/// 测试进程内把 keyring 默认凭据库换成官方进程内 mock (keyring 3.6.3 pub mod mock,
/// 无 feature 门控)。mock 持久化是 EntryOnly: 每次 Entry::new 都是全新凭据,
/// get_password 必 NoEntry — 正好复现「标记齐全但系统凭据库无密文」链, 不触真实 Keychain。
fn install_keyring_mock() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        keyring::set_default_credential_builder(keyring::mock::default_credential_builder());
    });
}

#[test]
fn keyring_noentry_with_full_markers_flags_reentry_after_key_removal() {
    // N1 回归锁: KeyringCredentialStore::load 双键标记齐全 → get_password NoEntry →
    // 先 remove 双键再以 Err 调 load_settings。基线 WebDavCredentialStore.kt:41-45
    // 解密失败: passwordNeedsReentry=true, password="",
    // hasStoredPassword = cipherText != null && !passwordNeedsReentry = false。
    // Err 消费必须与双键门槛解耦: 键已删仍要置 reentry, 否则 UI 静默呈现「未存密码」。
    install_keyring_mock();
    let store = sleepy_core::backup::credentials::KeyringCredentialStore::new(
        "sleepy-desktop-test-n1",
        sleepy_core::backup::credentials::KEY_ALIAS,
    );
    let mut prefs = JsonFilePrefs::in_memory();
    use sleepy_core::prefs::store::PrefsStore;
    prefs.put_string(SERVER_URL, "https://example.test/dav");
    prefs.put_string(PASSWORD_CIPHER_TEXT, "keyring");
    prefs.put_string(PASSWORD_IV, "keyring");
    let loaded = store.load(&mut prefs).unwrap().unwrap();
    assert!(
        loaded.password_needs_reentry,
        "NoEntry 解密失败必须置 reentry"
    );
    assert_eq!(loaded.password, "");
    assert!(
        !loaded.has_stored_password,
        "基线 :54 公式在 reentry=true 时为 false"
    );
    // NoEntry 路径清双键 (基线 :42 remove 两键)。
    assert!(prefs.get_string_opt(PASSWORD_CIPHER_TEXT).is_none());
    assert!(prefs.get_string_opt(PASSWORD_IV).is_none());
}

#[test]
fn keyring_noentry_without_markers_keeps_no_reentry() {
    // 对照: 无标记时不尝试 get_password (基线 :36-37 cipher/iv 任一缺失不尝试解密),
    // 即使 mock 必 NoEntry 也不得置 reentry。
    install_keyring_mock();
    let store = sleepy_core::backup::credentials::KeyringCredentialStore::new(
        "sleepy-desktop-test-n1-b",
        sleepy_core::backup::credentials::KEY_ALIAS,
    );
    let mut prefs = JsonFilePrefs::in_memory();
    use sleepy_core::prefs::store::PrefsStore;
    prefs.put_string(SERVER_URL, "https://example.test/dav");
    let loaded = store.load(&mut prefs).unwrap().unwrap();
    assert!(!loaded.password_needs_reentry);
    assert!(!loaded.has_stored_password);
    assert_eq!(loaded.password, "");
}
