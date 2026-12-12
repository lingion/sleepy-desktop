//! 逐条移植安卓 `NativeFormatOrderContractTest`(b356e2349:ui/screen/mine/NativeFormatOrderContractTest.kt:27-90), 4 用例。
//!
//! 安卓锁的是 UI 可点击行的顺序; 桌面端 core-3 把「顺序本身」锁成格式动作序列常量
//! (标题真源 = 安卓 values/strings.xml + values-zh-rCN/settings_widget_misc.xml 逐字),
//! screens 批渲染必须消费这些常量。断言 = 整个序列逐项相等(含相对位置), 不是存在性。
//!
//! 红绿验证: 初版常量故意按基线反序写入 → 4 用例全红; 按基线顺序修正 → 全绿(见 task-core-3-report.md)。

use sleepy_core::format::order_contract::{
    export_target_actions, import_format_actions, period_share_actions, schedule_share_actions,
    titles,
};

/// 基线 :37-50 importIdentifiesNativeFormatAboveCompatibleFormats:
/// native(format_plain) 在 wakeup_share/wakeup_json/ics/csv/html 五路之前。
#[test]
fn import_identifies_native_format_above_compatible_formats() {
    let actions = import_format_actions();
    assert_eq!(
        titles(&[
            "format_plain",
            "format_wakeup_share",
            "format_wakeup_json",
            "format_ics",
            "format_csv",
            "format_html",
        ]),
        actions.iter().map(|a| a.title).collect::<Vec<_>>()
    );
    // native 行底 <= 各兼容行顶(序列位置不变量)
    let native_pos = actions.iter().position(|a| a.key == "format_plain").unwrap();
    for key in ["format_wakeup_share", "format_wakeup_json", "format_ics", "format_csv", "format_html"] {
        let pos = actions.iter().position(|a| a.key == key).unwrap();
        assert!(native_pos < pos, "{key} 必须排在 native 之后");
    }
    let native = &actions[native_pos];
    assert_eq!("纯文本", native.title);
    assert!(native.description.unwrap().contains("Sleepy 原生格式"));
}

/// 基线 :63-78 selectingExportTargetShowsItsFormatsInOrder:
/// [表名] + web_link/native_file/share/json/calendar/ics/xiaoai; 选中作息表后 [作息名] + native/json。
#[test]
fn selecting_export_target_shows_its_formats_in_order() {
    let table_name = "Test timetable";
    let mut expected = vec![table_name.to_string()];
    expected.extend(
        titles(&[
            "export_web_link_title",
            "settings_export_native_file_title",
            "export_share_title",
            "export_json_title",
            "calendar_import_title",
            "export_ics_title",
            "export_xiaoai_title",
        ])
        .into_iter()
        .map(str::to_string),
    );
    assert_eq!(
        expected,
        std::iter::once(table_name.to_string())
            .chain(export_target_actions().iter().map(|a| a.title.to_string()))
            .collect::<Vec<_>>()
    );
    let period_name = "Test bell schedule";
    assert_eq!(
        vec![
            period_name.to_string(),
            "Sleepy 原生格式".to_string(),
            "JSON 格式".to_string(),
        ],
        std::iter::once(period_name.to_string())
            .chain(period_share_actions().iter().map(|a| a.title.to_string()))
            .collect::<Vec<_>>()
    );
}

/// 基线 :80-84 scheduleShareShowsLinkAndNativeFileBeforeCompatibleFormats:
/// web_link/native/share/json/ics。
#[test]
fn schedule_share_shows_link_and_native_file_before_compatible_formats() {
    assert_eq!(
        titles(&[
            "export_web_link_title",
            "export_native_title",
            "export_share_title",
            "export_json_title",
            "export_ics_title",
        ]),
        schedule_share_actions().iter().map(|a| a.title).collect::<Vec<_>>()
    );
}

/// 基线 :86-89 periodShareShowsNativeFileThenJson: native → json。
#[test]
fn period_share_shows_native_file_then_json() {
    assert_eq!(
        titles(&["period_table_share_native_title", "period_table_share_json_title"]),
        period_share_actions().iter().map(|a| a.title).collect::<Vec<_>>()
    );
}
