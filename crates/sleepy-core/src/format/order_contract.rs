//! 格式动作行序契约(NativeFormatOrderContractTest 的桌面 core 层锚)。
//! 顺序真源 = 安卓 UI 契约测试(b356e2349:NativeFormatOrderContractTest.kt:37-89),
//! 标题真源 = values/strings.xml 与 values-zh-rCN/settings_widget_misc.xml。
//! screens 批渲染必须消费这些序列, 禁自排; 顺序变化 = 本模块契约测试变红。

/// 一个可点击格式动作行: key = 安卓 string 资源名, title = zh-rCN 标题, description 可选。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatAction {
    pub key: &'static str,
    pub title: &'static str,
    pub description: Option<&'static str>,
}

const fn a(key: &'static str, title: &'static str) -> FormatAction {
    FormatAction {
        key,
        title,
        description: None,
    }
}

/// 标题查表(安卓 string 资源名 → zh-rCN 文本, 与基线逐字)。
pub fn titles(keys: &[&str]) -> Vec<&'static str> {
    keys.iter().map(|k| title_of(k)).collect()
}

pub fn title_of(key: &str) -> &'static str {
    match key {
        "format_plain" => "纯文本",
        "format_wakeup_share" => "WakeUp 分享文本",
        "format_wakeup_json" => "WakeUp JSON",
        "format_ics" => "ICS 日历",
        "format_csv" => "CSV 文件",
        "format_html" => "HTML 表格",
        "export_web_link_title" => "分享网页预览链接",
        "settings_export_native_file_title" => "课表原生文件",
        "export_share_title" => "分享文本",
        "export_json_title" => "WakeUp 兼容 JSON",
        "calendar_import_title" => "添加到系统日历",
        "export_ics_title" => "ICS 日历",
        "export_xiaoai_title" => "小爱课程表",
        "export_native_title" => "Sleepy 原生格式",
        "period_table_share_native_title" => "Sleepy 原生格式",
        "period_table_share_json_title" => "JSON 格式",
        other => panic!("未知格式动作 key: {other}"),
    }
}

/// 导入格式列表(AddTableScreen, 基线 :37-50): native 恒在五路兼容格式之前。
pub fn import_format_actions() -> Vec<FormatAction> {
    vec![
        FormatAction {
            key: "format_plain",
            title: title_of("format_plain"),
            description: Some("Sleepy 原生格式，一行一课，竖线分列；也可让 AI 从课表截图生成"),
        },
        a("format_wakeup_share", title_of("format_wakeup_share")),
        a("format_wakeup_json", title_of("format_wakeup_json")),
        a("format_ics", title_of("format_ics")),
        a("format_csv", title_of("format_csv")),
        a("format_html", title_of("format_html")),
    ]
}

/// 导出目标动作列表(ExportScreen 选中课表后, 基线 :70-73):
/// web_link → native_file → share → json → calendar → ics → xiaoai。
pub fn export_target_actions() -> Vec<FormatAction> {
    vec![
        a("export_web_link_title", title_of("export_web_link_title")),
        a(
            "settings_export_native_file_title",
            title_of("settings_export_native_file_title"),
        ),
        a("export_share_title", title_of("export_share_title")),
        a("export_json_title", title_of("export_json_title")),
        a("calendar_import_title", title_of("calendar_import_title")),
        a("export_ics_title", title_of("export_ics_title")),
        a("export_xiaoai_title", title_of("export_xiaoai_title")),
    ]
}

/// 课表分享面板动作(ShareScheduleSheet, 基线 :82-83):
/// web_link → native → share → json → ics。
pub fn schedule_share_actions() -> Vec<FormatAction> {
    vec![
        a("export_web_link_title", title_of("export_web_link_title")),
        a("export_native_title", title_of("export_native_title")),
        a("export_share_title", title_of("export_share_title")),
        a("export_json_title", title_of("export_json_title")),
        a("export_ics_title", title_of("export_ics_title")),
    ]
}

/// 作息表分享面板动作(PeriodTableShareSheet, 基线 :77/:87-88): native → json。
pub fn period_share_actions() -> Vec<FormatAction> {
    vec![
        a(
            "period_table_share_native_title",
            title_of("period_table_share_native_title"),
        ),
        a(
            "period_table_share_json_title",
            title_of("period_table_share_json_title"),
        ),
    ]
}
