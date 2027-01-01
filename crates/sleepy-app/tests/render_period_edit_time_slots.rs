//! 作息表编辑页节次折叠卡整宽化回归锁(PeriodTableEditScreen.kt:231-262
//! AccordionHeader 整宽卡片 + 箭头, 复用 render::manage::paint_time_slots_header)。

use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
use sleepy_app::render::period_edit::{draw_period_edit_page, PeriodEditAction, PeriodEditState};
use sleepy_app::render::strings::resolve_string;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::model::PeriodTable;
use sleepy_core::prefs::store::UiStyle;
use sleepy_core::time_table::TimeSlotRow;

fn base_input() -> RawInput {
    RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 1400.0),
        )),
        ..Default::default()
    }
}

fn rows() -> Vec<TimeSlotRow> {
    vec![TimeSlotRow {
        node: 1,
        start: "08:00".to_owned(),
        end: "08:45".to_owned(),
        edge_class: None,
    }]
}

fn frame(
    c: &Context,
    input: RawInput,
    scheme: &sleepy_app::theme::palette::WakeUpColorScheme,
    style: UiStyle,
    state: &mut PeriodEditState,
) -> (egui::FullOutput, Vec<PeriodEditAction>) {
    let mut actions = Vec::new();
    let mut out = c.run_ui(input, |ui| {
        actions = draw_period_edit_page(ui, scheme, style, state);
    });
    out.textures_delta.clear();
    (out, actions)
}

fn time_slots_card_fill_rect(
    out: &egui::FullOutput,
    scheme: &sleepy_app::theme::palette::WakeUpColorScheme,
) -> egui::Rect {
    let title = resolve_string("edit_table_time_slots");
    let title_center = out
        .shapes
        .iter()
        .find_map(|cl| match &cl.shape {
            Shape::Text(t) if t.galley.text() == title => Some(t.pos + t.galley.size() * 0.5),
            _ => None,
        })
        .expect("应画出节次折叠卡标题");
    // 名称卡先绘制, 且与节次卡同为 surface_container; 仅按颜色取首项会点错卡。
    out.shapes
        .iter()
        .find_map(|cl| match &cl.shape {
            Shape::Rect(r)
                if r.fill == scheme.surface_container && r.rect.contains(title_center) =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("应画出包含节次标题的折叠卡填充矩形")
}

/// 收起时折叠卡填充矩形宽应等于可用宽(整宽卡片, 不随内容收缩)。
#[test]
fn collapsed_time_slots_card_fill_rect_spans_available_width() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let mut state = PeriodEditState::new(
        PeriodTable {
            name: "甲".to_owned(),
            ..PeriodTable::default()
        },
        rows(),
        false,
    );
    state.time_slots_expanded = false;

    let (out, _) = frame(&ctx, base_input(), &scheme, UiStyle::Classic, &mut state);
    let available_width = 600.0 - 2.0 * 16.0; // 页边距 16 + 16。
    let fill_rect = time_slots_card_fill_rect(&out, &scheme);
    assert!(
        (fill_rect.width() - available_width).abs() < 0.5,
        "收起时折叠卡填充矩形应整宽, 实际宽度: {}",
        fill_rect.width()
    );
}

/// 点头部最右侧(箭头所在区域)也应触发 PeriodEditAction::ToggleTimeSlots
/// (整宽整行可点, 不止标题文字那一小块)。
#[test]
fn clicking_header_far_right_toggles_time_slots() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let mut state = PeriodEditState::new(
        PeriodTable {
            name: "乙".to_owned(),
            ..PeriodTable::default()
        },
        rows(),
        false,
    );
    state.time_slots_expanded = false;

    let (warmup, _) = frame(&ctx, base_input(), &scheme, UiStyle::Classic, &mut state);
    let fill_rect = time_slots_card_fill_rect(&warmup, &scheme);
    assert!(
        ctx.interactive_rects_last_pass().contains(&fill_rect),
        "收起时节次头的可点矩形应覆盖整张折叠卡: {fill_rect:?}"
    );
    // 最右侧偏内 2dp, 避开圆角边缘, 仍落在箭头右侧的整行命中区内。
    let far_right = egui::pos2(fill_rect.max.x - 2.0, fill_rect.center().y);

    let press = RawInput {
        events: vec![
            Event::PointerMoved(far_right),
            Event::PointerButton {
                pos: far_right,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let _ = frame(&ctx, press, &scheme, UiStyle::Classic, &mut state);

    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: far_right,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let (_out, actions) = frame(&ctx, release, &scheme, UiStyle::Classic, &mut state);
    assert!(
        actions.contains(&PeriodEditAction::ToggleTimeSlots),
        "点头部最右侧应触发折叠态切换"
    );
}

/// 收起与展开态箭头都应画出图形(经典旋转箭头 / 玻璃上下箭头), 不因整宽
/// 改造而丢失。
#[test]
fn time_slots_header_arrow_present_when_collapsed_and_expanded() {
    for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
        for expanded in [false, true] {
            let ctx = Context::default();
            install_fonts(&ctx);
            let scheme = light_scheme();
            let mut state = PeriodEditState::new(
                PeriodTable {
                    name: "丙".to_owned(),
                    ..PeriodTable::default()
                },
                rows(),
                false,
            );
            state.time_slots_expanded = expanded;

            let shape_count_before = {
                let (out, _) = frame(&ctx, base_input(), &scheme, style, &mut state);
                out.shapes.len()
            };
            // 二次画帧稳定动画插值(经典旋转箭头依赖 animate_bool_with_time)。
            let (out, _) = frame(&ctx, base_input(), &scheme, style, &mut state);
            assert!(
                shape_count_before > 0 && !out.shapes.is_empty(),
                "{style:?} expanded={expanded} 应画出形状"
            );
            let has_mesh = out
                .shapes
                .iter()
                .any(|cl| matches!(&cl.shape, Shape::Mesh(_)));
            assert!(
                has_mesh,
                "{style:?} expanded={expanded} 应画出箭头图形(mesh)"
            );
        }
    }
}
