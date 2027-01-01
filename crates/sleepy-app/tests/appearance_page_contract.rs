//! 外观页整页契约: 深浅、导航位置、应用材质三段的文字; 分区位置; 玻璃材质行点击回传。
//! 纯 CPU 无头 egui Context。点击先跑三帧让命中区落盘, 第四帧同帧按下并松开。

use egui::epaint::ClippedShape;
use egui::{pos2, vec2, Context, Event, Modifiers, PointerButton, RawInput, Rect, Shape};
use sleepy_app::render::settings::appearance_page::{
    show_appearance_page, AppearancePageAction, AppearancePageState,
};
use sleepy_app::render::settings::course_color_section::{CourseColorAction, CourseColorState};
use sleepy_app::render::settings::custom_theme::GridAction;
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::mine::settings::appearance::{
    dock_theme_options, DOCK_THEME_CLASSIC, DOCK_THEME_LIQUID_GLASS,
};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::course_color::{hsl_to_color, is_palette_dark, GoldenAngleColor};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{
    light_course_palette_primary, light_scheme, WakeUpColorScheme, KEY_DEFAULT, KEY_SYSTEM,
};

const CLASSIC: SettingsStyle = SettingsStyle::resolve(false, false);
const GLASMIO: SettingsStyle = SettingsStyle::resolve(true, true);

fn pane() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(412.0, 2400.0))
}

fn raw_input(time: f64) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 2400.0))),
        time: Some(time),
        ..Default::default()
    }
}

fn state<'a>(theme_mode: &'a str, dock_theme: &'a str) -> AppearancePageState<'a> {
    AppearancePageState {
        theme_mode,
        theme_key: KEY_DEFAULT,
        themes: &[],
        nav_dock: false,
        dock_theme,
        course_color: CourseColorState {
            colorless: false,
            mode: 0,
            seed: -1.0,
            preview_groups: &[],
            persisted_hues: &[],
        },
    }
}

fn paint(
    ctx: &Context,
    input: RawInput,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    state: &AppearancePageState,
) -> (Option<AppearancePageAction>, Vec<ClippedShape>) {
    let mut action = None;
    let area = pane();
    let mut output = ctx.run_ui(input, |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            ui.set_clip_rect(area);
            action = show_appearance_page(ui, scheme, style, state);
        });
    });
    output.textures_delta.clear();
    (action, output.shapes)
}

fn painted_texts(shapes: &[ClippedShape]) -> Vec<String> {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Text(t) => Some(t.galley.job.text.clone()),
            _ => None,
        })
        .collect()
}

fn text_rect(shapes: &[ClippedShape], text: &str) -> Option<Rect> {
    let pieces: Vec<(String, Rect)> = shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Text(t) => Some((
                t.galley.job.text.clone(),
                t.galley.rect.translate(t.pos.to_vec2()),
            )),
            _ => None,
        })
        .collect();
    for start in 0..pieces.len() {
        let mut joined = String::new();
        let mut bounds: Option<Rect> = None;
        for (piece, rect) in &pieces[start..] {
            joined.push_str(piece);
            if !text.starts_with(&joined) {
                break;
            }
            if !piece.is_empty() {
                bounds = Some(bounds.map_or(*rect, |b| b.union(*rect)));
            }
            if joined == text {
                return bounds;
            }
        }
    }
    None
}

fn whole_text_rect(shapes: &[ClippedShape], text: &str) -> Option<Rect> {
    shapes.iter().find_map(|c| match &c.shape {
        Shape::Text(t) if t.galley.job.text == text => {
            Some(t.galley.rect.translate(t.pos.to_vec2()))
        }
        _ => None,
    })
}

#[test]
fn mode_nav_and_material_labels_are_painted_in_both_styles() {
    let scheme = light_scheme();
    for style in [CLASSIC, GLASMIO] {
        let ctx = Context::default();
        install_fonts(&ctx);
        let page = state("system", DOCK_THEME_CLASSIC);
        let (_, shapes) = paint(&ctx, raw_input(0.0), &scheme, style, &page);
        let painted = painted_texts(&shapes);
        let mut expected: Vec<String> = [
            "theme_mode_system",
            "theme_mode_light",
            "theme_mode_dark",
            "settings_nav_style_docked",
            "settings_nav_style_floating",
        ]
        .iter()
        .map(|key| resolve_string(key))
        .collect();
        expected.extend(dock_theme_options().iter().map(|o| resolve_string(o.label)));
        for text in expected {
            assert!(
                text_rect(&shapes, &text).is_some(),
                "liquid_glass={} 缺少 {text}: {painted:?}",
                style.liquid_glass
            );
        }
    }
}

#[test]
fn mode_options_sit_between_the_first_and_second_section_titles() {
    let scheme = light_scheme();
    for style in [CLASSIC, GLASMIO] {
        let ctx = Context::default();
        install_fonts(&ctx);
        let page = state("system", DOCK_THEME_CLASSIC);
        let (_, shapes) = paint(&ctx, raw_input(0.0), &scheme, style, &page);
        let first =
            text_rect(&shapes, &resolve_string("theme_appearance")).expect("第一个分区标题");
        let second = text_rect(&shapes, &resolve_string("appearance_section_theme"))
            .expect("第二个分区标题");
        let mode = text_rect(&shapes, &resolve_string("theme_mode_system")).expect("深浅选项");
        assert!(
            mode.min.y >= first.max.y,
            "liquid_glass={} 深浅选项在第一个标题之上",
            style.liquid_glass
        );
        assert!(
            mode.max.y <= second.min.y,
            "liquid_glass={} 深浅选项在第二个标题之下",
            style.liquid_glass
        );
    }
}

fn click_glasmio_row(
    ctx: &Context,
    scheme: &WakeUpColorScheme,
    page: &AppearancePageState,
    title_key: &str,
) -> Option<AppearancePageAction> {
    let (_, probe) = paint(ctx, raw_input(0.0), scheme, GLASMIO, page);
    let pos = text_rect(&probe, &resolve_string(title_key))
        .expect("应用材质行标题")
        .center();
    for frame in 1..=3 {
        let hover = RawInput {
            events: vec![Event::PointerMoved(pos)],
            ..raw_input(frame as f64 / 60.0)
        };
        paint(ctx, hover, scheme, GLASMIO, page);
    }
    let click = RawInput {
        events: vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::default(),
            },
        ],
        ..raw_input(4.0 / 60.0)
    };
    paint(ctx, click, scheme, GLASMIO, page).0
}

#[test]
fn glasmio_liquid_glass_row_click_returns_dock_theme_and_selected_row_returns_none() {
    let scheme = light_scheme();
    let liquid_row = dock_theme_options()[1].label;
    let classic_row = dock_theme_options()[0].label;

    let ctx = Context::default();
    install_fonts(&ctx);
    let page = state("system", DOCK_THEME_CLASSIC);
    let picked = click_glasmio_row(&ctx, &scheme, &page, liquid_row);
    assert_eq!(
        picked,
        Some(AppearancePageAction::DockTheme(DOCK_THEME_LIQUID_GLASS))
    );

    let ctx = Context::default();
    install_fonts(&ctx);
    let page = state("system", DOCK_THEME_CLASSIC);
    let same = click_glasmio_row(&ctx, &scheme, &page, classic_row);
    assert_eq!(same, None);
}

fn click_at(
    ctx: &Context,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    page: &AppearancePageState,
    locate: impl Fn(&[ClippedShape]) -> egui::Pos2,
) -> Option<AppearancePageAction> {
    let (_, probe) = paint(ctx, raw_input(0.0), scheme, style, page);
    let pos = locate(&probe);
    for frame in 1..=3 {
        let hover = RawInput {
            events: vec![Event::PointerMoved(pos)],
            ..raw_input(frame as f64 / 60.0)
        };
        paint(ctx, hover, scheme, style, page);
    }
    let click = RawInput {
        events: vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::default(),
            },
        ],
        ..raw_input(4.0 / 60.0)
    };
    paint(ctx, click, scheme, style, page).0
}

#[test]
fn system_theme_card_texts_sit_above_the_first_preset_in_both_styles() {
    let scheme = light_scheme();
    let preset_name = resolve_string(&format!(
        "theme_name_{}",
        sleepy_app::theme::palette::all()[0].key
    ));
    for style in [CLASSIC, GLASMIO] {
        let ctx = Context::default();
        install_fonts(&ctx);
        let page = state("system", DOCK_THEME_CLASSIC);
        let (_, shapes) = paint(&ctx, raw_input(0.0), &scheme, style, &page);
        let title =
            whole_text_rect(&shapes, &resolve_string("theme_system")).expect("系统主题卡标题");
        let description =
            text_rect(&shapes, &resolve_string("theme_system_desc")).expect("系统主题卡说明");
        let preset = text_rect(&shapes, &preset_name).expect("第一行预设主题名");
        assert!(
            title.min.y < description.min.y,
            "liquid_glass={} 系统卡标题应在说明之上",
            style.liquid_glass
        );
        assert!(
            description.max.y <= preset.min.y,
            "liquid_glass={} 系统卡说明应在第一行预设之上",
            style.liquid_glass
        );
    }
}

#[test]
fn system_theme_card_center_click_returns_apply_system() {
    let scheme = light_scheme();
    let ctx = Context::default();
    install_fonts(&ctx);
    let page = state("system", DOCK_THEME_CLASSIC);
    let picked = click_at(&ctx, &scheme, CLASSIC, &page, |shapes| {
        let title =
            whole_text_rect(shapes, &resolve_string("theme_system")).expect("系统主题卡标题");
        shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Rect(r)
                    if r.fill == scheme.surface_container && r.rect.contains(title.center()) =>
                {
                    Some(r.rect.center())
                }
                _ => None,
            })
            .expect("系统主题卡底")
    });
    assert_eq!(
        picked,
        Some(AppearancePageAction::Grid(GridAction::Apply(
            KEY_SYSTEM.to_owned()
        )))
    );
}

#[test]
fn preset_swatches_use_the_opposite_brightness_like_android() {
    let scheme = light_scheme();
    let ctx = Context::default();
    install_fonts(&ctx);
    let page = state("system", DOCK_THEME_CLASSIC);
    let (_, shapes) = paint(&ctx, raw_input(0.0), &scheme, CLASSIC, &page);
    let opposite = sleepy_app::theme::palette::all()[0].dark.primary;
    let found = shapes.iter().any(|c| match &c.shape {
        Shape::Circle(circle) => {
            circle.fill == opposite && (circle.radius * 2.0 - 28.0).abs() <= 0.5
        }
        _ => false,
    });
    assert!(found, "浅色界面的预设色样应画深色主色 {opposite:?}");
}

fn count_text(shapes: &[ClippedShape], text: &str) -> usize {
    shapes
        .iter()
        .filter(|c| matches!(&c.shape, Shape::Text(t) if t.galley.job.text == text))
        .count()
}

fn fill_behind(shapes: &[ClippedShape], text: Rect, fill: egui::Color32) -> bool {
    shapes.iter().any(
        |c| matches!(&c.shape, Shape::Rect(r) if r.fill == fill && r.rect.contains(text.center())),
    )
}

#[test]
fn course_color_section_is_painted_in_both_styles() {
    let scheme = light_scheme();
    for style in [CLASSIC, GLASMIO] {
        let ctx = Context::default();
        install_fonts(&ctx);
        let page = state("system", DOCK_THEME_CLASSIC);
        let (_, shapes) = paint(&ctx, raw_input(0.0), &scheme, style, &page);
        for key in [
            "course_color_uniform",
            "course_color_classic",
            "course_color_follow_theme",
            "course_color_custom_seed",
            "course_color_preview",
            "course_color_recalc",
        ] {
            assert!(
                text_rect(&shapes, &resolve_string(key)).is_some(),
                "liquid_glass={} 缺少 {key}",
                style.liquid_glass
            );
        }
        let placeholder = resolve_string("format_help_example");
        assert_eq!(
            count_text(&shapes, &placeholder),
            5,
            "liquid_glass={} 占位预览应出现 5 次",
            style.liquid_glass
        );
        assert!(
            text_rect(&shapes, &resolve_string("course_color_seed_label")).is_none(),
            "liquid_glass={} 默认状态不应画基准色相行",
            style.liquid_glass
        );
    }
}

#[test]
fn course_color_seed_row_needs_custom_mode_and_colored_groups() {
    let scheme = light_scheme();
    for style in [CLASSIC, GLASMIO] {
        let ctx = Context::default();
        install_fonts(&ctx);
        let mut page = state("system", DOCK_THEME_CLASSIC);
        page.course_color.mode = 2;
        page.course_color.seed = 200.0;
        let (_, shapes) = paint(&ctx, raw_input(0.0), &scheme, style, &page);
        assert!(
            text_rect(&shapes, &resolve_string("course_color_seed_label")).is_some(),
            "liquid_glass={} 自定义档应画基准色相行",
            style.liquid_glass
        );
        assert!(
            text_rect(&shapes, "200°").is_some(),
            "liquid_glass={} 应读出 200°",
            style.liquid_glass
        );

        page.course_color.colorless = true;
        let (_, shapes) = paint(&ctx, raw_input(0.0), &scheme, style, &page);
        assert!(
            text_rect(&shapes, &resolve_string("course_color_seed_label")).is_none(),
            "liquid_glass={} 无色档不应画基准色相行",
            style.liquid_glass
        );
        assert!(
            text_rect(&shapes, &resolve_string("course_color_recalc")).is_none(),
            "liquid_glass={} 无色档不应画重新编排按钮",
            style.liquid_glass
        );
    }
}

#[test]
fn course_color_preview_capsules_use_persisted_hue_and_colorless_fill() {
    let scheme = light_scheme();
    let groups = [
        ("g1".to_owned(), "高等数学".to_owned()),
        ("g2".to_owned(), "大学物理".to_owned()),
    ];
    let persisted = [("g1".to_owned(), 120.0_f32)];
    let palette_dark = is_palette_dark(light_course_palette_primary());
    let (s, l) = GoldenAngleColor::hsl(120.0, palette_dark);
    let expected = hsl_to_color(120.0, s, l);
    for style in [CLASSIC, GLASMIO] {
        let ctx = Context::default();
        install_fonts(&ctx);
        let mut page = state("system", DOCK_THEME_CLASSIC);
        page.course_color.mode = 1;
        page.course_color.preview_groups = &groups[..];
        page.course_color.persisted_hues = &persisted[..];
        let (_, shapes) = paint(&ctx, raw_input(0.0), &scheme, style, &page);
        let math = text_rect(&shapes, "高等数学").expect("高等数学胶囊文字");
        assert!(
            fill_behind(&shapes, math, expected),
            "liquid_glass={} 高等数学胶囊应使用持久化色相 120",
            style.liquid_glass
        );

        page.course_color.colorless = true;
        let (_, shapes) = paint(&ctx, raw_input(0.0), &scheme, style, &page);
        for name in ["高等数学", "大学物理"] {
            let rect = text_rect(&shapes, name).expect("胶囊文字");
            assert!(
                fill_behind(&shapes, rect, scheme.secondary_container),
                "liquid_glass={} 无色档胶囊 {name} 应为次级容器色",
                style.liquid_glass
            );
        }
    }
}

#[test]
fn course_color_recalc_click_returns_recalc_action() {
    let scheme = light_scheme();
    for style in [CLASSIC, GLASMIO] {
        let ctx = Context::default();
        install_fonts(&ctx);
        let page = state("system", DOCK_THEME_CLASSIC);
        let picked = click_at(&ctx, &scheme, style, &page, |shapes| {
            text_rect(shapes, &resolve_string("course_color_recalc"))
                .expect("重新编排按钮文字")
                .center()
        });
        assert_eq!(
            picked,
            Some(AppearancePageAction::CourseColor(CourseColorAction::Recalc)),
            "liquid_glass={} 点击重新编排应返回 Recalc",
            style.liquid_glass
        );
    }
}

#[test]
fn course_color_seed_reading_follows_the_seed_after_leaving_the_page() {
    let scheme = light_scheme();
    let ctx = Context::default();
    install_fonts(&ctx);
    let mut page = state("system", DOCK_THEME_CLASSIC);
    page.course_color.mode = 2;
    page.course_color.seed = 100.0;
    let _ = paint(&ctx, raw_input(0.0), &scheme, CLASSIC, &page);
    for time in [1.0, 2.0] {
        let _ = ctx.run_ui(raw_input(time), |_| {});
    }
    page.course_color.seed = 200.0;
    let (_, shapes) = paint(&ctx, raw_input(3.0), &scheme, CLASSIC, &page);
    assert!(
        text_rect(&shapes, "200°").is_some(),
        "离开外观页后再进入应按当前种子 200 显示读数"
    );
}

#[test]
fn classic_nav_style_row_fills_the_card_and_centers_the_title() {
    let scheme = light_scheme();
    let ctx = Context::default();
    install_fonts(&ctx);
    let page = state("system", DOCK_THEME_CLASSIC);
    let mut shapes = Vec::new();
    for time in [0.0, 1.0 / 60.0, 2.0 / 60.0] {
        let (_, frame) = paint(&ctx, raw_input(time), &scheme, CLASSIC, &page);
        shapes = frame;
    }
    let title =
        whole_text_rect(&shapes, &resolve_string("settings_nav_style")).expect("导航位置标题");
    let docked =
        text_rect(&shapes, &resolve_string("settings_nav_style_docked")).expect("贴底选项文字");
    let floating =
        text_rect(&shapes, &resolve_string("settings_nav_style_floating")).expect("悬浮选项文字");
    assert!(
        (title.left() - 16.0).abs() < 1.5,
        "经典选项卡标题应贴卡片左内边距 16, 实际 {}",
        title.left()
    );
    assert!(
        (title.center().y - docked.center().y).abs() < 2.0,
        "经典选项卡标题应与分段按钮垂直居中对齐"
    );
    assert!(
        floating.center().x > 320.0,
        "经典选项卡分段按钮应靠右铺满整行, 实际 x {}",
        floating.center().x
    );
}
