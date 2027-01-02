//! 备份页 + WebDAV 表单纯逻辑: 页行序/双 busy 闸门/文件名时间戳/密码三分支/
//! 错误文案映射/导入弹窗按钮序/远端列表明细/大小格式化。
//! 基线证据 (冻结 b356e2349):
//! - BackupScreen.kt:304-409 页行序 = 说明文字 → 本地卡(创建→恢复) → WebDav 卡;
//!   :195-209 onMigrationExportClick 闸门 migrationBusy||webDavBusy,
//!   文件名 sleepy-backup-yyyyMMdd-HHmmss.sleepybackup (:201-202);
//!   :250 上传文件名 yyyyMMdd-HHmmss-SSS (多毫秒段);
//!   :122-150 runMigrationImport 缺陷保留: 闸门只查 webDavBusy 不查 migrationBusy,
//!   finally 恒 migrationBusy=false + pendingImportBytes=null (成败一致);
//!   :95-113 showWebDavError / :224-236 configureWebDav 错误分支同文案表,
//!   HTTP_STATUS 取 statusCode ?: 0;
//!   :465-515 导入弹窗: 原生玻璃 stacked 取消→合并→覆盖, 经典 confirm 行
//!   覆盖→合并 + 独立 dismiss 取消; 取消/dismiss 清 pendingImportBytes。
//! - WebDavBackupControls.kt:71-105/:107-163 卡行序 = 标题(未配置副标题
//!   webdav_section_sub / 已配置 webdav_configured_sub 带 serverUrl) →
//!   iff 已配置 { reentry 提示(仅 needsReentry, error 色) → 上传 → 恢复 };
//!   上传/恢复 enabled = !busy && !passwordNeedsReentry (:94/:100/:150/:158);
//!   busy 时上传标题换 webdav_working + spinner (:89-92/:151-156);
//!   :200-205 弹窗初值 serverUrl/username orEmpty, directory ?: "Sleepy"
//!   (null 才回退, 空串保留), password 恒空串, passwordVisible=false;
//!   :254 密码提示按 initial?.hasStoredPassword 二分; :296 reentry 提示;
//!   :310-314 移除按钮 iff initial != null, enabled=!busy;
//!   :209/:333/:345 busy 闸 dismiss/confirm;
//!   :321-330 三分支 passwordForTest/passwordToSave;
//!   :376/:386/:414 远端弹窗 busy 闸 dismiss/select;
//!   :379-410 空 → webdav_remote_empty, 非空 → keyed(fileName) 列表,
//!   明细 = lastModified.ifBlank{未知} + formatBackupSize;
//!   :419-423 formatBackupSize <1024 → "N B", <1MiB → "%.1f KB",
//!   否则 "%.1f MB", Locale.ROOT (Java %.1f = HALF_UP)。
//!
//! 接缝归属 (core-6, sleepy-core/src/backup, 在飞禁触碰):
//! - WebDAV 传输/PROPFIND/MKCOL/URL 与目录校验 (WebDavClient.kt target():175-204)
//!   归 core-6; 本批只保留 FailureKind → 文案 的 UI 映射。
//! - 凭据 Keystore 加解密与 hasStoredPassword/passwordNeedsReentry 判定
//!   (WebDavCredentialStore.kt load():30-55, save 的 null 保留/空串清除语义)
//!   归 core-6; 本批消费其结果字段。
//! - 守卫常量 MAX_BACKUP_BYTES=100MiB / MAX_XML_BYTES=2MiB
//!   (WebDavClient.kt:286-287) 以 WebDavGuards 显式参数注入, 本文件禁私藏副本;
//!   core-6 已收口: WebDavGuards::core_defaults() 直取 sleepy_core::backup
//!   常量(host-runtime 义务 8), 数值真源唯一。

use crate::render::strings::{format_string, resolve_string};
use sleepy_core::format::kotlin_is_blank;

/// 守卫常量注入面 (core-6 接缝; 数值真源 WebDavClient.kt:286-287)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WebDavGuards {
    pub max_backup_bytes: u64,
    pub max_xml_bytes: u64,
}

impl WebDavGuards {
    /// core-6 收口后的标准构造: 直取 core 常量, 本层禁数值副本。
    pub fn core_defaults() -> Self {
        Self {
            max_backup_bytes: sleepy_core::backup::MAX_BACKUP_BYTES,
            max_xml_bytes: sleepy_core::backup::MAX_XML_BYTES,
        }
    }
}

/// 上传体积闸 (WebDavClient.kt:87 bytes.size > MAX → FILE_TOO_LARGE)。
pub fn upload_size_failure(size_bytes: u64, guards: &WebDavGuards) -> Option<WebDavFailureKind> {
    if size_bytes > guards.max_backup_bytes {
        Some(WebDavFailureKind::FileTooLarge)
    } else {
        None
    }
}

/// XML 响应 contentLength 闸 (:263-266 > max → INVALID_RESPONSE; -1 未知放行)。
pub fn xml_content_length_failure(
    content_length: i64,
    guards: &WebDavGuards,
) -> Option<WebDavFailureKind> {
    if content_length > guards.max_xml_bytes as i64 {
        Some(WebDavFailureKind::InvalidResponse)
    } else {
        None
    }
}

/// WebDavFailureKind (WebDavClient.kt:34-43) 的 UI 侧镜像; 产生方在 core-6。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebDavFailureKind {
    InvalidConfiguration,
    HttpsRequired,
    Authentication,
    Forbidden,
    HttpStatus,
    FileTooLarge,
    InvalidResponse,
    Network,
}

/// 错误文案 (BackupScreen.kt:95-113; HTTP_STATUS 取 statusCode ?: 0)。
pub fn webdav_error_message(kind: WebDavFailureKind, status_code: Option<i32>) -> String {
    match kind {
        WebDavFailureKind::InvalidConfiguration => resolve_string("webdav_error_configuration"),
        WebDavFailureKind::HttpsRequired => resolve_string("webdav_error_https"),
        WebDavFailureKind::Authentication => resolve_string("webdav_error_authentication"),
        WebDavFailureKind::Forbidden => resolve_string("webdav_error_forbidden"),
        WebDavFailureKind::HttpStatus => format_string(
            "webdav_error_http_status",
            &[&status_code.unwrap_or(0).to_string()],
        ),
        WebDavFailureKind::FileTooLarge => resolve_string("webdav_error_too_large"),
        WebDavFailureKind::InvalidResponse => resolve_string("webdav_error_response"),
        WebDavFailureKind::Network => resolve_string("webdav_error_network"),
    }
}

/// 页行序 (BackupScreen.kt:314-408, 三个 item 内部展开)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupRowKind {
    Description,
    LocalCreate,
    LocalRestore,
    WebDavCard,
}

pub fn backup_page_rows() -> Vec<BackupRowKind> {
    vec![
        BackupRowKind::Description,
        BackupRowKind::LocalCreate,
        BackupRowKind::LocalRestore,
        BackupRowKind::WebDavCard,
    ]
}

/// 本地创建/恢复可用 (:327-328 / :334-335)。
pub fn local_actions_enabled(migration_busy: bool, webdav_busy: bool) -> bool {
    !migration_busy && !webdav_busy
}

/// 时间戳素材 (SimpleDateFormat 由调用方喂入, 本层只管拼接)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StampParts {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub millis: u32,
}

impl StampParts {
    fn yyyymmdd_hhmmss(&self) -> String {
        format!(
            "{:04}{:02}{:02}-{:02}{:02}{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

/// 本地导出文件名 (:201-202 yyyyMMdd-HHmmss)。
pub fn local_export_filename(stamp: &StampParts) -> String {
    format!("sleepy-backup-{}.sleepybackup", stamp.yyyymmdd_hhmmss())
}

/// WebDAV 上传文件名 (:250 yyyyMMdd-HHmmss-SSS)。
pub fn upload_filename(stamp: &StampParts) -> String {
    format!(
        "sleepy-backup-{}-{:03}.sleepybackup",
        stamp.yyyymmdd_hhmmss(),
        stamp.millis
    )
}

/// SavedWebDavSettings 镜像 (WebDavCredentialStore.kt:13-17); 判定逻辑归 core-6。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedWebDavSettings {
    pub server_url: String,
    pub directory: String,
    pub username: String,
    pub password: String,
    pub has_stored_password: bool,
    pub password_needs_reentry: bool,
}

/// WebDav 卡行模型 (WebDavBackupControls.kt:71-163)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebDavCardRow {
    Title { subtitle: String },
    ReentryNotice,
    Upload { enabled: bool, working: bool },
    Restore { enabled: bool },
}

/// 卡行序不变量: 标题永远第一; iff 已配置追加
/// [reentry 提示(仅 needsReentry)] → 上传 → 恢复。
pub fn webdav_card_rows(settings: Option<&SavedWebDavSettings>, busy: bool) -> Vec<WebDavCardRow> {
    let subtitle = match settings {
        None => resolve_string("webdav_section_sub"),
        Some(s) => format_string("webdav_configured_sub", &[&s.server_url]),
    };
    let mut rows = vec![WebDavCardRow::Title { subtitle }];
    if let Some(s) = settings {
        if s.password_needs_reentry {
            rows.push(WebDavCardRow::ReentryNotice);
        }
        let enabled = !busy && !s.password_needs_reentry;
        rows.push(WebDavCardRow::Upload {
            enabled,
            working: busy,
        });
        rows.push(WebDavCardRow::Restore { enabled });
    }
    rows
}

/// 设置弹窗初值 (:200-205): password 恒空串; directory null 才回退 "Sleepy"。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsDialogInit {
    pub server_url: String,
    pub directory: String,
    pub username: String,
    pub password: String,
    pub password_visible: bool,
}

pub fn settings_dialog_init(initial: Option<&SavedWebDavSettings>) -> SettingsDialogInit {
    SettingsDialogInit {
        server_url: initial.map(|s| s.server_url.clone()).unwrap_or_default(),
        directory: initial
            .map(|s| s.directory.clone())
            .unwrap_or_else(|| "Sleepy".into()),
        username: initial.map(|s| s.username.clone()).unwrap_or_default(),
        password: String::new(),
        password_visible: false,
    }
}

/// 密码提示语键 (:254)。
pub fn password_hint_key(initial: Option<&SavedWebDavSettings>) -> &'static str {
    if initial.map(|s| s.has_stored_password).unwrap_or(false) {
        "webdav_password_keep_hint"
    } else {
        "webdav_password_optional_hint"
    }
}

/// 弹窗按钮控制 (:209/:310-314/:333/:345)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsDialogControls {
    pub dismiss_enabled: bool,
    pub confirm_enabled: bool,
    pub forget_visible: bool,
    pub forget_enabled: bool,
}

pub fn settings_dialog_controls(has_initial: bool, busy: bool) -> SettingsDialogControls {
    SettingsDialogControls {
        dismiss_enabled: !busy,
        confirm_enabled: !busy,
        forget_visible: has_initial,
        forget_enabled: !busy,
    }
}

/// passwordToSave 三态 (CredentialStore save 语义: null 保留旧密文, 空串清除)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PasswordToSave {
    Typed(String),
    Keep,
    Clear,
}

/// passwordForTest (:321-325)。
pub fn password_for_test(typed: &str, initial: Option<&SavedWebDavSettings>) -> String {
    if !typed.is_empty() {
        typed.to_string()
    } else if initial.map(|s| s.has_stored_password).unwrap_or(false) {
        initial.unwrap().password.clone()
    } else {
        String::new()
    }
}

/// passwordToSave (:326-330)。
pub fn password_to_save(typed: &str, initial: Option<&SavedWebDavSettings>) -> PasswordToSave {
    if !typed.is_empty() {
        PasswordToSave::Typed(typed.to_string())
    } else if initial.map(|s| s.has_stored_password).unwrap_or(false) {
        PasswordToSave::Keep
    } else {
        PasswordToSave::Clear
    }
}

/// 导入弹窗动作 (:471-513)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportAction {
    Cancel,
    Merge,
    Overwrite,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDialogButtons {
    pub stacked: bool,
    /// confirmButton 槽内的按钮顺序。
    pub buttons: Vec<ImportAction>,
    /// 经典布局独立 dismissButton (原生玻璃为 None)。
    pub separate_dismiss: Option<ImportAction>,
}

pub fn import_dialog_buttons(native_dialog_actions: bool) -> ImportDialogButtons {
    if native_dialog_actions {
        ImportDialogButtons {
            stacked: true,
            buttons: vec![
                ImportAction::Cancel,
                ImportAction::Merge,
                ImportAction::Overwrite,
            ],
            separate_dismiss: None,
        }
    } else {
        ImportDialogButtons {
            stacked: false,
            buttons: vec![ImportAction::Overwrite, ImportAction::Merge],
            separate_dismiss: Some(ImportAction::Cancel),
        }
    }
}

/// runMigrationImport 闸门 (:122-124) — 缺陷保留: 只查 webDavBusy。
/// 完成后 finally 恒 migrationBusy=false + pendingImportBytes=null (:145-148),
/// 成败一致, 调用方按此清理。
pub fn import_run_gate(has_pending_bytes: bool, webdav_busy: bool) -> bool {
    has_pending_bytes && !webdav_busy
}

/// 导入成功文案 (:135-139, settings_migration_import_done)。
pub fn import_done_toast(time_tables: i64, courses: i64) -> String {
    format_string(
        "settings_migration_import_done",
        &[&time_tables.to_string(), &courses.to_string()],
    )
}

/// WebDAV 操作闸门 (:243-245/:261-263/:279-281): 配置存在且双 busy 均假。
pub fn webdav_operation_gate(has_settings: bool, migration_busy: bool, webdav_busy: bool) -> bool {
    has_settings && !migration_busy && !webdav_busy
}

/// 上传确认目标文案 (:178, webdav_upload_confirm_target "%1$s/%2$s")。
pub fn upload_confirm_target(server_url: &str, directory: &str) -> String {
    format_string("webdav_upload_confirm_target", &[server_url, directory])
}

/// Java String.format(Locale.ROOT, "%.1f", x) 语义 = HALF_UP 一位小数
/// (Rust {:.1} 是半偶, 1.25 会错成 1.2; 此处按 Java 十进制展开取整)。
fn java_one_decimal(value: f64) -> String {
    // 二进制 f64 的 1.25 精确可表示, HALF_UP 用 floor(x*10+0.5) 即 Java 语义;
    // 非精确十进制展开的差异对 B/KB/MB 场景 (2 的幂除法) 不构成边界。
    let scaled = (value * 10.0 + 0.5).floor();
    format!(
        "{}.{:01}",
        (scaled / 10.0).floor() as i64,
        (scaled % 10.0) as i64
    )
}

/// formatBackupSize (:419-423)。
pub fn format_backup_size(size_bytes: u64) -> String {
    if size_bytes < 1024 {
        format!("{size_bytes} B")
    } else if size_bytes < 1024 * 1024 {
        format!("{} KB", java_one_decimal(size_bytes as f64 / 1024.0))
    } else {
        format!(
            "{} MB",
            java_one_decimal(size_bytes as f64 / (1024.0 * 1024.0))
        )
    }
}

/// WebDavRemoteBackup 镜像 (WebDavClient.kt:28-32); 列表产出归 core-6。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteBackup {
    pub file_name: String,
    pub size_bytes: u64,
    pub last_modified: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteRow {
    pub file_name: String,
    pub detail: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteDialogView {
    pub empty_visible: bool,
    pub rows: Vec<RemoteRow>,
}

/// 远端弹窗 (:379-410): 空文案 vs keyed(fileName) 列表, ifBlank → 未知。
pub fn remote_dialog_view(backups: &[RemoteBackup], busy: bool) -> RemoteDialogView {
    if backups.is_empty() {
        return RemoteDialogView {
            empty_visible: true,
            rows: Vec::new(),
        };
    }
    let rows = backups
        .iter()
        .map(|b| {
            let modified = if kotlin_is_blank(&b.last_modified) {
                resolve_string("webdav_date_unknown")
            } else {
                b.last_modified.clone()
            };
            RemoteRow {
                file_name: b.file_name.clone(),
                detail: format_string(
                    "webdav_remote_file_detail",
                    &[&modified, &format_backup_size(b.size_bytes)],
                ),
                enabled: !busy,
            }
        })
        .collect();
    RemoteDialogView {
        empty_visible: false,
        rows,
    }
}

/// app-closeout 义务 1: WebDAV 设置对话框会话态
/// (WebDavBackupControls.kt:200-205 五个 remember + :311 showForgetConfirmation)。
/// 初值走 settings_dialog_init 单点; password/passwordVisible 不随 initial 重置
/// (基线 remember 无 key, :203-204)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebDavSettingsDialogState {
    pub server_url: String,
    pub directory: String,
    pub username: String,
    pub password: String,
    pub password_visible: bool,
    pub show_forget_confirmation: bool,
}

impl WebDavSettingsDialogState {
    /// 打开对话框时的 remember 初值(:200-205); showForgetConfirmation=false(:205)。
    pub fn open(initial: Option<&SavedWebDavSettings>) -> Self {
        let init = settings_dialog_init(initial);
        Self {
            server_url: init.server_url,
            directory: init.directory,
            username: init.username,
            password: init.password,
            password_visible: init.password_visible,
            show_forget_confirmation: false,
        }
    }

    /// confirmButton onClick(:319-331): config 三字段原样(不 trim, trim 在
    /// CredentialStore save 端点落盘), passwordForTest/passwordToSave 走已锁单点。
    pub fn confirm_payload(
        &self,
        initial: Option<&SavedWebDavSettings>,
    ) -> (WebDavConfigDraft, String, PasswordToSave) {
        let config = WebDavConfigDraft {
            server_url: self.server_url.clone(),
            directory: self.directory.clone(),
            username: self.username.clone(),
        };
        (
            config,
            password_for_test(&self.password, initial),
            password_to_save(&self.password, initial),
        )
    }
}

/// WebDavConfig(serverUrl, directory, username) 构造素材(:320)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebDavConfigDraft {
    pub server_url: String,
    pub directory: String,
    pub username: String,
}
