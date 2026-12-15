//! app-closeout 义务 2: TimeSlotEditor/SmartPeriodEditor 消费键存在性+逐字值锁。
//! 真源 values-zh-rCN / values-en strings.xml(b356e2349), 43 键逐字。
//! smart_period_* 四键真源 = smart_period_validation_strings.xml:3-6。

use sleepy_app::render::strings::{resolve_string, resolve_string_locale};

/// (键, zh 逐字, en 逐字)。
const EDITOR_KEYS: &[(&str, &str, &str)] = &[
    ("mode_manual", "手动模式", "Manual mode"),
    ("mode_auto", "自动模式", "Auto mode"),
    ("edit_period_input", "输入", "Input"),
    ("edit_period_duration_label", "每节时长", "Per-period duration"),
    ("edit_period_total_label", "总节数", "Total periods"),
    ("unit_minutes", "分钟", "minutes"),
    ("unit_periods", "节", "periods"),
    ("edit_period_first_start", "第一节开始", "First period starts"),
    ("short_duration", "短课时", "Short duration"),
    ("long_duration", "长课时", "Long duration"),
    ("short_break", "小课间", "Short break"),
    ("long_break", "大课间", "Long break"),
    ("duration_assign_hint", "课程时长分配（点击切换）", "Duration assignment (tap to toggle)"),
    ("break_assign_hint", "课间分配（点击切换）", "Break assignment (tap to toggle)"),
    ("preview", "预览", "Preview"),
    ("add_period", "添加一节", "Add period"),
    ("n_periods", "%1$d 节课", "%1$d periods"),
    ("add_label", "添加%1$s", "Add %1$s"),
    ("empty_placeholder", "(空)", "(Empty)"),
    ("period_time_range", "第%1$s节  %2$s ~ %3$s", "Period %1$s  %2$s ~ %3$s"),
    ("duration_period_n", "%1$d 分钟 %2$s", "%1$d min %2$s"),
    ("break_continuous_0", "  ↓ 0 分钟连续", "  ↓ 0 min continuous"),
    ("break_continuous_n", "  ↓ %1$d 分钟 %2$s", "  ↓ %1$d min %2$s"),
    ("break_min_two_periods", "总节数至少 2 节才能分配课间", "Need at least 2 periods to assign breaks"),
    ("duration_min_one_period", "至少 1 节才能分配课程时长", "Need at least 1 period to assign durations"),
    ("smart_period_invalid_start", "第一节开始时间需为 00:00–23:59，此次修改未应用。", "The first period must start between 00:00 and 23:59. This change was not applied."),
    ("smart_period_invalid_count", "总节数需在 1–1439 之间，并能排入当天，此次修改未应用。", "Use 1–1439 periods that fit within the day. This change was not applied."),
    ("smart_period_invalid_duration", "每节时长必须大于 0，课间不能小于 0，此次修改未应用。", "Period lengths must be positive and breaks cannot be negative. This change was not applied."),
    ("smart_period_exceeds_day", "课程与课间必须在当天 23:59 前结束，此次修改未应用，请减少节数、时长或课间。", "Periods and breaks must finish by 23:59 on the same day. This change was not applied; reduce the count, lengths, or breaks."),
    ("timeslot_row_blank_hint", "空白行可拖到任意位置", "Blank rows can move anywhere"),
    ("start_label", "开始", "Start"),
    ("end_label", "结束", "End"),
    ("delete_period", "删除此节", "Delete this period"),
];

#[test]
fn android_time_slot_editor_keys_resolve_zh_verbatim() {
    for (key, zh, _) in EDITOR_KEYS {
        assert_eq!(*zh, resolve_string(key), "zh 逐字: {key}");
    }
}

#[test]
fn android_time_slot_editor_keys_resolve_en_verbatim() {
    for (key, _, en) in EDITOR_KEYS {
        assert_eq!(*en, resolve_string_locale(key, "en"), "en 逐字: {key}");
    }
}
