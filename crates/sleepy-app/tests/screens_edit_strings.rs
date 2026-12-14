//! 课程编辑批义务 2: OccurrenceStringsTest.kt(48 行)逐字搬入。
//! 基线六 locale XML 校验按控制器裁决折算为 render/strings.rs 单点
//! 键存在 + 占位符一致性锁(桌面运行时 zh-CN/en 两档, 六 locale 全量
//! 归 CI 资源面, 报告记档)。断言口径逐字对基线:
//! - edge_node_range 格式化后必须同时含节次号与起止时间;
//! - 每个 occurrence 键非空白、无重复、zh/en 占位符多重集一致。

use sleepy_app::render::strings::{resolve_string, resolve_string_locale};

/// 基线 occurrence_strings.xml 全键(values 目录逐字核对, 40 键)。
const OCCURRENCE_KEYS: &[&str] = &[
    "occurrence_add_title",
    "occurrence_add_more",
    "occurrence_adjust",
    "occurrence_delete",
    "occurrence_delete_title",
    "occurrence_save",
    "occurrence_busy",
    "occurrence_date",
    "occurrence_node",
    "occurrence_step",
    "occurrence_custom_time",
    "occurrence_start",
    "occurrence_end",
    "occurrence_invalid_date",
    "occurrence_invalid_nodes",
    "occurrence_invalid_time",
    "occurrence_transfer_changed",
    "occurrence_stale",
    "occurrence_save_failed",
    "occurrence_move_confirm_title",
    "occurrence_span_confirm_title",
    "occurrence_change_confirm_message",
    "occurrence_destination_title",
    "occurrence_destination_message",
    "occurrence_direct",
    "occurrence_overwritten_title",
    "occurrence_overwritten_message",
    "occurrence_direct_anyway",
    "occurrence_follow_transfer",
    "occurrence_transfer_title",
    "occurrence_transfer_message",
    "occurrence_continue",
    "occurrence_table_changed",
    "occurrence_fixed_single_day",
    "occurrence_draft_stale",
    "occurrence_save_error_title",
    "occurrence_add_cell",
    "occurrence_quick_add",
    "occurrence_quick_add_start",
    "occurrence_quick_add_end",
];

/// 基线 Regex("%[1-9][0-9]*\\$[sd]") 的逐字符扫描等价物。
fn placeholders(value: &str) -> Vec<String> {
    let bytes = value.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let mut j = i + 1;
            let start_digits = j;
            if j < bytes.len() && bytes[j] >= b'1' && bytes[j] <= b'9' {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                if j + 1 < bytes.len() && bytes[j] == b'$' && (bytes[j + 1] == b's' || bytes[j + 1] == b'd') {
                    out.push(value[i..=j + 1].to_string());
                    i = j + 2;
                    continue;
                }
            }
            let _ = start_digits;
        }
        i += 1;
    }
    out.sort();
    out
}

/// 基线 String.format(Locale.ROOT, format, 13, "17:50", "18:35") 位置占位填充。
fn format_edge_node_range(template: &str) -> String {
    template
        .replace("%1$d", "13")
        .replace("%2$s", "17:50")
        .replace("%3$s", "18:35")
}

#[test]
fn occurrence_strings_edge_node_range_formats_the_node_and_both_times_in_every_locale() {
    for locale in ["zh-CN", "en"] {
        let template = resolve_string_locale("edge_node_range", locale);
        let label = format_edge_node_range(&template);
        for needle in ["13", "17:50", "18:35"] {
            assert!(label.contains(needle), "{locale}: {label}");
        }
    }
}

#[test]
fn occurrence_strings_all_supported_locales_translate_every_occurrence_string_with_matching_placeholders() {
    let mut seen = std::collections::HashSet::new();
    for key in OCCURRENCE_KEYS {
        assert!(seen.insert(*key), "duplicate resource name: {key}");
    }
    for key in OCCURRENCE_KEYS {
        let base = resolve_string(key);
        assert_ne!(&base, key, "values/{key} 缺键(裸键上屏)");
        assert!(!base.trim().is_empty(), "values/{key} is blank");
        let translated = resolve_string_locale(key, "en");
        assert_ne!(&translated, key, "values-en/{key} 缺键(裸键上屏)");
        assert!(!translated.trim().is_empty(), "values-en/{key} is blank");
        assert_eq!(
            placeholders(&base),
            placeholders(&translated),
            "en/{key} has incompatible placeholders"
        );
    }
}