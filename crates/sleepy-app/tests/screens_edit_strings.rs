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
                if j + 1 < bytes.len()
                    && bytes[j] == b'$'
                    && (bytes[j + 1] == b's' || bytes[j + 1] == b'd')
                {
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
fn occurrence_strings_all_supported_locales_translate_every_occurrence_string_with_matching_placeholders(
) {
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
// ---- 修复轮 1 P0: 编辑域 en 键值=基线 values-en 逐字(90+ 键全量锁) ----

/// 基线 values-en strings.xml 逐字(缺席键按默认 values 回落), 修复轮 1 生成器核对。
const EDIT_EN: &[(&str, &str)] = &[
    ("edit_course", "Edit Course"),
    ("create_course", "Create Course"),
    ("course_basic_info", "Basic Info"),
    (
        "course_basic_info_sub",
        "Teacher and room are shared; one course can have multiple time slots",
    ),
    ("course_name_required", "Course Name *"),
    ("course_alias", "Alias (optional)"),
    ("course_teacher", "Teacher"),
    ("course_room", "Room"),
    ("course_note", "Note (optional)"),
    ("course_color", "Color"),
    ("change_group_color", "Change group color"),
    ("reset_group_color", "Reset to auto"),
    ("color_group_auto", "Auto (golden angle)"),
    ("group_color_confirm_title", "Change group color"),
    (
        "group_color_confirm_msg",
        "The group color applies to every slot in this course that follows the group color.",
    ),
    ("color_custom_switch", "Custom color"),
    ("course_group_color", "Group color"),
    ("week_range", "Week Range"),
    (
        "week_range_sub",
        "Default week range for the course; use \"Apply to all slots\" to overwrite every slot",
    ),
    ("meeting_slots", "Time Slots"),
    (
        "meeting_slots_sub",
        "A course can have any number of time slots; each can select multiple days",
    ),
    ("slot_n", "Slot %1$d"),
    ("slot_summary_week_single", "Week %1$d"),
    ("slot_summary_week_range", "Weeks %1$d–%2$d"),
    ("slot_summary_period_single", "Period %1$d"),
    (
        "slot_summary_period_range",
        "Periods %1$d–%2$d (%3$d total)",
    ),
    ("slot_summary_time_range", "%1$s–%2$s"),
    ("slot_summary_teacher", "Teacher: %1$s"),
    ("slot_summary_room", "Room: %1$s"),
    ("apply_to_all_slots", "Apply to all slots"),
    ("week_every", "Weekly"),
    ("week_odd", "Odd weeks"),
    ("week_even", "Even weeks"),
    ("week_custom", "By weeks"),
    ("week_pick_summary", "%1$d weeks selected"),
    ("add_slot", "Add time slot"),
    ("save_course", "Save Course"),
    ("delete_course", "Delete Course"),
    (
        "delete_course_confirm",
        "Delete course \"%1$s\"? This cannot be undone.",
    ),
    ("select_at_least_one_day", "Select at least one day"),
    ("delete_slot", "Remove slot"),
    ("start_time", "Start Time"),
    ("end_time", "End Time"),
    (
        "course_name_exists",
        "A course with this name already exists. What would you like to do?",
    ),
    ("course_name_rename", "Rename"),
    ("course_name_modify_existing", "Edit the existing course"),
    ("conflict_detail_title", "Conflicts with existing courses"),
    ("conflict_detail_save_anyway", "Save anyway"),
    ("conflict_detail_go_back", "Go back"),
    (
        "conflict_detail_line",
        "Conflicts with \"%4$s\" — %1$s, period %2$s, %3$s",
    ),
    ("create_course_btn", "Create"),
    ("delete", "Delete"),
    ("confirm_delete", "Confirm Delete"),
    ("select_date", "Select date"),
    ("select_time", "Select time"),
    ("action_confirm", "OK"),
    ("label_from", "From"),
    ("irregular_options_section", "Advanced options"),
    (
        "irregular_options_section_sub",
        "Edge slots / custom times for special scheduling — no need to expand for regular courses",
    ),
    ("edge_node_range", "Period %1$d %2$s – %3$s"),
    ("irregular_node_switch", "Irregular period"),
    (
        "irregular_node_switch_sub",
        "Bind to an edge slot outside the standard grid (period 0 / -1 / N+1)",
    ),
    ("irregular_time_switch", "Irregular time"),
    (
        "irregular_time_switch_sub",
        "Override start/end for this block; may fall entirely outside the slot window",
    ),
    ("irregular_node_pick", "Choose period"),
    ("irregular_node_new", "Period %1$d (new)"),
    ("irregular_node_new_title", "New period %1$d"),
    ("edge_insert_start_label", "Start time"),
    ("edge_insert_end_label", "End time"),
    ("edge_insert_ok", "Add"),
    (
        "irregular_slot_edit_title",
        "Edit default time of period %1$d",
    ),
    ("irregular_duration_label", "Duration (minutes)"),
    ("expand", "Tap to expand"),
    ("collapse", "Tap to collapse"),
    ("accordion_expanded", "Expanded"),
    ("accordion_collapsed", "Collapsed"),
    ("schedule_current_week", "Week %1$d"),
    ("default_table_with_num", "Default %1$d"),
    ("course_name_empty", "Course name is required"),
    ("week_must_be_positive", "Week must be greater than 0"),
    (
        "slot_at_least_one_day",
        "Slot %1$d must have at least one day",
    ),
    (
        "slot_week_order",
        "Slot %1$d start week cannot be after its end week",
    ),
    ("slot_weeks_required", "Slot %1$d needs at least one week"),
    (
        "irregular_node_required",
        "Invalid irregular period in block %1$d; choose again",
    ),
    (
        "slot_start_node_positive",
        "Slot %1$d start period must be greater than 0",
    ),
    (
        "slot_step_positive",
        "Slot %1$d consecutive periods must be greater than 0",
    ),
    (
        "slot_step_exceeds_max",
        "Slot %1$d periods %2$d–%3$d exceed the timetable's max period (%4$d)",
    ),
    (
        "irregular_time_format",
        "Irregular start/end time should be HH:mm format",
    ),
    (
        "irregular_time_order",
        "Irregular start time must be before end time",
    ),
    ("fix_issues_first", "Please fix these issues first"),
    ("more_unexpanded", "%1$d more unexpanded"),
];

/// 修复轮 2 P1: 绘制层新消费键的值锁 — edge_node_label 基线 values:1094 / values-en:1047。
#[test]
fn edit_paint_consumed_edge_node_label_resolves_verbatim_in_both_locales() {
    assert_eq!(resolve_string("edge_node_label"), "第 %1$d 节");
    assert_eq!(
        resolve_string_locale("edge_node_label", "en"),
        "Period %1$d"
    );
    // 填充后禁裸键: 两档都必须含节次号。
    let zh = resolve_string("edge_node_label").replace("%1$d", "13");
    let en = resolve_string_locale("edge_node_label", "en").replace("%1$d", "13");
    assert!(
        zh.contains("13") && !zh.contains("edge_node_label"),
        "zh 裸键上屏: {zh}"
    );
    assert!(
        en.contains("13") && !en.contains("edge_node_label"),
        "en 裸键上屏: {en}"
    );
}

#[test]
fn edit_domain_strings_en_values_match_baseline_verbatim() {
    for (key, expected) in EDIT_EN {
        let actual = resolve_string_locale(key, "en");
        assert_eq!(&actual, expected, "values-en/{key} 必须逐字英文");
    }
}
