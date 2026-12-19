//! app-closeout 义务 4: 诊断导出钩子决策单点契约锁。
//! 基线(b356e2349):
//! - JwImportActivity.kt:369-375 exportDiagnosticDump 两路决策:
//!   :370 dumpProgress != null → return(忙闸, 先于记录判定);
//!   :372 snapshot?.result ?: lastCaptureResult ?: 早退
//!   statusMsg = jw_diag_export_failed("无抓取记录")(:373)。
//! - P1-4 钩子按预览来源分面: JwImportActivity.kt:819/:825 恒挂只属于
//!   WebView Activity 路; ImportSheet.kt:719 不传(:1394 默认 null), 该路
//!   diagnostics_row 恒 None(宿主分面锁在 app_closeout_diag_host)。
//! - strings.xml:695-696 / values-en:820-821 成功/失败文案模板逐字。
//! - JwDiagnosticSession.kt:69 sessionId = SimpleDateFormat("yyyyMMdd-HHmmss",
//!   Locale.US).format(Date()); JwCaptureDump.kt:84-85 zipName =
//!   "sleepy-jw-dump-{sessionId}.zip"。
//!
//! zip 条目逐字金像锁在 diag_dump.rs 单元测试(容器解析需 flate2,
//! 集成测试不可见 crate 私有依赖, 先例 u11t PNG 同文件锁)。

use sleepy_app::screens::import::diag_dump::{
    diag_export_failed_text, diag_export_saved_text, dump_zip_name, session_stamp, DiagSession,
};
use sleepy_app::screens::import::preview_ui::{export_diagnostics_decision, ExportDumpDecision};

#[test]
fn android_export_decision_busy_gate_precedes_record_check() {
    // :370 忙闸先判: 无论有无记录, dumpProgress 非空一律静默返回。
    assert_eq!(
        ExportDumpDecision::Busy,
        export_diagnostics_decision(true, false)
    );
    assert_eq!(
        ExportDumpDecision::Busy,
        export_diagnostics_decision(true, true)
    );
}

#[test]
fn android_export_decision_no_record_early_exit() {
    // :372-374 无快照且无 lastCaptureResult → 早退(文案路)。
    assert_eq!(
        ExportDumpDecision::NoRecord,
        export_diagnostics_decision(false, false)
    );
}

#[test]
fn android_export_decision_record_proceeds_to_dump() {
    // :384+ 有记录 → 进入 dump 管线。
    assert_eq!(
        ExportDumpDecision::Proceed,
        export_diagnostics_decision(false, true)
    );
}

#[test]
fn android_diag_export_failed_message_zh_en_verbatim() {
    // strings.xml:696 排查包生成失败：%1$s / values-en:821。
    assert_eq!(
        "排查包生成失败：无抓取记录",
        diag_export_failed_text("无抓取记录", "zh-CN"),
    );
    assert_eq!(
        "Failed to generate package: 无抓取记录",
        diag_export_failed_text("无抓取记录", "en"),
    );
}

#[test]
fn android_diag_export_saved_message_zh_en_verbatim() {
    // strings.xml:695 排查包已存到 Download/Sleepy/教务日志/%1$s / values-en:820。
    assert_eq!(
        "排查包已存到 Download/Sleepy/教务日志/sleepy-jw-dump-20260921-100509.zip",
        diag_export_saved_text("sleepy-jw-dump-20260921-100509.zip", "zh-CN"),
    );
    assert_eq!(
        "Saved to Download/Sleepy/教务日志/sleepy-jw-dump-20260921-100509.zip",
        diag_export_saved_text("sleepy-jw-dump-20260921-100509.zip", "en"),
    );
}

#[test]
fn android_session_stamp_format_yyyymmdd_hhmmss() {
    // JwDiagnosticSession.kt:69 SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US)。
    let now = chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
        .unwrap()
        .and_hms_opt(10, 5, 9)
        .unwrap();
    assert_eq!("20260921-100509", session_stamp(now));
}

#[test]
fn android_zip_name_uses_current_session_id() {
    // JwCaptureDump.kt:84-85: stamp = currentSessionId(), 非导出时刻新戳。
    let session = DiagSession::new("20260921-100509".to_owned(), || 0);
    assert_eq!(
        "sleepy-jw-dump-20260921-100509.zip",
        dump_zip_name(&session)
    );
}

#[test]
fn android_session_reset_restamps_and_clears() {
    // JwDiagnosticSession.kt:71-77 resetSession: 四通道清空 + :76 重戳。
    let mut session = DiagSession::new("20260921-100509".to_owned(), || 42);
    session.record_console("LOG", "hello", None);
    session.record_js_network("{\"a\":1}");
    session.reset_session("20260922-080000".to_owned());
    assert_eq!("20260922-080000", session.current_session_id());
    assert!(session
        .export_console()
        .contains("# Total: 0 console messages"));
    assert_eq!("[]", session.export_js_network());
}

#[test]
fn android_session_empty_exports_match_baseline_headers() {
    // exportNetlog :180-184 / exportConsole :200-204 空会话头部逐字。
    let session = DiagSession::new("20260921-100509".to_owned(), || 0);
    assert_eq!(
        "# Session: 20260921-100509\n# Total: 0 requests\n\
         # Format: +offsetMs METHOD status mime [MAIN|sub] [REDIRECT] url\n\n",
        session.export_netlog(),
    );
    assert_eq!(
        "# Session: 20260921-100509\n# Total: 0 console messages\n\
         # Format: +offsetMs LEVEL sourceId:line:col  message\n\n",
        session.export_console(),
    );
    // exportDownloads :161-162 空会话仅标题行(lines().size=1 ≤ 2 → 不落 manifest)。
    assert_eq!("# Download metadata\n", session.export_downloads());
    assert!(session.export_download_bodies().is_empty());
}

#[test]
fn android_session_netlog_records_reversed_with_flags_and_headers() {
    // :185-197 记录序 = 录入逆序; status<0 → unknown; mime null → "-";
    // MAIN/REDIRECT 旗标; 请求头 "  > " 响应头 "  < " 续行同前缀。
    let ticks = std::cell::Cell::new(0i64);
    let mut session = DiagSession::new("20260921-100509".to_owned(), || ticks.get());
    ticks.set(10);
    session.record_request(sleepy_app::screens::import::diag_dump::RequestRecord {
        method: None,
        url: "https://jw.example.edu/a".to_owned(),
        status: -1,
        mime: None,
        request_headers: Some("X-A: 1\nX-B: 2".to_owned()),
        response_headers: None,
        is_redirect: false,
        is_main_frame: true,
    });
    ticks.set(25);
    session.record_request(sleepy_app::screens::import::diag_dump::RequestRecord {
        method: Some("POST".to_owned()),
        url: "https://jw.example.edu/b".to_owned(),
        status: 302,
        mime: Some("text/html".to_owned()),
        request_headers: None,
        response_headers: Some("Location: /c".to_owned()),
        is_redirect: true,
        is_main_frame: false,
    });
    let netlog = session.export_netlog();
    assert!(netlog.contains("# Total: 2 requests\n"));
    let first = netlog.find("+10ms").unwrap();
    let second = netlog.find("+25ms").unwrap();
    assert!(first < second, "录入逆序导出(最早在前)");
    assert!(netlog.contains("+10ms GET unknown - MAIN https://jw.example.edu/a\n"));
    assert!(netlog.contains("  > X-A: 1\n  > X-B: 2\n"));
    assert!(netlog.contains("+25ms POST 302 text/html REDIRECT https://jw.example.edu/b\n"));
    assert!(netlog.contains("  < Location: /c\n"));
}

#[test]
fn android_session_console_and_js_network_exports() {
    // exportConsole :205-207 sourceId null → "-"; exportJsNetwork :177
    // 逆序 join ",", "[", "]"。
    let ticks = std::cell::Cell::new(0i64);
    let mut session = DiagSession::new("20260921-100509".to_owned(), || ticks.get());
    ticks.set(5);
    session.record_console("ERROR", "boom", Some("https://x/y.js"));
    ticks.set(9);
    session.record_console("LOG", "ok", None);
    let console = session.export_console();
    assert!(console.contains("+5ms ERROR https://x/y.js: boom\n"));
    assert!(console.contains("+9ms LOG -: ok\n"));
    session.record_js_network("{\"n\":1}");
    session.record_js_network("{\"n\":2}");
    assert_eq!("[{\"n\":1},{\"n\":2}]", session.export_js_network());
}

#[test]
fn android_session_download_body_cap_2mb_and_metadata() {
    // recordDownload :139-151 前 2MB 截断; exportDownloads :163-166 三行式;
    // exportDownloadBodies :156-159 (逆序索引, 字节)。
    let mut session = DiagSession::new("20260921-100509".to_owned(), || 7);
    let big = vec![0x41u8; 2 * 1024 * 1024 + 10];
    session.record_download(
        "https://jw.example.edu/kb.xls",
        "UA",
        "attachment; filename=kb.xls",
        "application/vnd.ms-excel",
        big.len() as i64,
        Some(big),
    );
    let bodies = session.export_download_bodies();
    assert_eq!(1, bodies.len());
    assert_eq!(0, bodies[0].0);
    assert_eq!(2 * 1024 * 1024, bodies[0].1.len(), "前 2MB 截断");
    let text = session.export_downloads();
    // ts = elapsedRealtime - startTimeMs(:84): 常值钟 7 → 相对偏移 0。
    assert!(text.contains("+0ms application/vnd.ms-excel 2097162 https://jw.example.edu/kb.xls\n"));
    assert!(text.contains("  User-Agent: UA\n"));
    assert!(text.contains("  Content-Disposition: attachment; filename=kb.xls\n"));
    // url 空白 → 整条丢弃(:139)。
    session.record_download("  ", "", "", "", 0, None);
    assert_eq!(1, session.export_download_bodies().len());
}
