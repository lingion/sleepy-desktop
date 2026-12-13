//! WebDavCredentialStore.kt 直译 (基线 b356e2349)。
//! 安卓: 端点存 EncryptedSharedPreferences, 密码用 Android Keystore AES-GCM 加密。
//! 桌面 (台账裁决): 端点存 PrefsStore 信封文档 ("sleepy_webdav"), 密码存系统 keyring。
//!
//! 语义逐条:
//! - load: server_url 空白 → None; 密文缺失 → 空密码; 解密失败 → 清密文 + passwordNeedsReentry。
//! - save: password=None 保留旧密码; 空串删除密码; 非空覆盖。端点三键 trim 后落盘。
//! - clear: 清文档 + 删凭据。
//! keyring 真实实现编译验证; 本机禁读 macOS Keychain, 真实存取归 CI/用户机。

use crate::prefs::store::PrefsStore;

use super::webdav::WebDavConfig;

pub const PREFERENCES: &str = "sleepy_webdav";
pub const KEY_ALIAS: &str = "sleepy.webdav.password.v1";
pub const SERVER_URL: &str = "server_url";
pub const DIRECTORY: &str = "directory";
pub const USERNAME: &str = "username";
pub const PASSWORD_CIPHER_TEXT: &str = "password_cipher_text";
pub const PASSWORD_IV: &str = "password_iv";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedWebDavSettings {
    pub config: WebDavConfig,
    pub password: String,
    pub has_stored_password: bool,
    pub password_needs_reentry: bool,
}

/// 凭据后端抽象: 安卓 Keystore 密文两键 ↔ 桌面 keyring 单键。
/// 桌面密文/IV 由系统凭据库托管, 两键退化为 "有密文" 标记 (报告记档)。
pub trait WebDavCredentialStore {
    type Error: std::fmt::Debug;
    /// load(context): 端点文档 + 密码。密码读取失败 → 清密文键 + password_needs_reentry
    /// (安卓 load 在解密失败时 remove 两键, 故 prefs 可变)。
    fn load(&self, prefs: &mut dyn PrefsStore) -> Result<Option<SavedWebDavSettings>, Self::Error>;
    /// save(context, config, password): None 保留旧密码, 空串删除, 非空覆盖。
    fn save(
        &mut self,
        prefs: &mut dyn PrefsStore,
        config: &WebDavConfig,
        password: Option<&str>,
    ) -> Result<SavedWebDavSettings, Self::Error>;
    /// clear(context): 清端点文档 + 删密码。
    fn clear(&mut self, prefs: &mut dyn PrefsStore) -> Result<(), Self::Error>;
}

fn load_settings(
    prefs: &dyn PrefsStore,
    password_result: Option<Result<String, ()>>,
) -> Option<SavedWebDavSettings> {
    let server_url = prefs.get_string_opt(SERVER_URL)?;
    if server_url.trim().is_empty() {
        return None;
    }
    // 基线 :54 hasStoredPassword = cipherText != null && !needsReentry: 只查密文键。
    let has_cipher = prefs.get_string_opt(PASSWORD_CIPHER_TEXT).is_some();
    // 基线 :36-37: cipher 与 iv 任一缺失 → 不尝试解密, 密码空 (不置 reentry)。
    let can_decrypt = has_cipher && prefs.get_string_opt(PASSWORD_IV).is_some();
    // 基线 :41-45: 解密失败 (NoEntry) 必置 reentry, 且这一分支优先于键存在性门槛 ——
    // KeyringCredentialStore::load 的 NoEntry 路径先清双键再调本函数 (Err 变体),
    // 键已删不得吞掉 reentry。门槛只控制 Ok 的密码取值, Err 一律置 reentry。
    let mut password_needs_reentry = false;
    let password = match password_result {
        Some(Err(())) => {
            password_needs_reentry = true;
            String::new()
        }
        Some(Ok(p)) if can_decrypt => p,
        Some(Ok(_)) | None => String::new(),
    };
    Some(SavedWebDavSettings {
        config: WebDavConfig {
            server_url,
            directory: prefs.get_string(DIRECTORY, "Sleepy"),
            username: prefs.get_string(USERNAME, ""),
        },
        password,
        has_stored_password: has_cipher && !password_needs_reentry,
        password_needs_reentry,
    })
}

fn save_endpoint(prefs: &mut dyn PrefsStore, config: &WebDavConfig) {
    prefs.put_string(SERVER_URL, config.server_url.trim());
    prefs.put_string(DIRECTORY, config.directory.trim());
    prefs.put_string(USERNAME, config.username.trim());
}

/// 内存实现 — 测试先行与无凭据库环境兜底。语义与 keyring 实现共用同一骨架。
#[derive(Debug, Default)]
pub struct MemoryCredentialStore {
    secret: Option<String>,
}

impl MemoryCredentialStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn sync_markers(&self, prefs: &mut dyn PrefsStore) {
        if self.secret.is_some() {
            prefs.put_string(PASSWORD_CIPHER_TEXT, "memory");
            prefs.put_string(PASSWORD_IV, "memory");
        } else {
            prefs.remove(PASSWORD_CIPHER_TEXT);
            prefs.remove(PASSWORD_IV);
        }
    }
}

impl WebDavCredentialStore for MemoryCredentialStore {
    type Error = std::convert::Infallible;

    fn load(&self, prefs: &mut dyn PrefsStore) -> Result<Option<SavedWebDavSettings>, Self::Error> {
        Ok(load_settings(prefs, self.secret.clone().map(Ok)))
    }

    fn save(
        &mut self,
        prefs: &mut dyn PrefsStore,
        config: &WebDavConfig,
        password: Option<&str>,
    ) -> Result<SavedWebDavSettings, Self::Error> {
        save_endpoint(prefs, config);
        if let Some(password) = password {
            self.secret = if password.is_empty() {
                None
            } else {
                Some(password.to_string())
            };
        }
        self.sync_markers(prefs);
        Ok(load_settings(prefs, self.secret.clone().map(Ok))
            .expect("server_url was just saved"))
    }

    fn clear(&mut self, prefs: &mut dyn PrefsStore) -> Result<(), Self::Error> {
        prefs.clear();
        self.secret = None;
        Ok(())
    }
}

/// keyring 实现 — 编译验证落地; 真实存取归 CI/用户机 (本机禁读 Keychain)。
pub struct KeyringCredentialStore {
    service: String,
    account: String,
}

impl KeyringCredentialStore {
    pub fn new(service: impl Into<String>, account: impl Into<String>) -> Self {
        Self {
            service: service.into(),
            account: account.into(),
        }
    }

    fn entry(&self) -> Result<keyring::Entry, keyring::Error> {
        keyring::Entry::new(&self.service, &self.account)
    }
}

impl WebDavCredentialStore for KeyringCredentialStore {
    type Error = keyring::Error;

    fn load(&self, prefs: &mut dyn PrefsStore) -> Result<Option<SavedWebDavSettings>, Self::Error> {
        let has_marker = prefs.get_string_opt(PASSWORD_CIPHER_TEXT).is_some()
            && prefs.get_string_opt(PASSWORD_IV).is_some();
        if !has_marker {
            return Ok(load_settings(prefs, None));
        }
        let secret = match self.entry()?.get_password() {
            Ok(p) => Ok(p),
            Err(keyring::Error::NoEntry) => {
                // 安卓解密失败路径: remove 密文两键 + passwordNeedsReentry。
                prefs.remove(PASSWORD_CIPHER_TEXT);
                prefs.remove(PASSWORD_IV);
                Err(())
            }
            Err(e) => return Err(e),
        };
        Ok(load_settings(prefs, Some(secret)))
    }

    fn save(
        &mut self,
        prefs: &mut dyn PrefsStore,
        config: &WebDavConfig,
        password: Option<&str>,
    ) -> Result<SavedWebDavSettings, Self::Error> {
        save_endpoint(prefs, config);
        if let Some(password) = password {
            if password.is_empty() {
                match self.entry()?.delete_credential() {
                    Ok(()) | Err(keyring::Error::NoEntry) => {}
                    Err(e) => return Err(e),
                }
                prefs.remove(PASSWORD_CIPHER_TEXT);
                prefs.remove(PASSWORD_IV);
            } else {
                self.entry()?.set_password(password)?;
                prefs.put_string(PASSWORD_CIPHER_TEXT, "keyring");
                prefs.put_string(PASSWORD_IV, "keyring");
            }
        }
        Ok(self.load(prefs)?.expect("server_url was just saved"))
    }

    fn clear(&mut self, prefs: &mut dyn PrefsStore) -> Result<(), Self::Error> {
        prefs.clear();
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e),
        }
    }
}
