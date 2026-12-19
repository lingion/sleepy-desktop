//! desktop-2 文件关联路由纯逻辑 (docs/DESIGN.md:139-141 桌面集成节)。
//! 对位安卓 ImportReceiverActivity.kt:17-24 (基线 b356e2349):
//! 外部 ACTION_VIEW → 读内容 → ScheduleParser 预览; 无 uri/空内容/异常 →
//! finishWithError 静默回主窗不弹 dialog (ImportReceiverActivity.kt:80-91)。
//!
//! 桌面注册面 = .sleepy/.sleepybackup/.ics (DESIGN.md 定令);
//! 安卓 ACTION_VIEW mimeType 面 (AndroidManifest.xml:106-121) 对应扩展名
//! 同样路由到 ScheduleText (文件管理器「打开方式」场景), 但不进安装器注册表。
//!
//! 平台壳接缝: Windows 注册表 / Linux desktop file+MIME 的写入配方在
//! packaging/ 静态资源 (安装器写入, portable 模式跳过); 进程侧 argv[1..]
//! 提取归 shell 接线批; screens-5 receiver 消费侧未派 (DESIGN.md:141 导入入口
//! 契约: 读内容→ParseResult→导入预览对话框), 消费接缝见 crate::desktop::import_seam。
//! 本模块零平台调用, 本机 (Hackintosh) 可直接单测。

use std::path::Path;

/// 桌面安装器注册的扩展名面 (小写, 无点)。
/// packaging/{linux,windows} 静态资源必须与该表逐字一致
/// (契约锁 packaging_registration_matches_router_table)。
pub const REGISTERED_EXTENSIONS: [&str; 3] = ["sleepy", "sleepybackup", "ics"];

/// 入口路由目标。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssocRoute {
    /// .sleepy 原生课表 JSON → ScheduleParser.parse 原生分支
    /// (core format::native_parser, sleepy-v1 格式)。
    NativeSchedule,
    /// .sleepybackup 迁移包 → MigrationPackageCodec 读包预览
    /// (core format 迁移链; 坏包写库前拒绝语义由 codec 承担)。
    BackupMigration,
    /// ICS/WakeUp JSON/文本/HTML/CSV/XML → ScheduleParser.parse 分派
    /// (ScheduleParser.kt:118-138 导入分派顺序由 parser 内部保证)。
    ScheduleText,
}

/// 外部打开决策 (ImportReceiverActivity 行为对位)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenDecision {
    /// 路由到导入预览 (screens-5 receiver 消费接缝)。
    ImportPreview(AssocRoute),
    /// 静默回主窗, 不弹任何 dialog (finishWithError 语义)。
    MainWindowOnly,
}

/// 扩展名提取 (basename 末段, 去点转小写; 无扩展名/尾点/dotfile → None)。
/// Windows 反斜杠路径按 basename 语义处理 (跨平台路径测试输入)。
pub fn extension_of(path: &str) -> Option<String> {
    let basename = path.rsplit(['/', '\\']).next().unwrap_or(path);
    Path::new(basename)
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty())
        .map(|e| e.to_ascii_lowercase())
}

/// 扩展名 → 路由。未知扩展名 None。
pub fn route_extension(ext: &str) -> Option<AssocRoute> {
    match ext.to_ascii_lowercase().as_str() {
        "sleepy" => Some(AssocRoute::NativeSchedule),
        "sleepybackup" => Some(AssocRoute::BackupMigration),
        // DESIGN.md 注册面 + AndroidManifest.xml:106-121 mimeType 对应扩展名。
        "ics" | "vcs" | "json" | "txt" | "html" | "htm" | "xhtml" | "csv" | "xml" => {
            Some(AssocRoute::ScheduleText)
        }
        _ => None,
    }
}

/// 双击/外部打开入口决策: 路径 → 导入预览或静默回主窗。
pub fn decide_open(path: &str) -> OpenDecision {
    match extension_of(path).as_deref().and_then(route_extension) {
        Some(route) => OpenDecision::ImportPreview(route),
        None => OpenDecision::MainWindowOnly,
    }
}

/// 内容级决策: 空/空白内容一律回主窗 (ImportReceiverActivity.kt:58-61)。
pub fn decide_open_content(path: &str, content: &str) -> OpenDecision {
    if content.trim().is_empty() {
        return OpenDecision::MainWindowOnly;
    }
    decide_open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_of_normalizes_case() {
        assert_eq!(extension_of("A.SLEEPY").as_deref(), Some("sleepy"));
    }

    #[test]
    fn route_is_total_for_registered() {
        for ext in REGISTERED_EXTENSIONS {
            assert!(route_extension(ext).is_some());
        }
    }
}
