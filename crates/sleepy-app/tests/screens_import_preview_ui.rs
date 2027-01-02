//! screens-5 预览对话框 UI 状态契约: ImportSheet.kt ImportPreviewDialog L1388-1746。
//! 锁: 冲突徽章色决策 (:1451) / 首 3 条截断+溢出 (:1531-1543) / 开关动作区钉在滚动区外
//! (:1657-1659 注释与结构) / 各分区容器色与条数上限。

use sleepy_app::render::strings::{current_ui_locale, set_ui_locale};
use sleepy_app::screens::import::preview_ui::{
    conflict_lines, decision_actions, preview_badge, preview_metrics, preview_sections,
    preview_sections_with_warning, preview_subtitle, preview_title, PreviewAction, PreviewBadge,
    PreviewDialogState, PreviewSectionKind, LAYOUT,
};
use sleepy_core::format::native_parser::ParseResult;
use sleepy_core::model::Course;
use sleepy_jw::pipeline::preview::{CourseConflict, ImportPreview};

fn course(name: &str, day: i32, start_node: i32, step: i32) -> Course {
    Course {
        id: 0,
        group_id: String::new(),
        table_id: 0,
        course_name: name.to_string(),
        teacher: String::new(),
        room: String::new(),
        day,
        start_node,
        step,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        color: "#FF6750A4".to_string(),
        own_time: false,
        is_irregular_node: false,
        start_time: String::new(),
        end_time: String::new(),
        credit: 0.0,
        note: String::new(),
        ..Course::default()
    }
}

fn preview(
    target: i64,
    conflicts: Vec<CourseConflict>,
    multi: Vec<String>,
    dropped: Vec<String>,
    warnings: Vec<String>,
) -> ImportPreview {
    ImportPreview {
        target_table_id: target,
        target_table_name: if target == 0 {
            "当前课表".to_string()
        } else {
            "现有课表".to_string()
        },
        parse_result: ParseResult {
            table_name: "导入名".to_string(),
            start_date: "2026-09-07".to_string(),
            courses: vec![course("新课", 2, 3, 2)],
            time_json: "[]".to_string(),
            nodes_per_day: 12,
            dropped_lines: dropped,
            warnings,
            max_week: 20,
            group_ids_authoritative: false,
            period_table: None,
            import_source_json: String::new(),
            combo_schedule_json: String::new(),
            jw_school_source_json: String::new(),
            undeclared: Default::default(),
        },
        existing_courses: Vec::new(),
        conflicts,
        multi_location_warnings: multi,
        effective_time_json: String::new(),
    }
}

fn conflict(name_in: &str, name_ex: &str, day: i32, node: i32) -> CourseConflict {
    CourseConflict {
        incoming: course(name_in, day, node, 2),
        existing: course(name_ex, 1, 1, 2),
    }
}

#[test]
fn defaults_are_backup_on_append_off_diagnostics_collapsed() {
    let state = PreviewDialogState::new(42);
    assert!(state.backup_original());
    assert!(!state.append_conflicts());
    assert!(!state.diagnostics_expanded());
    assert!(!state.is_applying());
}

#[test]
fn state_resets_when_preview_target_changes_remember_saveable_key() {
    let mut state = PreviewDialogState::new(42);
    state.set_backup_original(false);
    state.set_append_conflicts(true);
    state.toggle_diagnostics();
    state.reset_for_target(42);
    assert!(!state.backup_original());
    assert!(state.append_conflicts());
    // rememberSaveable(preview.targetTableId): key 变化 → 回到初值 (:1400-1402)。
    state.reset_for_target(43);
    assert!(state.backup_original());
    assert!(!state.append_conflicts());
    assert!(!state.diagnostics_expanded());
}

#[test]
fn title_and_subtitle_follow_target_table_id() {
    assert_eq!(preview_title(), "导入预览".to_string());
    assert_eq!(
        preview_subtitle(0, "当前课表"),
        ("（将作为新课表创建）".to_string(), true)
    );
    assert_eq!(
        preview_subtitle(7, "现有课表"),
        ("目标课表：现有课表".to_string(), false)
    );
}

#[test]
fn metrics_show_one_card_for_new_table_and_three_for_existing() {
    let empty = vec![];
    let new_table = preview(0, empty.clone(), vec![], vec![], vec![]);
    assert_eq!(preview_metrics(&new_table).len(), 1);
    assert_eq!(preview_metrics(&new_table)[0].badge, PreviewBadge::Incoming);

    let conflicted = preview(
        7,
        vec![conflict("新课", "旧课", 2, 3)],
        vec![],
        vec![],
        vec![],
    );
    let cards = preview_metrics(&conflicted);
    assert_eq!(cards.len(), 3);
    assert_eq!(
        cards.iter().map(|c| c.badge).collect::<Vec<_>>(),
        vec![
            PreviewBadge::Incoming,
            PreviewBadge::ConflictHit,
            PreviewBadge::Appendable,
        ]
    );
    assert_eq!(cards[0].value, "1");
    assert_eq!(cards[1].value, "1");
    assert_eq!(cards[2].value, "0");
}

#[test]
fn conflict_badge_switches_between_error_and_secondary_containers() {
    let hit = preview(
        7,
        vec![conflict("新课", "旧课", 2, 3)],
        vec![],
        vec![],
        vec![],
    );
    assert_eq!(
        preview_badge(&hit, PreviewBadge::ConflictHit),
        ("errorContainer", "onErrorContainer")
    );
    let clean = preview(7, vec![], vec![], vec![], vec![]);
    assert_eq!(
        preview_badge(&clean, PreviewBadge::ConflictHit),
        ("secondaryContainer", "onSecondaryContainer")
    );
    assert_eq!(
        preview_badge(&clean, PreviewBadge::Incoming),
        ("primaryContainer", "onPrimaryContainer")
    );
    assert_eq!(
        preview_badge(&clean, PreviewBadge::Appendable),
        ("tertiaryContainer", "onTertiaryContainer")
    );
}

#[test]
fn conflict_lines_lock_prefix_and_take_three_with_overflow() {
    let conflicts = (0..5)
        .map(|i| conflict(&format!("新{i}"), "旧课", 2, 3 + i))
        .collect();
    let p = preview(7, conflicts, vec![], vec![], vec![]);
    let lines = conflict_lines(&p);
    assert_eq!(
        lines,
        vec![
            "• 新0 ↔ 旧课（周二 3-4节）",
            "• 新1 ↔ 旧课（周二 4-5节）",
            "• 新2 ↔ 旧课（周二 5-6节）",
        ]
    );
    let sections = preview_sections(&p);
    let conflicts_section = sections
        .iter()
        .find(|s| s.kind == PreviewSectionKind::Conflicts)
        .unwrap();
    assert_eq!(
        conflicts_section.overflow.as_deref(),
        Some("还有 2 条冲突未展开")
    );
    assert_eq!(conflicts_section.items.len(), 3);
    // 容器色 surfaceContainer + 标题「冲突课程」(:1517-1545)。
    assert_eq!(conflicts_section.container, "surfaceContainer");
    assert_eq!(conflicts_section.title.as_deref(), Some("冲突课程"));
}

#[test]
fn multi_location_section_takes_five_and_overflow_uses_more_unexpanded() {
    let multi = (1..=7).map(|i| format!("地点提示{i}")).collect();
    let p = preview(7, vec![], multi, vec![], vec![]);
    let section = preview_sections(&p)
        .into_iter()
        .find(|s| s.kind == PreviewSectionKind::MultiLocation)
        .unwrap();
    assert_eq!(section.items.len(), 5);
    assert_eq!(section.overflow.as_deref(), Some("还有 2 条未展开"));
    assert_eq!(section.title.as_deref(), Some("部分课程存在多个上课地点"));
    assert_eq!(section.container, "secondaryContainer");
}

#[test]
fn dropped_and_warning_sections_lock_caps_and_reuse_conflict_more() {
    let dropped = (0..4).map(|i| format!("坏行{i}")).collect();
    let warnings = (0..6).map(|i| format!("提示{i}")).collect();
    let p = preview(7, vec![], vec![], dropped, warnings);
    let sections = preview_sections(&p);
    let dropped_section = sections
        .iter()
        .find(|s| s.kind == PreviewSectionKind::Dropped)
        .unwrap();
    assert_eq!(dropped_section.items.len(), 3);
    assert_eq!(
        dropped_section.overflow.as_deref(),
        Some("还有 1 条冲突未展开")
    );
    assert_eq!(dropped_section.title.as_deref(), Some("有 4 行没能识别"));
    assert_eq!(
        dropped_section.hint.as_deref(),
        Some("这些行被跳过了，检查格式后可以重新导入：")
    );
    assert_eq!(dropped_section.container, "errorContainer");
    assert!(dropped_section.monospace);
    let warn_section = sections
        .iter()
        .find(|s| s.kind == PreviewSectionKind::Warnings)
        .unwrap();
    assert_eq!(warn_section.items.len(), 4);
    assert_eq!(
        warn_section.overflow.as_deref(),
        Some("还有 2 条冲突未展开")
    );
    assert_eq!(warn_section.title.as_deref(), Some("提示"));
    assert_eq!(warn_section.container, "secondaryContainer");
    assert!(!warn_section.monospace);
}

#[test]
fn suggestion_row_only_for_existing_target_and_text_depends_on_conflicts() {
    let clean = preview(7, vec![], vec![], vec![], vec![]);
    let sections = preview_sections(&clean);
    let info = sections
        .iter()
        .find(|s| s.kind == PreviewSectionKind::Info)
        .unwrap();
    assert_eq!(
        info.items,
        vec![
            "导入后课表名\u{1}导入名".to_string(),
            "学期开始日期\u{1}2026-09-07".to_string(),
            "建议\u{1}没有冲突，可直接追加或覆盖".to_string(),
        ]
    );
    let conflicted = preview(
        7,
        vec![conflict("新课", "旧课", 2, 3)],
        vec![],
        vec![],
        vec![],
    );
    let info = preview_sections(&conflicted)
        .into_iter()
        .find(|s| s.kind == PreviewSectionKind::Info)
        .unwrap();
    assert_eq!(
        info.items[2],
        "建议\u{1}发现 1 门冲突课程。建议导入为新课表，或仅追加无冲突部分。"
    );
    let new_table = preview(0, vec![], vec![], vec![], vec![]);
    let info = preview_sections(&new_table)
        .into_iter()
        .find(|s| s.kind == PreviewSectionKind::Info)
        .unwrap();
    assert_eq!(info.items.len(), 2);
}

#[test]
fn switches_are_pinned_outside_scroll_and_only_for_existing_target() {
    let state = PreviewDialogState::new(7);
    let pinned = state.pinned_actions(7);
    assert!(pinned.outside_scroll);
    let switches: Vec<_> = pinned.switches.iter().map(|s| s.id).collect();
    assert_eq!(switches, vec!["backup", "append"]);
    assert_eq!(pinned.switches[0].title, "备份原课表");
    assert_eq!(
        pinned.switches[0].subtitle,
        "开启后先复制原课表作为备份，再添加本次课程"
    );
    assert_eq!(pinned.switches[1].title, "追加冲突课程");
    assert_eq!(
        pinned.switches[1].subtitle,
        "关闭后放弃与现有课程冲突的课程"
    );
    // String == &str 经 PartialEq<str for String> 成立, 断言保持原字面量。
    // 新建课表 (target=0) 不渲染两个开关 (:1662/:1704)。
    assert!(PreviewDialogState::new(0)
        .pinned_actions(0)
        .switches
        .is_empty());
    // 布局常量: 正文滚动区与动作区分离 (L1657-1659 注释语义)。
    const { assert!(LAYOUT.actions_outside_body) };
    assert_eq!(LAYOUT.body_spacing_dp, 14.0);
    assert_eq!(LAYOUT.title_spacing_dp, 6.0);
    assert_eq!(LAYOUT.metric_row_gap_dp, 8.0);
    assert_eq!(LAYOUT.metric_card_padding_v_dp, 12.0);
    assert_eq!(LAYOUT.metric_card_padding_h_dp, 10.0);
    assert_eq!(LAYOUT.section_padding_dp, 14.0);
    assert_eq!(LAYOUT.section_spacing_dp, 8.0);
    assert_eq!(LAYOUT.warning_section_spacing_dp, 6.0);
    assert_eq!(LAYOUT.switch_row_gap_dp, 10.0);
    assert_eq!(LAYOUT.action_column_gap_dp, 12.0);
    assert_eq!(LAYOUT.native_action_inset_dp, 16.0);
}

#[test]
fn apply_emits_single_decision_and_blocks_while_applying() {
    let mut state = PreviewDialogState::new(7);
    assert_eq!(state.apply(), Some((true, false)));
    state.set_append_conflicts(true);
    assert_eq!(state.apply(), Some((true, true)));
    state.set_applying(true);
    assert_eq!(state.apply(), None);
    assert_eq!(state.dismiss(), None);
    state.set_applying(false);
    assert_eq!(state.dismiss(), Some(()));
    // 动作行键序: cancel → apply (:1722-1740), 新建模式同样双键。
    let pinned = PreviewDialogState::new(7).pinned_actions(7);
    assert_eq!(
        pinned.buttons,
        vec![PreviewAction::Cancel, PreviewAction::Apply]
    );
    let buttons = decision_actions(false);
    assert_eq!(
        buttons.buttons,
        vec![PreviewAction::Cancel, PreviewAction::Apply]
    );
    assert!(buttons.cancel_enabled && buttons.apply_enabled);
    let blocked = decision_actions(true);
    assert!(!blocked.cancel_enabled && !blocked.apply_enabled);
}

#[test]
fn diagnostics_toggle_only_when_export_hook_supplied() {
    let p = preview(7, vec![], vec![], vec![], vec![]);
    let without = PreviewDialogState::new(7).diagnostics_row(false);
    assert!(without.is_none());
    let collapsed = PreviewDialogState::new(7).diagnostics_row(true).unwrap();
    assert_eq!(collapsed.toggle_label, "导入成功但解析有问题？");
    assert!(collapsed.export_label.is_none());
    let mut state = PreviewDialogState::new(7);
    state.toggle_diagnostics();
    let expanded = state.diagnostics_row(true).unwrap();
    assert_eq!(expanded.toggle_label, "点击收起");
    assert_eq!(expanded.export_label, Some("导出排查全量包".to_string()));
    assert!(expanded.export_enabled);
    let _ = p;
}

#[test]
fn diagnostics_export_disabled_while_applying() {
    // ImportSheet.kt:1639-1641 导出按钮 enabled = !isApplying。
    let mut state = PreviewDialogState::new(7);
    state.toggle_diagnostics();
    state.set_applying(true);
    let row = state.diagnostics_row(true).unwrap();
    assert_eq!(row.export_label, Some("导出排查全量包".to_string()));
    assert!(!row.export_enabled);
    state.set_applying(false);
    assert!(state.diagnostics_row(true).unwrap().export_enabled);
}

#[test]
fn parser_warning_renders_red_bar_first_only_when_supplied() {
    // ImportSheet.kt:1390 parserWarning 参数; :1432-1435 红条
    // (errorContainer 底 / onErrorContainer 字 / padding 12.dp), 正文首条。
    let p = preview(7, vec![], vec![], vec![], vec![]);
    // 不传 (ImportSheet.kt:719 调用) → 无 ParserWarning 分区, 与 preview_sections 一致。
    let without = preview_sections_with_warning(&p, None);
    assert!(without
        .iter()
        .all(|s| s.kind != PreviewSectionKind::ParserWarning));
    assert_eq!(without, preview_sections(&p));
    // 传入 → 红条在正文分区首位, 单条原文, 无截断无溢出。
    let with = preview_sections_with_warning(&p, Some("检测到跳课，部分课程未导入"));
    assert_eq!(with[0].kind, PreviewSectionKind::ParserWarning);
    assert_eq!(with[0].container, "errorContainer");
    assert_eq!(with[0].fg, Some("onErrorContainer"));
    assert_eq!(
        with[0].items,
        vec!["检测到跳课，部分课程未导入".to_string()]
    );
    assert!(with[0].title.is_none() && with[0].overflow.is_none());
    assert_eq!(with[1..], without[..]);
    // 空串 Some("") 也是非 null → 照渲 (基线仅判 null)。
    let empty = preview_sections_with_warning(&p, Some(""));
    assert_eq!(empty[0].kind, PreviewSectionKind::ParserWarning);
    assert_eq!(empty[0].items, vec![String::new()]);
    // LAYOUT: 红条 padding 12.dp (:1434), 前景 token onErrorContainer。
    assert_eq!(LAYOUT.parser_warning_padding_dp, 12.0);
}

// fix(import): 文案改按当前语言解析后, 切英文时标题/指标卡标签/开关标题/
// 确认按钮都不应再出现中文字符; 测试结束恢复原语言, 不泄漏到其它测试。
#[test]
fn english_locale_strips_chinese_from_title_cards_switches_and_confirm() {
    fn has_chinese(text: &str) -> bool {
        text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
    }

    let original_locale = current_ui_locale();
    set_ui_locale("en");

    assert!(
        !has_chinese(&preview_title()),
        "英文标题仍含中文: {}",
        preview_title()
    );

    let conflicted = preview(
        7,
        vec![conflict("新课", "旧课", 2, 3)],
        vec![],
        vec![],
        vec![],
    );
    let cards = preview_metrics(&conflicted);
    assert_eq!(cards.len(), 3);
    for card in &cards {
        assert!(
            !has_chinese(&card.label),
            "英文指标卡标签仍含中文: {}",
            card.label
        );
    }

    let pinned = PreviewDialogState::new(7).pinned_actions(7);
    assert_eq!(pinned.switches.len(), 2);
    for switch in &pinned.switches {
        assert!(
            !has_chinese(&switch.title),
            "英文开关标题仍含中文: {}",
            switch.title
        );
    }

    let confirm_label = sleepy_app::render::strings::resolve_string("import_confirm");
    assert!(
        !has_chinese(&confirm_label),
        "英文确认按钮仍含中文: {confirm_label}"
    );

    set_ui_locale(&original_locale);
}

fn overlap_json() -> String {
    let rows: Vec<sleepy_core::time_table::TimeSlotRow> = (1..=14)
        .map(|node| sleepy_core::time_table::TimeSlotRow {
            node,
            start: format!("{:02}:00", node + 7),
            end: format!("{:02}:45", node + 7),
            edge_class: None,
        })
        .collect();
    sleepy_core::time_table::build_time_json_from_rows(&rows)
}

fn overlap_parse(courses: Vec<Course>) -> ParseResult {
    ParseResult {
        table_name: "导入名".to_string(),
        start_date: "2026-09-07".to_string(),
        courses,
        time_json: String::new(),
        nodes_per_day: 12,
        dropped_lines: Vec::new(),
        warnings: Vec::new(),
        max_week: 20,
        group_ids_authoritative: false,
        period_table: None,
        import_source_json: String::new(),
        combo_schedule_json: String::new(),
        jw_school_source_json: String::new(),
        undeclared: Default::default(),
    }
}

#[test]
fn overlap_notice_lists_only_the_days_this_import_pushes_past_two_layers() {
    let time_json = overlap_json();
    let on = |name: &str, day: i32| course(name, day, 1, 2);
    let existing = vec![on("A", 1), on("B", 1), on("C", 1), on("D", 3), on("E", 3)];
    let incoming = overlap_parse(vec![
        on("F", 1),
        on("G", 3),
        on("H", 5),
        on("I", 5),
        on("J", 5),
    ]);
    let preview = sleepy_jw::pipeline::preview::create_import_preview(
        incoming,
        42,
        "Current semester",
        &existing,
        Vec::new(),
        &time_json,
    );

    assert_eq!(
        vec![3, 5],
        sleepy_app::screens::import::preview_ui::newly_overlapped_days(&preview, true, true)
    );
    assert_eq!(
        vec![5],
        sleepy_app::screens::import::preview_ui::newly_overlapped_days(&preview, false, true),
        "冲突课程不追加时, 周三仍是两层"
    );
    assert_eq!(
        vec![5],
        sleepy_app::screens::import::preview_ui::newly_overlapped_days(&preview, true, false),
        "覆盖或新建时只看导入的课程"
    );
}
