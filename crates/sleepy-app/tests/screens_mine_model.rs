//! 我的页结构契约 (screens-4 批, 单元 1)。
//! 安卓对照: MineSettingsNavigationContractTest.kt (8 入口顺序+图标+disclosure+课表设置路由),
//! SettingsNavigationStructureTest.java#mineEntriesFollowApprovedOrder (三标题四卡顺序)。
//! 基线证据: MineScreen.kt:100-111 (summaries), :129-142 (header), :145-157 (StatsCard),
//! :159-247 (三分组), :249-262 (关于卡), :272-286 (Stats 三列)。
//! 顺序锁顺序本身: 断言完整序列相等, 不只断言存在性。

use sleepy_app::screens::mine::model::{build_mine_view_model, MineCourse, MineInput, MineRoute};

fn course(name: &str, group_id: i64) -> MineCourse {
    MineCourse {
        course_name: name.to_string(),
        group_id,
    }
}

fn base_input() -> MineInput {
    MineInput {
        table_count: 2,
        courses: vec![course("高等数学", 1), course("大学英语", 2)],
        period_table_count: 1,
        liquid_glass: false,
        start_view: "cards".to_string(),
        reminder_enabled: false,
        language: "zh-CN".to_string(),
        update_notice_visible: false,
        version_name: "1.1.0".to_string(),
    }
}

#[test]
fn three_section_titles_then_about_card_in_baseline_order() {
    let view = build_mine_view_model(&base_input());
    let titles: Vec<&str> = view.sections.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(
        titles,
        vec![
            "settings_group_appearance_display",
            "settings_group_schedule_reminders",
            "settings_group_general_data"
        ]
    );
    // 第四卡 = 关于(无分组标题), 恒在三标题分组之后。
    assert_eq!(view.about.label, "about_title");
}

#[test]
fn eight_entries_follow_approved_order_across_cards() {
    let view = build_mine_view_model(&base_input());
    let mut labels: Vec<&str> = view
        .sections
        .iter()
        .flat_map(|s| s.entries.iter().map(|e| e.label.as_str()))
        .collect();
    labels.push(view.about.label.as_str());
    assert_eq!(
        labels,
        vec![
            "mine_appearance",
            "mine_schedule_settings",
            "reminder_title",
            "settings_holidays",
            "mine_widget",
            "mine_general",
            "settings_backup",
            "about_title"
        ]
    );
    let mut routes: Vec<MineRoute> = view
        .sections
        .iter()
        .flat_map(|s| s.entries.iter().map(|e| e.route))
        .collect();
    routes.push(view.about.route);
    assert_eq!(
        routes,
        vec![
            MineRoute::Appearance,
            MineRoute::ScheduleDisplay,
            MineRoute::Reminder,
            MineRoute::Holiday,
            MineRoute::Widget,
            MineRoute::General,
            MineRoute::Backup,
            MineRoute::About,
        ]
    );
}

#[test]
fn header_and_stats_three_columns_in_fixed_order() {
    let view = build_mine_view_model(&base_input());
    assert_eq!(view.header_title, "tab_mine");
    assert_eq!(view.header_subtitle, "mine_subtitle");
    let labels: Vec<&str> = view.stats.iter().map(|s| s.label.as_str()).collect();
    assert_eq!(
        labels,
        vec![
            "mine_stat_tables",
            "mine_stat_courses",
            "mine_stat_period_tables"
        ]
    );
    let routes: Vec<MineRoute> = view.stats.iter().map(|s| s.route).collect();
    assert_eq!(
        routes,
        vec![
            MineRoute::AllTables,
            MineRoute::CourseList,
            MineRoute::PeriodTables
        ]
    );
    let values: Vec<&str> = view.stats.iter().map(|s| s.value.as_str()).collect();
    assert_eq!(values, vec!["2", "2", "1"]);
}

#[test]
fn first_row_of_every_card_has_no_top_separator_and_all_rows_show_icon_and_disclosure() {
    for liquid_glass in [false, true] {
        let mut input = base_input();
        input.liquid_glass = liquid_glass;
        let view = build_mine_view_model(&input);
        for section in &view.sections {
            assert!(!section.entries.is_empty());
            for (index, entry) in section.entries.iter().enumerate() {
                assert_eq!(
                    entry.show_top_separator,
                    index > 0,
                    "{} 第 {} 行",
                    section.title,
                    index
                );
                assert!(entry.has_icon);
                assert!(entry.show_disclosure);
            }
        }
        assert!(!view.about.show_top_separator);
        assert!(view.about.has_icon);
        assert!(view.about.show_disclosure);
    }
}

#[test]
fn style_summary_follows_ui_style() {
    let mut input = base_input();
    let classic = build_mine_view_model(&input);
    assert_eq!(
        classic.sections[0].entries[0].detail.as_deref(),
        Some("dock_theme_classic")
    );
    input.liquid_glass = true;
    let glass = build_mine_view_model(&input);
    assert_eq!(
        glass.sections[0].entries[0].detail.as_deref(),
        Some("dock_theme_liquid_glass")
    );
}

#[test]
fn start_view_summary_maps_full_today_else_cards() {
    for (raw, expected) in [
        ("full", "settings_start_view_full"),
        ("today", "tab_today"),
        ("cards", "settings_start_view_cards"),
        ("unknown", "settings_start_view_cards"),
    ] {
        let mut input = base_input();
        input.start_view = raw.to_string();
        let view = build_mine_view_model(&input);
        assert_eq!(
            view.sections[0].entries[1].detail.as_deref(),
            Some(expected),
            "start_view={raw}"
        );
    }
}

#[test]
fn reminder_summary_on_off() {
    let mut input = base_input();
    let off = build_mine_view_model(&input);
    assert_eq!(
        off.sections[1].entries[0].detail.as_deref(),
        Some("settings_state_off")
    );
    input.reminder_enabled = true;
    let on = build_mine_view_model(&input);
    assert_eq!(
        on.sections[1].entries[0].detail.as_deref(),
        Some("settings_state_on")
    );
}

#[test]
fn language_summary_maps_four_locales_else_simplified() {
    for (raw, expected) in [
        ("zh-TW", "繁體中文"),
        ("en", "English"),
        ("ja", "日本語"),
        ("es", "Español"),
        ("zh-CN", "简体中文"),
        ("fr", "简体中文"),
    ] {
        let mut input = base_input();
        input.language = raw.to_string();
        let view = build_mine_view_model(&input);
        assert_eq!(
            view.sections[2].entries[0].detail.as_deref(),
            Some(expected),
            "lang={raw}"
        );
    }
}

#[test]
fn entries_without_detail_stay_none() {
    let view = build_mine_view_model(&base_input());
    assert_eq!(view.sections[1].entries[1].detail, None); // 节假日
    assert_eq!(view.sections[1].entries[2].detail, None); // 小组件
    assert_eq!(view.sections[2].entries[1].detail, None); // 备份
}

#[test]
fn about_detail_and_highlight_follow_update_notice() {
    let mut input = base_input();
    let quiet = build_mine_view_model(&input);
    assert_eq!(quiet.about.detail.as_deref(), Some("v1.1.0"));
    assert!(!quiet.about.highlighted);
    input.update_notice_visible = true;
    let noticed = build_mine_view_model(&input);
    assert_eq!(
        noticed.about.detail.as_deref(),
        Some("settings_update_available_short")
    );
    assert!(noticed.about.highlighted);
}

#[test]
fn course_count_distinct_by_name_with_blank_fallback_to_group_id() {
    let mut input = base_input();
    // 同名去重(distinctBy 保序); 空名回落 "#groupId"; Kotlin isBlank 语义(含 U+2003)。
    input.courses = vec![
        course("高等数学", 1),
        course("高等数学", 2),
        course("大学英语", 3),
        course("", 4),
        course("\u{2003}", 4), // 与上一门同组: 同一回落键, 只计 1
        course("   ", 5),
    ];
    let view = build_mine_view_model(&input);
    assert_eq!(view.stats[1].value, "4");
}

#[test]
fn blank_course_names_with_different_group_ids_count_separately() {
    let mut input = base_input();
    input.courses = vec![course("", 7), course("", 8)];
    let view = build_mine_view_model(&input);
    assert_eq!(view.stats[1].value, "2");
}

#[test]
fn stats_order_is_invariant_not_count_dependent() {
    let mut input = base_input();
    input.table_count = 0;
    input.courses.clear();
    input.period_table_count = 9;
    let view = build_mine_view_model(&input);
    let labels: Vec<&str> = view.stats.iter().map(|s| s.label.as_str()).collect();
    assert_eq!(
        labels,
        vec![
            "mine_stat_tables",
            "mine_stat_courses",
            "mine_stat_period_tables"
        ]
    );
    let values: Vec<&str> = view.stats.iter().map(|s| s.value.as_str()).collect();
    assert_eq!(values, vec!["0", "0", "9"]);
}
