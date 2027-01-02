//! WebDAV 远程备份 — WebDavClient.kt + WebDavCredentialStore.kt 桌面移植。
//! 安卓 OkHttp → reqwest blocking (rustls, 禁重定向); EncryptedSharedPreferences → keyring。

pub mod credentials;
pub mod webdav;
pub mod xml;

pub use credentials::{MemoryCredentialStore, SavedWebDavSettings, WebDavCredentialStore};
pub use webdav::{
    WebDavClient, WebDavConfig, WebDavFailure, WebDavFailureKind, WebDavRemoteBackup,
    WebDavTransport, MAX_BACKUP_BYTES, MAX_XML_BYTES,
};
