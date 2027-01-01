//! widgets-2 本批: 编辑页宽网格分区(WidgetEditWideGridSection.kt:93-151)
//! 真实绘制接线锁。纵向无侧位行/无形态切换行; 横向两行侧位, 点击后
//! EditPaintAction::WideSettings 回传 Right; 无课表显示 widget_create_schedule;
//! 有课画出真实预览(courseName 文字可见)。点击前先空画两帧让 egui 布局稳定;
//! 每帧都清 FullOutput.textures_delta(本文件不消费纹理, 清空避免误判)。

use std::collections::HashMap;

use chrono::NaiveDate;
use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::widgets::edit::{build_edit_sections, EditState};
use sleepy_app::screens::widgets::ui::{show_edit_page, EditPaintAction};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_app::widgets::appearance::TodayWidgetAppearance;
use sleepy_app::widgets::forms::WidgetFamily;
use sleepy_app::widgets::geometry::{
    WeekGridWideLabelSide, WeekGridWideMode, WeekGridWideSettings,
};
use sleepy_app::widgets::models::{DayData, TwoDayData, WeekData, WidgetData};
use sleepy_core::model::Course;
use sleepy_core::prefs::store::JsonFilePrefs;
use sleepy_core::time_table::DEFAULT_TIME_JSON;

fn ctx() -> Context {
    let c = Context::default();
    install_fonts(&c);
    c
}

fn base_input() -> RawInput {
    RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 1200.0),
        )),
        ..Default::default()
    }
}

fn style() -> SettingsStyle {
    SettingsStyle::resolve(false, false)
}

fn receiver_name(mode: WeekGridWideMode) -> &'static str {
    match mode {
        WeekGridWideMode::Vertical => "WeekGridVerticalWidgetProvider",
        WeekGridWideMode::Horizontal => "WeekGridHorizontalWidgetProvider",
    }
}

fn family_for(mode: WeekGridWideMode) -> WidgetFamily {
    match mode {
        WeekGridWideMode::Vertical => WidgetFamily::WeekGridVertical,
        WeekGridWideMode::Horizontal => WidgetFamily::WeekGridHorizontal,
    }
}

fn edit_state(mode: WeekGridWideMode, label_side: WeekGridWideLabelSide) -> EditState {
    EditState {
        widget_id: 1,
        current_binding: None,
        available_tables: vec![],
        use_alias: false,
        receiver_simple_name: Some(receiver_name(mode).to_string()),
        scroll_enabled: true,
        compact_today_first: true,
        wide_grid_settings: WeekGridWideSettings { mode, label_side },
        appearance: TodayWidgetAppearance::default(),
        custom_background_colors: vec![],
        opacity_baseline: 100,
    }
}

fn day(date: &str, courses: Vec<Course>) -> DayData {
    let date = NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap();
    DayData::new(date, 1, courses, DEFAULT_TIME_JSON.to_string())
}

fn sample_course() -> Course {
    Course {
        course_name: "数学".to_string(),
        start_node: 1,
        step: 2,
        ..Default::default()
    }
}

/// 有课时的 EditAppearancePreview: 第一天带一节样本课, 其余空。
fn preview_with_course(
    prefs: &JsonFilePrefs,
    mode: WeekGridWideMode,
) -> sleepy_app::screens::widgets::edit::EditAppearancePreview<'_> {
    let today = NaiveDate::parse_from_str("2026-12-07", "%Y-%m-%d").unwrap();
    let days = vec![
        day("2026-12-07", vec![sample_course()]),
        day("2026-12-08", vec![]),
    ];
    let week = WeekData::new(days, true);
    sleepy_app::screens::widgets::edit::EditAppearancePreview {
        prefs,
        family: family_for(mode),
        today: WidgetData::new(today, vec![], DEFAULT_TIME_JSON.to_string(), true),
        two_day: TwoDayData::new(vec![], true),
        week,
        resolved_today: today,
        now_min: Some(8 * 60),
        colors: HashMap::new(),
        neutral: 0xFF808080,
    }
}

fn text_shapes(output: &mut egui::FullOutput) -> Vec<String> {
    output.textures_delta.clear();
    output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Text(t) => Some(t.galley.job.text.clone()),
            _ => None,
        })
        .collect()
}

/// egui 0.38 context.rs:1686-1724 返回上个完整帧实际参与命中的控件矩形。
/// 用文字是否落入可交互控件区分单选行和普通预览说明。
fn label_is_interactive(ctx: &Context, output: &egui::FullOutput, label: &str) -> bool {
    let rects = ctx.interactive_rects_last_pass();
    output.shapes.iter().any(|shape| match &shape.shape {
        Shape::Text(text) if text.galley.job.text == label => {
            let center = text.pos + text.galley.size() / 2.0;
            rects.iter().any(|rect| rect.contains(center))
        }
        _ => false,
    })
}

#[test]
fn vertical_wide_grid_has_no_shape_or_side_rows() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state(WeekGridWideMode::Vertical, WeekGridWideLabelSide::Left);
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());
    let mut output = c.run_ui(base_input(), |ui| {
        let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
    });
    let texts = text_shapes(&mut output);
    // 安卓 WidgetEditWideGridSection.kt:108-123: 固定模式说明恒在预览卡内。
    assert_eq!(
        texts.iter().filter(|t| *t == "竖向七天，逐节推进").count(),
        1,
        "纵向预览应恰有一条固定模式说明: {texts:?}"
    );
    for label in ["竖向七天，逐节推进", "横向三天，逐日推进"] {
        assert!(
            !label_is_interactive(&c, &output, label),
            "纵向不该出现竖/横形态单选行: {label}"
        );
    }
    assert!(
        !texts
            .iter()
            .any(|t| t == "星期标签放左侧" || t == "星期标签放右侧"),
        "纵向没有侧位行: {texts:?}"
    );
}

#[test]
fn horizontal_wide_grid_click_right_emits_label_side_right() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state(WeekGridWideMode::Horizontal, WeekGridWideLabelSide::Left);
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());
    let prefs = JsonFilePrefs::in_memory();
    let preview = preview_with_course(&prefs, WeekGridWideMode::Horizontal);

    // 空画两帧, 让侧位行布局稳定下来再取其矩形。
    for _ in 0..2 {
        let mut warm = c.run_ui(base_input(), |ui| {
            let _ = show_edit_page(ui, &scheme, style(), &state, &sections, Some(&preview));
        });
        warm.textures_delta.clear();
    }
    let mut probe = c.run_ui(base_input(), |ui| {
        let _ = show_edit_page(ui, &scheme, style(), &state, &sections, Some(&preview));
    });
    probe.textures_delta.clear();
    // 正向对照保证采样器识别实际单选行, 而不是恒返回 false。
    for label in ["星期标签放左侧", "星期标签放右侧"] {
        assert!(
            label_is_interactive(&c, &probe, label),
            "应画出可交互的侧位行: {label}"
        );
    }
    let right_center = probe
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.job.text == "星期标签放右侧" => {
                Some(egui::pos2(t.pos.x, t.pos.y + t.galley.size().y / 2.0))
            }
            _ => None,
        })
        .next()
        .expect("应画出\"星期标签放右侧\"行");

    let press = RawInput {
        events: vec![
            Event::PointerMoved(right_center),
            Event::PointerButton {
                pos: right_center,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let mut mid = c.run_ui(press, |ui| {
        let _ = show_edit_page(ui, &scheme, style(), &state, &sections, Some(&preview));
    });
    mid.textures_delta.clear();
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: right_center,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let mut action = None;
    let mut release_output = c.run_ui(release, |ui| {
        action = show_edit_page(ui, &scheme, style(), &state, &sections, Some(&preview));
    });
    release_output.textures_delta.clear();
    assert_eq!(
        action,
        Some(EditPaintAction::WideSettings(WeekGridWideSettings {
            mode: WeekGridWideMode::Horizontal,
            label_side: WeekGridWideLabelSide::Right,
        })),
        "点击右侧行应回传 label_side=Right"
    );
}

#[test]
fn no_table_shows_create_schedule_message() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state(WeekGridWideMode::Vertical, WeekGridWideLabelSide::Left);
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());
    let mut output = c.run_ui(base_input(), |ui| {
        let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
    });
    let texts = text_shapes(&mut output);
    assert!(
        texts.iter().any(|t| t == "请先创建课表"),
        "没有课表应显示 widget_create_schedule 文案: {texts:?}"
    );
}

#[test]
fn ready_preview_paints_course_name() {
    // 安卓 WeekGridWidePreviewLoader.kt:90-97 以 300×160 绘制,
    // WeekGridWideRenderer.kt:62-69/101-136 给本例两字标题留有一行宽度。
    for (mode, side) in [
        (WeekGridWideMode::Vertical, WeekGridWideLabelSide::Left),
        (WeekGridWideMode::Horizontal, WeekGridWideLabelSide::Left),
        (WeekGridWideMode::Horizontal, WeekGridWideLabelSide::Right),
    ] {
        let c = ctx();
        let scheme = light_scheme();
        let state = edit_state(mode, side);
        let sections = build_edit_sections(state.receiver_simple_name.as_deref());
        let prefs = JsonFilePrefs::in_memory();
        let preview = preview_with_course(&prefs, mode);
        let mut output = c.run_ui(base_input(), |ui| {
            let _ = show_edit_page(ui, &scheme, style(), &state, &sections, Some(&preview));
        });
        let texts = text_shapes(&mut output);
        assert!(
            texts.iter().any(|t| t.contains('数') && t.contains('学')),
            "{mode:?}/{side:?} 有课时预览里应能找到课程名文字: {texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t == "请先创建课表"),
            "有真实预览帧时不该再显示无帧文案: {texts:?}"
        );
        // :154-162 仅横向绘制星期标签, 标签侧位来自正在编辑的设置。
        if mode == WeekGridWideMode::Vertical {
            assert!(!texts.iter().any(|t| t == "周一"), "纵向宽网格没有星期表头");
        } else {
            let text_x = |label: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        Shape::Text(text) if text.galley.job.text == label => Some(text.pos.x),
                        _ => None,
                    })
                    .expect(label)
            };
            let header_x = text_x("周一");
            let course_x = text_x("数学");
            match side {
                WeekGridWideLabelSide::Left => assert!(header_x < course_x),
                WeekGridWideLabelSide::Right => assert!(header_x > course_x),
            }
        }
    }
}

#[test]
fn ready_preview_keeps_appearance_background_alpha() {
    // 安卓 WeekGridWideRenderer.kt:144-149: 背景直接使用外观派生的 ARGB。
    // TodayWidgetAppearance.kt:12: (255 * opacity + 50) / 100。
    for (opacity, expected_alpha) in [(37, 94), (100, 255)] {
        let c = ctx();
        let scheme = light_scheme();
        let mut state = edit_state(WeekGridWideMode::Vertical, WeekGridWideLabelSide::Left);
        state.appearance.opacity = opacity;
        let sections = build_edit_sections(state.receiver_simple_name.as_deref());
        let prefs = JsonFilePrefs::in_memory();
        let mut preview = preview_with_course(&prefs, WeekGridWideMode::Vertical);
        preview.week.appearance = Some(state.appearance.clone());
        let mut output = c.run_ui(base_input(), |ui| {
            let _ = show_edit_page(ui, &scheme, style(), &state, &sections, Some(&preview));
        });
        output.textures_delta.clear();
        let backgrounds: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Rect(rect)
                    if rect.rect.width() > 300.0
                        && (rect.rect.aspect_ratio() - 300.0 / 160.0).abs() < 0.001 =>
                {
                    Some(rect)
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            backgrounds.len(),
            1,
            "必须画出唯一的 300:160 宽网格预览背景"
        );
        assert_eq!(
            i32::from(backgrounds[0].fill.to_srgba_unmultiplied()[3]),
            expected_alpha,
            "宽网格预览必须保留正在编辑的背景透明度"
        );
    }
}
