//! widget-gallery-cards 批续: 画廊卡片按压反馈与创建冷却契约
//! (WidgetGalleryScreen.kt:169-239/541-640)。命中判断用上一帧位置, 第一次
//! 点击前先空画两帧(与 tests/widget_gallery_expanded_group.rs 同口径)。
//! 只用 pub 接口(GalleryInteraction 字段 / gallery 模块函数 /
//! show_gallery_interactive), 不碰私有实现细节。

use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::widgets::gallery::{
    build_gallery_rows, card_enabled, expire_cooldowns, on_focus_gained, on_focus_lost,
    pin_begin_at, GalleryInteraction,
};
use sleepy_app::screens::widgets::ui::show_gallery_interactive;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_app::widgets::gallery::{build_groups, WidgetGalleryGroup};

#[path = "support/widget_gallery.rs"]
mod widget_gallery_fixture;

fn style() -> SettingsStyle {
    SettingsStyle::resolve(false, false)
}

fn base_input() -> RawInput {
    RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 3000.0),
        )),
        ..Default::default()
    }
}

/// 从不同家族构造 4 个单尺寸组(排成 2 行 2 列, 不带 AccordionChevron,
/// 避免折叠卡箭头几何干扰本批只关心的按压/冷却行为)。
fn four_single_size_groups() -> Vec<WidgetGalleryGroup> {
    let groups: Vec<WidgetGalleryGroup> = build_groups()
        .into_iter()
        .take(4)
        .map(widget_gallery_fixture::single_size_group)
        .collect();
    assert_eq!(groups.len(), 4, "需要构造 4 个单尺寸组才能排成 2 行 2 列");
    groups
}

/// 预览图纹理矩形(带 brush 的 Shape::Rect, 口径同
/// tests/widget_gallery_expanded_group.rs::textured_rects)。
fn textured_rects(shapes: &[egui::epaint::ClippedShape]) -> Vec<egui::Rect> {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Rect(r) if r.brush.is_some() => Some(r.rect),
            _ => None,
        })
        .collect()
}

/// 预览图纹理矩形的 tint(RectShape::filled 的 fill 字段, 本批图+字不随
/// enabled 变淡后, 这个值理应和 enabled 无关恒定)。
fn textured_tints(shapes: &[egui::epaint::ClippedShape]) -> Vec<egui::Color32> {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Rect(r) if r.brush.is_some() => Some(r.fill),
            _ => None,
        })
        .collect()
}

fn pointer_move_press(pos: Pos2) -> RawInput {
    RawInput {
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
    }
}

fn pointer_move_only(pos: Pos2) -> RawInput {
    RawInput {
        events: vec![Event::PointerMoved(pos)],
        ..base_input()
    }
}

fn pointer_release(pos: Pos2) -> RawInput {
    RawInput {
        events: vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    }
}

/// 按下未松手: 预览图网格整体缩到约 0.98, 卡片下方内容(第二行)位置不变;
/// 松手后恢复原宽度, 且只返回一次点击。
#[test]
fn press_without_release_scales_card_and_keeps_siblings_fixed() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let groups = four_single_size_groups();
    let rows = build_gallery_rows(&groups, None);
    let mut interaction = GalleryInteraction::default();

    let paint = |ui: &mut egui::Ui, interaction: &mut GalleryInteraction| -> Option<String> {
        show_gallery_interactive(ui, &scheme, &groups, &rows, interaction, style())
    };

    for _ in 0..2 {
        let mut warm = ctx.run_ui(base_input(), |ui| {
            paint(ui, &mut interaction);
        });
        warm.textures_delta.clear();
    }
    let mut probe = ctx.run_ui(base_input(), |ui| {
        paint(ui, &mut interaction);
    });
    probe.textures_delta.clear();
    let rects = textured_rects(&probe.shapes);
    assert!(rects.len() >= 4, "4 个单尺寸组应各画出一张预览图纹理矩形");
    let card0_rect = rects[0];
    let sibling_row_rect_before = rects[2];
    let pos = card0_rect.center();

    let mut clicked_on_press = None;
    let mut pressed_out = ctx.run_ui(pointer_move_press(pos), |ui| {
        clicked_on_press = paint(ui, &mut interaction);
    });
    pressed_out.textures_delta.clear();
    assert_eq!(clicked_on_press, None, "按下未松手不应算点击");

    let rects_pressed = textured_rects(&pressed_out.shapes);
    let pressed_width = rects_pressed[0].width();
    let expected_pressed_width = card0_rect.width() * 0.98;
    assert!(
        (pressed_width - expected_pressed_width).abs() < 0.5,
        "按压中预览图宽度应约为原宽度的 0.98: {pressed_width} vs {expected_pressed_width}"
    );
    let sibling_row_rect_pressed = rects_pressed[2];
    assert!(
        (sibling_row_rect_pressed.min - sibling_row_rect_before.min).length() < 0.01,
        "按压中卡片下方内容(第二行)的位置不应跳动: {:?} vs {:?}",
        sibling_row_rect_pressed.min,
        sibling_row_rect_before.min
    );

    let mut clicked_on_release = None;
    let mut released_out = ctx.run_ui(pointer_release(pos), |ui| {
        clicked_on_release = paint(ui, &mut interaction);
    });
    released_out.textures_delta.clear();
    assert_eq!(
        clicked_on_release,
        Some(groups[0].primary_variant.receiver_name.to_string()),
        "松手应回传该变体 receiver 名"
    );
    let rects_released = textured_rects(&released_out.shapes);
    assert!(
        (rects_released[0].width() - card0_rect.width()).abs() < 0.5,
        "松手后预览图宽度应恢复原宽度"
    );

    // 只返回一次点击: 再空画一帧(无新事件), 不应该再次回传点击。
    let mut clicked_again = None;
    let mut extra = ctx.run_ui(base_input(), |ui| {
        clicked_again = paint(ui, &mut interaction);
    });
    extra.textures_delta.clear();
    assert_eq!(clicked_again, None, "同一次点击不应回传两次");
}

/// 按下后移动超过 8 就取消按压: 松手不算点击, 按压态已释放。
#[test]
fn move_beyond_cancel_distance_releases_press_without_click() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let groups = four_single_size_groups();
    let rows = build_gallery_rows(&groups, None);
    let mut interaction = GalleryInteraction::default();

    let paint = |ui: &mut egui::Ui, interaction: &mut GalleryInteraction| -> Option<String> {
        show_gallery_interactive(ui, &scheme, &groups, &rows, interaction, style())
    };

    for _ in 0..2 {
        let mut warm = ctx.run_ui(base_input(), |ui| {
            paint(ui, &mut interaction);
        });
        warm.textures_delta.clear();
    }
    let mut probe = ctx.run_ui(base_input(), |ui| {
        paint(ui, &mut interaction);
    });
    probe.textures_delta.clear();
    let pos = textured_rects(&probe.shapes)[0].center();

    let mut pressed_out = ctx.run_ui(pointer_move_press(pos), |ui| {
        paint(ui, &mut interaction);
    });
    pressed_out.textures_delta.clear();
    assert!(
        interaction.active_pressed_card.is_some(),
        "按下应进入互斥按压态"
    );

    let moved_pos = pos + egui::vec2(20.0, 0.0);
    let mut moved_out = ctx.run_ui(pointer_move_only(moved_pos), |ui| {
        paint(ui, &mut interaction);
    });
    moved_out.textures_delta.clear();
    assert!(
        interaction.active_pressed_card.is_none(),
        "移动超过 8 应作废本次按压"
    );

    let mut clicked_on_release = None;
    let mut released_out = ctx.run_ui(pointer_release(moved_pos), |ui| {
        clicked_on_release = paint(ui, &mut interaction);
    });
    released_out.textures_delta.clear();
    assert_eq!(clicked_on_release, None, "移动取消后松手不应算点击");
    assert!(
        interaction.active_pressed_card.is_none(),
        "松手后按压态仍应是空闲"
    );
}

/// 按住多久都算: 持续按住几帧(不移动)再松手, 仍应回传一次点击。
#[test]
fn long_hold_release_still_counts_as_click() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let groups = four_single_size_groups();
    let rows = build_gallery_rows(&groups, None);
    let mut interaction = GalleryInteraction::default();

    let paint = |ui: &mut egui::Ui, interaction: &mut GalleryInteraction| -> Option<String> {
        show_gallery_interactive(ui, &scheme, &groups, &rows, interaction, style())
    };

    for _ in 0..2 {
        let mut warm = ctx.run_ui(base_input(), |ui| {
            paint(ui, &mut interaction);
        });
        warm.textures_delta.clear();
    }
    let mut probe = ctx.run_ui(base_input(), |ui| {
        paint(ui, &mut interaction);
    });
    probe.textures_delta.clear();
    let pos = textured_rects(&probe.shapes)[0].center();

    let mut pressed_out = ctx.run_ui(pointer_move_press(pos), |ui| {
        paint(ui, &mut interaction);
    });
    pressed_out.textures_delta.clear();

    // 按住期间空画若干帧(不移动, 不松手), 模拟「按住很久」, 互斥按压态应
    // 全程保持。
    for _ in 0..5 {
        let mut held = ctx.run_ui(pointer_move_only(pos), |ui| {
            paint(ui, &mut interaction);
        });
        held.textures_delta.clear();
        assert!(
            interaction.active_pressed_card.is_some(),
            "按住期间(未超距/未松手)不应被释放"
        );
    }

    let mut clicked_on_release = None;
    let mut released_out = ctx.run_ui(pointer_release(pos), |ui| {
        clicked_on_release = paint(ui, &mut interaction);
    });
    released_out.textures_delta.clear();
    assert_eq!(
        clicked_on_release,
        Some(groups[0].primary_variant.receiver_name.to_string()),
        "按住多久都算, 松手应回传点击"
    );
}

/// 冷却中的卡点击不返回, 图片颜色与未冷却时相同; 用 expire_cooldowns 推过
/// 2000 毫秒后又能点, 1999 毫秒时仍点不动。
#[test]
fn cooldown_blocks_click_until_pin_cooldown_ms_elapses() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let groups = four_single_size_groups();
    let rows = build_gallery_rows(&groups, None);
    let receiver = groups[0].primary_variant.receiver_name;
    let mut interaction = GalleryInteraction::default();

    let paint = |ui: &mut egui::Ui, interaction: &mut GalleryInteraction| -> Option<String> {
        show_gallery_interactive(ui, &scheme, &groups, &rows, interaction, style())
    };

    for _ in 0..2 {
        let mut warm = ctx.run_ui(base_input(), |ui| {
            paint(ui, &mut interaction);
        });
        warm.textures_delta.clear();
    }
    let mut probe = ctx.run_ui(base_input(), |ui| {
        paint(ui, &mut interaction);
    });
    probe.textures_delta.clear();
    let rects = textured_rects(&probe.shapes);
    let pos = rects[0].center();
    let tint_before_cooldown = textured_tints(&probe.shapes)[0];

    assert!(card_enabled(&interaction, receiver), "初始不在冷却");
    pin_begin_at(&mut interaction, receiver, 1_000);
    assert!(
        !card_enabled(&interaction, receiver),
        "pin_begin_at 后应进入冷却"
    );

    let mut cooling_probe = ctx.run_ui(base_input(), |ui| {
        paint(ui, &mut interaction);
    });
    cooling_probe.textures_delta.clear();
    let tint_during_cooldown = textured_tints(&cooling_probe.shapes)[0];
    assert_eq!(
        tint_before_cooldown, tint_during_cooldown,
        "冷却期间图片颜色应与未冷却时相同, 不应变淡"
    );

    let mut clicked_while_cooling = None;
    let mut pressed_cooling = ctx.run_ui(pointer_move_press(pos), |ui| {
        clicked_while_cooling = paint(ui, &mut interaction);
    });
    pressed_cooling.textures_delta.clear();
    let mut released_cooling = ctx.run_ui(pointer_release(pos), |ui| {
        let result = paint(ui, &mut interaction);
        if result.is_some() {
            clicked_while_cooling = result;
        }
    });
    released_cooling.textures_delta.clear();
    assert_eq!(clicked_while_cooling, None, "冷却中的卡点击不应返回");

    // 1999ms 时仍点不动。
    assert!(
        expire_cooldowns(&mut interaction, 1_000 + 1_999).is_some(),
        "未到期时应仍有剩余毫秒数"
    );
    assert!(
        !card_enabled(&interaction, receiver),
        "1999ms 时仍应在冷却中"
    );

    // 2000ms 到期后又能点。
    assert!(expire_cooldowns(&mut interaction, 1_000 + 2_000).is_none());
    assert!(
        card_enabled(&interaction, receiver),
        "2000ms 到期后应解除冷却"
    );

    let mut clicked_after_expiry = None;
    let mut pressed_after = ctx.run_ui(pointer_move_press(pos), |ui| {
        clicked_after_expiry = paint(ui, &mut interaction);
    });
    pressed_after.textures_delta.clear();
    let mut released_after = ctx.run_ui(pointer_release(pos), |ui| {
        let result = paint(ui, &mut interaction);
        if result.is_some() {
            clicked_after_expiry = result;
        }
    });
    released_after.textures_delta.clear();
    assert_eq!(
        clicked_after_expiry,
        Some(receiver.to_string()),
        "解除冷却后应能再次点击"
    );
}

/// on_focus_gained 在失焦之后调用会清空 cooling 与 cooling_until_ms 两张表。
#[test]
fn focus_gained_after_lost_clears_both_cooldown_tables() {
    let mut interaction = GalleryInteraction::default();
    pin_begin_at(&mut interaction, "TodayWidgetReceiver", 500);
    assert!(!interaction.cooling.is_empty());
    assert!(!interaction.cooling_until_ms.is_empty());

    on_focus_lost(&mut interaction);
    on_focus_gained(&mut interaction);

    assert!(interaction.cooling.is_empty(), "回焦应清空 cooling");
    assert!(
        interaction.cooling_until_ms.is_empty(),
        "回焦应清空 cooling_until_ms"
    );
}
