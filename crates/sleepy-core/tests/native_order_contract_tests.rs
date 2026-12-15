//! 逐条移植安卓 `NativeFormatOrderContractTest`(b356e2349:ui/screen/mine/NativeFormatOrderContractTest.kt:27-90), 4 用例。
//!
//! 安卓锁的是 UI 可点击行的顺序; 桌面端 core-3 把「顺序本身」锁成格式动作序列常量,
//! screens 批渲染必须消费这些常量。断言 = 整个序列逐项相等(key 与标题都比, 含相对位置)。
//!
//! 期望值 = 独立字面量, 不经被测模块的 titles()/title_of() 查表生成(同源自证锁不住顺序漂移)。
//! 标题真源逐字核对(基线 blob):
//! - values-zh-rCN/strings.xml: format_plain「纯文本」(:157), format_wakeup_share(:147),
//!   format_wakeup_json(:149), format_ics(:151), format_csv(:153), format_html(:155),
//!   export_native_title(:241), export_web_link_title(:242), export_json_title(:354),
//!   export_share_title(:356), export_xiaoai_title(:357), export_ics_title(:365),
//!   period_table_share_native_title(:1011), period_table_share_json_title(:1013)。
//! - values-zh-rCN/settings_widget_misc.xml: settings_export_native_file_title「课表原生文件」(:10)。
//! - values/strings.xml(zh-rCN 无覆写, 走默认资源): calendar_import_title「添加到系统日历」(:378)。
//!
//! 红绿验证: 初版常量按基线反序写入 → 4 用例全红; 修复轮 1 改独立字面量后,
//! 以实现内交换两个 key 的变异体再证红(见 task-core-3-report.md Fix round 1)。

use sleepy_core::format::order_contract::{
    export_target_actions, import_format_actions, period_share_actions, schedule_share_actions,
};

/// (key, title) 独立字面量序列比对: 顺序本身 + 每行 key 与标题都锁。
fn assert_sequence(
    expected: &[(&str, &str)],
    actual: &[sleepy_core::format::order_contract::FormatAction],
) {
    let actual_pairs: Vec<(&str, &str)> = actual.iter().map(|a| (a.key, a.title)).collect();
    assert_eq!(expected, actual_pairs.as_slice());
}

/// 基线 :37-50 importIdentifiesNativeFormatAboveCompatibleFormats:
/// native(format_plain) 在 wakeup_share/wakeup_json/ics/csv/html 五路之前。
#[test]
fn import_identifies_native_format_above_compatible_formats() {
    assert_sequence(
        &[
            ("format_plain", "纯文本"),
            ("format_wakeup_share", "WakeUp 分享文本"),
            ("format_wakeup_json", "WakeUp JSON"),
            ("format_ics", "ICS 日历"),
            ("format_csv", "CSV 文件"),
            ("format_html", "HTML 表格"),
        ],
        &import_format_actions(),
    );
    let actions = import_format_actions();
    // native 行底 <= 各兼容行顶(序列位置不变量)
    let native_pos = actions
        .iter()
        .position(|a| a.key == "format_plain")
        .unwrap();
    for key in [
        "format_wakeup_share",
        "format_wakeup_json",
        "format_ics",
        "format_csv",
        "format_html",
    ] {
        let pos = actions.iter().position(|a| a.key == key).unwrap();
        assert!(native_pos < pos, "{key} 必须排在 native 之后");
    }
    assert!(actions[native_pos]
        .description
        .unwrap()
        .contains("Sleepy 原生格式"));
}

/// 基线 :63-78 selectingExportTargetShowsItsFormatsInOrder:
/// [表名] + web_link/native_file/share/json/calendar/ics/xiaoai; 选中作息表后 [作息名] + native/json。
#[test]
fn selecting_export_target_shows_its_formats_in_order() {
    let table_name = "Test timetable";
    let expected_titles: Vec<String> = std::iter::once(table_name.to_string())
        .chain(
            [
                "分享网页预览链接",
                "课表原生文件",
                "分享文本",
                "WakeUp 兼容 JSON",
                "添加到系统日历",
                "ICS 日历",
                "小爱课程表",
            ]
            .into_iter()
            .map(str::to_string),
        )
        .collect();
    assert_eq!(
        expected_titles,
        std::iter::once(table_name.to_string())
            .chain(export_target_actions().iter().map(|a| a.title.to_string()))
            .collect::<Vec<_>>()
    );
    assert_sequence(
        &[
            ("export_web_link_title", "分享网页预览链接"),
            ("settings_export_native_file_title", "课表原生文件"),
            ("export_share_title", "分享文本"),
            ("export_json_title", "WakeUp 兼容 JSON"),
            ("calendar_import_title", "添加到系统日历"),
            ("export_ics_title", "ICS 日历"),
            ("export_xiaoai_title", "小爱课程表"),
        ],
        &export_target_actions(),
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
    assert_sequence(
        &[
            ("export_web_link_title", "分享网页预览链接"),
            ("export_native_title", "Sleepy 原生格式"),
            ("export_share_title", "分享文本"),
            ("export_json_title", "WakeUp 兼容 JSON"),
            ("export_ics_title", "ICS 日历"),
        ],
        &schedule_share_actions(),
    );
}

/// 基线 :86-89 periodShareShowsNativeFileThenJson: native → json。
#[test]
fn period_share_shows_native_file_then_json() {
    assert_sequence(
        &[
            ("period_table_share_native_title", "Sleepy 原生格式"),
            ("period_table_share_json_title", "JSON 格式"),
        ],
        &period_share_actions(),
    );
}
