//! app-closeout 义务 1: WebDAV 对话框宿主状态机接线契约。
//! 基线 BackupScreen.kt (冻结 b356e2349):
//! - :211-241 configureWebDav: 双 busy 闸(:212) → testConnection+save →
//!   成功 settings 更新+关弹窗+webdav_config_saved toast(:220-222);
//!   失败 webDavDialogError=映射文案, 弹窗保持(:224-236); finally busy=false;
//! - :243-259 uploadToWebDav / :261-277 loadRemoteBackups /
//!   :279-297 downloadRemoteBackup: settings null 或双 busy 一律 return;
//!   download 先关远端弹窗(:283)再下载, 成功 pendingImportBytes+弹窗;
//! - :404 onConfigure 清 dialogError; :436-452 onForget 清凭据+关弹窗+toast;
//! - :424-426 上传确认弹窗 settings null 渲染期兜底清标志。
//!   网络零外呼: mock transport 注入(core webdav_client_tests 先例);
//!   凭据 MemoryCredentialStore(core 生产实现, 非 mock)。

use std::collections::VecDeque;
use std::io::{self, Cursor};
use std::sync::Mutex;

use sleepy_app::host::backup_chain::{BackupChain, PrefsFiles};
use sleepy_app::screens::mine::backup_form::{PasswordToSave, StampParts, WebDavConfigDraft};
use sleepy_app::screens::mine::backup_host::{
    webdav_card_row_action, WebDavCardAction, WebDavHost,
};
use sleepy_core::backup::credentials::MemoryCredentialStore;
use sleepy_core::backup::webdav::{DavRequest, DavResponse, WebDavClient, WebDavTransport};
use sleepy_core::prefs::store::JsonFilePrefs;

#[derive(Default)]
struct MockTransport {
    requests: Mutex<Vec<(String, String)>>,
    responses: Mutex<VecDeque<(u16, Vec<u8>)>>,
}

impl MockTransport {
    fn enqueue(&self, status: u16, body: impl Into<Vec<u8>>) {
        self.responses
            .lock()
            .unwrap()
            .push_back((status, body.into()));
    }
    fn methods(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .map(|(m, _)| m.clone())
            .collect()
    }
}

impl WebDavTransport for MockTransport {
    fn execute(&self, request: &DavRequest) -> io::Result<DavResponse> {
        self.requests
            .lock()
            .unwrap()
            .push((request.method.clone(), request.url.to_string()));
        let (status, body) = self
            .responses
            .lock()
            .unwrap()
            .pop_front()
            .ok_or_else(|| io::Error::other("mock queue exhausted"))?;
        Ok(DavResponse {
            status,
            content_length: Some(body.len() as u64),
            body: Box::new(Cursor::new(body)),
        })
    }
}

const DIR: &str = "/dav/Sleepy";

fn collection_multistatus(href: &str) -> String {
    format!(
        "<D:multistatus xmlns:D=\"DAV:\"><D:response><D:href>{href}</D:href>\
         <D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop>\
         <D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response></D:multistatus>"
    )
}

fn host_with(responses: Vec<(u16, Vec<u8>)>) -> WebDavHost<MockTransport, MemoryCredentialStore> {
    let transport = MockTransport::default();
    for (status, body) in responses {
        transport.enqueue(status, body);
    }
    let mut prefs = JsonFilePrefs::in_memory();
    WebDavHost::new(
        WebDavClient::new(transport),
        MemoryCredentialStore::new(),
        &mut prefs,
    )
}

fn draft() -> WebDavConfigDraft {
    WebDavConfigDraft {
        server_url: "https://example.test/dav/".into(),
        directory: "Sleepy".into(),
        username: "alice".into(),
    }
}

fn stamp() -> StampParts {
    StampParts {
        year: 2026,
        month: 9,
        day: 21,
        hour: 10,
        minute: 0,
        second: 0,
        millis: 7,
    }
}

fn backup_repo() -> sleepy_app::host::repo::Repo<JsonFilePrefs, fn() -> i64> {
    let conn = sleepy_core::db::open_memory().unwrap();
    sleepy_app::host::repo::Repo::new(
        conn,
        sleepy_core::prefs::store::AppPrefs::new(JsonFilePrefs::in_memory()),
        || 1_700_000_000_000,
    )
}

#[test]
fn android_configure_success_saves_settings_closes_dialog_and_toasts() {
    let mut host = host_with(vec![(207, collection_multistatus(DIR).into_bytes())]);
    let mut chain = BackupChain::default();
    let mut prefs = JsonFilePrefs::in_memory();
    host.open_settings_dialog();
    host.configure(
        &mut chain,
        &mut prefs,
        draft(),
        "secret",
        &PasswordToSave::Typed("secret".into()),
    );
    assert!(!host.show_settings, ":221 showWebDavSettings=false");
    assert!(host.dialog_error.is_none(), ":214 成功路径无错误");
    let saved = host.settings.as_ref().expect(":220 webDavSettings=saved");
    assert_eq!("https://example.test/dav/", saved.server_url);
    assert!(saved.has_stored_password, "Typed 密码落凭据库");
    assert_eq!(
        Some("WebDAV 配置已验证并保存".to_owned()),
        host.take_toast(),
        ":222"
    );
    assert!(!chain.webdav_busy(), ":238 finally webDavBusy=false");
    assert_eq!(
        vec!["PROPFIND".to_owned()],
        host.client.transport().methods()
    );
}

#[test]
fn android_configure_failure_maps_dialog_error_and_keeps_dialog_open() {
    let mut host = host_with(vec![(401, Vec::new())]);
    let mut chain = BackupChain::default();
    let mut prefs = JsonFilePrefs::in_memory();
    host.open_settings_dialog();
    host.configure(
        &mut chain,
        &mut prefs,
        draft(),
        "bad",
        &PasswordToSave::Typed("bad".into()),
    );
    assert!(host.show_settings, "失败弹窗保持");
    assert_eq!(
        Some("服务器拒绝了用户名或密码，请检查后重试。".to_owned()),
        host.dialog_error,
        ":228 AUTHENTICATION 文案"
    );
    assert!(host.settings.is_none(), "失败不落配置");
    assert!(host.take_toast().is_none(), "dialogError 不走 Toast");
    assert!(!chain.webdav_busy(), ":238 finally");
}

#[test]
fn android_configure_http_status_error_carries_status_code() {
    let mut host = host_with(vec![(500, Vec::new())]);
    let mut chain = BackupChain::default();
    let mut prefs = JsonFilePrefs::in_memory();
    host.configure(&mut chain, &mut prefs, draft(), "", &PasswordToSave::Clear);
    assert_eq!(
        Some("服务器返回错误（HTTP 500）。".to_owned()),
        host.dialog_error,
        ":230 statusCode ?: 0"
    );
}

#[test]
fn android_configure_double_busy_gate_returns_without_network() {
    let mut host = host_with(vec![]);
    let mut prefs = JsonFilePrefs::in_memory();
    let mut chain = BackupChain::default();
    chain.set_webdav_busy(true);
    host.configure(&mut chain, &mut prefs, draft(), "x", &PasswordToSave::Clear);
    assert!(
        host.client.transport().methods().is_empty(),
        ":212 webDavBusy 闸"
    );
    assert!(chain.webdav_busy(), "闸门返回不动 busy");
    chain.set_webdav_busy(false);
    // migrationBusy 臂: on_export_click 置 busy 等 launcher 回调。
    let repo = backup_repo();
    let files = PrefsFiles::in_memory();
    assert!(chain
        .on_export_click(&repo, &files, 1_700_000_000_000)
        .is_some());
    host.configure(&mut chain, &mut prefs, draft(), "x", &PasswordToSave::Clear);
    assert!(
        host.client.transport().methods().is_empty(),
        ":212 migrationBusy 闸"
    );
}

#[test]
fn android_open_settings_clears_stale_dialog_error() {
    let mut host = host_with(vec![
        (401, Vec::new()),
        (207, collection_multistatus(DIR).into_bytes()),
    ]);
    let mut chain = BackupChain::default();
    let mut prefs = JsonFilePrefs::in_memory();
    host.configure(
        &mut chain,
        &mut prefs,
        draft(),
        "bad",
        &PasswordToSave::Clear,
    );
    assert!(host.dialog_error.is_some());
    host.open_settings_dialog();
    assert!(
        host.dialog_error.is_none(),
        ":404 onConfigure 先清 webDavDialogError"
    );
    assert!(host.show_settings);
}

#[test]
fn android_confirm_settings_dialog_blank_password_keeps_stored() {
    let mut host = host_with(vec![
        (207, collection_multistatus(DIR).into_bytes()),
        (404, Vec::new()),
        (201, Vec::new()),
        (201, Vec::new()),
        (207, collection_multistatus("/dav/Sleepy/v2").into_bytes()),
    ]);
    let mut chain = BackupChain::default();
    let mut prefs = JsonFilePrefs::in_memory();
    host.configure(
        &mut chain,
        &mut prefs,
        draft(),
        "secret",
        &PasswordToSave::Typed("secret".into()),
    );
    host.take_toast();
    // 二次打开: password remember 恒空串, hasStoredPassword=true → Keep。
    host.open_settings_dialog();
    assert_eq!("", host.dialog.password);
    assert_eq!(
        "留空会保留已保存的密码；如需清除，请先移除配置",
        host.password_hint_text(),
        ":254"
    );
    host.dialog.directory = "Sleepy/v2".into();
    host.confirm_settings_dialog(&mut chain, &mut prefs);
    let saved = host.settings.as_ref().unwrap();
    assert_eq!("Sleepy/v2", saved.directory);
    assert_eq!("secret", saved.password, "Keep=旧密码保留");
    assert!(!host.show_settings);
}

#[test]
fn android_forget_clears_credentials_closes_dialog_and_toasts() {
    let mut host = host_with(vec![(207, collection_multistatus(DIR).into_bytes())]);
    let mut chain = BackupChain::default();
    let mut prefs = JsonFilePrefs::in_memory();
    host.configure(
        &mut chain,
        &mut prefs,
        draft(),
        "secret",
        &PasswordToSave::Typed("secret".into()),
    );
    host.take_toast();
    host.open_settings_dialog();
    host.forget(&mut chain, &mut prefs);
    assert!(host.settings.is_none(), ":442 webDavSettings=null");
    assert!(!host.show_settings, ":443 关弹窗");
    assert_eq!(
        Some("已移除此设备上的 WebDAV 配置".to_owned()),
        host.take_toast(),
        ":444"
    );
    assert!(!chain.webdav_busy(), ":448 finally");
    // 闸门臂: migrationBusy 时 onForget 直接 return(:437)。
    let repo = backup_repo();
    let files = PrefsFiles::in_memory();
    assert!(chain
        .on_export_click(&repo, &files, 1_700_000_000_000)
        .is_some());
    host.forget(&mut chain, &mut prefs);
    assert!(host.take_toast().is_none(), "busy 闸零动作");
}

#[test]
fn android_upload_confirm_null_settings_render_fallback_clears_flag() {
    let mut host = host_with(vec![]);
    host.open_upload_confirm();
    assert!(host.show_upload_confirm);
    assert!(host.upload_confirm_target().is_none(), ":424 settings null");
    assert!(!host.show_upload_confirm, ":425 渲染期兜底清标志");
}

#[test]
fn android_upload_confirm_target_formats_server_and_directory() {
    let mut host = host_with(vec![(207, collection_multistatus(DIR).into_bytes())]);
    let mut chain = BackupChain::default();
    let mut prefs = JsonFilePrefs::in_memory();
    host.configure(&mut chain, &mut prefs, draft(), "", &PasswordToSave::Clear);
    host.open_upload_confirm();
    assert_eq!(
        Some("备份会发送到：https://example.test/dav//Sleepy".to_owned()),
        host.upload_confirm_target(),
        ":422 webdav_upload_confirm_target %1$s/%2$s"
    );
    assert!(host.show_upload_confirm, "有配置不兜底");
}

#[test]
fn android_confirm_upload_exports_uploads_with_millisecond_filename_and_toasts() {
    let mut host = host_with(vec![
        (207, collection_multistatus(DIR).into_bytes()),
        (201, Vec::new()),
    ]);
    let mut chain = BackupChain::default();
    let mut prefs = JsonFilePrefs::in_memory();
    host.configure(&mut chain, &mut prefs, draft(), "", &PasswordToSave::Clear);
    host.take_toast();
    let repo = backup_repo();
    let files = PrefsFiles::in_memory();
    host.open_upload_confirm();
    host.confirm_upload(&mut chain, &repo, &files, &stamp(), 1_700_000_000_000);
    assert!(!host.show_upload_confirm, ":420 先关确认弹窗");
    assert_eq!(
        Some("已上传：sleepy-backup-20260921-100000-007.sleepybackup".to_owned()),
        host.take_toast(),
        ":250-252 文件名多毫秒段 + upload_done"
    );
    assert!(!chain.webdav_busy(), ":256 finally");
    let methods = host.client.transport().methods();
    assert_eq!(vec!["PROPFIND".to_owned(), "PUT".to_owned()], methods);
}

#[test]
fn android_upload_failure_toasts_error_and_releases_busy() {
    let mut host = host_with(vec![
        (207, collection_multistatus(DIR).into_bytes()),
        (403, Vec::new()),
    ]);
    let mut chain = BackupChain::default();
    let mut prefs = JsonFilePrefs::in_memory();
    host.configure(&mut chain, &mut prefs, draft(), "", &PasswordToSave::Clear);
    host.take_toast();
    let repo = backup_repo();
    let files = PrefsFiles::in_memory();
    host.upload(&mut chain, &repo, &files, &stamp(), 1_700_000_000_000);
    assert_eq!(
        Some("服务器拒绝访问此目录，请检查账户权限。".to_owned()),
        host.take_toast(),
        ":254 showWebDavError FORBIDDEN"
    );
    assert!(!chain.webdav_busy());
}

#[test]
fn android_upload_without_settings_or_busy_is_noop() {
    let mut host = host_with(vec![]);
    let mut chain = BackupChain::default();
    let repo = backup_repo();
    let files = PrefsFiles::in_memory();
    host.upload(&mut chain, &repo, &files, &stamp(), 1_700_000_000_000);
    assert!(host.take_toast().is_none(), ":244 settings null return");
    assert!(host.client.transport().methods().is_empty());
}

#[test]
fn android_load_remote_success_lists_and_opens_dialog() {
    let listing = format!(
        "<D:multistatus xmlns:D=\"DAV:\">\
         <D:response><D:href>{DIR}/</D:href><D:propstat><D:prop>\
         <D:resourcetype><D:collection/></D:resourcetype></D:prop>\
         <D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>\
         <D:response><D:href>{DIR}/a.sleepybackup</D:href><D:propstat><D:prop>\
         <D:resourcetype/><D:getlastmodified>Mon, 21 Sep 2026 10:00:00 GMT</D:getlastmodified>\
         <D:getcontentlength>2048</D:getcontentlength></D:prop>\
         <D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response></D:multistatus>"
    );
    let mut host = host_with(vec![
        (207, collection_multistatus(DIR).into_bytes()),
        (207, listing.into_bytes()),
    ]);
    let mut chain = BackupChain::default();
    let mut prefs = JsonFilePrefs::in_memory();
    host.configure(&mut chain, &mut prefs, draft(), "", &PasswordToSave::Clear);
    host.take_toast();
    host.load_remote(&mut chain);
    assert!(host.show_remote, ":270 showRemoteBackups=true");
    let view = host.remote_view(&chain);
    assert!(!view.empty_visible);
    assert_eq!(1, view.rows.len());
    assert_eq!("a.sleepybackup", view.rows[0].file_name);
    assert_eq!(
        "修改时间：Mon, 21 Sep 2026 10:00:00 GMT · 大小：2.0 KB", view.rows[0].detail,
        ":398-405 明细模板 + formatBackupSize"
    );
    assert!(view.rows[0].enabled);
    assert!(!chain.webdav_busy(), ":274 finally");
}

#[test]
fn android_load_remote_failure_toasts_without_opening_dialog() {
    let mut host = host_with(vec![
        (207, collection_multistatus(DIR).into_bytes()),
        (500, Vec::new()),
    ]);
    let mut chain = BackupChain::default();
    let mut prefs = JsonFilePrefs::in_memory();
    host.configure(&mut chain, &mut prefs, draft(), "", &PasswordToSave::Clear);
    host.take_toast();
    host.load_remote(&mut chain);
    assert!(!host.show_remote, "失败不开远端弹窗");
    assert_eq!(
        Some("服务器返回错误（HTTP 500）。".to_owned()),
        host.take_toast()
    );
}

#[test]
fn android_download_remote_closes_dialog_then_stages_import_bytes() {
    let mut host = host_with(vec![
        (207, collection_multistatus(DIR).into_bytes()),
        (200, b"PK\x03\x04remote".to_vec()),
    ]);
    let mut chain = BackupChain::default();
    let mut prefs = JsonFilePrefs::in_memory();
    host.configure(&mut chain, &mut prefs, draft(), "", &PasswordToSave::Clear);
    host.take_toast();
    host.show_remote = true;
    host.download_remote(&mut chain, "a.sleepybackup");
    assert!(!host.show_remote, ":283 下载前关远端弹窗");
    assert!(chain.show_import_dialog(), ":290 showImportDialog=true");
    assert_eq!(
        Some(b"PK\x03\x04remote".as_slice()),
        chain.pending_import_bytes(),
        ":289"
    );
    assert!(!chain.webdav_busy(), ":294 finally");
}

#[test]
fn android_download_remote_failure_toasts_and_keeps_dialog_closed() {
    let mut host = host_with(vec![
        (207, collection_multistatus(DIR).into_bytes()),
        (404, Vec::new()),
    ]);
    let mut chain = BackupChain::default();
    let mut prefs = JsonFilePrefs::in_memory();
    host.configure(&mut chain, &mut prefs, draft(), "", &PasswordToSave::Clear);
    host.take_toast();
    host.show_remote = true;
    host.download_remote(&mut chain, "a.sleepybackup");
    assert!(!host.show_remote);
    assert!(!chain.show_import_dialog(), "失败不进导入弹窗");
    assert_eq!(
        Some("服务器返回错误（HTTP 404）。".to_owned()),
        host.take_toast()
    );
}

#[test]
fn android_card_busy_is_union_of_migration_and_webdav_busy() {
    let mut host = host_with(vec![(207, collection_multistatus(DIR).into_bytes())]);
    let mut chain = BackupChain::default();
    let mut prefs = JsonFilePrefs::in_memory();
    host.configure(&mut chain, &mut prefs, draft(), "", &PasswordToSave::Clear);
    // :403 busy = migrationBusy || webDavBusy。
    let rows = host.card_rows(&chain);
    assert_eq!(3, rows.len(), "标题→上传→恢复");
    chain.set_webdav_busy(true);
    let busy_rows = host.card_rows(&chain);
    assert!(
        matches!(
            busy_rows[1],
            sleepy_app::screens::mine::backup_form::WebDavCardRow::Upload {
                enabled: false,
                working: true
            }
        ),
        ":89-94 busy 换 working 标题且禁点"
    );
}

#[test]
fn android_card_row_action_maps_title_upload_restore_and_skips_reentry() {
    let mut host = host_with(vec![(207, collection_multistatus(DIR).into_bytes())]);
    let mut chain = BackupChain::default();
    let mut prefs = JsonFilePrefs::in_memory();
    host.configure(&mut chain, &mut prefs, draft(), "", &PasswordToSave::Clear);
    let s = host.settings.clone().unwrap();
    assert_eq!(
        Some(WebDavCardAction::Configure),
        webdav_card_row_action(Some(&s), false, 0)
    );
    assert_eq!(
        Some(WebDavCardAction::Upload),
        webdav_card_row_action(Some(&s), false, 1)
    );
    assert_eq!(
        Some(WebDavCardAction::Restore),
        webdav_card_row_action(Some(&s), false, 2)
    );
    assert_eq!(None, webdav_card_row_action(Some(&s), false, 3));
    // reentry 行插在标题后, 不可点; 上传/恢复索引后移。
    let mut reentry = s.clone();
    reentry.password_needs_reentry = true;
    assert_eq!(
        Some(WebDavCardAction::Configure),
        webdav_card_row_action(Some(&reentry), false, 0)
    );
    assert_eq!(
        None,
        webdav_card_row_action(Some(&reentry), false, 1),
        "reentry 提示行无回调"
    );
    assert_eq!(
        Some(WebDavCardAction::Upload),
        webdav_card_row_action(Some(&reentry), false, 2)
    );
    assert_eq!(
        None,
        webdav_card_row_action(None, false, 1),
        "未配置只有标题行"
    );
}
