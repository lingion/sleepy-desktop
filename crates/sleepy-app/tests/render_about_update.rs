//! P2-3(修复轮1): 关于页更新 banner(dismiss 按版本)与自动检查开关(clearCache)
//! 生产接线。基线 AboutScreen.kt:303-317 UpdateBanner(:785-847) + :429-435
//! Switch onCheckedChange(!v → UpdateNotifier.clearCache)。

use egui::{pos2, Context, Event, Modifiers, PointerButton, RawInput, Shape};
use sleepy_app::render::settings::{show_about_page, AboutUpdateUi};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;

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

fn style() -> SettingsStyle {
    SettingsStyle::resolve(false, false)
}

#[test]
fn about_banner_visible_only_with_update_and_dismiss_emits() {
    let c = ctx();
    let scheme = light_scheme();
    // 无更新: 不画 banner, 开关默认 checked=true 由宿主注入。
    let mut off = c.run_ui(base_input(), |ui| {
        show_about_page(
            ui,
            &scheme,
            style(),
            "版本 1.1.0（构建 10100）",
            &mut AboutUpdateUi {
                update_version: None,
                update_check_enabled: true,
                checking: false,
            },
        );
    });
    off.textures_delta.clear();
    let texts_off: Vec<String> = off
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Text(t) => Some(t.galley.job.text.clone()),
            _ => None,
        })
        .collect();
    assert!(
        !texts_off.iter().any(|t| t.contains("可用,点此查看")),
        "无更新不画 banner(开关 detail 含\"新版本\"字样, 不据此判): {texts_off:?}"
    );

    // 有更新: banner 文案带 v 前缀(基线 :814 "v$version")。
    let mut on = c.run_ui(base_input(), |ui| {
        show_about_page(
            ui,
            &scheme,
            style(),
            "版本 1.1.0（构建 10100）",
            &mut AboutUpdateUi {
                update_version: Some("9.9.9".into()),
                update_check_enabled: true,
                checking: false,
            },
        );
    });
    on.textures_delta.clear();
    let texts: Vec<String> = on
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Text(t) => Some(t.galley.job.text.clone()),
            _ => None,
        })
        .collect();
    assert!(
        texts.iter().any(|t| t == "新版 v9.9.9 可用,点此查看"),
        "banner 文案: {texts:?}"
    );

    // 点叉号 → Dismissed 出口(宿主 UpdateNotifier.dismiss + prefs 写回)。
    // 叉号现在是 48dp 的 Close 图标按钮, 位于横幅右端(右内边距 4): 取横幅容器右缘内 28dp 处。
    let pos = on
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Rect(r)
                if r.rect.width() > 300.0 && r.rect.height() < 80.0 && r.fill.a() > 0 =>
            {
                Some(pos2(r.rect.max.x - 28.0, r.rect.center().y))
            }
            _ => None,
        })
        .expect("dismiss 叉号");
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
    let mut mid = c.run_ui(press, |ui| {
        show_about_page(
            ui,
            &scheme,
            style(),
            "版本 1.1.0（构建 10100）",
            &mut AboutUpdateUi {
                update_version: Some("9.9.9".into()),
                update_check_enabled: true,
                checking: false,
            },
        );
    });
    mid.textures_delta.clear();
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let mut action = None;
    let mut out = c.run_ui(release, |ui| {
        action = show_about_page(
            ui,
            &scheme,
            style(),
            "版本 1.1.0（构建 10100）",
            &mut AboutUpdateUi {
                update_version: Some("9.9.9".into()),
                update_check_enabled: true,
                checking: false,
            },
        );
    });
    out.textures_delta.clear();
    assert_eq!(
        action,
        Some(sleepy_app::render::settings::AboutPageAction::DismissUpdate),
        "叉号发射 dismiss 出口"
    );
}

#[test]
fn about_update_check_toggle_off_emits_disabled() {
    let c = ctx();
    let scheme = light_scheme();
    let mut first = c.run_ui(base_input(), |ui| {
        show_about_page(
            ui,
            &scheme,
            style(),
            "版本 1.1.0（构建 10100）",
            &mut AboutUpdateUi {
                update_version: None,
                update_check_enabled: true,
                checking: false,
            },
        );
    });
    first.textures_delta.clear();
    // 开关行文案(基线 :429-435 卡标题+detail)。
    let texts: Vec<String> = first
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Text(t) => Some(t.galley.job.text.clone()),
            _ => None,
        })
        .collect();
    assert!(
        texts.iter().any(|t| t == "自动检查更新"),
        "开关标题: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.starts_with("启动时自动检查")),
        "开关 detail: {texts:?}"
    );
    // 开关命中: Material3 Switch 轨道 = 最右侧 52x32 的填充矩形(fill 非透明)。
    // 行是标题+detail 两行, 开关垂直居中整行, 不按标题 y 定位;
    // 行右侧位置随 ctx 可用宽浮动, 不按固定 x 阈定位。
    let cb = first
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Rect(r)
                if (r.rect.width() - 52.0).abs() < 0.6
                    && (r.rect.height() - 32.0).abs() < 0.6
                    && r.fill.a() > 0 =>
            {
                Some(r.rect.center())
            }
            _ => None,
        })
        .max_by(|a, b| a.x.total_cmp(&b.x))
        .expect("checkbox 框");
    let press = RawInput {
        events: vec![
            Event::PointerMoved(cb),
            Event::PointerButton {
                pos: cb,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let mut mid = c.run_ui(press, |ui| {
        show_about_page(
            ui,
            &scheme,
            style(),
            "版本 1.1.0（构建 10100）",
            &mut AboutUpdateUi {
                update_version: None,
                update_check_enabled: true,
                checking: false,
            },
        );
    });
    mid.textures_delta.clear();
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: cb,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let mut action = None;
    let mut state = AboutUpdateUi {
        update_version: None,
        update_check_enabled: true,
        checking: false,
    };
    let mut out = c.run_ui(release, |ui| {
        action = show_about_page(ui, &scheme, style(), "版本 1.1.0（构建 10100）", &mut state);
    });
    out.textures_delta.clear();
    assert_eq!(
        action,
        Some(sleepy_app::render::settings::AboutPageAction::UpdateCheckChanged(false)),
        "关闭开关发射 false(宿主 clearCache)"
    );
    assert!(!state.update_check_enabled, "开关状态写回注入结构");
}
