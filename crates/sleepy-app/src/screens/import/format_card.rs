//! screens-5 导入支持格式卡决策模型 (ImportSheet.kt:1178-1183 ImportFormat,
//! :1097-1175 FormatRow 消费的行序/键)。本层只给枚举与键, 纯决策, 禁 GUI。
//! 行序按页面展示序(对位 :962-994 SupportedFormatsGrouped
//! 的 rows 列表字面量序, 安卓源码里的 private enum class 声明序与此不同,
//! 展示序才是真源)。

/// 支持格式标识 — "支持格式"卡片 6 行, 详情弹窗(本步未画)按它取 strings。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportFormat {
    Plain,
    WakeupShare,
    WakeupJson,
    Ics,
    Csv,
    Html,
}

impl ImportFormat {
    /// 展示序(固定序, 对位 :962-994): PLAIN、WAKEUP_SHARE、WAKEUP_JSON、ICS、CSV、HTML。
    pub const ALL: [ImportFormat; 6] = [
        ImportFormat::Plain,
        ImportFormat::WakeupShare,
        ImportFormat::WakeupJson,
        ImportFormat::Ics,
        ImportFormat::Csv,
        ImportFormat::Html,
    ];

    /// 名称文案键(strings.xml format_*)。
    pub fn name_key(self) -> &'static str {
        match self {
            ImportFormat::Plain => "format_plain",
            ImportFormat::WakeupShare => "format_wakeup_share",
            ImportFormat::WakeupJson => "format_wakeup_json",
            ImportFormat::Ics => "format_ics",
            ImportFormat::Csv => "format_csv",
            ImportFormat::Html => "format_html",
        }
    }

    /// 说明文案键(strings.xml format_*_desc, WAKEUP_SHARE/JSON 分走
    /// format_wakeup_desc/format_json_desc, 非 *_share_desc/*_json_desc)。
    pub fn desc_key(self) -> &'static str {
        match self {
            ImportFormat::Plain => "format_plain_desc",
            ImportFormat::WakeupShare => "format_wakeup_desc",
            ImportFormat::WakeupJson => "format_json_desc",
            ImportFormat::Ics => "format_ics_desc",
            ImportFormat::Csv => "format_csv_desc",
            ImportFormat::Html => "format_html_desc",
        }
    }

    /// 适用场景文案键(strings.xml format_*_when, ImportSheet.kt:1195-1385
    /// FormatDetailDialog 正文首段)。
    pub fn when_key(self) -> &'static str {
        match self {
            ImportFormat::Plain => "format_plain_when",
            ImportFormat::WakeupShare => "format_wakeup_share_when",
            ImportFormat::WakeupJson => "format_wakeup_json_when",
            ImportFormat::Ics => "format_ics_when",
            ImportFormat::Csv => "format_csv_when",
            ImportFormat::Html => "format_html_when",
        }
    }

    /// 识别要求数组键(strings_arrays.rs format_*_spec, resolve_array 消费)。
    pub fn spec_array_key(self) -> &'static str {
        match self {
            ImportFormat::Plain => "format_plain_spec",
            ImportFormat::WakeupShare => "format_wakeup_share_spec",
            ImportFormat::WakeupJson => "format_wakeup_json_spec",
            ImportFormat::Ics => "format_ics_spec",
            ImportFormat::Csv => "format_csv_spec",
            ImportFormat::Html => "format_html_spec",
        }
    }

    /// 示例块文案键(strings.xml format_*_example, desktop_new 自造键:
    /// 基线只读依据无 res 字符串资源访问, 内容按格式语法自拟最小示例,
    /// 待线上核验; 存字面 \n 转义, 画前经 unescape_example 还原)。
    pub fn example_key(self) -> &'static str {
        match self {
            ImportFormat::Plain => "format_plain_example",
            ImportFormat::WakeupShare => "format_wakeup_share_example",
            ImportFormat::WakeupJson => "format_wakeup_json_example",
            ImportFormat::Ics => "format_ics_example",
            ImportFormat::Csv => "format_csv_example",
            ImportFormat::Html => "format_html_example",
        }
    }

    /// dbgTag 后缀(:968-975 import_format#<name>, 安卓枚举常量名)。
    pub fn dbg_name(self) -> &'static str {
        match self {
            ImportFormat::Plain => "PLAIN",
            ImportFormat::WakeupShare => "WAKEUP_SHARE",
            ImportFormat::WakeupJson => "WAKEUP_JSON",
            ImportFormat::Ics => "ICS",
            ImportFormat::Csv => "CSV",
            ImportFormat::Html => "HTML",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_order_matches_user_decree() {
        let dbg: Vec<&str> = ImportFormat::ALL.iter().map(|f| f.dbg_name()).collect();
        assert_eq!(
            dbg,
            ["PLAIN", "WAKEUP_SHARE", "WAKEUP_JSON", "ICS", "CSV", "HTML"]
        );
    }

    #[test]
    fn keys_are_distinct() {
        let mut keys: Vec<&str> = ImportFormat::ALL.iter().map(|f| f.name_key()).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), 6);
    }
}
