//! host-runtime 义务 11 (数据管线之备份恢复链): BackupScreen 宿主装配。
//! 冻结基线 b356e2349 BackupScreen.kt:
//! - :79-81 migrationPrefsStore = PrefsStore { name -> getSharedPreferences(name) }:
//!   每个 SharedPreferences 文件 = 一个信封文档(core-2 JsonFilePrefs 同构)。
//!   桌面 PrefsFiles: 文件名 → JsonFilePrefs, 按需建文档; 主文件由宿主注入
//!   与 AppPrefs 共真相源(main.rs 同一 path), 其余文件按目录约定落盘。
//! - :116-121 exportCompleteBackup: {DATABASE, PREFERENCES, WIDGETS}。
//! - :122-150 runMigrationImport: pending null → return; webDavBusy → return
//!   (缺陷保留: 只查 webDavBusy, screens-4 import_run_gate 已锁);
//!   busy=true → import → done toast + refreshWidgets; catch → fail toast;
//!   finally busy=false + pending=null。桌面同步折算(单线程宿主)。
//! - :186-195 importLauncher: 读失败 → fail toast; 成功 → pending + 弹窗。
//! - :198-215 onMigrationExportClick(双 busy 闸, 收集失败 fail+busy=false)
//!   + exportLauncher(uri null 静默 busy=false / 写成功 ok / 写失败 fail)。
//! - :465-475 弹窗 dismiss/Cancel: 关弹窗 + 清 pending; Merge/Overwrite:
//!   关弹窗 → runMigrationImport。
//!   executor import/export、codec 文件清单、SqliteDaos 均消费 core 单点。

use std::collections::HashSet;
use std::path::PathBuf;

use indexmap::IndexMap;
use sleepy_core::migration::database::SqliteDaos;
use sleepy_core::migration::executor::{self, ImportMode, MigrationPrefsStore};
use sleepy_core::migration::{MigrationFailureReason, MigrationModule};
use sleepy_core::prefs::codec::PrefValue;
use sleepy_core::prefs::store::{JsonFilePrefs, PrefsStore};

use crate::host::repo::Repo;
use crate::render::strings::resolve_string;

/// 文件名 → prefs 信封文档 (getSharedPreferences(name) 对位)。
/// 主文件 sleepy_prefs 与宿主 AppPrefs 同一 path 注入, 保证共真相源;
/// in_memory 实例供契约测试。落盘 persist_all 对位 SharedPreferences apply。
pub struct PrefsFiles {
    docs: IndexMap<String, JsonFilePrefs>,
    dir: Option<PathBuf>,
    main_path: Option<PathBuf>,
}

impl PrefsFiles {
    pub fn in_memory() -> Self {
        Self {
            docs: IndexMap::new(),
            dir: None,
            main_path: None,
        }
    }

    /// 宿主构造: dir = prefs 目录; main_path = 主文件真实路径(与 AppPrefs 同 path)。
    pub fn open(dir: PathBuf, main_path: PathBuf) -> Self {
        Self {
            docs: IndexMap::new(),
            dir: Some(dir),
            main_path: Some(main_path),
        }
    }

    fn path_for(&self, file_name: &str) -> Option<PathBuf> {
        if file_name == "sleepy_prefs" {
            if let Some(p) = &self.main_path {
                return Some(p.clone());
            }
        }
        self.dir
            .as_ref()
            .map(|d| d.join(format!("{file_name}.json")))
    }

    fn ensure(&mut self, file_name: &str) -> &mut JsonFilePrefs {
        if !self.docs.contains_key(file_name) {
            let doc = match self.path_for(file_name) {
                Some(p) => JsonFilePrefs::open(p).unwrap_or_else(|_| JsonFilePrefs::in_memory()),
                None => JsonFilePrefs::in_memory(),
            };
            self.docs.insert(file_name.to_owned(), doc);
        }
        self.docs.get_mut(file_name).expect("doc just ensured")
    }

    /// 宿主 AppPrefs 内存态可能被外部更新: 主文件文档重读盘对齐。
    pub fn reload_main(&mut self) {
        self.docs.shift_remove("sleepy_prefs");
    }

    /// 丢弃文件文档快照，下次访问时重读磁盘；纯内存实例保留数据。
    pub fn discard_cached(&mut self) {
        if self.dir.is_some() {
            self.docs.clear();
        }
    }

    /// 全量落盘 (SharedPreferences apply 对位)。
    pub fn persist_all(&self) -> std::io::Result<()> {
        for doc in self.docs.values() {
            doc.persist()?;
        }
        Ok(())
    }
}

impl MigrationPrefsStore for PrefsFiles {
    fn entries(&self, file_name: &str) -> IndexMap<String, PrefValue> {
        match self.docs.get(file_name) {
            Some(doc) => doc.all(),
            None => match self.path_for(file_name) {
                // 未触碰过的文件按需读盘一次(getSharedPreferences 惰性打开)。
                Some(p) => JsonFilePrefs::open(p)
                    .map(|doc| doc.all())
                    .unwrap_or_default(),
                None => IndexMap::new(),
            },
        }
    }

    fn entries_mut(&mut self, file_name: &str) -> &mut IndexMap<String, PrefValue> {
        self.ensure(file_name).entries_mut()
    }
}

pub struct ImportOutcome {
    pub message: String,
    pub succeeded: bool,
    pub failure: Option<MigrationFailureReason>,
}

/// BackupScreen 迁移状态机 (migrationBusy/pendingImportBytes/pendingExportBytes/
/// showImportDialog/webDavBusy + toast 队列 + refreshWidgets 计数)。
#[derive(Default)]
pub struct BackupChain {
    migration_busy: bool,
    webdav_busy: bool,
    pending_import_bytes: Option<Vec<u8>>,
    pending_export_bytes: Option<Vec<u8>>,
    show_import_dialog: bool,
    toasts: Vec<String>,
    refresh_widgets_requests: usize,
}

impl BackupChain {
    pub fn migration_busy(&self) -> bool {
        self.migration_busy
    }

    pub fn set_webdav_busy(&mut self, busy: bool) {
        self.webdav_busy = busy;
    }

    pub fn webdav_busy(&self) -> bool {
        self.webdav_busy
    }

    pub fn pending_import_bytes(&self) -> Option<&[u8]> {
        self.pending_import_bytes.as_deref()
    }

    pub fn show_import_dialog(&self) -> bool {
        self.show_import_dialog
    }

    pub fn refresh_widgets_requests(&self) -> usize {
        self.refresh_widgets_requests
    }

    /// Toast 一次性取走(宿主逐条上屏)。
    pub fn take_toast(&mut self) -> Option<String> {
        if self.toasts.is_empty() {
            None
        } else {
            Some(self.toasts.remove(0))
        }
    }

    /// importLauncher(:186-195) 读到字节: pending + 弹窗。
    pub fn stage_import_bytes(&mut self, bytes: Vec<u8>) {
        self.pending_import_bytes = Some(bytes);
        self.show_import_dialog = true;
    }

    /// importLauncher(:190-191) 读失败分支。
    pub fn import_read_failed(&mut self) {
        self.toasts
            .push(resolve_string("settings_migration_import_fail"));
    }

    /// 弹窗 dismiss/Cancel(:467/:475): 关弹窗 + 清 pending。
    pub fn dismiss_import_dialog(&mut self) {
        self.show_import_dialog = false;
        self.pending_import_bytes = None;
    }

    /// 弹窗 Merge/Overwrite(:481-499): 关弹窗 → runMigrationImport。
    pub fn confirm_import<F: Fn() -> i64 + Clone, S: PrefsStore>(
        &mut self,
        mode: ImportMode,
        repo: &mut Repo<S, F>,
        prefs: &mut PrefsFiles,
    ) -> Option<ImportOutcome> {
        self.show_import_dialog = false;
        self.run_import(mode, repo, prefs)
    }

    /// runMigrationImport(:122-150)。返回导入结果，toast 文案仍存入队列。
    pub fn run_import<F: Fn() -> i64 + Clone, S: PrefsStore>(
        &mut self,
        mode: ImportMode,
        repo: &mut Repo<S, F>,
        prefs: &mut PrefsFiles,
    ) -> Option<ImportOutcome> {
        let bytes = self.pending_import_bytes.clone()?;
        if self.webdav_busy {
            return None;
        }
        self.migration_busy = true;
        let outcome = {
            let conn = repo.connection();
            let imported = match conn.unchecked_transaction() {
                Ok(tx) => {
                    // 同一事务四实例(core SqliteDaos 注释: 分别以 &mut dyn 借用四次)。
                    let mut course_dao = SqliteDaos::new(&tx);
                    let mut table_dao = SqliteDaos::new(&tx);
                    let mut period_dao = SqliteDaos::new(&tx);
                    let mut draft_dao = SqliteDaos::new(&tx);
                    match executor::import(
                        &bytes,
                        mode,
                        &mut *prefs,
                        &mut course_dao,
                        &mut table_dao,
                        &mut period_dao,
                        &mut draft_dao,
                    ) {
                        Ok(report) => match tx.commit() {
                            Ok(()) => Ok(report),
                            Err(_) => {
                                prefs.discard_cached();
                                Err(MigrationFailureReason::Damaged)
                            }
                        },
                        Err(error) => Err(error.reason()),
                    }
                }
                Err(_) => Err(MigrationFailureReason::Damaged),
            };
            match imported {
                Ok(report) => {
                    let msg = resolve_string("settings_migration_import_done")
                        .replacen("%1$d", &report.counts.time_tables.to_string(), 1)
                        .replacen("%2$d", &report.counts.courses.to_string(), 1);
                    self.refresh_widgets_requests += 1;
                    ImportOutcome {
                        message: msg,
                        succeeded: true,
                        failure: None,
                    }
                }
                Err(reason) => ImportOutcome {
                    message: resolve_string("settings_migration_import_fail"),
                    succeeded: false,
                    failure: Some(reason),
                },
            }
        };
        self.migration_busy = false;
        self.pending_import_bytes = None;
        self.toasts.push(outcome.message.clone());
        Some(outcome)
    }

    /// exportCompleteBackup(:116-121): DATABASE+PREFERENCES+WIDGETS 三模块。
    pub fn export_complete_backup<F: Fn() -> i64 + Clone, S: PrefsStore>(
        repo: &Repo<S, F>,
        prefs: &PrefsFiles,
        created_at: i64,
    ) -> Result<Vec<u8>, sleepy_core::migration::MigrationPackageException> {
        let selected: HashSet<MigrationModule> = [
            MigrationModule::Database,
            MigrationModule::Preferences,
            MigrationModule::Widgets,
        ]
        .into_iter()
        .collect();
        let conn = repo.connection();
        let daos = SqliteDaos::new(conn);
        executor::export(&selected, prefs, &daos, &daos, &daos, &daos, created_at).map(|r| r.bytes)
    }

    /// onMigrationExportClick(:198-215): 双 busy 闸; 收集成功 pendingExport +
    /// busy 保持到 launcher 回调; 收集失败 fail toast + busy=false。
    /// 文件对话框平台面归宿主/CI, 字节产物在此返回。
    pub fn on_export_click<F: Fn() -> i64 + Clone, S: PrefsStore>(
        &mut self,
        repo: &Repo<S, F>,
        prefs: &PrefsFiles,
        now_millis: i64,
    ) -> Option<Vec<u8>> {
        if self.migration_busy || self.webdav_busy {
            return None;
        }
        self.migration_busy = true;
        match Self::export_complete_backup(repo, prefs, now_millis) {
            Ok(bytes) => {
                self.pending_export_bytes = Some(bytes.clone());
                Some(bytes)
            }
            Err(_) => {
                self.toasts
                    .push(resolve_string("settings_migration_export_fail"));
                self.migration_busy = false;
                None
            }
        }
    }

    /// exportLauncher(:153-176) 回调。chose_uri=false 对位 uri==null 静默;
    /// write_ok 对位 openOutputStream 写成败。finally busy=false 三分支一致。
    pub fn export_launcher_result(&mut self, chose_uri: bool, write_ok: bool) {
        let bytes = self.pending_export_bytes.take();
        if !chose_uri || bytes.is_none() {
            self.migration_busy = false;
            return;
        }
        self.migration_busy = true;
        let toast = if write_ok {
            resolve_string("settings_migration_export_ok")
        } else {
            resolve_string("settings_migration_export_fail")
        };
        self.toasts.push(toast);
        self.migration_busy = false;
    }
}
