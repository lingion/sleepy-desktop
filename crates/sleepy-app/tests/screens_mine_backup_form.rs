//! 备份页 + WebDAV 表单契约 (screens-4 批, 单元 9)。
//! 安卓对照: 无 mine 级独立测试类 (WebDavClientTest.kt 属客户端层, core-6 域);
//! 本文件由基线源码逐条抽取(行序/联动/缺陷保留)。
//! 基线证据 (冻结 b356e2349):
//! - BackupScreen.kt:304-409 页行序 = 说明文字 → 本地卡(创建→恢复) → WebDav 卡;
//!   :195-209 导出闸门 migrationBusy||webDavBusy, 文件名 sleepy-backup-
//!   yyyyMMdd-HHmmss.sleepybackup; :250 上传文件名多 -SSS 毫秒段;
//!   :122-150 runMigrationImport 只查 webDavBusy (不查 migrationBusy, 缺陷保留),
//!   finally 恒 busy=false + pendingImportBytes=null;
//!   :95-113 / :224-236 WebDavFailure → 中文文案映射, HTTP_STATUS 取 statusCode?:0;
//!   :465-515 导入弹窗: 原生玻璃 stacked 顺序 取消→合并→覆盖, 经典 confirm 行
//!   覆盖→合并 + 独立 dismiss 取消; 取消清 pending。
//! - WebDavBackupControls.kt:71-105/:107-163 卡行序 = 标题(未配置副标题/已配置
//!   显示 serverUrl) → iff 已配置 { reentry 提示(仅 needsReentry) → 上传 → 恢复 },
//!   上传/恢复 enabled = !busy && !passwordNeedsReentry;
//!   :200-205 弹窗初值 serverUrl/directory(?: "Sleepy")/username orEmpty,
//!   password 恒空串, passwordVisible=false; :254 提示语按 hasStoredPassword 二分;
//!   :310-314 移除按钮 iff initial != null, enabled=!busy;
//!   :321-330 三分支 passwordForTest/passwordToSave;
//!   :379-410 远端弹窗空文案 vs keyed(fileName) 列表, 明细 ifBlank→未知 + 大小;
//!   :419-423 formatBackupSize B/KB/MB, %.1f Locale.ROOT (HALF_UP)。
//!   接缝归属: WebDAV 传输/URL 校验/凭据加解密归 core-6 (sleepy-core/src/backup,
//!   WebDavClient.kt target():175-204 与 CredentialStore 不在本批实现);
//!   守卫常量以 WebDavGuards 显式参数注入, core-6 收口后切消费其常量。

use sleepy_app::screens::mine::backup_form::{
    backup_page_rows, format_backup_size, import_dialog_buttons, import_done_toast,
    import_run_gate, local_actions_enabled, local_export_filename, password_for_test,
    password_hint_key, password_to_save, remote_dialog_view, settings_dialog_controls,
    settings_dialog_init, upload_confirm_target, upload_filename, upload_size_failure,
    webdav_card_rows, webdav_error_message, webdav_operation_gate, xml_content_length_failure,
    BackupRowKind, ImportAction, PasswordToSave, RemoteBackup, SavedWebDavSettings, StampParts,
    WebDavCardRow, WebDavFailureKind, WebDavGuards,
};

fn guards() -> WebDavGuards {
    // 基线 WebDavClient.kt:286-287 (100 MiB / 2 MiB), 经参数注入, 非本批实现。
    WebDavGuards {
        max_backup_bytes: 100 * 1024 * 1024,
        max_xml_bytes: 2 * 1024 * 1024,
    }
}

fn saved(reentry: bool) -> SavedWebDavSettings {
    SavedWebDavSettings {
        server_url: "https://dav.example.com/remote".into(),
        directory: "Sleepy".into(),
        username: "u".into(),
        password: "stored-secret".into(),
        has_stored_password: !reentry,
        password_needs_reentry: reentry,
    }
}

#[test]
fn page_rows_are_description_then_local_create_restore_then_webdav_card() {
    // BackupScreen.kt:314-408 三个 item 的固定顺序。
    let rows = backup_page_rows();
    assert_eq!(
        rows,
        vec![
            BackupRowKind::Description,
            BackupRowKind::LocalCreate,
            BackupRowKind::LocalRestore,
            BackupRowKind::WebDavCard,
        ]
    );
}

#[test]
fn local_actions_gate_on_both_busy_flags() {
    // :327-328 / :334-335 enabled = !migrationBusy && !webDavBusy。
    assert!(local_actions_enabled(false, false));
    assert!(!local_actions_enabled(true, false));
    assert!(!local_actions_enabled(false, true));
    assert!(!local_actions_enabled(true, true));
}

#[test]
fn export_and_upload_filenames_differ_only_by_millisecond_segment() {
    // :201 yyyyMMdd-HHmmss (本地) vs :250 yyyyMMdd-HHmmss-SSS (上传)。
    let stamp = StampParts {
        year: 2026,
        month: 12,
        day: 13,
        hour: 8,
        minute: 5,
        second: 7,
        millis: 42,
    };
    assert_eq!(
        local_export_filename(&stamp),
        "sleepy-backup-20261213-080507.sleepybackup"
    );
    assert_eq!(
        upload_filename(&stamp),
        "sleepy-backup-20261213-080507-042.sleepybackup"
    );
    let zero = StampParts {
        year: 2026,
        month: 1,
        day: 2,
        hour: 3,
        minute: 4,
        second: 5,
        millis: 6,
    };
    assert_eq!(
        upload_filename(&zero),
        "sleepy-backup-20260102-030405-006.sleepybackup"
    );
}

#[test]
fn webdav_card_unconfigured_is_single_title_row_with_optional_subtitle() {
    let rows = webdav_card_rows(None, false);
    assert_eq!(rows.len(), 1);
    match &rows[0] {
        WebDavCardRow::Title { subtitle } => {
            assert_eq!(subtitle, "可选：备份到你自己的 WebDAV 服务器")
        }
        other => panic!("expected title row, got {other:?}"),
    }
}

#[test]
fn webdav_card_configured_rows_follow_title_reentry_upload_restore_order() {
    // :80-102 顺序不变量: reentry 提示 iff needsReentry, 永远在上传之前。
    let settings = saved(true);
    let rows = webdav_card_rows(Some(&settings), false);
    assert_eq!(rows.len(), 4);
    match &rows[0] {
        WebDavCardRow::Title { subtitle } => {
            assert_eq!(subtitle, "服务器：https://dav.example.com/remote");
        }
        other => panic!("expected title, got {other:?}"),
    }
    assert!(matches!(rows[1], WebDavCardRow::ReentryNotice));
    match (&rows[2], &rows[3]) {
        (WebDavCardRow::Upload { enabled, working }, WebDavCardRow::Restore { enabled: re }) => {
            assert!(!enabled && !working && !re);
        }
        other => panic!("expected upload+restore, got {other:?}"),
    }
    // 无 reentry: 三行, 上传/恢复可用。
    let ok = saved(false);
    let rows = webdav_card_rows(Some(&ok), false);
    assert_eq!(rows.len(), 3);
    assert!(matches!(
        rows[1],
        WebDavCardRow::Upload {
            enabled: true,
            working: false
        }
    ));
    assert!(matches!(rows[2], WebDavCardRow::Restore { enabled: true }));
}

#[test]
fn webdav_card_busy_shows_working_title_but_reentry_still_blocks() {
    // :89-94 busy 时标题换 正在处理 + spinner, enabled 仍需 !reentry。
    let ok = saved(false);
    let rows = webdav_card_rows(Some(&ok), true);
    assert!(matches!(
        rows[1],
        WebDavCardRow::Upload {
            enabled: false,
            working: true
        }
    ));
    assert!(matches!(rows[2], WebDavCardRow::Restore { enabled: false }));
}

#[test]
fn settings_dialog_init_defaults_directory_and_always_clears_password() {
    // :200-204 password 恒空串; directory ?: "Sleepy" (null 才回退, 空串保留)。
    let fresh = settings_dialog_init(None);
    assert_eq!(fresh.server_url, "");
    assert_eq!(fresh.directory, "Sleepy");
    assert_eq!(fresh.username, "");
    assert_eq!(fresh.password, "");
    assert!(!fresh.password_visible);
    let mut settings = saved(false);
    settings.directory = "".into();
    let init = settings_dialog_init(Some(&settings));
    assert_eq!(init.directory, "");
    assert_eq!(init.server_url, settings.server_url);
    assert_eq!(init.password, "");
}

#[test]
fn password_hint_and_forget_follow_initial_presence_and_stored_flag() {
    // :254 keep iff hasStoredPassword; :310 forget iff initial != null。
    assert_eq!(password_hint_key(None), "webdav_password_optional_hint");
    assert_eq!(
        password_hint_key(Some(&saved(false))),
        "webdav_password_keep_hint"
    );
    assert_eq!(
        password_hint_key(Some(&saved(true))),
        "webdav_password_optional_hint"
    );
    let idle = settings_dialog_controls(true, false);
    assert!(
        idle.dismiss_enabled && idle.confirm_enabled && idle.forget_visible && idle.forget_enabled
    );
    let busy = settings_dialog_controls(true, true);
    assert!(
        !busy.dismiss_enabled
            && !busy.confirm_enabled
            && busy.forget_visible
            && !busy.forget_enabled
    );
    let fresh = settings_dialog_controls(false, false);
    assert!(!fresh.forget_visible);
}

#[test]
fn password_three_way_branches_match_baseline() {
    // :321-330 typed 非空 → typed/typed; 空且 hasStoredPassword → stored/null(保留);
    // 否则 ""/""(清除)。reentry 时 hasStoredPassword=false → 空输入按清除走。
    let stored = saved(false);
    assert_eq!(password_for_test("typed", Some(&stored)), "typed");
    assert_eq!(
        password_to_save("typed", Some(&stored)),
        PasswordToSave::Typed("typed".into())
    );
    assert_eq!(password_for_test("", Some(&stored)), "stored-secret");
    assert_eq!(password_to_save("", Some(&stored)), PasswordToSave::Keep);
    assert_eq!(password_for_test("", None), "");
    assert_eq!(password_to_save("", None), PasswordToSave::Clear);
    let reentry = saved(true);
    assert_eq!(password_for_test("", Some(&reentry)), "");
    assert_eq!(password_to_save("", Some(&reentry)), PasswordToSave::Clear);
}

#[test]
fn failure_kinds_map_to_chinese_messages_with_status_default_zero() {
    // BackupScreen.kt:95-113; HTTP_STATUS statusCode ?: 0。
    assert_eq!(
        webdav_error_message(WebDavFailureKind::InvalidConfiguration, None),
        "请检查服务器地址、备份目录和用户名。"
    );
    assert_eq!(
        webdav_error_message(WebDavFailureKind::HttpsRequired, None),
        "服务器地址必须使用 HTTPS。"
    );
    assert_eq!(
        webdav_error_message(WebDavFailureKind::Authentication, None),
        "服务器拒绝了用户名或密码，请检查后重试。"
    );
    assert_eq!(
        webdav_error_message(WebDavFailureKind::Forbidden, None),
        "服务器拒绝访问此目录，请检查账户权限。"
    );
    assert_eq!(
        webdav_error_message(WebDavFailureKind::HttpStatus, Some(503)),
        "服务器返回错误（HTTP 503）。"
    );
    assert_eq!(
        webdav_error_message(WebDavFailureKind::HttpStatus, None),
        "服务器返回错误（HTTP 0）。"
    );
    assert_eq!(
        webdav_error_message(WebDavFailureKind::FileTooLarge, None),
        "备份文件超过 100 MB 限制。"
    );
    assert_eq!(
        webdav_error_message(WebDavFailureKind::InvalidResponse, None),
        "服务器返回的 WebDAV 数据无法识别。"
    );
    assert_eq!(
        webdav_error_message(WebDavFailureKind::Network, None),
        "无法连接服务器，请检查网络和 HTTPS 证书。"
    );
}

#[test]
fn import_dialog_button_order_differs_between_native_glass_and_classic() {
    // :471-513 native stacked 取消→合并→覆盖(确认位); 经典 confirm 行 覆盖→合并,
    // 取消是独立 dismissButton。
    let native = import_dialog_buttons(true);
    assert!(native.stacked);
    assert_eq!(
        native.buttons,
        vec![
            ImportAction::Cancel,
            ImportAction::Merge,
            ImportAction::Overwrite
        ]
    );
    assert_eq!(native.separate_dismiss, None);
    let classic = import_dialog_buttons(false);
    assert!(!classic.stacked);
    assert_eq!(
        classic.buttons,
        vec![ImportAction::Overwrite, ImportAction::Merge]
    );
    assert_eq!(classic.separate_dismiss, Some(ImportAction::Cancel));
}

#[test]
fn import_run_gate_checks_webdav_busy_only_and_requires_pending_bytes() {
    // :122-124 缺陷保留: 只查 webDavBusy, migrationBusy 不在闸门里。
    assert!(import_run_gate(true, false));
    assert!(!import_run_gate(false, false));
    assert!(!import_run_gate(true, true));
    // :145-148 finally 恒释放 busy 并清 pending, 成败一致 (结构锁在实现文档)。
    assert_eq!(import_done_toast(3, 42), "导入完成：3 张课表、42 门课程");
}

#[test]
fn webdav_operations_require_settings_and_idle_both_flags() {
    // :243-245 / :261-263 / :279-281 settings null 或任一 busy → 不动作。
    assert!(webdav_operation_gate(true, false, false));
    assert!(!webdav_operation_gate(false, false, false));
    assert!(!webdav_operation_gate(true, true, false));
    assert!(!webdav_operation_gate(true, false, true));
    // :412-427 上传确认弹窗: settings 变 null → 自动收起。
    assert_eq!(
        upload_confirm_target("https://dav.example.com/remote", "Sleepy"),
        "备份会发送到：https://dav.example.com/remote/Sleepy"
    );
}

#[test]
fn size_guards_are_injected_parameters_not_local_constants() {
    // 接缝: 常量由调用方注入 (core-6 收口后换真源), 本批只消费。
    let g = guards();
    assert_eq!(upload_size_failure(100 * 1024 * 1024, &g), None);
    assert_eq!(
        upload_size_failure(100 * 1024 * 1024 + 1, &g),
        Some(WebDavFailureKind::FileTooLarge)
    );
    // 注入不同守卫立即生效 (证明没有私藏副本)。
    let tiny = WebDavGuards {
        max_backup_bytes: 10,
        max_xml_bytes: 5,
    };
    assert_eq!(
        upload_size_failure(11, &tiny),
        Some(WebDavFailureKind::FileTooLarge)
    );
    // XML: contentLength > max → INVALID_RESPONSE; -1 (未知长度) 放行。
    assert_eq!(xml_content_length_failure(2 * 1024 * 1024, &g), None);
    assert_eq!(
        xml_content_length_failure(2 * 1024 * 1024 + 1, &g),
        Some(WebDavFailureKind::InvalidResponse)
    );
    assert_eq!(xml_content_length_failure(-1, &g), None);
}

#[test]
fn format_backup_size_uses_b_kb_mb_with_half_up_one_decimal() {
    // :419-423; Java %.1f = HALF_UP, 1280/1024=1.25 → "1.3 KB" (Rust 默认
    // 半偶会错成 1.2, 此处锁 Java 语义)。
    assert_eq!(format_backup_size(0), "0 B");
    assert_eq!(format_backup_size(1023), "1023 B");
    assert_eq!(format_backup_size(1024), "1.0 KB");
    assert_eq!(format_backup_size(1280), "1.3 KB");
    assert_eq!(format_backup_size(1536), "1.5 KB");
    assert_eq!(format_backup_size(1024 * 1024 - 1), "1024.0 KB");
    assert_eq!(format_backup_size(1024 * 1024), "1.0 MB");
    assert_eq!(format_backup_size(1024 * 1024 + 512 * 1024), "1.5 MB");
}

#[test]
fn remote_dialog_empty_text_vs_keyed_rows_with_ifblank_date_and_busy_gate() {
    // :379-410 空 → 文案; 非空 → 按 fileName 键控列表, 明细 ifBlank→未知。
    let empty = remote_dialog_view(&[], false);
    assert!(empty.empty_visible);
    assert!(empty.rows.is_empty());
    let backups = vec![
        RemoteBackup {
            file_name: "a.sleepybackup".into(),
            size_bytes: 2048,
            last_modified: "Sat, 12 Dec 2026 23:00:00 GMT".into(),
        },
        RemoteBackup {
            file_name: "b.sleepybackup".into(),
            size_bytes: 10,
            last_modified: "  ".into(),
        },
    ];
    let view = remote_dialog_view(&backups, false);
    assert!(!view.empty_visible);
    assert_eq!(view.rows.len(), 2);
    assert_eq!(view.rows[0].file_name, "a.sleepybackup");
    assert_eq!(
        view.rows[0].detail,
        "修改时间：Sat, 12 Dec 2026 23:00:00 GMT · 大小：2.0 KB"
    );
    // isBlank("  ")=true → 未知 (JDK 28 码点白空格单点)。
    assert_eq!(view.rows[1].detail, "修改时间：未知 · 大小：10 B");
    assert!(view.rows.iter().all(|r| r.enabled));
    let busy = remote_dialog_view(&backups, true);
    assert!(busy.rows.iter().all(|r| !r.enabled));
}
