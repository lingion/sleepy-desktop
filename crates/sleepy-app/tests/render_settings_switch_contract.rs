//! 设置页开关契约: 所有设置开关都是 Material3 Switch 样式, 不是 egui 复选框。
//! 纯 CPU 无头 egui Context 单帧, 断言输出形状几何与颜色, 不出图、不碰 GPU。
//! 依据 Material3 Switch 默认几何: 轨道 52x32 全圆角; 选中轨道 primary、拇指 onPrimary 直径 24;
//! 未选中轨道 surfaceVariant(G10-003: AboutScreen.kt:437-442 显式 SwitchDefaults.colors 给的
//! uncheckedTrackColor, 该函数全站共用) 加 2dp outline 描边、拇指 outline 直径 16。

use egui::epaint::ClippedShape;
use egui::{pos2, vec2, Context, RawInput, Rect, Shape};
use sleepy_app::render::choice_menu::ChoiceSession;
use sleepy_app::render::settings::{show_general_page, show_widget_page};
use sleepy_app::screens::mine::settings::general::UndoState;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::mine::settings::widget::GlobalCardState;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{light_scheme, WakeUpColorScheme};

const CLASSIC: SettingsStyle = SettingsStyle::resolve(false, false);
const TRACK_W: f32 = 52.0;
const TRACK_H: f32 = 32.0;

fn run_in_pane(page: impl FnMut(&mut egui::Ui)) -> Vec<ClippedShape> {
    let mut page = page;
    let ctx = Context::default();
    install_fonts(&ctx);
    let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(412.0, 900.0));
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 1200.0))),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
            ui.set_clip_rect(pane);
            page(ui);
        });
    });
    output.textures_delta.clear();
    output.shapes
}

/// 轨道: 52x32 的矩形形状。
fn track_rects(shapes: &[ClippedShape]) -> Vec<&egui::epaint::RectShape> {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r)
                if (r.rect.width() - TRACK_W).abs() < 0.6
                    && (r.rect.height() - TRACK_H).abs() < 0.6 =>
            {
                Some(r)
            }
            _ => None,
        })
        .collect()
}

fn thumb_radius_and_fill(shapes: &[ClippedShape], track: Rect) -> Option<(f32, egui::Color32)> {
    shapes.iter().find_map(|c| match &c.shape {
        Shape::Circle(circle) if track.contains(circle.center) => {
            Some((circle.radius, circle.fill))
        }
        _ => None,
    })
}

fn general_page_shapes(scheme: &WakeUpColorScheme, high_refresh: bool) -> Vec<ClippedShape> {
    let mut value = high_refresh;
    let mut undo = UndoState::initial(10);
    let mut language_menu = ChoiceSession::idle();
    run_in_pane(|ui| {
        let _ = show_general_page(
            ui,
            scheme,
            CLASSIC,
            "zh-CN",
            &mut language_menu,
            &mut value,
            &mut undo,
        );
    })
}

#[test]
fn general_page_high_refresh_is_a_material_switch_when_on() {
    let scheme = light_scheme();
    let shapes = general_page_shapes(&scheme, true);
    let tracks = track_rects(&shapes);
    assert_eq!(tracks.len(), 1, "want one 52x32 switch track");
    let track = tracks[0];
    assert_eq!(track.fill, scheme.primary, "checked track fill");
    let (radius, fill) = thumb_radius_and_fill(&shapes, track.rect).expect("thumb inside track");
    assert!((radius - 12.0).abs() < 0.3, "checked thumb radius {radius}");
    assert_eq!(fill, scheme.on_primary, "checked thumb fill");
}

#[test]
fn general_page_high_refresh_is_a_material_switch_when_off() {
    let scheme = light_scheme();
    let shapes = general_page_shapes(&scheme, false);
    let tracks = track_rects(&shapes);
    assert_eq!(tracks.len(), 1, "want one 52x32 switch track");
    let track = tracks[0];
    assert_eq!(track.fill, scheme.surface_variant, "unchecked track fill");
    assert_eq!(
        track.stroke.color, scheme.outline,
        "unchecked track outline"
    );
    assert!(
        (track.stroke.width - 2.0).abs() < 0.1,
        "unchecked outline width {}",
        track.stroke.width
    );
    let (radius, fill) = thumb_radius_and_fill(&shapes, track.rect).expect("thumb inside track");
    assert!(
        (radius - 8.0).abs() < 0.3,
        "unchecked thumb radius {radius}"
    );
    assert_eq!(fill, scheme.outline, "unchecked thumb fill");
}

#[test]
fn widget_page_toggles_are_all_material_switches() {
    let scheme = light_scheme();
    let (mut colorless, mut separator, mut vert_punct) = (true, false, true);
    let mut card_state = GlobalCardState::default();
    let shapes = run_in_pane(|ui| {
        let _ = show_widget_page(
            ui,
            &scheme,
            CLASSIC,
            true,
            &mut card_state,
            &mut colorless,
            &mut separator,
            &mut vert_punct,
        );
    });
    assert_eq!(track_rects(&shapes).len(), 3, "three widget toggles");
}
