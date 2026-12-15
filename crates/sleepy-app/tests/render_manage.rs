//! render-1 义务4: screens-3 管理页族绘制接线纯逻辑锁。
//! 真源: manage/{courses,tables,periods,edit_table} 已锁模型 +
//! 基线 CourseListScreen.kt / AllTablesScreen.kt / PeriodTablesScreen.kt 视觉常量。
//! 只锁配色决议/宽度档位/文案折算, 绘制面 cargo check 编译验证。

use sleepy_app::render::manage::{
    arrangement_label, course_card_corner, group_title_text, period_row_corner,
    table_actions_layout, table_card_colors, table_marker_size, TableActionsLayout,
};
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::model::Course;
use sleepy_core::prefs::store::UiStyle;

#[test]
fn group_title_falls_back_to_detail_title_only_when_blank() {
    // CourseListScreen.kt:105 group.name.ifBlank { course_detail_title }。
    assert_eq!(group_title_text("高等数学"), "高等数学");
    assert_eq!(group_title_text("  \n "), "课程详情");
}

#[test]
fn course_and_period_cards_use_26dp_liquid_and_16dp_classic() {
    // CourseListScreen.kt:99-100 / PeriodTablesScreen.kt:164-165:
    // LiquidGlass FlClashGlassShape(26) / classic shapes.large=16。
    assert_eq!(course_card_corner(UiStyle::LiquidGlass), 26.0);
    assert_eq!(course_card_corner(UiStyle::Classic), 16.0);
    assert_eq!(period_row_corner(UiStyle::LiquidGlass), 26.0);
    assert_eq!(period_row_corner(UiStyle::Classic), 16.0);
}

#[test]
fn arrangement_label_joins_day_and_week_range_with_middle_dot() {
    // CourseListScreen.kt:169-186: dayLabel · course_week_range。
    let course = Course {
        day: 3,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        ..Default::default()
    };
    let label = arrangement_label(&course);
    assert!(label.starts_with("周三 · "), "label = {label}");
    assert!(label.ends_with("(1-16周)"), "label = {label}");
}

#[test]
fn table_card_colors_follow_current_row_pairing() {
    // AllTablesScreen.kt:145 底色 + :186-190 M3 对比度配对:
    // 当前行 primaryContainer / onPrimaryContainer(副标题 0.8),
    // 非当前行 surfaceContainer / onSurface + onSurfaceVariant。
    let scheme = light_scheme();
    let current = table_card_colors(&scheme, true);
    assert_eq!(current.background, scheme.primary_container);
    assert_eq!(current.title, scheme.on_primary_container);
    assert_eq!(
        current.subtitle.to_srgba_unmultiplied()[3],
        (0.8f32 * 255.0).round() as u8
    );
    let other = table_card_colors(&scheme, false);
    assert_eq!(other.background, scheme.surface_container);
    assert_eq!(other.title, scheme.on_surface);
    assert_eq!(other.subtitle, scheme.on_surface_variant);
}

#[test]
fn table_header_widths_follow_24_20_marker_ladder() {
    // AllTablesScreen.kt:157-163: actionsWidth=48*3;
    // regularHeaderFits = maxWidth >= 24+12+minTitle+actions;
    // markerSize = fits ? 24 : 20; titleGap = fits ? 12 : 8;
    // actionsBelow = maxWidth < marker+gap+minTitle+actions。
    // minTitle=40, actions=144: fits 门槛 220, below 门槛 212。
    let wide = table_actions_layout(300.0, 40.0);
    assert_eq!(wide.marker_size, 24.0);
    assert_eq!(wide.title_gap, 12.0);
    assert_eq!(wide.layout, TableActionsLayout::Inline);
    let mid = table_actions_layout(215.0, 40.0);
    assert_eq!(mid.marker_size, 20.0);
    assert_eq!(mid.title_gap, 8.0);
    assert_eq!(mid.layout, TableActionsLayout::Inline);
    let narrow = table_actions_layout(150.0, 40.0);
    assert_eq!(narrow.marker_size, 20.0);
    assert_eq!(narrow.title_gap, 8.0);
    assert_eq!(narrow.layout, TableActionsLayout::Below);
}

#[test]
fn marker_size_helper_matches_ladder() {
    assert_eq!(table_marker_size(true), 24.0);
    assert_eq!(table_marker_size(false), 20.0);
}
// ==================== 修复轮 P3-4: 节次列只读标签 ====================

#[test]
fn edit_form_node_column_paints_readonly_baseline_label_not_dead_textedit() {
    // 基线 TimeSlotEditor.kt:455 courseNodeLabel = course_node_format(index+1)
    // 是只读 Text; 死绑定 TextEdit(row.node.to_string() 临时值) 删除。
    use egui::{Context, RawInput, Shape};
    use sleepy_app::screens::manage::edit_table::{EditTableForm, SchedulePolicy};
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 3000.0),
        )),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut form = EditTableForm {
                    name: "大三上".to_owned(),
                    start_date: "2026-09-07".to_owned(),
                    max_week_text: "20".to_owned(),
                    rows: vec![sleepy_core::time_table::TimeSlotRow {
                        node: 1,
                        start: "08:00".to_owned(),
                        end: "08:45".to_owned(),
                        edge_class: None,
                    }],
                    stored_config: None,
                    baseline_time_json: String::new(),
                    baseline_config_json: String::new(),
                };
                sleepy_app::render::manage::show_edit_table_form(
                    ui,
                    &scheme,
                    &mut form,
                    SchedulePolicy::None,
                    false,
                );
            });
    });
    output.textures_delta.clear();
    let texts: Vec<String> = output
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Text(t) => Some(t.galley.job.text.clone()),
            _ => None,
        })
        .collect();
    assert!(
        texts.iter().any(|t| t == "第1节"),
        "节次列应画基线只读标签: {texts:?}"
    );
}
