//! MigrationBackup.kt 直译 (基线 b356e2349)。
//! .sleepybackup 单文件 ZIP 容器; `.sleepy` 仍保留给 sleepy-v1。

pub mod database;
pub mod executor;
pub mod package;

pub use database::{CourseRow, DatabaseSnapshot, ImportDraftRow, PeriodTableRow, TimeTableRow};
pub use executor::{
    ExportResult, ImportCounts, ImportMode, ImportReport, MigrationImportError, MigrationPrefsStore,
};
pub use package::{MigrationFailureReason, MigrationPackageContent, MigrationPackageException};

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

pub const FILE_EXTENSION: &str = "sleepybackup";
pub const FORMAT: &str = "sleepy-migration";
pub const VERSION: i32 = 1;
pub const ENTRY_MANIFEST: &str = "manifest.json";
pub const ENTRY_MODULES_DIR: &str = "modules";
pub const ENTRY_EXTENSIONS_DIR: &str = "extensions";

/// manifest 模型 (MigrationBackup.kt:19-24)。kotlinx encodeDefaults=true → 全字段输出;
/// ignoreUnknownKeys=true → serde 默认忽略未知字段。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    #[serde(default = "default_format")]
    pub format: String,
    #[serde(default = "default_version")]
    pub version: i32,
    pub created_at: i64,
    pub modules: Vec<String>,
}

fn default_format() -> String {
    FORMAT.to_string()
}

fn default_version() -> i32 {
    VERSION
}

impl Default for Manifest {
    fn default() -> Self {
        Self {
            format: default_format(),
            version: default_version(),
            created_at: 0,
            modules: Vec::new(),
        }
    }
}

/// 模块枚举, 声明序 = 安卓枚举 ordinal (导出/导入执行序均按它排)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MigrationModule {
    Database,
    Preferences,
    Widgets,
    PersistedState,
    Credentials,
}

impl MigrationModule {
    pub const ALL: [MigrationModule; 5] = [
        MigrationModule::Database,
        MigrationModule::Preferences,
        MigrationModule::Widgets,
        MigrationModule::PersistedState,
        MigrationModule::Credentials,
    ];

    pub fn entry_name(self) -> &'static str {
        match self {
            MigrationModule::Database => "database",
            MigrationModule::Preferences => "preferences",
            MigrationModule::Widgets => "widgets",
            MigrationModule::PersistedState => "persisted_state",
            MigrationModule::Credentials => "credentials",
        }
    }

    pub fn from_entry_name(name: &str) -> Option<MigrationModule> {
        MigrationModule::ALL
            .into_iter()
            .find(|m| m.entry_name() == name)
    }
}

/// 依赖闭包 (MigrationBackup.kt:48-64): DATABASE → PERSISTED_STATE。
pub struct MigrationModuleDeps;

impl MigrationModuleDeps {
    pub fn required(module: MigrationModule) -> &'static [MigrationModule] {
        match module {
            MigrationModule::Database => &[MigrationModule::PersistedState],
            _ => &[],
        }
    }

    /// 选中集合 → 含依赖闭包的集合 (BFS, 新依赖才继续展开)。
    pub fn resolve(selected: &HashSet<MigrationModule>) -> HashSet<MigrationModule> {
        let mut out = selected.clone();
        let mut pending: Vec<MigrationModule> = selected.iter().copied().collect();
        while let Some(module) = pending.pop() {
            for dependency in Self::required(module) {
                if out.insert(*dependency) {
                    pending.push(*dependency);
                }
            }
        }
        out
    }
}
