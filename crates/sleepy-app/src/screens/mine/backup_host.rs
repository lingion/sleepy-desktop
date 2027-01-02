//! host-runtime 义务 8: WebDavError 公共错误面宿主消费。
//! 基线 BackupScreen.kt:95-113 showWebDavError(error: Throwable):
//! is WebDavFailure → kind 八条文案(HTTP_STATUS 取 statusCode ?: 0),
//! else → webdav_error_generic(values-zh-rCN strings.xml:459 逐字)。
//! core 公共面 sleepy_core::backup::webdav::WebDavError{Failure, Io}:
//! Failure 经 failure() 取分类 + 状态码; Io = readLimited(:269-283) 响应体
//! IOException 原样外抛路径, 基线 catch(Exception) 落入 else → generic。
//! 文案单点仍走 backup_form::webdav_error_message(screens-4 已锁),
//! 本层只做 core 错误面 → 已锁文案面的桥接, 禁复制文案表。

use sleepy_core::backup::webdav::{WebDavError, WebDavFailureKind as CoreKind};

use super::backup_form::{webdav_error_message, WebDavFailureKind};

use std::io;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};

use crate::desktop::file_picker::{
    open_backup_with_picker, save_file_with_picker, BackupFilePicker, FileSelection, RfdFilePicker,
    SaveFileRequest,
};

/// Native file work is independent of WebDAV and never owns a database handle.
/// P00 can pump this same context state on every frame, including after Back.
pub struct LocalBackupFiles {
    picker: Arc<dyn BackupFilePicker>,
    pending: Option<(BackupFileKind, mpsc::Receiver<BackupFileCompletion>)>,
}

#[derive(Clone, Copy)]
enum BackupFileKind {
    Export,
    Restore,
}

#[derive(Debug)]
pub enum BackupFileCompletion {
    Export(io::Result<FileSelection<PathBuf>>),
    Restore(io::Result<FileSelection<Vec<u8>>>),
}

impl Default for LocalBackupFiles {
    fn default() -> Self {
        Self::new(Arc::new(RfdFilePicker))
    }
}

impl LocalBackupFiles {
    pub fn new(picker: Arc<dyn BackupFilePicker>) -> Self {
        Self {
            picker,
            pending: None,
        }
    }

    pub fn in_context(ctx: &egui::Context) -> Arc<Mutex<Self>> {
        ctx.data_mut(|data| {
            data.get_temp_mut_or_default::<Arc<Mutex<Self>>>(egui::Id::unique("local_backup_files"))
                .clone()
        })
    }

    pub fn is_busy(&self) -> bool {
        self.pending.is_some()
    }

    /// The supplied bytes are the one export already collected by BackupChain.
    pub fn start_export(
        &mut self,
        ctx: &egui::Context,
        request: SaveFileRequest,
        bytes: Vec<u8>,
    ) -> bool {
        self.start(ctx, BackupFileKind::Export, move |picker| {
            BackupFileCompletion::Export(save_file_with_picker(picker, &request, &bytes))
        })
    }

    pub fn start_restore(&mut self, ctx: &egui::Context, locale: String) -> bool {
        self.start(ctx, BackupFileKind::Restore, move |picker| {
            BackupFileCompletion::Restore(open_backup_with_picker(picker, &locale))
        })
    }

    fn start(
        &mut self,
        ctx: &egui::Context,
        kind: BackupFileKind,
        work: impl FnOnce(&dyn BackupFilePicker) -> BackupFileCompletion + Send + 'static,
    ) -> bool {
        if self.is_busy() {
            return false;
        }
        let (tx, rx) = mpsc::channel();
        let picker = self.picker.clone();
        let ctx = ctx.clone();
        self.pending = Some((kind, rx));
        // Dropping tx after a spawn failure is observed as Disconnected below.
        let _ = std::thread::Builder::new()
            .name("sleepy-backup-file".into())
            .spawn(move || {
                let completion = work(picker.as_ref());
                let _ = tx.send(completion);
                ctx.request_repaint();
            });
        true
    }

    /// None means still working (or idle), not cancellation. Completion is taken once.
    pub fn poll(&mut self) -> Option<BackupFileCompletion> {
        let (kind, receiver) = self.pending.as_ref()?;
        let kind = *kind;
        match receiver.try_recv() {
            Ok(completion) => {
                self.pending = None;
                Some(completion)
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.pending = None;
                let error = io::Error::other("backup file worker disconnected");
                Some(match kind {
                    BackupFileKind::Export => BackupFileCompletion::Export(Err(error)),
                    BackupFileKind::Restore => BackupFileCompletion::Restore(Err(error)),
                })
            }
        }
    }

    /// Only the UI thread applies state transitions or produces resource-key toasts.
    pub fn apply_completion(chain: &mut BackupChain, completion: BackupFileCompletion) {
        match completion {
            BackupFileCompletion::Export(Ok(FileSelection::Cancelled)) => {
                chain.export_launcher_result(false, false);
            }
            BackupFileCompletion::Export(Ok(FileSelection::Selected(_))) => {
                chain.export_launcher_result(true, true);
            }
            BackupFileCompletion::Export(Err(_)) => {
                chain.export_launcher_result(true, false);
            }
            BackupFileCompletion::Restore(Ok(FileSelection::Selected(bytes))) => {
                chain.stage_import_bytes(bytes);
            }
            BackupFileCompletion::Restore(Ok(FileSelection::Cancelled)) => {}
            BackupFileCompletion::Restore(Err(_)) => chain.import_read_failed(),
        }
    }
}

/// core kind → screens-4 已锁 UI 镜像(变体一一对应)。
fn app_kind(kind: CoreKind) -> WebDavFailureKind {
    match kind {
        CoreKind::InvalidConfiguration => WebDavFailureKind::InvalidConfiguration,
        CoreKind::HttpsRequired => WebDavFailureKind::HttpsRequired,
        CoreKind::Authentication => WebDavFailureKind::Authentication,
        CoreKind::Forbidden => WebDavFailureKind::Forbidden,
        CoreKind::HttpStatus => WebDavFailureKind::HttpStatus,
        CoreKind::FileTooLarge => WebDavFailureKind::FileTooLarge,
        CoreKind::InvalidResponse => WebDavFailureKind::InvalidResponse,
        CoreKind::Network => WebDavFailureKind::Network,
    }
}

/// Toast 文案决策(:95-113)。Failure → kind 映射; Io → generic。
/// HTTP_STATUS 状态码 u16 → i32(基线 Int 槽), None 走 ?: 0。
pub fn webdav_error_toast(error: &WebDavError) -> String {
    match error.failure() {
        Some(failure) => {
            webdav_error_message(app_kind(failure.kind), failure.status_code.map(i32::from))
        }
        None => crate::render::strings::resolve_string("webdav_error_generic"),
    }
}

// ── app-closeout 义务 1: WebDAV 对话框宿主状态机 ──
// BackupScreen.kt :86-93 六个 remember(webDavSettings/showWebDavSettings/
// showWebDavUploadConfirm/webDavDialogError/remoteBackups/showRemoteBackups)
// + :211-241 configureWebDav + :243-259 uploadToWebDav + :261-277
// loadRemoteBackups + :279-297 downloadRemoteBackup + :400-407 卡回调
// + :412-463 三弹窗装配 + :436-452 onForget。
// 桌面折算: migrationScope.launch 同步执行(backup_chain 先例);
// webDavBusy 真源在 BackupChain(义务 11 已接), 本层经参数读写。

use sleepy_core::backup::credentials::WebDavCredentialStore;
use sleepy_core::backup::webdav::{WebDavClient, WebDavConfig, WebDavTransport};
use sleepy_core::prefs::store::PrefsStore;

use super::backup_form::{
    password_hint_key, remote_dialog_view, settings_dialog_controls, upload_confirm_target,
    webdav_card_rows, webdav_operation_gate, PasswordToSave, RemoteBackup, RemoteDialogView,
    SavedWebDavSettings, SettingsDialogControls, StampParts, WebDavCardRow, WebDavConfigDraft,
    WebDavSettingsDialogState,
};
use crate::host::backup_chain::BackupChain;
use crate::render::strings::resolve_string;

/// core SavedWebDavSettings → screens-4 已锁 UI 镜像。
fn ui_settings(s: &sleepy_core::backup::credentials::SavedWebDavSettings) -> SavedWebDavSettings {
    SavedWebDavSettings {
        server_url: s.config.server_url.clone(),
        directory: s.config.directory.clone(),
        username: s.config.username.clone(),
        password: s.password.clone(),
        has_stored_password: s.has_stored_password,
        password_needs_reentry: s.password_needs_reentry,
    }
}

/// UI 镜像 → core SavedWebDavSettings(config 三字段 + 密码/判定)。
fn core_settings(s: &SavedWebDavSettings) -> sleepy_core::backup::credentials::SavedWebDavSettings {
    sleepy_core::backup::credentials::SavedWebDavSettings {
        config: WebDavConfig {
            server_url: s.server_url.clone(),
            directory: s.directory.clone(),
            username: s.username.clone(),
        },
        password: s.password.clone(),
        has_stored_password: s.has_stored_password,
        password_needs_reentry: s.password_needs_reentry,
    }
}

/// 卡行点击动作(WebDavBackupCard 三回调, BackupScreen.kt:404-406)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebDavCardAction {
    Configure,
    Upload,
    Restore,
}

/// 行索引 → 卡回调(webdav_card_rows 序: 标题[→reentry]→上传→恢复)。
pub fn webdav_card_row_action(
    settings: Option<&SavedWebDavSettings>,
    busy: bool,
    index: usize,
) -> Option<WebDavCardAction> {
    match webdav_card_rows(settings, busy).get(index)? {
        WebDavCardRow::Title { .. } => Some(WebDavCardAction::Configure),
        WebDavCardRow::ReentryNotice => None,
        WebDavCardRow::Upload { .. } => Some(WebDavCardAction::Upload),
        WebDavCardRow::Restore { .. } => Some(WebDavCardAction::Restore),
    }
}

/// WebDAV 宿主状态机(客户端/凭据库泛型注入, 测试零外呼)。
pub struct WebDavHost<T: WebDavTransport, C: WebDavCredentialStore> {
    pub client: WebDavClient<T>,
    pub credentials: C,
    /// webDavSettings remember(:87), 初值 = CredentialStore.load(:87)。
    pub settings: Option<SavedWebDavSettings>,
    /// showWebDavSettings(:88)。
    pub show_settings: bool,
    /// 设置对话框五个 remember + showForgetConfirmation(:200-205)。
    pub dialog: WebDavSettingsDialogState,
    /// webDavDialogError(:91)。
    pub dialog_error: Option<String>,
    /// showWebDavUploadConfirm(:90)。
    pub show_upload_confirm: bool,
    /// remoteBackups(:92)。
    pub remote_backups: Vec<RemoteBackup>,
    /// showRemoteBackups(:93)。
    pub show_remote: bool,
    /// Toast 队列(与 BackupChain 同型, 宿主逐条上屏)。
    toasts: Vec<String>,
}

impl<T: WebDavTransport, C: WebDavCredentialStore> WebDavHost<T, C> {
    /// :86-87 webDavClient remember + webDavSettings = load(context)。
    /// load Err 折算 None(桌面新增面: keyring 后端整体不可用; 基线
    /// Keystore load 内部消化失败置 reentry, 该分支在 core load Ok 路径)。
    pub fn new(client: WebDavClient<T>, credentials: C, prefs: &mut dyn PrefsStore) -> Self {
        let settings = credentials
            .load(prefs)
            .ok()
            .flatten()
            .map(|s| ui_settings(&s));
        let dialog = WebDavSettingsDialogState::open(settings.as_ref());
        Self {
            client,
            credentials,
            settings,
            show_settings: false,
            dialog,
            dialog_error: None,
            show_upload_confirm: false,
            remote_backups: Vec::new(),
            show_remote: false,
            toasts: Vec::new(),
        }
    }

    pub fn take_toast(&mut self) -> Option<String> {
        if self.toasts.is_empty() {
            None
        } else {
            Some(self.toasts.remove(0))
        }
    }

    /// 卡行模型(:400-407): busy = migrationBusy || webDavBusy(:403)。
    pub fn card_rows(&self, chain: &BackupChain) -> Vec<WebDavCardRow> {
        webdav_card_rows(
            self.settings.as_ref(),
            chain.migration_busy() || chain.webdav_busy(),
        )
    }

    /// onConfigure(:404): webDavDialogError=null; showWebDavSettings=true。
    /// 对话框 remember 初值按打开时 initial 重播种(:200-202 remember(initial) key)。
    pub fn open_settings_dialog(&mut self) {
        self.dialog_error = None;
        self.dialog = WebDavSettingsDialogState::open(self.settings.as_ref());
        self.show_settings = true;
    }

    /// onUpload(:405): showWebDavUploadConfirm=true(闸门在卡行 enabled)。
    pub fn open_upload_confirm(&mut self) {
        self.show_upload_confirm = true;
    }

    /// 设置对话框控制面(:209/:310-314/:333/:345), busy=webDavBusy(:432)。
    pub fn dialog_controls(&self, chain: &BackupChain) -> SettingsDialogControls {
        settings_dialog_controls(self.settings.is_some(), chain.webdav_busy())
    }

    /// 密码提示语键(:254)。
    pub fn password_hint(&self) -> &'static str {
        password_hint_key(self.settings.as_ref())
    }

    /// 密码提示语文案(:251-257 supportingText), 键经文案单点解析。
    pub fn password_hint_text(&self) -> String {
        resolve_string(self.password_hint())
    }

    /// dismiss(:434): showWebDavSettings=false; busy 闸在绘制层(:209/:345)。
    pub fn dismiss_settings_dialog(&mut self) {
        self.show_settings = false;
    }

    /// configureWebDav(:211-241)。双 busy 闸(:212) → webDavBusy=true +
    /// dialogError=null(:213-214) → testConnection+save(:217-219) →
    /// 成功 webDavSettings=saved(:220) + 关弹窗(:221) + config_saved toast(:222);
    /// 失败 dialogError=映射文案(:224-236, 弹窗保持); finally webDavBusy=false(:238)。
    /// 同步折算: busy 窗在单线程宿主内不可观测(backup_chain 先例)。
    pub fn configure(
        &mut self,
        chain: &mut BackupChain,
        prefs: &mut dyn PrefsStore,
        config: WebDavConfigDraft,
        password_for_test: &str,
        password_to_save: &PasswordToSave,
    ) {
        if chain.migration_busy() || chain.webdav_busy() {
            return;
        }
        chain.set_webdav_busy(true);
        self.dialog_error = None;
        let core_config = WebDavConfig {
            server_url: config.server_url,
            directory: config.directory,
            username: config.username,
        };
        let to_save: Option<&str> = match password_to_save {
            PasswordToSave::Typed(p) => Some(p.as_str()),
            PasswordToSave::Keep => None,
            PasswordToSave::Clear => Some(""),
        };
        let result = self
            .client
            .test_connection(&core_config, password_for_test)
            .map_err(|e| webdav_error_toast(&e))
            .and_then(|()| {
                self.credentials
                    .save(prefs, &core_config, to_save)
                    .map(|saved| ui_settings(&saved))
                    .map_err(|_| resolve_string("webdav_error_generic"))
            });
        match result {
            Ok(saved) => {
                self.settings = Some(saved);
                self.show_settings = false;
                self.toasts.push(resolve_string("webdav_config_saved"));
            }
            Err(message) => self.dialog_error = Some(message),
        }
        chain.set_webdav_busy(false);
    }

    /// confirm 按钮消费: 对话框 payload 单点 → configure。
    pub fn confirm_settings_dialog(&mut self, chain: &mut BackupChain, prefs: &mut dyn PrefsStore) {
        let (config, for_test, to_save) = self.dialog.confirm_payload(self.settings.as_ref());
        self.configure(chain, prefs, config, &for_test, &to_save);
    }

    /// onForget(:436-452): 双 busy 闸 → webDavBusy=true → clear →
    /// settings=null + 关弹窗 + config_forgotten toast; 失败 showWebDavError;
    /// finally webDavBusy=false。
    pub fn forget(&mut self, chain: &mut BackupChain, prefs: &mut dyn PrefsStore) {
        if chain.migration_busy() || chain.webdav_busy() {
            return;
        }
        chain.set_webdav_busy(true);
        match self.credentials.clear(prefs) {
            Ok(()) => {
                self.settings = None;
                self.show_settings = false;
                self.toasts.push(resolve_string("webdav_config_forgotten"));
            }
            Err(_) => self.toasts.push(resolve_string("webdav_error_generic")),
        }
        chain.set_webdav_busy(false);
    }

    /// 上传确认弹窗文案(:415-417 settings.config 两字段; :424-426
    /// settings==null → showWebDavUploadConfirm=false 渲染期兜底)。
    /// 返回 None = 弹窗不渲染且确认标志已被兜底清掉。
    pub fn upload_confirm_target(&mut self) -> Option<String> {
        match &self.settings {
            Some(s) => Some(upload_confirm_target(&s.server_url, &s.directory)),
            None => {
                self.show_upload_confirm = false;
                None
            }
        }
    }

    /// 确认上传(:419-422): 先关确认弹窗再 uploadToWebDav。
    pub fn confirm_upload<F: Fn() -> i64 + Clone, S: PrefsStore>(
        &mut self,
        chain: &mut BackupChain,
        repo: &crate::host::repo::Repo<S, F>,
        prefs_files: &crate::host::backup_chain::PrefsFiles,
        stamp: &StampParts,
        now_millis: i64,
    ) {
        self.show_upload_confirm = false;
        self.upload(chain, repo, prefs_files, stamp, now_millis);
    }

    /// uploadToWebDav(:243-259): settings null → return; 双 busy 闸;
    /// exportCompleteBackup → 文件名 yyyyMMdd-HHmmss-SSS(:250) → upload →
    /// upload_done toast(带文件名); 失败 showWebDavError; finally busy=false。
    pub fn upload<F: Fn() -> i64 + Clone, S: PrefsStore>(
        &mut self,
        chain: &mut BackupChain,
        repo: &crate::host::repo::Repo<S, F>,
        prefs_files: &crate::host::backup_chain::PrefsFiles,
        stamp: &StampParts,
        now_millis: i64,
    ) {
        let Some(settings) = self.settings.clone() else {
            return;
        };
        if !webdav_operation_gate(true, chain.migration_busy(), chain.webdav_busy()) {
            return;
        }
        chain.set_webdav_busy(true);
        let core = core_settings(&settings);
        let result = BackupChain::export_complete_backup(repo, prefs_files, now_millis)
            .map_err(|_| resolve_string("webdav_error_generic"))
            .and_then(|bytes| {
                let file_name = super::backup_form::upload_filename(stamp);
                self.client
                    .upload(&core.config, &core.password, &file_name, &bytes)
                    .map(|()| file_name)
                    .map_err(|e| webdav_error_toast(&e))
            });
        match result {
            Ok(file_name) => self
                .toasts
                .push(resolve_string("webdav_upload_done").replacen("%1$s", &file_name, 1)),
            Err(message) => self.toasts.push(message),
        }
        chain.set_webdav_busy(false);
    }

    /// loadRemoteBackups(:261-277): settings null → return; 双 busy 闸;
    /// listBackups → remoteBackups + showRemoteBackups=true; 失败 toast;
    /// finally busy=false。
    pub fn load_remote(&mut self, chain: &mut BackupChain) {
        let Some(settings) = self.settings.clone() else {
            return;
        };
        if !webdav_operation_gate(true, chain.migration_busy(), chain.webdav_busy()) {
            return;
        }
        chain.set_webdav_busy(true);
        let core = core_settings(&settings);
        match self.client.list_backups(&core.config, &core.password) {
            Ok(backups) => {
                self.remote_backups = backups
                    .into_iter()
                    .map(|b| RemoteBackup {
                        file_name: b.file_name,
                        size_bytes: b.size_bytes.max(0) as u64,
                        last_modified: b.last_modified,
                    })
                    .collect();
                self.show_remote = true;
            }
            Err(e) => self.toasts.push(webdav_error_toast(&e)),
        }
        chain.set_webdav_busy(false);
    }

    /// 远端弹窗视图(:379-410), busy=webDavBusy(:459)。
    pub fn remote_view(&self, chain: &BackupChain) -> RemoteDialogView {
        remote_dialog_view(&self.remote_backups, chain.webdav_busy())
    }

    /// dismiss 远端弹窗(:460), busy 闸在绘制层(:376/:414)。
    pub fn dismiss_remote(&mut self) {
        self.show_remote = false;
    }

    /// downloadRemoteBackup(:279-297): settings null → return; 双 busy 闸;
    /// webDavBusy=true 后立即 showRemoteBackups=false(:283); download →
    /// pendingImportBytes + showImportDialog=true(经 BackupChain stage);
    /// 失败 toast; finally busy=false。
    pub fn download_remote(&mut self, chain: &mut BackupChain, file_name: &str) {
        let Some(settings) = self.settings.clone() else {
            return;
        };
        if !webdav_operation_gate(true, chain.migration_busy(), chain.webdav_busy()) {
            return;
        }
        chain.set_webdav_busy(true);
        self.show_remote = false;
        let core = core_settings(&settings);
        match self
            .client
            .download(&core.config, &core.password, file_name)
        {
            Ok(bytes) => chain.stage_import_bytes(bytes),
            Err(e) => self.toasts.push(webdav_error_toast(&e)),
        }
        chain.set_webdav_busy(false);
    }
}
