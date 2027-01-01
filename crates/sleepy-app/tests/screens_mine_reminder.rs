//! 提醒设置页契约 (screens-4 批, 单元 5b)。
//! 安卓对照: ReminderInlineScopeContractTest.java (行序: master → attention →
//! TableReminderCard 一次 → if(masterEnabled) → beforeClass; 页面无 onOpenTableReminder),
//! TableReminderSettingsTest.kt (DAO SQL 归数据层, 此处只锁行联动)。
//! 基线证据: ReminderScreen.kt:540-565 (onMasterToggle: 关只写 master+cancelAll,
//! 不覆写子开关), :582-636 (master/attention/TableReminderCard),
//! :638-1001 (master 门控 beforeClass 卡: 分钟过滤 :693-700, debounce :341-348,
//! 形态互斥 :735-751 切回横幅 requestStop, fluid 字段 :787-813),
//! :1003-1084 (daily 卡: today/tomorrow 开关+时间行+预览),
//! :1087-1190 (dateRules 卡恒在: off 显示 inactive, on 四子开关 enabled=dateRulesEnabled
//! + advanced 按钮), :1192-1217 (master 门控 classDnd), :1222-1229 (reliability 恒在),
//!   :1288-1296 (时间选择器初值回退 7/22, %02d 格式化),
//!   :110-244 (预览数据: 排序 startTime?:MAX 再 startNode, 下节课搜索窗
//!   maxWeek.coerceAtLeast(1)*7+7, 今日候选须 start>now, ifBlank 回退/teacher trim)。

use chrono::{NaiveDate, NaiveTime};
use sleepy_app::screens::mine::settings::reminder::{
    attention_visible, before_class_card_rows, build_before_class_preview_text,
    build_daily_preview_text, class_dnd_toggle, daily_card_rows, date_rules_card_rows,
    debounce_minutes, filter_minutes_input, master_toggle_off, master_toggle_on,
    parse_hhmm_own_time, picker_confirm_text, picker_initial, preview_course_start_time,
    reminder_page_rows, select_mode, short_date_slash, sort_preview_courses, DailyTimeTarget,
    MasterOnOutcome, MinutesAccept, ModeSelection, ReminderCourseInput, ReminderDayPreview,
    ReminderGatesSnapshot, ReminderPageRowKind, FLUID_FIELD_OPTIONS,
};
use sleepy_core::time_table::NodeTime;

fn gates_all_on() -> ReminderGatesSnapshot {
    ReminderGatesSnapshot {
        master_enabled: true,
        before_class_enabled: true,
        fluid_enabled: true,
        daily_enabled: true,
        date_rules_enabled: true,
        class_dnd_enabled: true,
    }
}

#[test]
fn page_row_order_master_attention_table_card_before_daily_rules_dnd_reliability() {
    // ReminderInlineScopeContractTest: TableReminderCard 恰一次且带实时 master 开关。
    let rows = reminder_page_rows(&gates_all_on(), true);
    let keys: Vec<&str> = rows.iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        vec![
            "reminder_master",
            "settings_reminder_permissions_attention",
            "settings_table_reminder_scope",
            "reminder_before_class",
            "reminder_daily",
            "reminder_date_rules",
            "reminder_class_dnd",
            "reminder_permissions",
        ]
    );
    let table = rows
        .iter()
        .find(|r| r.key == "settings_table_reminder_scope")
        .unwrap();
    assert_eq!(
        table.kind,
        ReminderPageRowKind::TableReminderCard {
            master_enabled: true
        }
    );
    // 页面不导航去旧 TableReminderScreen (无 onOpenTableReminder 入口)。
    assert!(rows.iter().all(|r| r.kind != ReminderPageRowKind::Navigate));
}

#[test]
fn master_off_hides_before_daily_dnd_but_keeps_table_card_and_rules() {
    let gates = ReminderGatesSnapshot {
        master_enabled: false,
        ..gates_all_on()
    };
    let rows = reminder_page_rows(&gates, false);
    let keys: Vec<&str> = rows.iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        vec![
            "reminder_master",
            "settings_table_reminder_scope",
            "reminder_date_rules",
            "reminder_permissions",
        ]
    );
    let table = rows
        .iter()
        .find(|r| r.key == "settings_table_reminder_scope")
        .unwrap();
    assert_eq!(
        table.kind,
        ReminderPageRowKind::TableReminderCard {
            master_enabled: false
        }
    );
}

#[test]
fn attention_banner_only_when_snapshot_degraded() {
    // :620 reliabilitySnapshot?.let { !notif || !exactAlarm } == true; null 不显示。
    assert!(!attention_visible(None));
    assert!(!attention_visible(Some((true, true))));
    assert!(attention_visible(Some((false, true))));
    assert!(attention_visible(Some((true, false))));
    assert!(attention_visible(Some((false, false))));
}

#[test]
fn master_off_writes_only_master_and_cancels_without_touching_children() {
    // :555-564 关 master 不覆写子开关, 重开后 daily/beforeClass 配置保留。
    let effect = master_toggle_off();
    assert!(!effect.persist_master);
    assert!(effect.cancel_all);
    assert!(!effect.request_reschedule);
    assert!(effect.child_writes.is_empty());
}

#[test]
fn master_on_with_permission_persists_and_reschedules() {
    let outcome = master_toggle_on(true);
    assert_eq!(outcome, MasterOnOutcome::PersistAndReschedule);
}

#[test]
fn master_on_without_permission_requests_it_then_result_decides() {
    // :548-554 未授权 → requestNotificationPermission(enableReminders=true);
    // :371-375 granted → 写 prefs+重排, denied → 写 false。
    assert_eq!(master_toggle_on(false), MasterOnOutcome::RequestPermission);
    use sleepy_app::screens::mine::settings::reminder::permission_result;
    let granted = permission_result(true);
    assert!(granted.persist_master);
    assert!(granted.request_reschedule);
    let denied = permission_result(false);
    assert!(!denied.persist_master);
    assert!(!denied.request_reschedule);
}

#[test]
fn minutes_filter_keeps_only_digits_and_accepts_up_to_999() {
    // :693-700 digits.isEmpty → ""; v = toIntOrNull ?: 0; v<=999 才收。
    assert_eq!(
        filter_minutes_input("1a2b", "10"),
        MinutesAccept::Accepted("12".into())
    );
    assert_eq!(
        filter_minutes_input("abc", "10"),
        MinutesAccept::Accepted("".into())
    );
    assert_eq!(
        filter_minutes_input("999", "10"),
        MinutesAccept::Accepted("999".into())
    );
    assert_eq!(filter_minutes_input("1000", "10"), MinutesAccept::Rejected);
    // 溢出 toIntOrNull=null → 0 → <=999 收 (基线缺陷保留: 超长数字串反而清空为原串)。
    assert_eq!(
        filter_minutes_input("99999999999999", "10"),
        MinutesAccept::Accepted("99999999999999".into())
    );
    // 全角数字 Char.isDigit=true (BMP Nd), java parseInt 接受。
    assert_eq!(
        filter_minutes_input("１２", "10"),
        MinutesAccept::Accepted("１２".into())
    );
    // 代理对数字非 BMP Nd → 过滤后为空 → 清空。
    assert_eq!(
        filter_minutes_input("𝟏𝟐", "10"),
        MinutesAccept::Accepted("".into())
    );
}

#[test]
fn debounce_coerces_into_1_999_and_skips_blank_or_unparseable() {
    // :341-348 isBlank 早退; delay(500); toIntOrNull?.coerceIn(1,999)。
    assert_eq!(debounce_minutes(""), None);
    assert_eq!(debounce_minutes("  "), None);
    assert_eq!(debounce_minutes("\u{2003}"), None);
    assert_eq!(debounce_minutes("0"), Some(1));
    assert_eq!(debounce_minutes("10"), Some(10));
    assert_eq!(debounce_minutes("999"), Some(999));
    // 溢出串: toIntOrNull=null → 早退不落库。
    assert_eq!(debounce_minutes("99999999999999"), None);
    // 全角 "１２" parseInt=12。
    assert_eq!(debounce_minutes("１２"), Some(12));
}

#[test]
fn mode_options_order_banner_then_fluid_and_switch_stops_fluid_service() {
    // :735-751 互斥分段; mode != beforeClassMode 才动作, 切回横幅 requestStop。
    use sleepy_app::screens::mine::settings::reminder::mode_options;
    let opts = mode_options();
    let keys: Vec<&str> = opts.iter().map(|o| o.0).collect();
    assert_eq!(keys, vec!["banner", "fluid"]);
    let switch = select_mode("banner", "fluid");
    assert_eq!(
        switch,
        ModeSelection::Changed {
            persist_mode: "fluid",
            fluid_enabled: true,
            request_stop: true
        }
    );
    let back = select_mode("fluid", "banner");
    assert_eq!(
        back,
        ModeSelection::Changed {
            persist_mode: "banner",
            fluid_enabled: false,
            request_stop: true
        }
    );
    assert_eq!(select_mode("fluid", "fluid"), ModeSelection::Unchanged);
}

#[test]
fn fluid_field_options_order_name_time_room_countdown_and_label_fallback() {
    // :799-804 下拉序 name/time/room/countdown; fluidPrimaryLabel else → room。
    let keys: Vec<&str> = FLUID_FIELD_OPTIONS.iter().map(|o| o.0).collect();
    assert_eq!(keys, vec!["name", "time", "room", "countdown"]);
    let labels: Vec<String> = FLUID_FIELD_OPTIONS
        .iter()
        .map(|o| sleepy_app::render::strings::resolve_string(o.1))
        .collect();
    assert_eq!(labels, vec!["课程名称", "上课时间", "上课地点", "倒计时"]);
    use sleepy_app::screens::mine::settings::reminder::fluid_primary_label;
    assert_eq!(
        sleepy_app::render::strings::resolve_string(fluid_primary_label("name")),
        "课程名称"
    );
    assert_eq!(
        sleepy_app::render::strings::resolve_string(fluid_primary_label("time")),
        "上课时间"
    );
    assert_eq!(
        sleepy_app::render::strings::resolve_string(fluid_primary_label("countdown")),
        "倒计时"
    );
    assert_eq!(
        sleepy_app::render::strings::resolve_string(fluid_primary_label("room")),
        "上课地点"
    );
    assert_eq!(
        sleepy_app::render::strings::resolve_string(fluid_primary_label("garbage")),
        "上课地点"
    );
}

#[test]
fn before_class_card_rows_expand_minutes_preview_mode_then_fluid_block() {
    let off = before_class_card_rows(false, "banner", false);
    let keys: Vec<&str> = off.iter().map(|r| r.key).collect();
    assert_eq!(keys, vec!["reminder_before_class_toggle"]);
    let on_banner = before_class_card_rows(true, "banner", false);
    let keys: Vec<&str> = on_banner.iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        vec![
            "reminder_before_class_toggle",
            "reminder_before_minutes",
            "reminder_before_class_preview",
            "reminder_mode",
        ]
    );
    // fluid 由独立 fluidEnabled 偏好驱动 (:787), 与 mode 联动写入 (:744)。
    let on_fluid = before_class_card_rows(true, "fluid", true);
    let keys: Vec<&str> = on_fluid.iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        vec![
            "reminder_before_class_toggle",
            "reminder_before_minutes",
            "reminder_before_class_preview",
            "reminder_mode",
            "reminder_fluid_fields",
            "reminder_fluid_test",
        ]
    );
}

#[test]
fn daily_card_rows_expand_today_time_preview_then_tomorrow() {
    let off = daily_card_rows(false);
    let keys: Vec<&str> = off.iter().map(|r| r.key).collect();
    assert_eq!(keys, vec!["reminder_daily_toggle"]);
    let on = daily_card_rows(true);
    let keys: Vec<&str> = on.iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        vec![
            "reminder_daily_toggle",
            "reminder_daily_today_toggle",
            "reminder_daily_today_time",
            "reminder_daily_today_preview",
            "reminder_tomorrow_toggle",
            "reminder_tomorrow_time",
            "reminder_tomorrow_preview",
        ]
    );
}

#[test]
fn date_rules_off_shows_inactive_on_shows_four_children_enabled_and_advanced() {
    // :1120-1187 off → inactive 文案; on → 四子开关 enabled=dateRulesEnabled + 按钮。
    let off = date_rules_card_rows(false);
    let keys: Vec<&str> = off.iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        vec!["reminder_date_rules_toggle", "reminder_date_rules_inactive"]
    );
    let on = date_rules_card_rows(true);
    let keys: Vec<&str> = on.iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        vec![
            "reminder_date_rules_toggle",
            "reminder_date_rules_advanced_subtitle",
            "reminder_date_rules_public_holiday",
            "reminder_date_rules_transfer_holiday",
            "reminder_date_rules_makeup_workday",
            "reminder_date_rules_ordinary_weekend",
            "reminder_date_rules_advanced_button",
        ]
    );
    for key in [
        "reminder_date_rules_public_holiday",
        "reminder_date_rules_transfer_holiday",
        "reminder_date_rules_makeup_workday",
        "reminder_date_rules_ordinary_weekend",
    ] {
        let row = on.iter().find(|r| r.key == key).unwrap();
        assert_eq!(row.enabled, Some(true));
    }
    let button = on
        .iter()
        .find(|r| r.key == "reminder_date_rules_advanced_button")
        .unwrap();
    assert_eq!(
        button.kind,
        sleepy_app::screens::mine::settings::reminder::ReminderSubRowKind::AdvancedButton
    );
}

#[test]
fn class_dnd_on_without_policy_access_launches_settings_instead_of_persisting() {
    // :1199-1215 on 且未授权 → policyLauncher; off 或已授权 → 直接写。
    use sleepy_app::screens::mine::settings::reminder::ClassDndOutcome;
    assert_eq!(
        class_dnd_toggle(true, false),
        ClassDndOutcome::LaunchPolicySettings
    );
    assert_eq!(class_dnd_toggle(true, true), ClassDndOutcome::Persist(true));
    assert_eq!(
        class_dnd_toggle(false, false),
        ClassDndOutcome::Persist(false)
    );
    // 系统页回跳: 以实际授权状态落定 (:356-363)。
    use sleepy_app::screens::mine::settings::reminder::policy_access_result;
    assert_eq!(policy_access_result(true), ClassDndOutcome::Persist(true));
    assert_eq!(policy_access_result(false), ClassDndOutcome::Persist(false));
}

#[test]
fn picker_initial_falls_back_to_7_today_22_tomorrow_and_formats_two_digits() {
    // :1288-1296 parts.getOrNull(n)?.toIntOrNull() ?: 默认。
    assert_eq!(picker_initial("08:30", DailyTimeTarget::Today), (8, 30));
    assert_eq!(picker_initial("", DailyTimeTarget::Today), (7, 0));
    assert_eq!(
        picker_initial("garbage", DailyTimeTarget::Tomorrow),
        (22, 0)
    );
    assert_eq!(picker_initial("9:5", DailyTimeTarget::Today), (9, 5));
    // %02d 格式化 (:1299-1301)。
    assert_eq!(picker_confirm_text(7, 5), "07:05");
    assert_eq!(picker_confirm_text(22, 0), "22:00");
}

#[test]
fn course_start_time_prefers_own_time_then_node_lookup() {
    // :180-187 ownTime && startTime.isNotBlank → H:mm parse (失败 null);
    // 否则 nodes.find{node==startNode}?.start。
    let nodes = vec![NodeTime {
        node: 1,
        start: NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
        end: NaiveTime::from_hms_opt(8, 45, 0).unwrap(),
    }];
    let mut course = ReminderCourseInput {
        course_name: "高数".into(),
        room: "A101".into(),
        teacher: "张三".into(),
        start_node: 1,
        own_time: true,
        start_time: "9:30".into(),
    };
    assert_eq!(
        preview_course_start_time(&course, &nodes),
        Some(NaiveTime::from_hms_opt(9, 30, 0).unwrap())
    );
    course.start_time = "  ".into();
    assert_eq!(
        preview_course_start_time(&course, &nodes),
        Some(NaiveTime::from_hms_opt(8, 0, 0).unwrap()),
        "isBlank 的自有时间回落节次表"
    );
    course.own_time = false;
    assert_eq!(
        preview_course_start_time(&course, &nodes),
        Some(NaiveTime::from_hms_opt(8, 0, 0).unwrap())
    );
    course.start_node = 9;
    assert_eq!(preview_course_start_time(&course, &nodes), None);
    course.start_node = 1;
    course.own_time = true;
    course.start_time = "25:00".into();
    assert_eq!(
        preview_course_start_time(&course, &nodes),
        None,
        "非法 H:mm 解析失败即 null"
    );
    assert_eq!(
        parse_hhmm_own_time("9:5"),
        Some(NaiveTime::from_hms_opt(9, 5, 0).unwrap())
    );
}

#[test]
fn preview_sort_is_start_time_null_last_then_start_node() {
    // :141 compareBy { startTime ?: LocalTime.MAX }.thenBy { startNode }。
    let nodes = vec![
        NodeTime {
            node: 1,
            start: NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
            end: NaiveTime::from_hms_opt(8, 45, 0).unwrap(),
        },
        NodeTime {
            node: 3,
            start: NaiveTime::from_hms_opt(10, 0, 0).unwrap(),
            end: NaiveTime::from_hms_opt(10, 45, 0).unwrap(),
        },
    ];
    let a = ReminderCourseInput {
        course_name: "晚课".into(),
        room: String::new(),
        teacher: String::new(),
        start_node: 3,
        own_time: false,
        start_time: String::new(),
    };
    let b = ReminderCourseInput {
        course_name: "无时间".into(),
        room: String::new(),
        teacher: String::new(),
        start_node: 1,
        own_time: true,
        start_time: "99:99".into(),
    };
    let c = ReminderCourseInput {
        course_name: "早课".into(),
        room: String::new(),
        teacher: String::new(),
        start_node: 1,
        own_time: false,
        start_time: String::new(),
    };
    let sorted = sort_preview_courses(vec![a.clone(), b.clone(), c.clone()], &nodes);
    let names: Vec<&str> = sorted.iter().map(|c| c.course_name.as_str()).collect();
    assert_eq!(
        names,
        vec!["早课", "晚课", "无时间"],
        "null 时间按 MAX 沉底"
    );
    // 同 start 时间按 startNode 次序。
    let d = ReminderCourseInput {
        course_name: "同刻低节".into(),
        room: String::new(),
        teacher: String::new(),
        start_node: 1,
        own_time: true,
        start_time: "8:00".into(),
    };
    let e = ReminderCourseInput {
        course_name: "同刻高节".into(),
        room: String::new(),
        teacher: String::new(),
        start_node: 3,
        own_time: true,
        start_time: "8:00".into(),
    };
    let sorted = sort_preview_courses(vec![e, d], &nodes);
    assert_eq!(sorted[0].course_name, "同刻低节");
}

fn day_preview(
    date: NaiveDate,
    courses: Vec<ReminderCourseInput>,
    nodes: &[NodeTime],
) -> ReminderDayPreview {
    ReminderDayPreview::from_courses(date, courses, nodes)
}

#[test]
fn daily_preview_text_uses_ifblank_fallbacks_and_trimmed_teacher() {
    // :191-219 courseName.ifBlank→课程, room.ifBlank→未知教室,
    // teacher.trim().takeIf{isNotEmpty}→"，老师：X" 否则空串。
    let nodes = vec![NodeTime {
        node: 1,
        start: NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
        end: NaiveTime::from_hms_opt(8, 45, 0).unwrap(),
    }];
    let date = NaiveDate::from_ymd_opt(2026, 9, 1).unwrap(); // 周二
    let course = ReminderCourseInput {
        course_name: "高等数学".into(),
        room: "A101".into(),
        teacher: "  张三  ".into(),
        start_node: 1,
        own_time: false,
        start_time: String::new(),
    };
    let day = day_preview(date, vec![course], &nodes);
    let text = build_daily_preview_text(&day, "reminder_preview_today_date");
    assert_eq!(
        text,
        "示例：今日 9/1（周二），您有 1 节课。第一节课是「高等数学」，于 08:00 在 A101 上课，老师：张三"
    );
    // ifBlank 回退 + teacher 全空白省略。U+2003 属 JDK 空白 (core grammar 单点)。
    let blank = ReminderCourseInput {
        course_name: "\u{2003}".into(),
        room: " ".into(),
        teacher: "\u{2003}".into(),
        start_node: 1,
        own_time: false,
        start_time: String::new(),
    };
    let day = day_preview(date, vec![blank], &nodes);
    let text = build_daily_preview_text(&day, "reminder_preview_tomorrow_date");
    assert_eq!(
        text,
        "示例：明日 9/1（周二），您有 1 节课。第一节课是「课程」，于 08:00 在 未知教室 上课"
    );
    // 无课 → no_course 文案。
    let empty = day_preview(date, vec![], &nodes);
    assert_eq!(
        build_daily_preview_text(&empty, "reminder_preview_today_date"),
        "示例：今日 9/1（周二），暂无课程。"
    );
}

#[test]
fn daily_preview_text_english_locale_uses_english_templates() {
    // 英文下: 今日/明日/无课程三种文案都应是英文, 课前见下一测试。
    use sleepy_app::screens::mine::settings::reminder::build_daily_preview_text_locale;
    let nodes = vec![NodeTime {
        node: 1,
        start: NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
        end: NaiveTime::from_hms_opt(8, 45, 0).unwrap(),
    }];
    let date = NaiveDate::from_ymd_opt(2026, 9, 1).unwrap(); // Tuesday
    let course = ReminderCourseInput {
        course_name: "Calculus".into(),
        room: "A101".into(),
        teacher: "  John  ".into(),
        start_node: 1,
        own_time: false,
        start_time: String::new(),
    };
    let day = day_preview(date, vec![course], &nodes);
    let text = build_daily_preview_text_locale(&day, "reminder_preview_today_date", "en");
    assert_eq!(
        text,
        "Example: Today, 9/1 (Tue) — 1 classes. First class: Calculus at 08:00 in A101, Teacher: John"
    );
    let tomorrow_text =
        build_daily_preview_text_locale(&day, "reminder_preview_tomorrow_date", "en");
    assert_eq!(
        tomorrow_text,
        "Example: Tomorrow, 9/1 (Tue) — 1 classes. First class: Calculus at 08:00 in A101, Teacher: John"
    );
    let empty = day_preview(date, vec![], &nodes);
    let no_course = build_daily_preview_text_locale(&empty, "reminder_preview_today_date", "en");
    assert_eq!(no_course, "Example: Today, 9/1 (Tue) — no classes.");
    // 课程名恰好是 "%1$s" 字样时原样显示, 不被当占位符二次替换。
    let literal_percent = ReminderCourseInput {
        course_name: "%1$s".into(),
        room: "A101".into(),
        teacher: String::new(),
        start_node: 1,
        own_time: false,
        start_time: String::new(),
    };
    let day_literal = day_preview(date, vec![literal_percent], &nodes);
    let literal_text =
        build_daily_preview_text_locale(&day_literal, "reminder_preview_today_date", "en");
    assert_eq!(
        literal_text,
        "Example: Today, 9/1 (Tue) — 1 classes. First class: %1$s at 08:00 in A101"
    );
}

#[test]
fn before_class_preview_uses_next_class_or_no_course_text() {
    use sleepy_app::screens::mine::settings::reminder::{
        ReminderCoursePreview, ReminderSchedulePreview,
    };
    let date = NaiveDate::from_ymd_opt(2026, 9, 2).unwrap(); // 周三
    let course = ReminderCourseInput {
        course_name: "线性代数".into(),
        room: "B202".into(),
        teacher: String::new(),
        start_node: 1,
        own_time: true,
        start_time: "10:00".into(),
    };
    let preview = ReminderSchedulePreview {
        today: day_preview(date, vec![], &[]),
        tomorrow: day_preview(date, vec![], &[]),
        next_class: Some(ReminderCoursePreview {
            date,
            course,
            start_time: "10:00".into(),
        }),
    };
    assert_eq!(
        build_before_class_preview_text(&preview),
        "示例：9/2（周三），下节课是「线性代数」，于 10:00 在 B202 上课"
    );
    let none = ReminderSchedulePreview {
        next_class: None,
        ..preview
    };
    assert_eq!(
        build_before_class_preview_text(&none),
        "示例：未来没有可提醒的课程。"
    );
}

#[test]
fn before_class_preview_english_locale_uses_english_templates() {
    use sleepy_app::screens::mine::settings::reminder::{
        build_before_class_preview_text_locale, ReminderCoursePreview, ReminderSchedulePreview,
    };
    let date = NaiveDate::from_ymd_opt(2026, 9, 2).unwrap(); // Wednesday
    let course = ReminderCourseInput {
        course_name: "Linear Algebra".into(),
        room: "B202".into(),
        teacher: String::new(),
        start_node: 1,
        own_time: true,
        start_time: "10:00".into(),
    };
    let preview = ReminderSchedulePreview {
        today: day_preview(date, vec![], &[]),
        tomorrow: day_preview(date, vec![], &[]),
        next_class: Some(ReminderCoursePreview {
            date,
            course,
            start_time: "10:00".into(),
        }),
    };
    assert_eq!(
        build_before_class_preview_text_locale(&preview, "en"),
        "Example: 9/2 (Wed) — next class: Linear Algebra at 10:00 in B202"
    );
    let none = ReminderSchedulePreview {
        next_class: None,
        ..preview
    };
    assert_eq!(
        build_before_class_preview_text_locale(&none, "en"),
        "Example: No upcoming classes to remind you about."
    );
}

#[test]
fn next_class_search_window_and_today_future_filter() {
    // :157 searchDays = maxWeek.coerceAtLeast(1)*7+7; :163 offset==0 须 start>now。
    use sleepy_app::screens::mine::settings::reminder::{find_next_class, preview_search_days};
    assert_eq!(preview_search_days(0), 14);
    assert_eq!(preview_search_days(18), 133);
    let nodes = vec![NodeTime {
        node: 1,
        start: NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
        end: NaiveTime::from_hms_opt(8, 45, 0).unwrap(),
    }];
    let today = NaiveDate::from_ymd_opt(2026, 9, 1).unwrap();
    let course = ReminderCourseInput {
        course_name: "高数".into(),
        room: String::new(),
        teacher: String::new(),
        start_node: 1,
        own_time: false,
        start_time: String::new(),
    };
    let now = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
    // 今日 8:00 已过 → 跳明天 (courses_on 回调按日期给课)。
    let found = find_next_class(
        today,
        now,
        18,
        // 每个日期都排这门课(原写法 today 与其余日期两分支相同)。
        |_| vec![course.clone()],
        &nodes,
    );
    let next = found.expect("明天有课");
    assert_eq!(next.date, today.succ_opt().unwrap());
    // 今日 7:00 未过 → 今天命中。
    let now_early = NaiveTime::from_hms_opt(7, 0, 0).unwrap();
    let found = find_next_class(today, now_early, 18, |_| vec![course.clone()], &nodes);
    assert_eq!(found.unwrap().date, today);
    // 无 start 时间的课被 mapNotNull 滤掉。
    let no_time = ReminderCourseInput {
        start_node: 9,
        ..course.clone()
    };
    let found = find_next_class(today, now_early, 0, |_| vec![no_time.clone()], &nodes);
    assert!(found.is_none());
}

#[test]
fn short_date_slash_has_no_leading_zeros() {
    // DateUtils.kt:118 "${monthValue}/${dayOfMonth}"。
    let d = NaiveDate::from_ymd_opt(2026, 1, 5).unwrap();
    assert_eq!(short_date_slash(d), "1/5");
    let d = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
    assert_eq!(short_date_slash(d), "12/25");
}
