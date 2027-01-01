//! widgets-2 本批: 编辑页 Schedule/Alias/Compact 三个分区改用
//! display_mode_option_row(DisplayModeOption 合并口径, SettingsCards.kt:318-368)
//! 后的真实绘制接线锁。整行一个命中矩形: 点文字右侧的空白处(行尾)也能触发与
//! 点文字本身相同的动作; 选中行画出 CHECK_OUTLINED 对勾, 未选中行不画。
//! 纯 CPU 无头 egui Context, 点击前先空画两帧, 让布局与字体图集稳定。

use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
use sleepy_app::render::settings::mine_separator_color;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::widgets::edit::{
    build_alias_options, build_compact_options, build_edit_sections, build_schedule_options,
    EditSection, EditState,
};
use sleepy_app::screens::widgets::ui::{show_edit_page, EditPaintAction};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{dark_scheme, light_scheme, WakeUpColorScheme};
use sleepy_app::widgets::appearance::TodayWidgetAppearance;
use sleepy_app::widgets::geometry::{
    WeekGridWideLabelSide, WeekGridWideMode, WeekGridWideSettings,
};

fn ctx() -> Context {
    let c = Context::default();
    c.set_visuals(egui::Visuals::light());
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

fn glass_style() -> SettingsStyle {
    SettingsStyle::resolve(true, true)
}

/// 只测课表、别名、三天窗口的选项行, 避免把外观卡自己的分隔线算进来。
fn option_sections(state: &EditState) -> Vec<EditSection> {
    assert_eq!(build_schedule_options(state).len(), 2);
    assert_eq!(build_alias_options(state.use_alias).len(), 2);
    assert_eq!(build_compact_options(state.compact_today_first).len(), 2);
    let sections: Vec<_> = build_edit_sections(state.receiver_simple_name.as_deref())
        .into_iter()
        .filter(|section| {
            matches!(
                section,
                EditSection::Schedule | EditSection::Alias | EditSection::Compact
            )
        })
        .collect();
    assert_eq!(
        sections,
        [
            EditSection::Schedule,
            EditSection::Alias,
            EditSection::Compact
        ],
        "夹具应挂载三个选项行分区"
    );
    sections
}

fn paint_with_style(
    c: &Context,
    input: RawInput,
    scheme: &WakeUpColorScheme,
    state: &EditState,
    sections: &[EditSection],
    style: SettingsStyle,
) -> (egui::FullOutput, Option<EditPaintAction>) {
    let mut action = None;
    let mut out = c.run_ui(input, |ui| {
        action = show_edit_page(ui, scheme, style, state, sections, None);
    });
    out.textures_delta.clear();
    (out, action)
}

/// display_mode_option_row 的分隔线矩形: mine_separator_color 填充、高度 1dp
/// 的矩形(经典/玻璃用同一颜色函数, 按 style 区分取值, 这里只按形状+填充色筛选,
/// 不关心具体是哪个 style 的颜色, 调用方按自己传入的 style 取正确颜色比较)。
fn divider_rects(output: &egui::FullOutput, color: egui::Color32) -> Vec<egui::Rect> {
    output
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) if r.fill == color && (r.rect.height() - 1.0).abs() < 0.01 => {
                Some(r.rect)
            }
            _ => None,
        })
        .collect()
}

/// 经典主题三个选项行(Alias 分区「原名」「别名」两行, Compact 分区两行)上方
/// 都不应画分隔线图元(DisplayModeOption 经典分支完全不读 showTopSeparator)。
#[test]
fn classic_option_rows_have_no_top_divider() {
    for dark in [false, true] {
        let (probe, scheme) = option_probe(dark, style());
        let classic_separator = mine_separator_color(&scheme, style(), dark);
        assert!(
            divider_rects(&probe, classic_separator).is_empty(),
            "经典主题的选项行不应画出分隔线矩形(dark={dark})"
        );
    }
}

/// 玻璃主题下, 第二行起(index>0)应画出分隔线; 第一行(index==0)不画。
#[test]
fn glass_option_rows_show_divider_from_second_row() {
    for dark in [false, true] {
        let (probe, scheme) = option_probe(dark, glass_style());
        let glass_separator = mine_separator_color(&scheme, glass_style(), dark);
        let dividers = divider_rects(&probe, glass_separator);
        assert_eq!(
            dividers.len(),
            3,
            "三个两行选项卡应各画一条玻璃分隔线(dark={dark})"
        );
        let labels = [
            ("widget_edit_default_label", "数学课表"),
            ("settings_name_original", "settings_name_alias"),
            (
                "widget_edit_compact_today_first",
                "widget_edit_compact_today_second",
            ),
        ];
        for (first, second) in labels {
            let first = text_center(&probe, &sleepy_app::render::strings::resolve_string(first));
            let second = text_center(&probe, &sleepy_app::render::strings::resolve_string(second));
            let card = probe
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    Shape::Rect(rect)
                        if rect.fill == scheme.surface_container
                            && rect.rect.contains(first)
                            && rect.rect.contains(second) =>
                    {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .expect("两条选项应位于同一张分组卡内");
            let in_card: Vec<_> = dividers
                .iter()
                .filter(|rect| card.contains_rect(**rect))
                .collect();
            assert_eq!(in_card.len(), 1, "每张卡只有第二行上方一条分隔线");
            let divider = in_card[0];
            assert!((divider.left() - card.left() - 16.0).abs() < 0.5);
            assert!((card.right() - divider.right() - 16.0).abs() < 0.5);
            assert!((divider.top() - first.y - 26.0).abs() < 0.5);
            assert!((second.y - divider.bottom() - 26.0).abs() < 0.5);
        }
    }
}

fn option_probe(dark: bool, style: SettingsStyle) -> (egui::FullOutput, WakeUpColorScheme) {
    let c = ctx();
    c.set_visuals(if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    });
    let scheme = if dark { dark_scheme() } else { light_scheme() };
    let state = edit_state();
    let sections = option_sections(&state);
    for _ in 0..2 {
        let _ = paint_with_style(&c, base_input(), &scheme, &state, &sections, style);
    }
    let (probe, _) = paint_with_style(&c, base_input(), &scheme, &state, &sections, style);
    (probe, scheme)
}

/// Alias 分区「原名」「别名」两个选项行首尾相接, 不留 item_spacing 缝隙
/// (误差不超过 0.5)。
#[test]
fn adjacent_option_rows_abut_without_gap() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state();
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());

    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, &sections);
    }
    let (probe, _) = paint(&c, base_input(), &scheme, &state, &sections);
    let first_center = text_center(&probe, "原名");
    let second_center = text_center(&probe, "别名");
    // 两行行高相同(均无副标题), 中心间距即为行高; 用行高一半还原行底/行顶,
    // 再断言行底==行顶(首尾相接)。两行都是 52 的最小行高(无换行文本)。
    const ROW_H: f32 = 52.0;
    let first_bottom = first_center.y + ROW_H / 2.0;
    let second_top = second_center.y - ROW_H / 2.0;
    assert!(
        (first_bottom - second_top).abs() < 0.5,
        "相邻选项行应首尾相接, 实际缝隙 {}",
        (first_bottom - second_top).abs()
    );
}

/// 重置行最小高不小于 52, 且左侧 16 内边距区域(最左 4 像素处)也能触发重置。
#[test]
fn reset_row_min_height_and_left_padding_clickable() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state();
    let sections = vec![EditSection::Appearance];

    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, &sections);
    }
    let (probe, _) = paint(&c, base_input(), &scheme, &state, &sections);
    let reset_text = sleepy_app::render::strings::resolve_string("widget_reset_appearance");
    let reset_center = text_center(&probe, &reset_text);

    let card = probe
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Rect(r)
                if r.fill == scheme.surface_container && r.rect.contains(reset_center) =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("重置行应在外观卡内");
    let row_height = 2.0 * (card.bottom() - reset_center.y);
    assert!(row_height >= 52.0, "重置行最小高应为 52: {row_height}");
    // 卡片之外还有页面的 16dp 内边距, 从卡片左边缘向内取 4dp。
    let left_edge = egui::pos2(card.left() + 4.0, reset_center.y);
    let press = RawInput {
        events: vec![
            Event::PointerMoved(left_edge),
            Event::PointerButton {
                pos: left_edge,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let _ = paint(&c, press, &scheme, &state, &sections);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: left_edge,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let (_, action) = paint(&c, release, &scheme, &state, &sections);
    assert_eq!(
        action,
        Some(EditPaintAction::SetAppearance(
            sleepy_app::screens::widgets::edit::reset_appearance()
        )),
        "点重置行最左侧 4 像素处(左右 16 内边距之内)也应触发重置"
    );
}

/// 同时挂 Schedule/Alias/Compact 三个分区(Compact 要求 receiver 命中
/// compact_window::applies_to 的两个 receiver 之一)。
fn edit_state() -> EditState {
    EditState {
        widget_id: 1,
        current_binding: None,
        available_tables: vec![(7, "数学课表".to_string())],
        use_alias: false,
        receiver_simple_name: Some("WeekListSmallWidgetReceiver".to_string()),
        scroll_enabled: true,
        compact_today_first: true,
        wide_grid_settings: WeekGridWideSettings {
            mode: WeekGridWideMode::Vertical,
            label_side: WeekGridWideLabelSide::Left,
        },
        appearance: TodayWidgetAppearance::default(),
        custom_background_colors: vec![],
        opacity_baseline: 100,
    }
}

fn paint(
    c: &Context,
    input: RawInput,
    scheme: &WakeUpColorScheme,
    state: &EditState,
    sections: &[EditSection],
) -> (egui::FullOutput, Option<EditPaintAction>) {
    let mut action = None;
    let mut out = c.run_ui(input, |ui| {
        action = show_edit_page(ui, scheme, style(), state, sections, None);
    });
    out.textures_delta.clear();
    (out, action)
}

fn text_center(output: &egui::FullOutput, needle: &str) -> egui::Pos2 {
    output
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Text(t) if t.galley.text() == needle => {
                Some(egui::pos2(t.pos.x, t.pos.y + t.galley.size().y / 2.0))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("应画出 {needle:?} 行"))
}

fn has_primary_check_near(
    output: &egui::FullOutput,
    scheme: &WakeUpColorScheme,
    row_center_y: f32,
) -> bool {
    output.shapes.iter().any(|c| match &c.shape {
        Shape::Mesh(m) if !m.vertices.is_empty() && m.vertices[0].color == scheme.primary => {
            let b = m.calc_bounds();
            b.center().x > 400.0 && (b.center().y - row_center_y).abs() < 20.0
        }
        _ => false,
    })
}

/// 点行尾空白(文字右侧, 未选中行没有对勾, 该处确为空白)也能触发动作。
#[test]
fn clicking_schedule_option_tail_emits_bind_table() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state();
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());

    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, &sections);
    }
    let (probe, _) = paint(&c, base_input(), &scheme, &state, &sections);
    let center = text_center(&probe, "数学课表");
    let tail = egui::pos2(580.0, center.y);

    let press = RawInput {
        events: vec![
            Event::PointerMoved(tail),
            Event::PointerButton {
                pos: tail,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let _ = paint(&c, press, &scheme, &state, &sections);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: tail,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let (_, action) = paint(&c, release, &scheme, &state, &sections);
    assert_eq!(
        action,
        Some(EditPaintAction::BindTable(Some(7))),
        "点课表选项行尾空白应回传 BindTable(Some(7))"
    );
}

#[test]
fn clicking_alias_option_tail_emits_set_alias() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state();
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());

    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, &sections);
    }
    let (probe, _) = paint(&c, base_input(), &scheme, &state, &sections);
    let center = text_center(&probe, "别名");
    let tail = egui::pos2(580.0, center.y);

    let press = RawInput {
        events: vec![
            Event::PointerMoved(tail),
            Event::PointerButton {
                pos: tail,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let _ = paint(&c, press, &scheme, &state, &sections);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: tail,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let (_, action) = paint(&c, release, &scheme, &state, &sections);
    assert_eq!(
        action,
        Some(EditPaintAction::SetAlias(true)),
        "点别名选项行尾空白应回传 SetAlias(true)"
    );
}

#[test]
fn clicking_compact_option_tail_emits_set_compact_today_first() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state();
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());

    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, &sections);
    }
    let (probe, _) = paint(&c, base_input(), &scheme, &state, &sections);
    let center = text_center(&probe, "今日居于第二位");
    let tail = egui::pos2(580.0, center.y);

    let press = RawInput {
        events: vec![
            Event::PointerMoved(tail),
            Event::PointerButton {
                pos: tail,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let _ = paint(&c, press, &scheme, &state, &sections);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: tail,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let (_, action) = paint(&c, release, &scheme, &state, &sections);
    assert_eq!(
        action,
        Some(EditPaintAction::SetCompactTodayFirst(false)),
        "点三天窗口选项行尾空白应回传 SetCompactTodayFirst(false)"
    );
}

/// 选中行(原名, use_alias=false 时选中)画出 primary 色对勾; 未选中行(别名)不画。
#[test]
fn selected_option_row_paints_check_unselected_does_not() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state();
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());

    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, &sections);
    }
    let (probe, _) = paint(&c, base_input(), &scheme, &state, &sections);
    let selected_y = text_center(&probe, "原名").y;
    let unselected_y = text_center(&probe, "别名").y;

    assert!(
        has_primary_check_near(&probe, &scheme, selected_y),
        "选中的\"原名\"行应画出 primary 色对勾"
    );
    assert!(
        !has_primary_check_near(&probe, &scheme, unselected_y),
        "未选中的\"别名\"行不应画对勾"
    );
}
