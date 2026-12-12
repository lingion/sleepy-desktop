//! desktop-2 文件关联路由契约 (docs/DESIGN.md:139-141 桌面集成节)。
//! 对位安卓 ImportReceiverActivity.kt:17-24 (基线 b356e2349):
//! 外部打开 → 读内容 → 解析预览; 无 uri/空内容/异常 → 静默回主窗不弹窗。
//! 桌面注册面 = .sleepy/.sleepybackup/.ics (DESIGN.md 定令);
//! 安卓 ACTION_VIEW mimeType 注册面对应的扩展名同样可路由 (打开方式场景)。

use sleepy_app::desktop::file_assoc::{
    decide_open, decide_open_content, extension_of, route_extension, AssocRoute, OpenDecision,
    REGISTERED_EXTENSIONS,
};

#[test]
fn sleepy_routes_native_schedule() {
    assert_eq!(
        decide_open("/home/u/课表.sleepy"),
        OpenDecision::ImportPreview(AssocRoute::NativeSchedule)
    );
}

#[test]
fn sleepybackup_routes_backup_migration() {
    assert_eq!(
        decide_open("/home/u/backup.sleepybackup"),
        OpenDecision::ImportPreview(AssocRoute::BackupMigration)
    );
}

#[test]
fn ics_routes_schedule_text() {
    assert_eq!(
        decide_open("/home/u/calendar.ics"),
        OpenDecision::ImportPreview(AssocRoute::ScheduleText)
    );
}

#[test]
fn extension_case_insensitive() {
    assert_eq!(
        decide_open("/x/A.SLEEPY"),
        OpenDecision::ImportPreview(AssocRoute::NativeSchedule)
    );
    assert_eq!(
        decide_open("/x/B.Ics"),
        OpenDecision::ImportPreview(AssocRoute::ScheduleText)
    );
    assert_eq!(
        decide_open("/x/C.SleepyBackup"),
        OpenDecision::ImportPreview(AssocRoute::BackupMigration)
    );
}

#[test]
fn android_view_surface_extensions_route_schedule_text() {
    // AndroidManifest.xml:106-121 mimeType 注册面: json/txt/html/xhtml/csv/xml/vcs
    // 全部走 ScheduleParser 预览 (ImportReceiverActivity 同一条 parse 路径)。
    for ext in ["json", "txt", "html", "htm", "xhtml", "csv", "xml", "vcs"] {
        assert_eq!(
            decide_open(&format!("/x/table.{ext}")),
            OpenDecision::ImportPreview(AssocRoute::ScheduleText),
            "extension {ext}"
        );
    }
}

#[test]
fn unknown_extension_opens_main_window_only() {
    // ImportReceiverActivity.finishWithError: 回主窗不弹任何 dialog。
    assert_eq!(decide_open("/x/app.exe"), OpenDecision::MainWindowOnly);
    assert_eq!(decide_open("/x/pic.png"), OpenDecision::MainWindowOnly);
}

#[test]
fn no_extension_opens_main_window_only() {
    assert_eq!(decide_open("/x/sleepy"), OpenDecision::MainWindowOnly);
    assert_eq!(decide_open(""), OpenDecision::MainWindowOnly);
}

#[test]
fn trailing_dot_is_no_extension() {
    assert_eq!(decide_open("/x/table."), OpenDecision::MainWindowOnly);
    assert_eq!(extension_of("/x/table."), None);
}

#[test]
fn leading_dotfile_has_no_extension() {
    // std::path::Path::extension 语义: ".sleepy" 是 dotfile 不是扩展名。
    assert_eq!(extension_of("/x/.sleepy"), None);
    assert_eq!(decide_open("/x/.sleepy"), OpenDecision::MainWindowOnly);
}

#[test]
fn multi_dot_uses_last_segment() {
    assert_eq!(
        decide_open("/x/my.table.v2.sleepy"),
        OpenDecision::ImportPreview(AssocRoute::NativeSchedule)
    );
    assert_eq!(extension_of("a.b.c.ICS").as_deref(), Some("ics"));
}

#[test]
fn windows_backslash_path_uses_basename() {
    assert_eq!(
        decide_open(r"C:\Users\lingion\课表.sleepy"),
        OpenDecision::ImportPreview(AssocRoute::NativeSchedule)
    );
    // 目录名带点不影响: 扩展名只看 basename。
    assert_eq!(
        decide_open(r"C:\dir.sleepy\file"),
        OpenDecision::MainWindowOnly
    );
}

#[test]
fn blank_content_falls_back_main_window() {
    // ImportReceiverActivity.kt:58-61 isNullOrBlank → finishWithError("empty")。
    assert_eq!(
        decide_open_content("/x/a.sleepy", ""),
        OpenDecision::MainWindowOnly
    );
    assert_eq!(
        decide_open_content("/x/a.sleepy", "  \n\t "),
        OpenDecision::MainWindowOnly
    );
}

#[test]
fn nonblank_content_keeps_route() {
    assert_eq!(
        decide_open_content("/x/a.sleepy", "{}"),
        OpenDecision::ImportPreview(AssocRoute::NativeSchedule)
    );
}

#[test]
fn registered_extensions_table_lock() {
    // DESIGN.md 桌面注册面恰为三项; 安装器写入面与本表一致
    // (packaging 对齐契约在 packaging_registration_matches_router_table)。
    assert_eq!(REGISTERED_EXTENSIONS, ["sleepy", "sleepybackup", "ics"]);
    for ext in REGISTERED_EXTENSIONS {
        assert!(route_extension(ext).is_some(), "{ext} must route");
    }
}

#[test]
fn route_extension_rejects_unknown() {
    assert_eq!(route_extension("exe"), None);
    assert_eq!(route_extension(""), None);
}
