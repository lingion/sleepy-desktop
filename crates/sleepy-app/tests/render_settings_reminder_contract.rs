//! 提醒页顶部两块的契约: 总开关画成带前导图标盒、标题加副标题的卡片(ReminderCard),
//! 权限提示画成整宽 tonal 动作按钮而不是红字。纯 CPU 无头 egui Context,
//! 断言输出形状的几何、颜色与文案, 不出图、不碰 GPU。
//! 依据 ReminderScreen.kt 总开关卡片与权限提示按钮、ReminderCard、IconBox 的结构:
//! 卡片 surfaceContainer + 大圆角 + padding 16, 图标盒 36dp primaryContainer,
//! 标题 titleSmall onSurface, 副标题 bodySmall onSurfaceVariant。

use egui::epaint::ClippedShape;
use egui::{pos2, vec2, Context, RawInput, Rect, Shape};
use sleepy_app::render::settings::show_reminder_page;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::mine::settings::reminder::ReminderGatesSnapshot;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{light_scheme, WakeUpColorScheme};

const CLASSIC: SettingsStyle = SettingsStyle::resolve(false, false);
const PANE_W: f32 = 412.0;
const CARD_RADIUS: u8 = 16;
const ICON_BOX: f32 = 36.0;
const BUTTON_H: f32 = 40.0;

fn gates() -> ReminderGatesSnapshot {
    ReminderGatesSnapshot {
        master_enabled: true,
        before_class_enabled: false,
        fluid_enabled: false,
        daily_enabled: false,
        date_rules_enabled: false,
        class_dnd_enabled: false,
    }
}

fn frame_with_date_rules(
    ctx: &Context,
    scheme: &WakeUpColorScheme,
    attention: bool,
    date_rules_enabled: bool,
) -> Vec<ClippedShape> {
    let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(PANE_W, 900.0));
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 1200.0))),
        ..Default::default()
    };
    let mut gates = gates();
    gates.date_rules_enabled = date_rules_enabled;
    let mut before = sleepy_app::render::settings::BeforeClassState::new(
        10,
        "room".into(),
        "reminder_before_class_preview".into(),
    );
    let mut choices = sleepy_app::screens::mine::settings::reminder::DateRuleChoices {
        public_holiday: true,
        transfer_holiday: true,
        makeup_workday: true,
        ordinary_weekend: true,
    };
    let mut daily_choices = sleepy_app::screens::mine::settings::reminder::DailyReminderChoices {
        today_enabled: false,
        tomorrow_enabled: false,
        today_time: "07:00".into(),
        tomorrow_time: "22:00".into(),
    };
    let reliability = sleepy_app::screens::mine::settings::reminder::desktop_reliability_snapshot();
    let mut output = ctx.run_ui(input, |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
            ui.set_clip_rect(pane);
            show_reminder_page(
                ui,
                scheme,
                CLASSIC,
                &mut gates,
                attention,
                &mut choices,
                &mut before,
                &mut daily_choices,
                "reminder_daily_today_preview",
                "reminder_tomorrow_preview",
                &reliability,
            );
        });
    });
    output.textures_delta.clear();
    output.shapes
}

fn frame(ctx: &Context, scheme: &WakeUpColorScheme, attention: bool) -> Vec<ClippedShape> {
    frame_with_date_rules(ctx, scheme, attention, false)
}

fn new_ctx() -> Context {
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx
}

fn rects_with_fill(shapes: &[ClippedShape], fill: egui::Color32) -> Vec<&egui::epaint::RectShape> {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) if r.fill == fill => Some(r),
            _ => None,
        })
        .collect()
}

fn texts(shapes: &[ClippedShape]) -> Vec<(String, egui::Color32)> {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Text(t) => {
                let color = t
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|s| s.format.color)
                    .unwrap_or(t.fallback_color);
                Some((t.galley.text().to_string(), color))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn master_is_a_card_with_icon_box_title_and_subtitle() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let shapes = frame(&ctx, &scheme, false);

    let cards = rects_with_fill(&shapes, scheme.surface_container);
    let card = cards
        .iter()
        .min_by(|a, b| a.rect.min.y.total_cmp(&b.rect.min.y))
        .expect("master card container");
    assert!(
        (card.rect.width() - PANE_W).abs() < 1.0,
        "card width {}",
        card.rect.width()
    );
    assert_eq!(card.corner_radius.nw, CARD_RADIUS, "card corner radius");

    let boxes = rects_with_fill(&shapes, scheme.primary_container);
    let icon_box = boxes.first().expect("leading icon box");
    assert!(
        (icon_box.rect.width() - ICON_BOX).abs() < 0.6
            && (icon_box.rect.height() - ICON_BOX).abs() < 0.6,
        "icon box {:?}",
        icon_box.rect.size()
    );
    assert!(
        card.rect.contains_rect(icon_box.rect),
        "icon box inside card"
    );

    let all = texts(&shapes);
    let title = all
        .iter()
        .find(|(t, _)| t == "开启提醒")
        .expect("master title text");
    assert_eq!(title.1, scheme.on_surface, "title colour");
    let sub = all
        .iter()
        .find(|(t, _)| t == "允许 Sleepy 发送课程通知")
        .expect("master subtitle text");
    assert_eq!(sub.1, scheme.on_surface_variant, "subtitle colour");
}

#[test]
fn attention_is_a_full_width_tonal_button_not_error_text() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let shapes = frame(&ctx, &scheme, true);

    let tonal = rects_with_fill(&shapes, scheme.secondary_container);
    assert_eq!(tonal.len(), 1, "want one tonal button background");
    let r = tonal[0];
    assert!(
        (r.rect.width() - PANE_W).abs() < 1.0,
        "button width {}",
        r.rect.width()
    );
    assert!(
        (r.rect.height() - BUTTON_H).abs() < 0.6,
        "button height {}",
        r.rect.height()
    );
    let all = texts(&shapes);
    let label = all
        .iter()
        .find(|(t, _)| t == "提醒权限需要处理")
        .expect("attention label");
    assert_eq!(label.1, scheme.on_secondary_container, "label colour");
    assert!(
        all.iter().all(|(_, c)| *c != scheme.error),
        "no error-coloured text left"
    );
}

#[test]
fn attention_button_is_absent_when_permissions_are_fine() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let shapes = frame(&ctx, &scheme, false);
    assert!(rects_with_fill(&shapes, scheme.secondary_container).is_empty());
}

// C07a 第 1 步: 按日期设置提醒卡(ReminderScreen.kt:1087-1190)关闭态只画标题/副标题/
// inactive 文案, 子开关与 advanced 按钮都不上屏。
#[test]
fn date_rules_off_shows_inactive_text_only() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let shapes = frame_with_date_rules(&ctx, &scheme, false, false);

    let all = texts(&shapes);
    assert!(
        all.iter()
            .any(|(t, _)| t == "当前未生效。关闭时所有日期照常提醒，子选项会保留。"),
        "关闭态应有 inactive 文案"
    );
    for missing in [
        "法定节假日提醒",
        "调休放假日提醒",
        "补班日提醒",
        "普通周末提醒",
        "打开节假日调休设置",
    ] {
        assert!(
            all.iter().all(|(t, _)| t != missing),
            "关闭态不应上屏 {missing}"
        );
    }
    assert!(
        rects_with_fill(&shapes, scheme.secondary_container).is_empty(),
        "关闭态不应有 advanced 按钮底色"
    );
}

// 开启态: 分隔线之后的 advanced 副标题 + 四子开关 + 整宽 advanced 按钮全部上屏,
// inactive 文案不应再出现。
#[test]
fn date_rules_on_shows_four_toggles_and_advanced_button() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let shapes = frame_with_date_rules(&ctx, &scheme, false, true);

    let all = texts(&shapes);
    assert!(
        all.iter()
            .all(|(t, _)| t != "当前未生效。关闭时所有日期照常提醒，子选项会保留。"),
        "开启态不应再有 inactive 文案"
    );
    for expected in [
        "法定节假日提醒",
        "调休放假日提醒",
        "补班日提醒",
        "普通周末提醒",
        "打开节假日调休设置",
    ] {
        assert!(
            all.iter().any(|(t, _)| t == expected),
            "开启态应上屏 {expected}"
        );
    }
    let tonal = rects_with_fill(&shapes, scheme.secondary_container);
    assert_eq!(tonal.len(), 1, "开启态应恰有一个 advanced 按钮底色");
    assert!(
        (tonal[0].rect.left() - 16.0).abs() < 1.0
            && (tonal[0].rect.right() - (PANE_W - 16.0)).abs() < 1.0,
        "advanced 按钮应整宽"
    );
    assert!(
        (tonal[0].rect.height() - BUTTON_H).abs() < 0.6,
        "advanced 按钮高度应为 40"
    );
}

// 权限卡最下面应能找到桌面运行时说明文案(reminder_desktop_runtime_note);
// 这行是桌面平台特有的, 安卓没有对应文案, 故不进 ANDROID_KEYS 基线清单
// (render_strings_coverage.rs), 只在这里单独锁存在性与跨语言覆盖。
#[test]
fn permissions_card_shows_desktop_runtime_note() {
    use sleepy_app::render::strings::{resolve_string, resolve_string_locale};

    let scheme = light_scheme();
    let ctx = new_ctx();
    let shapes = frame(&ctx, &scheme, false);
    let all = texts(&shapes);
    let expected = resolve_string("reminder_desktop_runtime_note");
    assert!(
        all.iter().any(|(t, _)| t == &expected),
        "权限卡应上屏桌面运行时说明文案"
    );

    for locale in ["zh", "en", "es", "ja", "zh-TW"] {
        let got = resolve_string_locale("reminder_desktop_runtime_note", locale);
        assert!(
            got != "reminder_desktop_runtime_note" && !got.is_empty(),
            "{locale} 下 reminder_desktop_runtime_note 未命中"
        );
    }
}

// 权限卡精确闹钟/电池两行对位 ReminderReliabilityCard(:1522-1548)的
// heightIn(min=44.dp).padding(vertical=8.dp): 两行文字中心间距应恰为 44
// (行间无额外间距, DESCRIPTION_GAP_DP 已去掉改 0)。小组件行下应补一行
// settings_reminder_widget_optional(安卓有, 桌面之前漏掉)。整卡顺序应为
// 标题→通知→精确闹钟→电池→小组件→小组件说明→桌面运行说明。
#[test]
fn permissions_card_reliability_rows_match_android_geometry_and_order() {
    use sleepy_app::render::strings::resolve_string;

    let scheme = light_scheme();
    let ctx = new_ctx();
    let shapes = frame(&ctx, &scheme, false);

    let text_center_y = |text: &str| -> f32 {
        shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.text() == text => {
                    Some(t.pos.y + t.galley.size().y / 2.0)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("文案 {text:?} 未上屏"))
    };

    let reliability = sleepy_app::screens::mine::settings::reminder::desktop_reliability_snapshot();
    let line =
        |template_key: &str,
         status: sleepy_app::screens::mine::settings::reminder::ReliabilityStatus| {
            resolve_string(template_key).replacen("%1$s", &resolve_string(status.string_key()), 1)
        };
    let title = resolve_string("settings_reminder_permissions");
    let notification = line(
        "reminder_reliability_notification",
        reliability.notification,
    );
    let exact_alarm = line("reminder_reliability_exact_alarm", reliability.exact_alarm);
    let battery = line("reminder_reliability_battery", reliability.battery);
    let widget = line("reminder_reliability_widget", reliability.widget);
    let widget_optional = resolve_string("settings_reminder_widget_optional");
    let runtime_note = resolve_string("reminder_desktop_runtime_note");

    // 说明行存在。
    assert!(
        texts(&shapes).iter().any(|(t, _)| t == &widget_optional),
        "应上屏小组件说明行(settings_reminder_widget_optional)"
    );

    // 精确闹钟/电池两行文字中心间距恰为 44。
    let exact_y = text_center_y(&exact_alarm);
    let battery_y = text_center_y(&battery);
    assert!(
        (battery_y - exact_y - 44.0).abs() < 0.6,
        "精确闹钟/电池两行文字中心间距应为 44, 实为 {}",
        battery_y - exact_y
    );

    // 顺序: 标题/通知/精确闹钟/电池/小组件/小组件说明/桌面运行说明。
    let order = [
        title.as_str(),
        notification.as_str(),
        exact_alarm.as_str(),
        battery.as_str(),
        widget.as_str(),
        widget_optional.as_str(),
        runtime_note.as_str(),
    ];
    let ys: Vec<f32> = order.iter().map(|t| text_center_y(t)).collect();
    for pair in ys.windows(2) {
        assert!(
            pair[0] < pair[1],
            "顺序应为标题/通知/精确闹钟/电池/小组件/小组件说明/桌面运行说明"
        );
    }
}
