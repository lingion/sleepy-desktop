//! M-071 批次 0 + jw-capture-behavior 批: 登录子页「导入此页」入口绘制
//! (对位安卓 `JwWebViewLoginScreen.kt:1089-1127` 的 `CaptureBar`/
//! `onCapturePage` 按钮)。
//!
//! 与安卓的唯一差异(登录网页是独立 wry 子窗口, 不在 egui 树里, 所以这个
//! 入口画在**主窗口**的登录子页上, 不是像安卓那样悬浮在 WebView 内容之上
//! 的底栏——回复里会单独写明这一处布局差异)不影响本函数的纯绘制契约:
//! 本函数只负责画面 + 点击判定, 不持有任何会话状态、不生成 `capture_id`
//! (由调用方在点击后生成并转交 `LoginHost::request_capture`)。
//!
//! jw-capture-behavior 批次改动(对齐安卓 :848/:620/:464 三处, 回复里逐条
//! 列出行号): 按钮 `enabled = webViewRef != null`(:848), 不随抓取中状态
//! 置灰——安卓侧同一会话里再次点击只是重建 `fetchBudget`(旧 captureId
//! 自然失效, 见 `host::jw_fetch::JwFetchBudget` 文档), 不是靠按钮置灰去
//! 重; 桌面曾经加的"抓取中置灰吞点击"一道闸已按本批移除。第二行文案不再
//! 随抓取态切到 `jw_fetching`(安卓 :620 `jw_fetching` 只是一条
//! snackbar 提示, 不是底栏常驻文案的替换), 改由调用方把这条提示推进桌面
//! 已有的提示条通道(`ShellApp::show_import_message`), 本函数不再感知
//! "是否正在抓取"这件事, 签名也相应去掉该参数。第二行具体取哪个导航提示
//! 键由调用方按 :464-470 同款判据(`school.type` 声明类型, 非识别出的
//! 协议类型)算好后以 `nav_hint_key` 传入, 本函数只负责 resolve + 画。

use egui::Color32;

use crate::render::strings::resolve_string_locale;
use crate::screens::mine::settings::layout::LIQUID_GLASS_CARD_CORNER_DP;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};

/// JwWebViewLoginScreen.kt:464-470 直译: 清华→`jw_nav_hint_thu`, 新版青果
/// (`kingo_new`)→`jw_nav_hint_kingo_new`, 其余→`jw_nav_hint`。安卓按
/// `school.type`(声明类型)判定, 不是识别出的协议类型, 入参同样是声明类型
/// (桌面 `School.ty`)。
pub fn capture_nav_hint_key(school_type: Option<&str>) -> &'static str {
    match school_type {
        Some("thu") => "jw_nav_hint_thu",
        Some("kingo_new") => "jw_nav_hint_kingo_new",
        _ => "jw_nav_hint",
    }
}

/// 本帧的点击结果。`Capture` 时调用方应生成一个新的 `capture_id` 并调用
/// 一次 `LoginHost::request_capture`(每次点击都是新编号, 对位安卓
/// `UUID.randomUUID()`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JwImportCaptureBarAction {
    None,
    Capture,
}

/// 生产登录页入口：玻璃主题复用可拖的三行提示卡，经典主题保留原捕获条。
pub fn paint_jw_import_capture_bar_interactive(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    locale: &str,
    nav_hint_key: &str,
    glass: bool,
    chrome: &mut crate::render::jw_login_glass_toolbar::JwGlassChromeState,
) -> JwImportCaptureBarAction {
    if !glass {
        return paint_jw_import_capture_bar(ui, scheme, locale, nav_hint_key, false);
    }
    use crate::render::jw_glass_paint::{
        jw_glass_capture_bar_height, paint_jw_glass_capture_bar_interactive,
        JwGlassCaptureBarAction,
    };
    let navigation_hint = resolve_string_locale(nav_hint_key, locale);
    let height = jw_glass_capture_bar_height(ui, scheme, locale, Some(&navigation_hint));
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let (action, _) = paint_jw_glass_capture_bar_interactive(
        ui,
        scheme,
        locale,
        true,
        Some(&navigation_hint),
        rect,
        1.0,
        chrome,
    );
    match action {
        JwGlassCaptureBarAction::Capture => JwImportCaptureBarAction::Capture,
        JwGlassCaptureBarAction::None => JwImportCaptureBarAction::None,
    }
}

fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    let mut format = text_format(token);
    format.color = color;
    ui.label(egui::text::LayoutJob::single_section(
        text.to_owned(),
        format,
    ));
}

/// 绘制「完成登录后 / 导航提示 / 导入此页」一行, 返回本帧点击动作。按钮
/// 恒为可点(对位安卓 `enabled = webViewRef != null`, :848), 不随抓取中
/// 状态置灰; 第二行文案恒为 `nav_hint_key` 解析结果, 不随抓取态切换
/// (`jw_fetching` 改由调用方走提示条通道, 不在本函数绘制范围)。同一次
/// 点击是否应真的发起新一代抓取(旧一代失效)由调用方经
/// `LoginHost::request_capture`/`JwFetchBudget` 处理, 本函数只产出点击
/// 信号本身。
///
/// `glass` 决定容器的内边距、圆角与底色: 经典贴安卓 `CaptureBar`
/// (JwWebViewLoginScreen.kt:1094-1100) 无圆角、底色 `surface`、四周内边距
/// 16dp; 玻璃贴安卓无 GlassHost 宿主分支的 `JwImportGlassCaptureBar`
/// (JwImportGlassChrome.kt:805-807) 内边距 horizontal=16dp/vertical=8dp,
/// 圆角沿用既有玻璃卡片惯例 `LIQUID_GLASS_CARD_CORNER_DP`、底色换成半透明
/// 的 `surface_container_high`(与 ExpandableCard 等场景同一套"玻璃/经典
/// 底板差异"惯例, 不新增独立玻璃视觉规范; 外层容器本身安卓两种主题都没有
/// 圆角容器, 这里的圆角只是桌面既有玻璃卡片外观延续)。按钮两种主题都是
/// Material3 Button 默认值(primary 底、onPrimary 字、shapes.extraLarge
/// 圆角), 经典/玻璃在安卓侧真实差异只有图标尺寸(24dp/20dp)与按钮内边距
/// 来源组件不同(Button 默认 ContentPadding / GlassButton 显式
/// contentPadding), 其余取值一致, 不替两者各自造一套视觉规范。
pub fn paint_jw_import_capture_bar(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    locale: &str,
    nav_hint_key: &str,
    glass: bool,
) -> JwImportCaptureBarAction {
    // 经典: JwWebViewLoginScreen.kt:1094-1127 CaptureBar — Row fillMaxWidth,
    // background(colors.surface), padding(16.dp), item 间距 12.dp,
    // verticalAlignment = CenterVertically, 无圆角(容器本身不是卡片, 只是
    // 贴底的 Row, 高度随内容)。
    //
    // 玻璃(无 GlassHost 宿主分支, JwImportGlassChrome.kt:773-855
    // JwImportGlassCaptureBar 的 else 分支): fillMaxWidth 外层
    // padding(horizontal=16.dp, vertical=8.dp), 间距 12.dp; 按钮走
    // `GlassButton`(非 glasmio 分支), contentPadding
    // horizontal=16.dp/vertical=10.dp, 图标 Icons.Rounded.CheckCircle
    // size=20.dp, 文字前 padding(start=6.dp)。本函数只画桌面"无玻璃宿主"
    // 这一条(桌面玻璃抓取条另有批次接线, 回复里写明), 外层容器底色与圆角
    // 沿用既有玻璃卡片惯例(`LIQUID_GLASS_CARD_CORNER_DP`,
    // `surface_container_high` 乘 0.92), 不改变本函数原有的玻璃/经典底板
    // 差异约定。
    const CLASSIC_PADDING_DP: f32 = 16.0;
    const GLASS_H_PADDING_DP: f32 = 16.0;
    const GLASS_V_PADDING_DP: f32 = 8.0;
    const ITEM_GAP_DP: f32 = 12.0;

    // Material3 Button 默认值(ButtonDefaults, M3 1.x): minHeight 40.dp,
    // ContentPadding = PaddingValues(horizontal = 24.dp, vertical = 10.dp)。
    // 经典 CaptureBar 图标 Icons.Outlined.CheckCircle 用显式
    // `Modifier.padding(end = 6.dp)`(:1121), 未声明尺寸 → Icon 默认
    // 24.dp(Material Icon 组件默认尺寸)。玻璃分支图标显式 size = 20.dp,
    // 文字前距 6.dp(:789/798, :808/816 对应 size=20.dp)。
    const BUTTON_MIN_HEIGHT_DP: f32 = 40.0;
    const BUTTON_H_PADDING_DP: f32 = 24.0;
    const BUTTON_ICON_GAP_DP: f32 = 6.0;
    let button_icon_size_dp: f32 = if glass { 20.0 } else { 24.0 };
    // Button 默认形状 = shapes.extraLarge(M3 1.x ButtonDefaults.shape),
    // 桌面 ShapeToken::ExtraLarge = 28.dp(theme/shape.rs)。
    let button_radius = corner_radius(ShapeToken::ExtraLarge);

    let mut action = JwImportCaptureBarAction::None;

    let corner = if glass {
        LIQUID_GLASS_CARD_CORNER_DP
    } else {
        0.0
    };
    let fill = if glass {
        scheme.surface_container_high.gamma_multiply(0.92)
    } else {
        scheme.surface
    };

    let (h_pad, v_pad) = if glass {
        (GLASS_H_PADDING_DP, GLASS_V_PADDING_DP)
    } else {
        (CLASSIC_PADDING_DP, CLASSIC_PADDING_DP)
    };

    egui::Frame::NONE
        .fill(fill)
        .corner_radius(egui::CornerRadius::same(corner as u8))
        .inner_margin(egui::Margin::symmetric(h_pad as i8, v_pad as i8))
        .show(ui, |ui| {
            // 按钮尺寸先算好(文字 + 图标 + 内边距), 文字列再拿
            // `可用宽度 - 按钮宽 - 间距` 占满剩余宽度(对位 `weight(1f)`),
            // 按钮因此天然贴右(Row 末项, 经典/玻璃两处都没有额外的
            // Arrangement.End, 列占满剩余宽度后按钮自然落在行尾)。
            let button_text = resolve_string_locale("jw_import_page", locale);
            let mut button_format = text_format(TypeToken::LabelLarge);
            button_format.color = scheme.on_primary;
            let button_galley = ui
                .painter()
                .layout_job(egui::text::LayoutJob::single_section(
                    button_text.clone(),
                    button_format,
                ));
            let button_content_w =
                button_icon_size_dp + BUTTON_ICON_GAP_DP + button_galley.size().x;
            let button_w = button_content_w + BUTTON_H_PADDING_DP * 2.0;
            let button_h = BUTTON_MIN_HEIGHT_DP.max(button_galley.size().y);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = ITEM_GAP_DP;
                let avail = ui.available_width();
                let text_w = (avail - button_w - ITEM_GAP_DP).max(0.0);

                ui.allocate_ui_with_layout(
                    egui::vec2(text_w, button_h),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(text_w);
                        styled_label(
                            ui,
                            &resolve_string_locale("jw_after_login", locale),
                            TypeToken::BodySmall,
                            scheme.on_surface_variant,
                        );
                        styled_label(
                            ui,
                            &resolve_string_locale(nav_hint_key, locale),
                            TypeToken::BodyMedium,
                            scheme.on_surface,
                        );
                    },
                );

                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(button_w, button_h), egui::Sense::click());
                // 按钮恒为可点(本批已去掉禁用态, 见模块头注记), 填充色恒为
                // Material3 Button 默认值 primary/onPrimary。
                let (container, content) = (scheme.primary, scheme.on_primary);
                ui.painter().rect_filled(
                    rect,
                    egui::CornerRadius::same(button_radius as u8),
                    container,
                );

                let icon_rect = egui::Rect::from_min_size(
                    egui::pos2(
                        rect.min.x + BUTTON_H_PADDING_DP,
                        rect.center().y - button_icon_size_dp / 2.0,
                    ),
                    egui::vec2(button_icon_size_dp, button_icon_size_dp),
                );
                crate::render::icons::paint_icon(
                    ui.painter(),
                    &crate::render::icons::CHECK_CIRCLE_OUTLINED,
                    icon_rect,
                    content,
                );

                let mut format = text_format(TypeToken::LabelLarge);
                format.color = content;
                let galley = ui
                    .painter()
                    .layout_job(egui::text::LayoutJob::single_section(button_text, format));
                let text_pos = egui::pos2(
                    icon_rect.max.x + BUTTON_ICON_GAP_DP,
                    rect.center().y - galley.size().y / 2.0,
                );
                ui.painter().galley(text_pos, galley, content);

                if response.clicked() {
                    action = JwImportCaptureBarAction::Capture;
                }
            });
        });

    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};

    fn scheme() -> WakeUpColorScheme {
        crate::theme::palette::light_scheme()
    }

    fn app_ctx() -> Context {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        ctx
    }

    fn base_input() -> RawInput {
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 120.0),
            )),
            ..Default::default()
        }
    }

    fn label_center(output: &egui::FullOutput, label: &str) -> egui::Pos2 {
        output
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == label => Some(t.pos + t.galley.size() / 2.0),
                _ => None,
            })
            .unwrap_or_else(|| panic!("应画出「{label}」文案"))
    }

    fn click_at(pos: egui::Pos2) -> RawInput {
        RawInput {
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
            ..base_input()
        }
    }

    #[test]
    fn idle_first_frame_produces_no_action() {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut out = ctx.run_ui(base_input(), |ui| {
            let action = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", "jw_nav_hint", false);
            assert_eq!(action, JwImportCaptureBarAction::None);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn idle_button_click_returns_capture_action() {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", "jw_nav_hint", false);
        });
        primed.textures_delta.clear();

        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", "jw_nav_hint", false);
        });
        frame1.textures_delta.clear();
        let center = label_center(&frame1, "导入此页");

        let mut action = JwImportCaptureBarAction::None;
        let mut frame2 = ctx.run_ui(click_at(center), |ui| {
            action = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", "jw_nav_hint", false);
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwImportCaptureBarAction::Capture);
    }

    /// 对齐安卓 :848: 按钮不随"抓取中"置灰, 再次点击仍应正常产出
    /// `Capture`(旧一代由调用方经 `JwFetchBudget` 失效, 不是靠这里吞点击)。
    #[test]
    fn repeated_click_while_capturing_still_dispatches_new_capture() {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", "jw_nav_hint", false);
        });
        primed.textures_delta.clear();

        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", "jw_nav_hint", false);
        });
        frame1.textures_delta.clear();
        // 第二行文字恒为导航提示, 不应出现 `jw_fetching`("正在抓取课表…")
        // 这个旧的常驻态文案——该提示已改走调用方的提示条通道。
        assert!(frame1
            .shapes
            .iter()
            .all(|c| !matches!(&c.shape, Shape::Text(t) if t.galley.job.text == "正在抓取课表…")));
        let center = label_center(&frame1, "导入此页");

        let mut action = JwImportCaptureBarAction::None;
        let mut frame2 = ctx.run_ui(click_at(center), |ui| {
            action = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", "jw_nav_hint", false);
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwImportCaptureBarAction::Capture);
    }

    /// JwWebViewLoginScreen.kt:464-470 三支判据直译核验(清华/新版青果/
    /// 其余), 入参是声明类型, 不是识别出的协议类型。
    #[test]
    fn nav_hint_key_selects_thu_and_kingo_new_variants() {
        assert_eq!(capture_nav_hint_key(Some("thu")), "jw_nav_hint_thu");
        assert_eq!(
            capture_nav_hint_key(Some("kingo_new")),
            "jw_nav_hint_kingo_new"
        );
        assert_eq!(capture_nav_hint_key(Some("qz")), "jw_nav_hint");
        assert_eq!(capture_nav_hint_key(None), "jw_nav_hint");
    }

    /// 三条引导文字各自应选对(逐字核验 resolve 结果与 strings_locales
    /// 的中文取值一致, 不只断言键名)。
    #[test]
    fn each_nav_hint_key_paints_its_own_resolved_text() {
        let ctx = app_ctx();
        let scheme = scheme();
        for (key, expected) in [
            ("jw_nav_hint", "导航到「个人课表」页，再点右侧按钮"),
            (
                "jw_nav_hint_thu",
                "导航到选课系统「整体课表」页，选好学期后点「导入此页」",
            ),
            (
                "jw_nav_hint_kingo_new",
                "选择「主控」中的「教学安排」，或「班级课表」中的「格式二」，点击检索后导入。",
            ),
        ] {
            let mut out = ctx.run_ui(base_input(), |ui| {
                let _ = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", key, false);
            });
            out.textures_delta.clear();
            assert!(
                out.shapes
                    .iter()
                    .any(|c| matches!(&c.shape, Shape::Text(t) if t.galley.job.text == expected)),
                "键 {key} 应画出「{expected}」"
            );
        }
    }

    #[test]
    fn production_glass_capture_resolves_all_three_lines_in_every_existing_locale() {
        for locale in ["zh-CN", "en", "es", "ja", "zh-TW"] {
            for hint in ["jw_nav_hint", "jw_nav_hint_thu", "jw_nav_hint_kingo_new"] {
                let ctx = app_ctx();
                let mut chrome = Default::default();
                let mut output = ctx.run_ui(base_input(), |ui| {
                    let _ = paint_jw_import_capture_bar_interactive(
                        ui,
                        &scheme(),
                        locale,
                        hint,
                        true,
                        &mut chrome,
                    );
                });
                output.textures_delta.clear();
                for key in [
                    "jw_after_login",
                    hint,
                    "jw_glass_drag_hint",
                    "jw_import_page",
                ] {
                    let text = resolve_string_locale(key, locale);
                    assert_ne!(text, key, "{locale} {key}");
                    assert!(
                        output.shapes.iter().any(|shape| {
                            matches!(&shape.shape, Shape::Text(t) if t.galley.job.text == text)
                        }),
                        "{locale} {key}"
                    );
                }
            }
        }
    }

    fn button_rect(output: &egui::FullOutput) -> egui::Rect {
        output
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Rect(r) if r.corner_radius.nw == 28 && r.fill.a() > 0 => Some(r.rect),
                _ => None,
            })
            .unwrap_or_else(|| panic!("应画出 extraLarge 圆角(28)的按钮填充矩形"))
    }

    /// 文字列与容器左边缘的间距 = 经典内边距 16dp(JwWebViewLoginScreen.kt:1100
    /// `padding(16.dp)`)。
    #[test]
    fn text_column_has_classic_left_padding() {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut out = ctx.run_ui(base_input(), |ui| {
            let _ = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", "jw_nav_hint", false);
        });
        out.textures_delta.clear();
        let pos = out
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == "完成登录后" => Some(t.pos),
                _ => None,
            })
            .unwrap_or_else(|| panic!("应画出首行提示文案"));
        assert!(
            (pos.x - 16.0).abs() < 0.5,
            "文字列左边距应为 16dp, 实测 {}",
            pos.x
        );
    }

    /// 按钮应落在容器右侧(右边距同为 16dp 内边距), 且完整落在容器内。
    #[test]
    fn button_sits_at_right_edge_inside_container() {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut out = ctx.run_ui(base_input(), |ui| {
            let _ = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", "jw_nav_hint", false);
        });
        out.textures_delta.clear();
        let rect = button_rect(&out);
        assert!(
            (600.0 - 16.0 - rect.max.x).abs() < 0.5,
            "按钮右边距应贴容器 16dp 内边距, 实测右边距 {}",
            600.0 - rect.max.x
        );
        assert!(
            rect.min.x > 300.0,
            "按钮应在容器右半侧, 实测 min.x={}",
            rect.min.x
        );
    }

    /// 按钮填充色应为主题 primary(安卓 Button 默认 containerColor =
    /// MaterialTheme.colorScheme.primary), 不是 egui 默认灰。
    #[test]
    fn button_fill_matches_theme_primary() {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut out = ctx.run_ui(base_input(), |ui| {
            let _ = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", "jw_nav_hint", false);
        });
        out.textures_delta.clear();
        let rect_shape = out
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Rect(r) if r.corner_radius.nw == 28 && r.fill.a() > 0 => Some(r.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("应画出按钮填充矩形"));
        assert_eq!(rect_shape.fill, scheme.primary);
    }

    /// 窄窗口下文字列与按钮不应重叠(各自占用互斥的横向区间)。
    #[test]
    fn narrow_window_text_and_button_do_not_overlap() {
        let ctx = app_ctx();
        let scheme = scheme();
        let narrow = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(260.0, 160.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(narrow, |ui| {
            let _ = paint_jw_import_capture_bar(ui, &scheme, "zh-CN", "jw_nav_hint", false);
        });
        out.textures_delta.clear();
        let rect = button_rect(&out);
        let text_max_x = out
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::Text(t)
                    if t.galley.job.text == "完成登录后"
                        || t.galley.job.text == "导航到「个人课表」页，再点右侧按钮" =>
                {
                    Some(t.pos.x + t.galley.size().x)
                }
                _ => None,
            })
            .fold(0.0_f32, f32::max);
        assert!(
            text_max_x <= rect.min.x,
            "窄窗口下文字列(止于 {text_max_x})不应越过按钮左边缘({})",
            rect.min.x
        );
    }
}
