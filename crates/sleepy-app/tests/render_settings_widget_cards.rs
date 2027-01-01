//! 小组件设置页卡片契约(本批新增): 甲/乙/丙/丁/戊五块接入验收。
//! - 点折叠卡标题行右端空白处可折叠, 折叠后 colorless/separator 两个开关不再出现;
//!   再点恢复。
//! - 管理入口导航行(甲块)左右边缘内侧点击都回传 widget_manage_entry。
//! - 经典主题点开关行的文字(非开关本体)不改变开关; 点开关本体仍可切换。
//!
//! 纯 CPU 无头 egui Context, 命中/布局判断前先空画两帧, 让字体图集与几何稳定;
//! 点击坐标取自绘制输出里控件的实际矩形, 不手写常量。

use egui::epaint::ClippedShape;
use egui::{pos2, vec2, Context, Event, PointerButton, RawInput, Rect, Shape};
use sleepy_app::render::settings::show_widget_page;
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::mine::settings::widget::GlobalCardState;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{light_scheme, WakeUpColorScheme};

const CLASSIC: SettingsStyle = SettingsStyle::resolve(false, false);
/// glasmio 分支(liquid_glass && glass_host_present)。
const GLASS: SettingsStyle = SettingsStyle::resolve(true, true);
const TRACK_W: f32 = 52.0;
const TRACK_H: f32 = 32.0;
const PANE_W: f32 = 412.0;

struct State {
    card_state: GlobalCardState,
    colorless: bool,
    separator: bool,
    vert_punct: bool,
}

impl State {
    fn new() -> Self {
        Self {
            card_state: GlobalCardState::default(),
            colorless: false,
            separator: false,
            vert_punct: false,
        }
    }
}

fn new_ctx() -> Context {
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx
}

fn frame(
    ctx: &Context,
    scheme: &WakeUpColorScheme,
    state: &mut State,
    events: Vec<Event>,
) -> (Vec<ClippedShape>, Option<&'static str>) {
    frame_with_style(ctx, scheme, CLASSIC, state, events)
}

/// 与 frame 同口径, 多一个 style 参数(本批新增, 供经典/玻璃两支分叉测试复用;
/// 不改 frame 的既有签名, 旧用例不受影响)。
fn frame_with_style(
    ctx: &Context,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    state: &mut State,
    events: Vec<Event>,
) -> (Vec<ClippedShape>, Option<&'static str>) {
    frame_with_style_and_width(ctx, scheme, style, state, events, PANE_W)
}

fn frame_with_style_and_width(
    ctx: &Context,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    state: &mut State,
    events: Vec<Event>,
    pane_width: f32,
) -> (Vec<ClippedShape>, Option<&'static str>) {
    let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(pane_width, 1200.0));
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 1400.0))),
        events,
        ..Default::default()
    };
    let mut clicked = None;
    let mut output = ctx.run_ui(input, |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
            ui.set_clip_rect(pane);
            clicked = show_widget_page(
                ui,
                scheme,
                style,
                true,
                &mut state.card_state,
                &mut state.colorless,
                &mut state.separator,
                &mut state.vert_punct,
            );
        });
    });
    output.textures_delta.clear();
    (output.shapes, clicked)
}

fn track_rects(shapes: &[ClippedShape]) -> Vec<Rect> {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r)
                if (r.rect.width() - TRACK_W).abs() < 0.6
                    && (r.rect.height() - TRACK_H).abs() < 0.6 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .collect()
}

/// surfaceContainer 填充的卡片背景矩形, 按 y 升序排列(甲/乙/丙/丁四块依次出现;
/// 戊块刷新按钮是 secondaryContainer 底, 不落在这组里)。
fn card_rects(shapes: &[ClippedShape], scheme: &WakeUpColorScheme) -> Vec<Rect> {
    let mut rects: Vec<Rect> = shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) if r.fill == scheme.surface_container => Some(r.rect),
            _ => None,
        })
        .collect();
    rects.sort_by(|a, b| a.min.y.partial_cmp(&b.min.y).unwrap());
    rects
}

fn text_rect(shapes: &[ClippedShape], text: &str) -> Option<Rect> {
    shapes.iter().find_map(|c| match &c.shape {
        Shape::Text(t) if t.galley.job.text == text => {
            Some(t.galley.rect.translate(t.pos.to_vec2()))
        }
        _ => None,
    })
}

fn click_events(pos: egui::Pos2) -> Vec<Event> {
    vec![
        Event::PointerMoved(pos),
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        },
    ]
}

/// 戊块刷新按钮背景矩形(secondaryContainer 底, 整宽 40dp 高)。
fn refresh_button_rect(shapes: &[ClippedShape], scheme: &WakeUpColorScheme) -> Rect {
    shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Rect(r) if r.fill == scheme.secondary_container => Some(r.rect),
            _ => None,
        })
        .expect("应画出刷新按钮背景")
}

/// 折叠卡标题行箭头网格(单色 Shape::Mesh, 顶点颜色均为同一个 tint): 返回
/// (外框 bbox, 顶点颜色, 顶点坐标列表)列表, 按 y 升序供测试区分折叠/展开两态
/// 命中的那一个; 顶点坐标列表用于判定两态是否换了不同符号(bbox 可能同为
/// icon_dp 方框, 真正变化的是顶点几何)。
fn appearance_chevron_meshes(
    shapes: &[ClippedShape],
    header_rect: Rect,
) -> Vec<(Rect, egui::Color32, Vec<egui::Pos2>)> {
    let mut found: Vec<(Rect, egui::Color32, Vec<egui::Pos2>)> = shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Mesh(mesh) if !mesh.vertices.is_empty() => {
                let bounds = mesh.calc_bounds();
                // 只取落在折叠卡标题行矩形内的网格(标题走 Shape::Text, 不会被
                // 这里的 Shape::Mesh 过滤器收进来)。
                if header_rect.contains_rect(bounds) {
                    let positions = mesh.vertices.iter().map(|v| v.pos).collect();
                    Some((bounds, mesh.vertices[0].color, positions))
                } else {
                    None
                }
            }
            _ => None,
        })
        .collect();
    found.sort_by(|a, b| a.0.min.y.partial_cmp(&b.0.min.y).unwrap());
    found
}

#[test]
fn appearance_card_header_toggles_expanded_content() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let mut state = State::new();
    for _ in 0..2 {
        let _ = frame(&ctx, &scheme, &mut state, vec![]);
    }
    let (shapes, _) = frame(&ctx, &scheme, &mut state, vec![]);
    assert_eq!(
        track_rects(&shapes).len(),
        3,
        "展开态应有 colorless/separator/vert_punct 三个开关"
    );
    let cards = card_rects(&shapes, &scheme);
    assert!(cards.len() >= 2, "至少应有甲/乙两张卡片背景");
    let header_rect = cards[1]; // 乙: 全局外观折叠卡, 按 y 升序排在甲块之后。
    let blank = pos2(header_rect.center().x, header_rect.min.y + 24.0);

    let (shapes, _) = frame(&ctx, &scheme, &mut state, click_events(blank));
    assert_eq!(
        track_rects(&shapes).len(),
        1,
        "折叠后只剩丁块 vert_punct 一个开关, colorless/separator 不再出现"
    );

    let (shapes, _) = frame(&ctx, &scheme, &mut state, click_events(blank));
    assert_eq!(track_rects(&shapes).len(), 3, "再点一次应恢复展开");
}

#[test]
fn manage_entry_row_clicks_from_either_inner_edge() {
    let scheme = light_scheme();
    for from_left in [true, false] {
        let ctx = new_ctx();
        let mut state = State::new();
        for _ in 0..2 {
            let _ = frame(&ctx, &scheme, &mut state, vec![]);
        }
        let (shapes, _) = frame(&ctx, &scheme, &mut state, vec![]);
        let cards = card_rects(&shapes, &scheme);
        let nav_rect = cards[0]; // 甲: 管理入口导航行所在的分组卡。
        let x = if from_left {
            nav_rect.min.x + 2.0
        } else {
            nav_rect.max.x - 2.0
        };
        let pos = pos2(x, nav_rect.center().y);
        let (_, clicked) = frame(&ctx, &scheme, &mut state, click_events(pos));
        assert_eq!(
            clicked,
            Some("widget_manage_entry"),
            "左右内侧(from_left={from_left})都应回传导航行 key"
        );
    }
}

#[test]
fn classic_toggle_row_text_click_does_not_flip_switch() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let mut state = State::new();
    for _ in 0..2 {
        let _ = frame(&ctx, &scheme, &mut state, vec![]);
    }
    let (shapes, _) = frame(&ctx, &scheme, &mut state, vec![]);
    let title = resolve_string("settings_widget_colorless");
    let text_pos = text_rect(&shapes, &title)
        .expect("colorless 标题文字应画出")
        .center();
    let _ = frame(&ctx, &scheme, &mut state, click_events(text_pos));
    assert!(!state.colorless, "经典主题点开关行文字不应改变开关");

    let (shapes, _) = frame(&ctx, &scheme, &mut state, vec![]);
    let track_pos = track_rects(&shapes)[0].center();
    let _ = frame(&ctx, &scheme, &mut state, click_events(track_pos));
    assert!(state.colorless, "点开关本体仍应能切换开关值");
}

#[test]
fn refresh_button_icon_area_click_returns_key() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let mut state = State::new();
    for _ in 0..2 {
        let _ = frame(&ctx, &scheme, &mut state, vec![]);
    }
    let (shapes, _) = frame(&ctx, &scheme, &mut state, vec![]);
    let button_rect = refresh_button_rect(&shapes, &scheme);
    // 图标+8dp间距+文字整体居中, 图标并不贴按钮左内侧。
    // 从按钮内部实际绘制的唯一图标网格取点, 确保覆盖的是图标点击。
    let icons: Vec<_> = shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            Shape::Mesh(mesh) if !mesh.vertices.is_empty() => {
                let bounds = mesh.calc_bounds();
                button_rect.contains_rect(bounds).then_some(bounds)
            }
            _ => None,
        })
        .collect();
    assert_eq!(icons.len(), 1, "刷新按钮内应恰有一个图标网格");
    let icon_pos = icons[0].center();
    let (_, clicked) = frame(&ctx, &scheme, &mut state, click_events(icon_pos));
    assert_eq!(
        clicked,
        Some("mine_refresh_widgets"),
        "点刷新按钮图标区域应回传刷新键"
    );
}

#[test]
fn refresh_button_text_area_click_returns_key() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let mut state = State::new();
    for _ in 0..2 {
        let _ = frame(&ctx, &scheme, &mut state, vec![]);
    }
    let (shapes, _) = frame(&ctx, &scheme, &mut state, vec![]);
    let title = resolve_string("mine_refresh_widgets");
    let text_pos = text_rect(&shapes, &title)
        .expect("刷新按钮文字应画出")
        .center();
    let (_, clicked) = frame(&ctx, &scheme, &mut state, click_events(text_pos));
    assert_eq!(
        clicked,
        Some("mine_refresh_widgets"),
        "点刷新按钮文字区域应回传刷新键"
    );
}

#[test]
fn appearance_card_chevron_rotation_still_allows_collapse_and_expand() {
    // 折叠指示改为同一图标按进度旋转(非二态换图标)之后, 折叠卡整行仍要能展开/收起;
    // 行为口径同 appearance_card_header_toggles_expanded_content, 这里只断言
    // 旋转改造没有破坏点击命中区。
    let scheme = light_scheme();
    let ctx = new_ctx();
    let mut state = State::new();
    for _ in 0..2 {
        let _ = frame(&ctx, &scheme, &mut state, vec![]);
    }
    let (shapes, _) = frame(&ctx, &scheme, &mut state, vec![]);
    let cards = card_rects(&shapes, &scheme);
    let header_rect = cards[1];
    let blank = pos2(header_rect.center().x, header_rect.min.y + 24.0);

    for _ in 0..2 {
        let _ = frame(&ctx, &scheme, &mut state, click_events(blank));
    }
    let (shapes, _) = frame(&ctx, &scheme, &mut state, vec![]);
    assert_eq!(
        track_rects(&shapes).len(),
        3,
        "两次点击(折叠再展开)后应恢复展开态的三个开关"
    );
}

#[test]
fn glasmio_appearance_card_header_toggles_expanded_content() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let mut state = State::new();
    for _ in 0..2 {
        let _ = frame_with_style(&ctx, &scheme, GLASS, &mut state, vec![]);
    }
    let (shapes, _) = frame_with_style(&ctx, &scheme, GLASS, &mut state, vec![]);
    assert_eq!(
        track_rects(&shapes).len(),
        3,
        "玻璃主题展开态也应有 colorless/separator/vert_punct 三个开关"
    );
    let cards = card_rects(&shapes, &scheme);
    assert!(cards.len() >= 2, "至少应有甲/乙两张卡片背景");
    let header_rect = cards[1];
    let blank = pos2(header_rect.center().x, header_rect.min.y + 24.0);

    let (shapes, _) = frame_with_style(&ctx, &scheme, GLASS, &mut state, click_events(blank));
    assert_eq!(
        track_rects(&shapes).len(),
        1,
        "玻璃主题折叠后同样只剩丁块 vert_punct 一个开关"
    );

    let (shapes, _) = frame_with_style(&ctx, &scheme, GLASS, &mut state, click_events(blank));
    assert_eq!(track_rects(&shapes).len(), 3, "再点一次应恢复展开");
}

#[test]
fn glasmio_appearance_chevron_swaps_glyph_without_rotation() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let mut state = State::new();
    for _ in 0..2 {
        let _ = frame_with_style(&ctx, &scheme, GLASS, &mut state, vec![]);
    }
    let (shapes, _) = frame_with_style(&ctx, &scheme, GLASS, &mut state, vec![]);
    let cards = card_rects(&shapes, &scheme);
    let header_rect = cards[1];
    let tint = sleepy_app::render::settings::disclosure_tint(&scheme, GLASS);

    let expanded_meshes = appearance_chevron_meshes(&shapes, header_rect);
    assert_eq!(
        expanded_meshes.len(),
        1,
        "展开态应只有一枚箭头网格(不旋转, 单图标)"
    );
    let (expanded_bounds, expanded_color, expanded_positions) = expanded_meshes[0].clone();
    assert!(
        expanded_bounds.width() <= 17.5 && expanded_bounds.height() <= 17.5,
        "玻璃主题箭头外框应不超过 17.5(icon_dp=17), 实得 {expanded_bounds:?}"
    );
    assert_eq!(expanded_color, tint, "箭头顶点颜色应为 disclosure_tint");

    let blank = pos2(header_rect.center().x, header_rect.min.y + 24.0);
    let (shapes, _) = frame_with_style(&ctx, &scheme, GLASS, &mut state, click_events(blank));
    let cards = card_rects(&shapes, &scheme);
    let header_rect = cards[1];
    let collapsed_meshes = appearance_chevron_meshes(&shapes, header_rect);
    assert_eq!(collapsed_meshes.len(), 1, "收起态同样只有一枚箭头网格");
    let (collapsed_bounds, collapsed_color, collapsed_positions) = collapsed_meshes[0].clone();
    assert!(
        collapsed_bounds.width() <= 17.5 && collapsed_bounds.height() <= 17.5,
        "收起态箭头外框也应不超过 17.5, 实得 {collapsed_bounds:?}"
    );
    assert_eq!(
        collapsed_color, tint,
        "收起态箭头顶点颜色也应为 disclosure_tint"
    );
    assert_ne!(
        expanded_positions, collapsed_positions,
        "展开/收起两态应换成不同符号, 网格外框(KEYBOARD_ARROW_UP/DOWN_ROUNDED 的\
         有效绘制区)不应完全相同"
    );
}

#[test]
fn classic_appearance_chevron_is_not_glasmio_sized() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let mut state = State::new();
    for _ in 0..2 {
        let _ = frame(&ctx, &scheme, &mut state, vec![]);
    }
    let (shapes, _) = frame(&ctx, &scheme, &mut state, vec![]);
    let cards = card_rects(&shapes, &scheme);
    let header_rect = cards[1];

    let meshes = appearance_chevron_meshes(&shapes, header_rect);
    assert_eq!(meshes.len(), 1, "经典主题标题行也应只有一枚箭头网格");
    let (bounds, color, _) = meshes[0].clone();
    // EXPAND_MORE_OUTLINED 路径("M16.59 8.59L12 13.17 7.41 8.59 6 10l6 6 6-6-1.41-1.41z",
    // 24x24 viewBox)的实际外框: x∈[6,18] width=12, y∈[8.59,16] height=7.41,
    // 旋转 180°(绕图标矩形中心点反演)不改变外框尺寸, 只改变位置。按
    // viewBox 比例折算: 24dp 图标外框宽 = 12*(24/24) = 12; 17dp 图标外框宽
    // = 12*(17/24) = 8.5。两者中点 = (12+8.5)/2 = 10.25, 用作「是否仍是
    // 24dp 大图标」的尺寸阈值, 比旧版写死的 17.5(来自另一枚图标
    // KEYBOARD_ARROW_UP/DOWN_ROUNDED 的 17dp 口径)更贴合 EXPAND_MORE_OUTLINED
    // 自身的两档尺寸。
    assert!(
        bounds.width() > 10.25,
        "经典主题箭头应仍是 24dp 大图标(外框宽度应大于 24dp/17dp 两档宽度\
         (12/8.5)的中点 10.25), 不应被改成玻璃态的 17dp 小图标(实得外框 {bounds:?})"
    );
    assert_eq!(
        color, scheme.on_surface_variant,
        "经典主题箭头颜色应为 on_surface_variant, 不应被改成玻璃画法的颜色"
    );
}

#[test]
fn glasmio_appearance_toggle_rows_keep_horizontal_padding_and_top_separators() {
    sleepy_app::render::strings::set_ui_locale("zh-CN");
    let scheme = light_scheme();
    let ctx = new_ctx();
    let mut state = State::new();
    for _ in 0..2 {
        let _ = frame_with_style_and_width(&ctx, &scheme, GLASS, &mut state, vec![], 280.0);
    }
    let (shapes, _) = frame_with_style_and_width(&ctx, &scheme, GLASS, &mut state, vec![], 280.0);
    let cards = card_rects(&shapes, &scheme);
    let appearance_card = cards[1];
    let tracks = track_rects(&shapes);
    assert_eq!(tracks.len(), 3, "展开态应有三个开关");

    for (key, track) in ["settings_widget_colorless", "settings_widget_separator"]
        .into_iter()
        .zip(&tracks)
    {
        let title = text_rect(&shapes, &resolve_string(key)).expect("应画出外观开关标题");
        assert!(
            (title.left() - appearance_card.left() - 16.0).abs() <= 0.5,
            "{key} 标题左缘应距卡片左缘 16dp: {title:?}, 卡片 {appearance_card:?}"
        );
        assert!(
            (appearance_card.right() - track.right() - 16.0).abs() <= 0.5,
            "{key} 开关右缘应距卡片右缘 16dp: {track:?}, 卡片 {appearance_card:?}"
        );
    }

    let separator_color = sleepy_app::render::settings::mine_separator_color(
        &scheme,
        GLASS,
        ctx.global_style().visuals.dark_mode,
    );
    let separators: Vec<_> = shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            Shape::Rect(rect)
                if (rect.rect.height() - 1.0).abs() < 0.01
                    && rect.fill == separator_color
                    && appearance_card.contains_rect(rect.rect) =>
            {
                Some(rect.rect)
            }
            _ => None,
        })
        .collect();
    assert_eq!(separators.len(), 2, "玻璃外观卡的两个开关行各有行顶分隔线");
    for (key, separator) in ["settings_widget_colorless", "settings_widget_separator"]
        .into_iter()
        .zip(separators)
    {
        let title = text_rect(&shapes, &resolve_string(key)).expect("应画出外观开关标题");
        assert!(separator.bottom() <= title.top(), "{key} 分隔线应在行顶");
        assert!(
            (separator.left() - appearance_card.left() - 16.0).abs() <= 0.5
                && (appearance_card.right() - separator.right() - 16.0).abs() <= 0.5,
            "{key} 分隔线左右应各内缩 16dp: {separator:?}, 卡片 {appearance_card:?}"
        );
    }
}

#[test]
fn advanced_toggle_keeps_vertical_padding_with_wrapped_subtitle() {
    sleepy_app::render::strings::set_ui_locale("zh-CN");
    let scheme = light_scheme();
    for (name, style, padding) in [("经典", CLASSIC, 8.0), ("玻璃", GLASS, 12.0)] {
        let ctx = new_ctx();
        let mut state = State::new();
        for _ in 0..2 {
            let _ = frame_with_style_and_width(&ctx, &scheme, style, &mut state, vec![], 280.0);
        }
        let (shapes, _) =
            frame_with_style_and_width(&ctx, &scheme, style, &mut state, vec![], 280.0);
        let cards = card_rects(&shapes, &scheme);
        assert_eq!(cards.len(), 4, "{name}主题应有四张分组卡片");
        let advanced_card = cards[3];
        let title = text_rect(
            &shapes,
            &resolve_string("settings_widget_vert_punct_experimental"),
        )
        .expect("应画出高级选项开关标题");
        let subtitle_text = resolve_string("settings_vert_punct_sub");
        let subtitle = text_rect(&shapes, &subtitle_text).expect("应画出高级选项开关副标题");
        let subtitle_rows = shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(text) if text.galley.job.text == subtitle_text => {
                    Some(text.galley.rows.len())
                }
                _ => None,
            })
            .expect("应能取得副标题行数");
        assert!(subtitle_rows > 1, "{name}主题窄页宽夹具必须让副标题折行");
        assert!(
            title.top() - advanced_card.top() >= padding - 0.5,
            "{name}主题标题顶边距应至少为 {padding}dp: {title:?}, 卡片 {advanced_card:?}"
        );
        assert!(
            advanced_card.bottom() - subtitle.bottom() >= padding - 0.5,
            "{name}主题副标题底边距应至少为 {padding}dp: {subtitle:?}, 卡片 {advanced_card:?}"
        );
    }
}
