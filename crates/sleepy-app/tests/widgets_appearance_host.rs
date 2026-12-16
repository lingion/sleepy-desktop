//! host-runtime 义务 16: appearanceScheme 覆写决议 + 紧凑表头注入。
//! 基线 WeekGridWidgetProvider.kt:219-236(b356e2349):
//!   scheme = resolveSchemePublic(context, data.themeKey, isDark) — 按小组件
//!   自身数据键取色, 非 app 当前主题;
//!   appearanceScheme = data.appearance?.let { resolveTodayScheme(
//!       schemeForAppearance(context, data.themeKey, isDark), it) };
//!   bgSurface = appearanceScheme?.bg ?: scheme.surface;
//!   fgPrimary/fgOnSurface/fgOnSurfaceVar 同型覆写;
//!   bgToday = scheme.primaryContainer(恒不覆写)。
//! schemeForAppearance(WidgetBitmapRenderers.kt:59-77): bg = s.surface,
//! 其余同名槽直取, toIntArgb 不透明。resolveSchemePublic(WidgetContent.kt:
//! 101-151): system+API31 动态取色(桌面缝恒假 → byKey 未知键回落 Default);
//! custom: 前缀 → store getById → derive, 缺失 → byKey(KEY_DEFAULT)
//! (注意: 与 App 端 fallback_custom_theme 字面量派生不同, widget 路径回落预设);
//! 其余 byKey 预设。
//! 桌面原实现 paint_week_grid_compact 直取传入 scheme.*, 既未按 data.theme_key
//! 决议也未消费 data.appearance — 本锁补宿主决议面并逐槽注入。

use chrono::NaiveDate;
use egui::{Context, RawInput, Shape};
use sleepy_app::render::widgets_paint::show_week_grid_compact_widget;
use sleepy_app::theme::custom::{CustomSchemeDeriver, CustomTheme, CustomThemeStore};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{by_key, light_scheme, to_argb};
use sleepy_app::widgets::appearance::{resolve_today_scheme, TodayWidgetAppearance, WidgetScheme};
use sleepy_app::widgets::models::{DayData, WeekData};
use sleepy_app::widgets::scheme_host::{
    argb_to_color32, compact_header_colors, resolve_widget_color_scheme, scheme_for_appearance,
};
use sleepy_core::model::Course;
use sleepy_core::prefs::store::JsonFilePrefs;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn custom_theme(id: &str) -> CustomTheme {
    CustomTheme {
        id: id.to_string(),
        name: "海雾".to_string(),
        primary: "#336699".to_string(),
        secondary: "#557799".to_string(),
        tertiary: "#996633".to_string(),
        surface_hue: 210.0,
        surface_chroma: 12.0,
        created_at: 0,
    }
}

#[test]
fn preset_key_resolves_theme_presets_light_and_dark_and_unknown_falls_back() {
    let prefs = JsonFilePrefs::in_memory();
    assert_eq!(
        resolve_widget_color_scheme(&prefs, "ocean", false),
        by_key(Some("ocean")).light
    );
    assert_eq!(
        resolve_widget_color_scheme(&prefs, "ocean", true),
        by_key(Some("ocean")).dark
    );
    assert_eq!(
        resolve_widget_color_scheme(&prefs, "no-such-key", false),
        by_key(None).light
    );
}

#[test]
fn system_key_falls_back_to_default_preset_on_desktop_seam() {
    // 桌面无 Material You(动态取色缝恒假), system 与未知键同走 byKey 回落。
    let prefs = JsonFilePrefs::in_memory();
    assert_eq!(
        resolve_widget_color_scheme(&prefs, "system", false),
        by_key(None).light
    );
    assert_eq!(
        resolve_widget_color_scheme(&prefs, "system", true),
        by_key(None).dark
    );
}

#[test]
fn custom_key_derives_from_store_same_deriver_as_app() {
    let mut prefs = JsonFilePrefs::in_memory();
    let theme = custom_theme("t1");
    CustomThemeStore::save(&mut prefs, theme.clone());
    assert_eq!(
        resolve_widget_color_scheme(&prefs, "custom:t1", false),
        CustomSchemeDeriver::derive(&theme, false)
    );
    assert_eq!(
        resolve_widget_color_scheme(&prefs, "custom:t1", true),
        CustomSchemeDeriver::derive(&theme, true)
    );
}

#[test]
fn custom_key_missing_falls_back_to_default_preset_not_app_fallback_literal() {
    // WidgetContent.kt:129-132: widget 路径缺失回落 byKey(KEY_DEFAULT),
    // 与 App 端 fallback_custom_theme 派生不同 — 禁抄 App 缝。
    let prefs = JsonFilePrefs::in_memory();
    assert_eq!(
        resolve_widget_color_scheme(&prefs, "custom:gone", false),
        by_key(None).light
    );
    assert_eq!(
        resolve_widget_color_scheme(&prefs, "custom:gone", true),
        by_key(None).dark
    );
}

#[test]
fn scheme_for_appearance_maps_bg_to_surface_and_all_slots_opaque_argb() {
    let s = light_scheme();
    let ws = scheme_for_appearance(&s, true);
    assert_eq!(
        ws,
        WidgetScheme {
            bg: to_argb(s.surface),
            primary: to_argb(s.primary),
            primary_container: to_argb(s.primary_container),
            secondary_container: to_argb(s.secondary_container),
            on_primary_container: to_argb(s.on_primary_container),
            on_surface: to_argb(s.on_surface),
            on_surface_variant: to_argb(s.on_surface_variant),
            surface_container: to_argb(s.surface_container),
            surface_container_lowest: to_argb(s.surface_container_lowest),
            surface_variant: to_argb(s.surface_variant),
            is_dark: true,
            minimal: false,
            course_color_marker: false,
            course_fill_alpha: None,
        }
    );
}

fn sample_week(theme_key: &str, appearance: Option<TodayWidgetAppearance>) -> WeekData {
    let tj = sleepy_core::time_table::DEFAULT_TIME_JSON.to_string();
    let course = |id: i64| Course {
        id,
        day: 1,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 20,
        course_name: format!("课程{id}"),
        ..Course::default()
    };
    let mon = DayData::new(d("2026-12-07"), 1, vec![course(1)], tj.clone());
    let tue = DayData::new(d("2026-12-08"), 2, vec![course(2)], tj);
    let mut data = WeekData::new(vec![mon, tue], true);
    data.visible_days = vec![1, 2];
    data.compact_window = data.days.clone();
    data.theme_key = theme_key.to_string();
    data.appearance = appearance;
    data
}

fn dark_appearance() -> TodayWidgetAppearance {
    TodayWidgetAppearance {
        opacity: 100,
        background_color_hex: Some("#262A30".to_string()),
        ..TodayWidgetAppearance::default()
    }
}

#[test]
fn compact_header_colors_without_appearance_use_base_scheme_slots() {
    let prefs = JsonFilePrefs::in_memory();
    let data = sample_week("default", None);
    let scheme = light_scheme();
    let c = compact_header_colors(&prefs, &data, &scheme);
    assert_eq!(c.bg_surface, to_argb(scheme.surface));
    assert_eq!(c.bg_today, to_argb(scheme.primary_container));
    assert_eq!(c.fg_primary, to_argb(scheme.primary));
    assert_eq!(c.fg_on_surface, to_argb(scheme.on_surface));
    assert_eq!(c.fg_on_surface_var, to_argb(scheme.on_surface_variant));
}

#[test]
fn compact_header_colors_appearance_overrides_four_slots_but_not_today_and_resolves_widget_theme() {
    // data.theme_key=ocean 而传入 app scheme=Default light: 覆写基底必须按
    // 小组件自身键决议(:225), 禁拿 app 当前 scheme 充当基底。
    let prefs = JsonFilePrefs::in_memory();
    let appearance = dark_appearance();
    let data = sample_week("ocean", Some(appearance.clone()));
    let scheme = light_scheme();
    let ocean = by_key(Some("ocean")).light;
    let resolved = resolve_today_scheme(
        &scheme_for_appearance(&ocean, data.is_dark),
        Some(&appearance),
    );
    let c = compact_header_colors(&prefs, &data, &scheme);
    assert_eq!(
        c.bg_surface, resolved.bg,
        "bgSurface = appearanceScheme.bg(:227)"
    );
    assert_eq!(c.fg_primary, resolved.primary, "fgPrimary 覆写(:230)");
    assert_eq!(
        c.fg_on_surface, resolved.on_surface,
        "fgOnSurface 覆写(:231)"
    );
    assert_eq!(
        c.fg_on_surface_var, resolved.on_surface_variant,
        "fgOnSurfaceVar 覆写(:232)"
    );
    assert_eq!(
        c.bg_today,
        to_argb(scheme.primary_container),
        "bgToday 恒取传入 scheme(:229), 禁覆写"
    );
    assert_ne!(c.bg_surface, to_argb(scheme.surface), "覆写必须真实生效");
}

struct Recorded {
    rects: Vec<(egui::Rect, egui::Color32, u8)>,
    texts: Vec<(String, egui::Color32)>,
    // 与 texts 逐条对应的文字左上角位置, 只供按区域收窄选择器, 原有两列不动。
    text_pos: Vec<egui::Pos2>,
}

fn record(data: &WeekData) -> Recorded {
    let ctx = Context::default();
    install_fonts(&ctx);
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(800.0, 1000.0),
        )),
        ..Default::default()
    };
    let data = data.clone();
    let scheme = light_scheme();
    let prefs = JsonFilePrefs::in_memory();
    let mut output = ctx.run_ui(input, |ui| {
        show_week_grid_compact_widget(
            ui,
            &data,
            d("2026-12-07"),
            700.0,
            900.0,
            2.0,
            1.0,
            12,
            false,
            false,
            false,
            "dot",
            &Default::default(),
            0,
            &scheme,
            &prefs,
            |_| 0xFFE57373,
        );
    });
    output.textures_delta.clear();
    let mut rec = Recorded {
        rects: Vec::new(),
        texts: Vec::new(),
        text_pos: Vec::new(),
    };
    for clipped in &output.shapes {
        match &clipped.shape {
            Shape::Rect(r) => rec.rects.push((r.rect, r.fill, r.corner_radius.nw)),
            Shape::Text(t) => {
                rec.texts.push((
                    t.galley.job.text.clone(),
                    t.galley.job.sections[0].format.color,
                ));
                rec.text_pos.push(t.pos);
            }
            _ => {}
        }
    }
    rec
}

#[test]
fn compact_paint_injects_appearance_colors_into_header_cells_and_texts() {
    let appearance = dark_appearance();
    let data = sample_week("default", Some(appearance.clone()));
    let scheme = light_scheme();
    let resolved = resolve_today_scheme(
        &scheme_for_appearance(
            &resolve_widget_color_scheme(&JsonFilePrefs::in_memory(), "default", false),
            false,
        ),
        Some(&appearance),
    );
    let rec = record(&data);
    let bg = argb_to_color32(resolved.bg);
    // 表头格只取时间列右侧: 安卓 WeekGridWidgetProvider.kt:348-351 在时间列上方另画
    // 角落格, 同为 bgSurface、圆角 14dp, 不是表头格。时间列右缘 =
    // outerPad 6dp + timeW 40dp(:340-341、:348-351); 实现的 dp() 是 rounded_dp, 只按
    // density 对齐像素格, 坐标单位仍是 dp, 录制窗口原点在 (0, 0), 所以是 46。
    let time_col_right = 6.0 + 40.0;
    let header_cells: Vec<_> = rec
        .rects
        .iter()
        .filter(|(r, _, corner)| *corner == 14 && r.left() >= time_col_right)
        .collect();
    assert_eq!(header_cells.len(), 2, "两列表头格");
    let today_fill = scheme.primary_container;
    let today_cells: Vec<_> = header_cells
        .iter()
        .filter(|(_, f, _)| *f == today_fill)
        .collect();
    let override_cells: Vec<_> = header_cells.iter().filter(|(_, f, _)| *f == bg).collect();
    assert_eq!(
        today_cells.len(),
        1,
        "今日格恒 primaryContainer, 禁被外观覆写"
    );
    assert_eq!(
        override_cells.len(),
        1,
        "非今日格必须填 appearanceScheme.bg"
    );
    assert!(today_cells[0].0.left() < override_cells[0].0.left());
    let today_name = rec
        .texts
        .iter()
        .find(|(t, _)| t == "周一")
        .expect("周一天名");
    let other_name = rec
        .texts
        .iter()
        .find(|(t, _)| t == "周二")
        .expect("周二天名");
    assert_eq!(
        today_name.1,
        argb_to_color32(resolved.primary),
        "今日天名 fgPrimary 覆写"
    );
    assert_eq!(
        other_name.1,
        argb_to_color32(resolved.on_surface),
        "非今日天名 fgOnSurface 覆写"
    );
    let sub_color = argb_to_color32(resolved.on_surface_variant);
    // 只数时间列右侧的字: 安卓 :232 只有一个 fgOnSurfaceVar, 表头第二行(:387)与时间列
    // 各节的短横三段时间(:642-669 里的 :653)同用它, 有外观时一起覆写; 时间列的字不是
    // 「两列第二行」。阈值同上面的 time_col_right, 按文字左上角横坐标比。
    let subs: Vec<_> = rec
        .texts
        .iter()
        .zip(&rec.text_pos)
        .filter(|((t, c), p)| {
            *c == sub_color && t != "周一" && t != "周二" && p.x >= time_col_right
        })
        .collect();
    assert_eq!(subs.len(), 2, "两列第二行 fgOnSurfaceVar 覆写");
}

#[test]
fn compact_paint_without_appearance_keeps_locked_baseline_colors() {
    let data = sample_week("default", None);
    let scheme = light_scheme();
    let rec = record(&data);
    // 表头格只取时间列右侧, 理由同上一条: 安卓 :348-351 的时间列角落格也是 surface、
    // 圆角 14dp; 时间列右缘 = outerPad 6dp + timeW 40dp = 46(:340-341、:348-351)。
    let time_col_right = 6.0 + 40.0;
    let surface_cells: Vec<_> = rec
        .rects
        .iter()
        .filter(|(r, f, corner)| {
            *f == scheme.surface && *corner == 14 && r.left() >= time_col_right
        })
        .collect();
    assert_eq!(surface_cells.len(), 1, "无外观时非今日格仍 surface");
    let today_name = rec.texts.iter().find(|(t, _)| t == "周一").unwrap();
    assert_eq!(today_name.1, scheme.primary);
    let other_name = rec.texts.iter().find(|(t, _)| t == "周二").unwrap();
    assert_eq!(other_name.1, scheme.on_surface);
}
