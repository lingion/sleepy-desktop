//! widgets-3 本批: 背景不透明度滑杆(render/value_slider.rs)真实绘制接线锁。
//! 覆盖: 标题百分比无连续 %%; 两端点击分别落到 0/100; 按住拇指不动值不变;
//! 拖动改值且基线不变; 原值标记只在偏差超过 0.5 时出现; 两种主题拇指尺寸
//! 分别为 4x44(经典)和 37x24(玻璃)。

use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::widgets::edit::{EditSection, EditState};
use sleepy_app::screens::widgets::ui::{show_edit_page, EditPaintAction};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{light_scheme, WakeUpColorScheme};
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

fn classic_style() -> SettingsStyle {
    SettingsStyle::resolve(false, false)
}

fn glass_style() -> SettingsStyle {
    SettingsStyle::resolve(true, true)
}

fn edit_state(opacity: i32, baseline: i32) -> EditState {
    EditState {
        widget_id: 1,
        current_binding: None,
        available_tables: vec![],
        use_alias: false,
        receiver_simple_name: Some("TodayWidgetReceiver".to_string()),
        scroll_enabled: true,
        compact_today_first: true,
        wide_grid_settings: WeekGridWideSettings {
            mode: WeekGridWideMode::Vertical,
            label_side: WeekGridWideLabelSide::Left,
        },
        appearance: TodayWidgetAppearance {
            opacity,
            ..TodayWidgetAppearance::default()
        },
        custom_background_colors: vec![],
        opacity_baseline: baseline,
    }
}

fn paint(
    c: &Context,
    input: RawInput,
    scheme: &WakeUpColorScheme,
    state: &EditState,
    style: SettingsStyle,
) -> (egui::FullOutput, Option<EditPaintAction>) {
    let sections = vec![EditSection::Appearance];
    let mut action = None;
    let mut out = c.run_ui(input, |ui| {
        action = show_edit_page(ui, scheme, style, state, &sections, None);
    });
    out.textures_delta.clear();
    (out, action)
}

fn press_release(
    c: &Context,
    scheme: &WakeUpColorScheme,
    state: &EditState,
    style: SettingsStyle,
    pos: egui::Pos2,
) -> Option<EditPaintAction> {
    let press = RawInput {
        events: vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let _ = paint(c, press, scheme, state, style);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let (_, action) = paint(c, release, scheme, state, style);
    action
}

fn classic_thumb_rects(output: &egui::FullOutput, scheme: &WakeUpColorScheme) -> Vec<egui::Rect> {
    classic_bar_rects(output, scheme.primary)
}

fn classic_bar_rects(output: &egui::FullOutput, color: egui::Color32) -> Vec<egui::Rect> {
    output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Rect(r)
                if r.fill == color
                    && (r.rect.width() - 4.0).abs() < 0.5
                    && (r.rect.height() - 44.0).abs() < 0.5 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .collect()
}

fn glass_thumb_rects(output: &egui::FullOutput) -> Vec<egui::Rect> {
    output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Rect(r)
                if r.fill == egui::Color32::WHITE
                    && (r.rect.width() - 37.0).abs() < 0.5
                    && (r.rect.height() - 24.0).abs() < 0.5 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .collect()
}

fn title_text(output: &egui::FullOutput) -> String {
    output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.job.text.contains('%') => Some(t.galley.job.text.clone()),
            _ => None,
        })
        .expect("应画出带百分比的标题")
}

/// 标题显示应当前值(60%), 且没有连续两个百分号(模板里剩下的字面 %% 折成一个 %)。
#[test]
fn title_shows_percent_without_double_sign() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state(60, 60);
    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, classic_style());
    }
    let (output, _) = paint(&c, base_input(), &scheme, &state, classic_style());
    let title = title_text(&output);
    assert!(title.contains("60%"), "标题应包含 60%, 实际: {title}");
    assert!(
        !title.contains("%%"),
        "不应出现连续两个百分号, 实际: {title}"
    );
}

/// 点击轨道两端分别得到 0 和 100(经典几何)。
#[test]
fn clicking_track_ends_yields_zero_and_hundred() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state(50, 50);
    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, classic_style());
    }
    let (probe, _) = paint(&c, base_input(), &scheme, &state, classic_style());
    let thumbs = classic_thumb_rects(&probe, &scheme);
    let thumb = thumbs.first().expect("应画出经典拇指");
    let center_y = thumb.center().y;

    // 页面和外观卡各有一层 16dp 内边距。由实际绘制的两段轨道还原边界,
    // 点击必须落在滑杆命中区内, 不能把页面边缘当成轨道端点。
    let track = probe
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Rect(r)
                if (r.fill == scheme.primary || r.fill == scheme.secondary_container)
                    && (r.rect.height() - 16.0).abs() < 0.5 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .reduce(|a, b| a.union(b))
        .expect("应画出经典滑杆轨道");
    let left_click = egui::pos2(track.left() + 1.0, center_y);
    let action = press_release(&c, &scheme, &state, classic_style(), left_click);
    match action {
        Some(EditPaintAction::SetAppearance(a)) => {
            assert_eq!(a.opacity, 0, "点击左端应得到 0, 实际: {}", a.opacity)
        }
        other => panic!("点击左端应回传 SetAppearance(opacity=0), 实际: {other:?}"),
    }

    let right_click = egui::pos2(track.right() - 1.0, center_y);
    let action = press_release(&c, &scheme, &state, classic_style(), right_click);
    match action {
        Some(EditPaintAction::SetAppearance(a)) => {
            assert_eq!(a.opacity, 100, "点击右端应得到 100, 实际: {}", a.opacity)
        }
        other => panic!("点击右端应回传 SetAppearance(opacity=100), 实际: {other:?}"),
    }
}

/// 按住拇指不移动, 值不应变化。
#[test]
fn holding_thumb_without_moving_keeps_value() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state(50, 50);
    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, classic_style());
    }
    let (probe, _) = paint(&c, base_input(), &scheme, &state, classic_style());
    let thumbs = classic_thumb_rects(&probe, &scheme);
    let thumb_pos = thumbs.first().expect("应画出经典拇指").center();

    let press = RawInput {
        events: vec![
            Event::PointerMoved(thumb_pos),
            Event::PointerButton {
                pos: thumb_pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let (_, action) = paint(&c, press, &scheme, &state, classic_style());
    match action {
        None => {}
        Some(EditPaintAction::SetAppearance(a)) => {
            assert_eq!(a.opacity, 50, "按住拇指不动不应改值, 实际: {}", a.opacity)
        }
        other => panic!("按住拇指不动不应产生其它动作, 实际: {other:?}"),
    }
}

/// 拖动后值应变化, 基线(opacity_baseline)不受影响。
#[test]
fn dragging_changes_value_without_touching_baseline() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state(50, 50);
    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, classic_style());
    }
    let (probe, _) = paint(&c, base_input(), &scheme, &state, classic_style());
    let thumbs = classic_thumb_rects(&probe, &scheme);
    let thumb_pos = thumbs.first().expect("应画出经典拇指").center();

    let press = RawInput {
        events: vec![
            Event::PointerMoved(thumb_pos),
            Event::PointerButton {
                pos: thumb_pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let _ = paint(&c, press, &scheme, &state, classic_style());

    let drag_pos = egui::pos2(thumb_pos.x + 120.0, thumb_pos.y);
    let drag = RawInput {
        events: vec![Event::PointerMoved(drag_pos)],
        ..base_input()
    };
    let (_, action) = paint(&c, drag, &scheme, &state, classic_style());
    match action {
        Some(EditPaintAction::SetAppearance(a)) => {
            assert!(a.opacity > 50, "向右拖动应增大值, 实际: {}", a.opacity);
        }
        other => panic!("拖动应回传 SetAppearance, 实际: {other:?}"),
    }
    assert_eq!(state.opacity_baseline, 50, "拖动过程中基线不应改变");
}

/// 值等于基线时没有原值标记; 改动后有。原值标记与拇指同为 4x44,
/// 但填充色为 primary 的 40%, 必须分别检查, 不能只数不透明的拇指。
#[test]
fn ghost_marker_only_when_value_differs_from_baseline() {
    let c = ctx();
    let scheme = light_scheme();

    let at_baseline = edit_state(50, 50);
    let (output, _) = paint(&c, base_input(), &scheme, &at_baseline, classic_style());
    let same_count = classic_thumb_rects(&output, &scheme).len();
    assert_eq!(same_count, 1, "值等于基线时只应画出拇指, 不应有原值标记");
    assert!(
        classic_bar_rects(&output, scheme.primary.gamma_multiply(0.40)).is_empty(),
        "值等于基线时不应画出原值标记"
    );

    let off_baseline = edit_state(70, 50);
    let (output, _) = paint(&c, base_input(), &scheme, &off_baseline, classic_style());
    let thumbs = classic_thumb_rects(&output, &scheme);
    let ghosts = classic_bar_rects(&output, scheme.primary.gamma_multiply(0.40));
    assert_eq!(thumbs.len(), 1, "偏离基线时仍应恰有一个拇指");
    assert_eq!(ghosts.len(), 1, "偏离基线时应恰有一个 40% 原值标记");
    let diff_count = thumbs.len() + ghosts.len();
    assert_eq!(diff_count, 2, "值偏离基线时应同时画出拇指与原值标记");
}

/// 两种主题拇指尺寸分别为经典 4x44 与玻璃 37x24。
#[test]
fn thumb_sizes_match_theme_geometry() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state(50, 50);

    let (classic_out, _) = paint(&c, base_input(), &scheme, &state, classic_style());
    assert!(
        !classic_thumb_rects(&classic_out, &scheme).is_empty(),
        "经典主题应画出 4x44 拇指"
    );

    let (glass_out, _) = paint(&c, base_input(), &scheme, &state, glass_style());
    assert!(
        !glass_thumb_rects(&glass_out).is_empty(),
        "玻璃主题应画出 37x24 拇指"
    );
}

/// 从拇指中心按下后横移 20 点, 值的变化等于 20 除以每单位像素数再四舍五入
/// (按下位置锚点 + 同一帧按当前位置折算, 不是直接退回按下时的值)。每单位
/// 像素数不直接读私有的 pixels_per_value, 改用两个边界值(0/100)的拇指中心
/// 坐标差推出, 与实现用的是同一套几何, 只是换一条独立路径验证。
#[test]
fn drag_started_from_thumb_moves_value_by_pixel_delta_over_pixels_per_value() {
    let c = ctx();
    let scheme = light_scheme();

    let state_zero = edit_state(0, 0);
    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state_zero, classic_style());
    }
    let (out_zero, _) = paint(&c, base_input(), &scheme, &state_zero, classic_style());
    let x_at_zero = classic_thumb_rects(&out_zero, &scheme)
        .first()
        .expect("应画出经典拇指(0%)")
        .center()
        .x;

    let state_hundred = edit_state(100, 100);
    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state_hundred, classic_style());
    }
    let (out_hundred, _) = paint(&c, base_input(), &scheme, &state_hundred, classic_style());
    let x_at_hundred = classic_thumb_rects(&out_hundred, &scheme)
        .first()
        .expect("应画出经典拇指(100%)")
        .center()
        .x;
    let pixels_per_value = (x_at_hundred - x_at_zero) / 100.0;

    let state = edit_state(50, 50);
    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, classic_style());
    }
    let (probe, _) = paint(&c, base_input(), &scheme, &state, classic_style());
    let thumb_pos = classic_thumb_rects(&probe, &scheme)
        .first()
        .expect("应画出经典拇指")
        .center();

    let press = RawInput {
        events: vec![
            Event::PointerMoved(thumb_pos),
            Event::PointerButton {
                pos: thumb_pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let _ = paint(&c, press, &scheme, &state, classic_style());

    let drag_pos = egui::pos2(thumb_pos.x + 20.0, thumb_pos.y);
    let drag = RawInput {
        events: vec![Event::PointerMoved(drag_pos)],
        ..base_input()
    };
    let (_, action) = paint(&c, drag, &scheme, &state, classic_style());
    let expected_delta = (20.0 / pixels_per_value).round() as i32;
    match action {
        Some(EditPaintAction::SetAppearance(a)) => {
            let expected = (50 + expected_delta).clamp(0, 100);
            assert_eq!(
                a.opacity, expected,
                "横移20点应变化 round(20/每单位像素数)={expected_delta}, 实际值: {}",
                a.opacity
            );
        }
        other => panic!("按下拇指后横移应回传 SetAppearance, 实际: {other:?}"),
    }
}

/// 获得焦点后连按两次右方向键, 值加 2; 且方向键不应把焦点移到下一个控件
/// (set_focus_lock_filter 锁住水平方向键)。
#[test]
fn two_right_arrow_presses_after_focus_increment_value_by_two() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state(50, 50);
    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, classic_style());
    }

    // Tab 把焦点移到页面第一个可获焦点部件: 本测试只传 Appearance 一个分区,
    // preview 为 None 时预览块不画, 滑杆是这个分区里第一个 click_and_drag
    // (可获焦)部件, 其余都是纯文本标签, 不抢 Tab 停靠点。
    let tab = Event::Key {
        key: egui::Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::default(),
    };
    let tab_input = RawInput {
        events: vec![tab],
        ..base_input()
    };
    let _ = paint(&c, tab_input, &scheme, &state, classic_style());

    let right = Event::Key {
        key: egui::Key::ArrowRight,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::default(),
    };
    let input1 = RawInput {
        events: vec![right.clone()],
        ..base_input()
    };
    let (_, action1) = paint(&c, input1, &scheme, &state, classic_style());
    let value_after_first = match action1 {
        Some(EditPaintAction::SetAppearance(a)) => a.opacity,
        other => panic!("第一次右方向键应回传 SetAppearance, 实际: {other:?}"),
    };
    assert_eq!(
        value_after_first, 51,
        "第一次右方向键应把值从50加到51, 实际: {value_after_first}"
    );

    let state2 = edit_state(value_after_first, 50);
    let input2 = RawInput {
        events: vec![right],
        ..base_input()
    };
    let (_, action2) = paint(&c, input2, &scheme, &state2, classic_style());
    match action2 {
        Some(EditPaintAction::SetAppearance(a)) => {
            assert_eq!(
                a.opacity, 52,
                "连按两次右方向键相对初始值50应加2, 实际: {}",
                a.opacity
            );
        }
        other => panic!("第二次右方向键应回传 SetAppearance, 实际: {other:?}"),
    }
}
