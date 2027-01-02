//! MigrationExecutor.kt 直译 (基线 b356e2349)。
//! 全量迁移编排层: 把协议层 (ZIP) 与各模块 codec (prefs/database) 接起来。
//!
//! 约束:
//! - 导出选中 DATABASE 自动带上 PERSISTED_STATE 依赖闭包;
//! - 导入先完整读包校验, 坏包在写任何本机数据前被拒绝;
//! - 包内缺失的文件/模块不动本机 (设备自有设置优先于默认);
//! - CREDENTIALS 枚举保留但当前两端均无内容, 暂不进包。
//!
//! prefs codec 消费 core-2 公共 API (prefs::codec), 语义单点不复制。
//! 文件清单消费 core-2 prefs::codec::{PREFERENCES, WIDGETS, PERSISTED_STATE}。
//! 模块 decode 失败原样冒泡 (安卓 MigrationExecutor.import 不包 decode 异常)。

use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;

use crate::prefs::codec::{self, PrefValue, PrefsFileSnapshot, PrefsSnapshot};

use super::database::{self, CourseDao, ImportDraftDao, PeriodTableDao, TimeTableDao};
use super::{
    package, Manifest, MigrationFailureReason, MigrationModule, MigrationModuleDeps,
    MigrationPackageException,
};

/// prefs 文件访问抽象 (文件名 → 信封键值), 便于测试注入。
/// 桌面映射: 每个 SharedPreferences 文件 = 一个信封文档 (core-2 JsonFilePrefs 同构)。
pub trait MigrationPrefsStore {
    fn entries(&self, file_name: &str) -> IndexMap<String, PrefValue>;
    fn entries_mut(&mut self, file_name: &str) -> &mut IndexMap<String, PrefValue>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportMode {
    Overwrite,
    Merge,
}

#[derive(Debug)]
pub struct ExportResult {
    pub bytes: Vec<u8>,
    /// 实际进包模块, 枚举 ordinal 序。
    pub modules: Vec<MigrationModule>,
    pub manifest: Manifest,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImportCounts {
    pub period_tables: usize,
    pub time_tables: usize,
    pub courses: usize,
    pub import_drafts: usize,
    pub pref_files: usize,
    pub pref_keys: usize,
}

#[derive(Debug)]
pub struct ImportReport {
    pub mode: ImportMode,
    pub applied_modules: Vec<MigrationModule>,
    pub unknown_modules: Vec<String>,
    pub counts: ImportCounts,
}

/// 导入失败: 容器层错误沿用 MigrationPackageException, 模块解码失败原样冒泡
/// (安卓 MigrationExecutor.import 不包装 database/prefs codec 的 decode 异常)。
#[derive(Debug)]
pub enum MigrationImportError {
    Package(MigrationPackageException),
    Decode(serde_json::Error),
}

impl std::fmt::Display for MigrationImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MigrationImportError::Package(error) => error.fmt(f),
            MigrationImportError::Decode(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for MigrationImportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            MigrationImportError::Package(error) => Some(error),
            MigrationImportError::Decode(error) => Some(error),
        }
    }
}

impl From<MigrationPackageException> for MigrationImportError {
    fn from(error: MigrationPackageException) -> Self {
        MigrationImportError::Package(error)
    }
}

impl From<serde_json::Error> for MigrationImportError {
    fn from(error: serde_json::Error) -> Self {
        MigrationImportError::Decode(error)
    }
}

impl MigrationImportError {
    /// 失败文案: 容器层取 MigrationPackageException 原文, 解码层取 serde 原文。
    pub fn message(&self) -> String {
        match self {
            MigrationImportError::Package(error) => error.message().to_string(),
            MigrationImportError::Decode(error) => error.to_string(),
        }
    }

    /// 失败分类: 容器层取 MigrationPackageException 的分类, 解码层一律按损坏处理。
    pub fn reason(&self) -> MigrationFailureReason {
        match self {
            MigrationImportError::Package(error) => error.reason(),
            MigrationImportError::Decode(_) => MigrationFailureReason::Damaged,
        }
    }
}

/// 模块文件清单 (MigrationPrefsFileMap.filesOf), 消费 core-2 常量。
fn files_of(module: MigrationModule) -> &'static [&'static str] {
    match module {
        MigrationModule::Preferences => &codec::PREFERENCES,
        MigrationModule::Widgets => &codec::WIDGETS,
        MigrationModule::PersistedState => &codec::PERSISTED_STATE,
        _ => &[],
    }
}

/// 导出。created_at 由调用方注入 (AppClock.millis() 对位)。
pub fn export(
    selected: &HashSet<MigrationModule>,
    prefs_store: &dyn MigrationPrefsStore,
    course_dao: &dyn CourseDao,
    time_table_dao: &dyn TimeTableDao,
    period_table_dao: &dyn PeriodTableDao,
    import_draft_dao: &dyn ImportDraftDao,
    created_at: i64,
) -> Result<ExportResult, MigrationPackageException> {
    let mut modules: Vec<MigrationModule> = MigrationModuleDeps::resolve(selected)
        .into_iter()
        .filter(|m| *m != MigrationModule::Credentials) // 暂无内容, 不进包
        .collect();
    modules.sort(); // 枚举 ordinal 序
    let mut payloads: IndexMap<MigrationModule, String> = IndexMap::new();
    for module in modules {
        let payload = match module {
            MigrationModule::Database => database::encode(&database::collect(
                course_dao,
                time_table_dao,
                period_table_dao,
                import_draft_dao,
            )),
            MigrationModule::Preferences
            | MigrationModule::Widgets
            | MigrationModule::PersistedState => codec::encode(&collect_prefs(prefs_store, module)),
            MigrationModule::Credentials => continue,
        };
        payloads.insert(module, payload);
    }
    let manifest = Manifest {
        created_at,
        modules: payloads
            .keys()
            .map(|m| m.entry_name().to_string())
            .collect(),
        ..Default::default()
    };
    let bytes = package::write(&payloads, created_at)?;
    Ok(ExportResult {
        bytes,
        modules: payloads.keys().copied().collect(),
        manifest,
    })
}

fn collect_prefs(prefs_store: &dyn MigrationPrefsStore, module: MigrationModule) -> PrefsSnapshot {
    let mut files: IndexMap<String, PrefsFileSnapshot> = IndexMap::new();
    for file_name in files_of(module) {
        // 空 prefs 文件不进包: 无信息量, 且让接收端保留自有设置 (设备设置优先于默认)
        let entries = prefs_store.entries(file_name);
        if !entries.is_empty() {
            files.insert(file_name.to_string(), codec::collect(entries));
        }
    }
    PrefsSnapshot { files }
}

/// 导入。先完整校验并解码, 任何坏包都在触碰本机数据之前失败。
pub fn import(
    bytes: &[u8],
    mode: ImportMode,
    prefs_store: &mut dyn MigrationPrefsStore,
    course_dao: &mut dyn CourseDao,
    time_table_dao: &mut dyn TimeTableDao,
    period_table_dao: &mut dyn PeriodTableDao,
    import_draft_dao: &mut dyn ImportDraftDao,
) -> Result<ImportReport, MigrationImportError> {
    let content = package::read(bytes)?;
    import_content(
        content,
        mode,
        prefs_store,
        course_dao,
        time_table_dao,
        period_table_dao,
        import_draft_dao,
    )
}

/// 导入编排层 (MigrationExecutor.kt:97-149 的循环体)。
/// 入参是已解包的包内容, 校验与写库两段与 `import` 共用同一条路径;
/// 各模块 `decode` 的 serde 错误原样作为 `source` 抛出, 不另立异常类型与文案
/// (安卓 `MigrationDatabaseCodec.decode` / `MigrationPrefsCodec.decode` 不包异常)。
pub fn import_content(
    content: package::MigrationPackageContent,
    mode: ImportMode,
    prefs_store: &mut dyn MigrationPrefsStore,
    course_dao: &mut dyn CourseDao,
    time_table_dao: &mut dyn TimeTableDao,
    period_table_dao: &mut dyn PeriodTableDao,
    import_draft_dao: &mut dyn ImportDraftDao,
) -> Result<ImportReport, MigrationImportError> {
    let database_snapshot = match content.modules.get(&MigrationModule::Database) {
        Some(payload) => Some(database::decode(payload)?),
        None => None,
    };
    let mut pref_modules = Vec::new();
    for module in [
        MigrationModule::Preferences,
        MigrationModule::Widgets,
        MigrationModule::PersistedState,
    ] {
        if let Some(payload) = content.modules.get(&module) {
            pref_modules.push((module, codec::decode(payload)?));
        }
    }

    let mut counts = ImportCounts::default();
    let mut applied: Vec<MigrationModule> = Vec::new();
    let mut table_id_map: HashMap<i64, i64> = HashMap::new();

    if let Some(snapshot) = &database_snapshot {
        match mode {
            ImportMode::Overwrite => database::apply_overwrite(
                snapshot,
                course_dao,
                time_table_dao,
                period_table_dao,
                import_draft_dao,
            ),
            ImportMode::Merge => {
                table_id_map = database::apply_merge(
                    snapshot,
                    course_dao,
                    time_table_dao,
                    period_table_dao,
                    import_draft_dao,
                );
            }
        }
        counts.period_tables = snapshot.period_tables.len();
        counts.time_tables = snapshot.time_tables.len();
        counts.courses = snapshot.restorable_courses().len();
        counts.import_drafts = snapshot.import_drafts.len();
        applied.push(MigrationModule::Database);
    }

    for (module, snapshot) in &pref_modules {
        let merge = mode == ImportMode::Merge;
        // 包内缺失的 prefs 文件不动本机; 包内文件按 mode 整文件替换或同名覆盖
        for (file_name, file_snapshot) in &snapshot.files {
            let effective = if merge {
                let local = prefs_store.entries(file_name);
                codec::remap_table_ids(file_snapshot, &local, &table_id_map)
            } else {
                file_snapshot.clone()
            };
            codec::apply(prefs_store.entries_mut(file_name), &effective, merge);
        }
        counts.pref_files += snapshot.files.len();
        counts.pref_keys += snapshot
            .files
            .values()
            .map(|f| f.entries.len())
            .sum::<usize>();
        applied.push(*module);
    }
    applied.sort();
    Ok(ImportReport {
        mode,
        applied_modules: applied,
        unknown_modules: content.unknown_modules,
        counts,
    })
}
