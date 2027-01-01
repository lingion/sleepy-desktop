//! widgets-2 本批: 编辑页外观分区(WidgetEditAppearanceSection.kt)
//! 课程色标记/剩余课程胶囊开关与重置行归入同一张分组卡的真实绘制接线锁。
//! 三行(课程色标记标题、剩余课程胶囊标题、重置行标题)文字落点都在卡片矩形
//! 内, 且左边缘彼此相同、等于卡片左边缘+16(卡自身 0 内边距, 行各自补 16,
//! 不叠成 32)。点击重置行仍回传默认外观。宽网格族没有两个开关但仍有重置行。

use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
use sleepy_app::screens::widgets::edit::{build_edit_sections, reset_appearance, EditState};
use sleepy_app::screens::widgets::ui::{show_edit_page, EditPaintAction};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_app::widgets::appearance::TodayWidgetAppearance;
use sleepy_app::widgets::geometry::{
    WeekGridWideLabelSide, WeekGridWideMode, WeekGridWideSettings,
};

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

fn style() -> sleepy_app::screens::mine::settings::layout::SettingsStyle {
    sleepy_app::screens::mine::settings::layout::SettingsStyle::resolve(false, false)
}

fn edit_state(receiver: &str, appearance: TodayWidgetAppearance) -> EditState {
    EditState {
        widget_id: 1,
        current_binding: None,
        available_tables: vec![],
        use_alias: false,
        receiver_simple_name: Some(receiver.to_string()),
        scroll_enabled: true,
        compact_today_first: true,
        wide_grid_settings: WeekGridWideSettings {
            mode: WeekGridWideMode::Vertical,
            label_side: WeekGridWideLabelSide::Left,
        },
        appearance,
        custom_background_colors: vec![],
        opacity_baseline: 100,
    }
}

/// 用背景颜色标题定位唯一的外观分组卡。页面后续设置卡也有同样的底色和宽度,
/// 不能用宽度区分; 开关和重置行是否同卡仍由各测试独立断言。
fn card_rect(
    output: &egui::FullOutput,
    scheme: &sleepy_app::theme::palette::WakeUpColorScheme,
) -> egui::Rect {
    let title = resolve("widget_background_color");
    let title_pos = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.job.text == title => Some(t.pos),
            _ => None,
        })
        .expect("应画出外观卡的背景颜色标题");
    let mut cards = output.shapes.iter().filter_map(|s| match &s.shape {
        Shape::Rect(r) if r.fill == scheme.surface_container && r.rect.contains(title_pos) => {
            Some(r.rect)
        }
        _ => None,
    });
    let card = cards.next().expect("应画出包含背景颜色标题的外观分组卡");
    assert!(cards.next().is_none(), "背景颜色标题应只属于一张分组卡");
    card
}

fn text_entries(output: &mut egui::FullOutput) -> Vec<(String, egui::Pos2)> {
    output.textures_delta.clear();
    output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Text(t) => Some((t.galley.job.text.clone(), t.pos)),
            _ => None,
        })
        .collect()
}

fn find_pos(entries: &[(String, egui::Pos2)], needle: &str) -> egui::Pos2 {
    entries
        .iter()
        .find(|(text, _)| text.contains(needle))
        .unwrap_or_else(|| panic!("没找到文字: {needle}; 已画出的文字: {entries:?}"))
        .1
}

/// 带尺寸的文字条目: (文本, 左上角位置, galley 尺寸), 用于算垂直中心。
fn text_entries_with_size(output: &mut egui::FullOutput) -> Vec<(String, egui::Pos2, egui::Vec2)> {
    output.textures_delta.clear();
    output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Text(t) => Some((t.galley.job.text.clone(), t.pos, t.galley.rect.size())),
            _ => None,
        })
        .collect()
}

fn find_center_y(entries: &[(String, egui::Pos2, egui::Vec2)], needle: &str) -> f32 {
    let (_, pos, size) = entries
        .iter()
        .find(|(text, _, _)| text.contains(needle))
        .unwrap_or_else(|| panic!("没找到文字: {needle}; 已画出的文字: {entries:?}"));
    pos.y + size.y / 2.0
}

/// 宽 1dp 的分隔线矩形(外观卡内分隔线, appearance_card_divider 画的 hairline)。
fn thin_divider_rects(output: &egui::FullOutput) -> Vec<egui::Rect> {
    output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Rect(r) if (r.rect.height() - 1.0).abs() < 0.1 => Some(r.rect),
            _ => None,
        })
        .collect()
}

#[test]
fn appearance_toggles_and_reset_row_sit_inside_the_card_with_one_16_inset() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state("TodayWidgetReceiver", TodayWidgetAppearance::default());
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());
    let mut output = c.run_ui(base_input(), |ui| {
        let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
    });
    output.textures_delta.clear();
    let card = card_rect(&output, &scheme);
    let marker_title = resolve("widget_course_color_marker");
    let capsule_title = resolve("widget_show_remaining_course_capsule");
    let reset_title = resolve("widget_reset_appearance");
    let entries = text_entries(&mut output);
    let marker_pos = find_pos(&entries, &marker_title);
    let capsule_pos = find_pos(&entries, &capsule_title);
    let reset_pos = find_pos(&entries, &reset_title);

    for (label, pos) in [
        ("课程色标记", marker_pos),
        ("剩余课程胶囊", capsule_pos),
        ("重置", reset_pos),
    ] {
        assert!(
            pos.x >= card.left() && pos.x < card.right(),
            "{label} 文字左边缘 {pos:?} 应落在卡片 {card:?} 的横向范围内"
        );
        assert!(
            pos.y >= card.top() && pos.y < card.bottom(),
            "{label} 文字纵坐标 {pos:?} 应落在卡片 {card:?} 的纵向范围内"
        );
    }

    const EPS: f32 = 0.5;
    assert!(
        (marker_pos.x - capsule_pos.x).abs() < EPS,
        "课程色标记与剩余课程胶囊的左边缘应相同: {marker_pos:?} vs {capsule_pos:?}"
    );
    assert!(
        (marker_pos.x - reset_pos.x).abs() < EPS,
        "开关行与重置行的左边缘应相同: {marker_pos:?} vs {reset_pos:?}"
    );
    assert!(
        (marker_pos.x - (card.left() + 16.0)).abs() < EPS,
        "左边缘应是卡片左边缘+16(单层缩进, 不叠成 32): 行左边缘 {marker_pos:?}, 卡片左边缘 {}",
        card.left()
    );
}

#[test]
fn clicking_reset_row_restores_default_appearance() {
    let c = ctx();
    let scheme = light_scheme();
    let custom = TodayWidgetAppearance {
        opacity: 40,
        background_color_hex: Some("#112233".to_string()),
        course_color_marker: !TodayWidgetAppearance::default().course_color_marker,
        show_remaining_course_capsule: !TodayWidgetAppearance::default()
            .show_remaining_course_capsule,
    };
    let state = edit_state("TodayWidgetReceiver", custom);
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());

    // 先空画两帧, 让分组卡/行布局稳定, 再定位重置行矩形。
    let mut warm = c.run_ui(base_input(), |ui| {
        let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
    });
    warm.textures_delta.clear();
    let mut warm2 = c.run_ui(base_input(), |ui| {
        let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
    });
    warm2.textures_delta.clear();

    let reset_title = resolve("widget_reset_appearance");
    let reset_pos = find_pos(&text_entries(&mut warm2), &reset_title);
    let click_at = egui::pos2(reset_pos.x + 4.0, reset_pos.y + 4.0);

    let press = RawInput {
        events: vec![
            Event::PointerMoved(click_at),
            Event::PointerButton {
                pos: click_at,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let mut mid = c.run_ui(press, |ui| {
        let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
    });
    mid.textures_delta.clear();
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: click_at,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let mut action = None;
    let mut release_output = c.run_ui(release, |ui| {
        action = show_edit_page(ui, &scheme, style(), &state, &sections, None);
    });
    release_output.textures_delta.clear();
    assert_eq!(
        action,
        Some(EditPaintAction::SetAppearance(reset_appearance())),
        "点击重置行应回传默认外观"
    );
}

#[test]
fn wide_grid_family_has_no_toggles_but_still_has_reset_row() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state(
        "WeekGridVerticalWidgetProvider",
        TodayWidgetAppearance::default(),
    );
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());
    let mut output = c.run_ui(base_input(), |ui| {
        let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
    });
    let entries = text_entries(&mut output);
    let marker_title = resolve("widget_course_color_marker");
    let capsule_title = resolve("widget_show_remaining_course_capsule");
    assert!(
        !entries.iter().any(|(t, _)| t.contains(&marker_title)),
        "宽网格族不应有课程色标记开关: {entries:?}"
    );
    assert!(
        !entries.iter().any(|(t, _)| t.contains(&capsule_title)),
        "宽网格族不应有剩余课程胶囊开关: {entries:?}"
    );
    let reset_title = resolve("widget_reset_appearance");
    let _ = find_pos(&entries, &reset_title); // 仍应有重置行。
}

/// 背景底色标题行: 标题("widget_background_color")与右侧默认文案
/// ("widget_background_color_default")应在同一横排里垂直居中对齐
/// (WidgetEditAppearanceSection.kt:264-303 一个横排、两端 Align.CenterVertically)。
#[test]
fn background_color_title_aligns_with_trailing_text_vertical_center() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state("TodayWidgetReceiver", TodayWidgetAppearance::default());
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());
    let mut output = c.run_ui(base_input(), |ui| {
        let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
    });
    let entries = text_entries_with_size(&mut output);
    let title_center_y = find_center_y(&entries, &resolve("widget_background_color"));
    let trailing_center_y = find_center_y(&entries, &resolve("widget_background_color_default"));
    assert!(
        (title_center_y - trailing_center_y).abs() <= 1.0,
        "标题与右侧默认文案垂直中心差应不超过 1: {title_center_y} vs {trailing_center_y}"
    );
}

/// 外观卡内分隔线左右各缩进 16(HorizontalDivider padding horizontal
/// dividerInset), 不像 reminder_sub_divider 那样通栏铺满。
#[test]
fn appearance_card_dividers_are_inset_16_on_both_sides() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state("TodayWidgetReceiver", TodayWidgetAppearance::default());
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());
    let mut output = c.run_ui(base_input(), |ui| {
        let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
    });
    output.textures_delta.clear();
    let card = card_rect(&output, &scheme);
    let dividers: Vec<_> = thin_divider_rects(&output)
        .into_iter()
        .filter(|rect| rect.top() >= card.top() && rect.bottom() <= card.bottom())
        .collect();
    assert!(!dividers.is_empty(), "外观卡内应画出至少一条分隔线");
    const EPS: f32 = 0.5;
    for rect in &dividers {
        assert!(
            (rect.left() - (card.left() + 16.0)).abs() < EPS,
            "分隔线左端应离卡片左边 16: 分隔线 {rect:?}, 卡片 {card:?}"
        );
        assert!(
            (rect.right() - (card.right() - 16.0)).abs() < EPS,
            "分隔线右端应离卡片右边 16: 分隔线 {rect:?}, 卡片 {card:?}"
        );
    }
}

/// 本文件内部专用的字符串解析薄封装, 避免每处都写长路径。
fn resolve(key: &str) -> String {
    sleepy_app::render::strings::resolve_string(key)
}
