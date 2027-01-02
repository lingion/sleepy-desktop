//! 从“我的”页真实入口进入，点击实际画出的开关，经过帧末落盘后重建应用。
//! 小组件图元经悬浮窗共用的 paint_widget_form 绘制，覆盖三个偏好的实际消费者。
use crate::{ShellApp, Subpage, TestDataDir};
use egui::{Color32, Context, Event, FullOutput, PointerButton, RawInput, Rect, Shape};
use sleepy_app::host::float_runtime::paint_widget_form;
use sleepy_app::render::settings::{SWITCH_TRACK_H_DP, SWITCH_TRACK_W_DP};
use sleepy_app::render::strings::{resolve_string, set_ui_locale};
use sleepy_app::screens::mine::model::MineRoute;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{by_key, light_scheme, KEY_OCEAN};
use sleepy_app::widgets::forms::WidgetFamily;
use sleepy_app::widgets::models::{DayData, TwoDayData, WeekData, WidgetData};
use sleepy_core::model::Course;
use sleepy_core::prefs::keys::{
    KEY_VERT_PUNCT_REPLACE, KEY_WIDGET_COLORLESS, KEY_WIDGET_SEPARATOR,
};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs, PrefsStore, UiStyle};

fn app(data: &TestDataDir) -> ShellApp {
    ShellApp::new(
        AppPrefs::new(JsonFilePrefs::open(data.paths().prefs()).unwrap()),
        None,
        Some(data.paths()),
    )
    .unwrap()
}

fn context() -> Context {
    set_ui_locale("zh");
    let ctx = Context::default();
    ctx.set_visuals(egui::Visuals::light());
    ctx.all_styles_mut(|s| s.animation_time = 0.0);
    install_fonts(&ctx);
    ctx
}

fn frame(
    ctx: &Context,
    app: &mut ShellApp,
    style: SettingsStyle,
    events: Vec<Event>,
) -> FullOutput {
    set_ui_locale("zh");
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(600.0, 1800.0),
        )),
        events,
        ..Default::default()
    };
    let scheme = light_scheme();
    let ui_style = if style.liquid_glass {
        sleepy_app::shell::nav::UiStyle::LiquidGlass
    } else {
        sleepy_app::shell::nav::UiStyle::Classic
    };
    let mut output = ctx.run_ui(input, |ui| {
        if let Some(page) = app.subpages.last().copied() {
            app.paint_subpage(ui, page, &scheme, style, ui_style, false);
        } else {
            app.paint_mine(
                ui,
                &scheme,
                style,
                if style.liquid_glass {
                    UiStyle::LiquidGlass
                } else {
                    UiStyle::Classic
                },
            );
        }
    });
    app.persist_prefs_frame_end();
    output.textures_delta.clear();
    output
}

fn settled(ctx: &Context, app: &mut ShellApp, style: SettingsStyle) -> FullOutput {
    // 新页面第一帧可能只有布局占位，先经过稳定帧再定位与点击。
    for _ in 0..2 {
        let _ = frame(ctx, app, style, vec![]);
    }
    frame(ctx, app, style, vec![])
}

fn text_rect(output: &FullOutput, text: &str) -> Rect {
    output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            Shape::Text(t) if t.galley.text() == text => {
                let rect = Rect::from_min_size(t.pos, t.galley.size());
                shape.clip_rect.contains_rect(rect).then_some(rect)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("应在可见区域画出 {text}"))
}

fn switches(output: &FullOutput) -> Vec<(Rect, Color32)> {
    let mut tracks: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            Shape::Rect(r)
                if (r.rect.width() - SWITCH_TRACK_W_DP).abs() < 0.5
                    && (r.rect.height() - SWITCH_TRACK_H_DP).abs() < 0.5
                    && shape.clip_rect.contains_rect(r.rect) =>
            {
                Some((r.rect, r.fill))
            }
            _ => None,
        })
        .collect();
    tracks.sort_by(|a, b| a.0.top().total_cmp(&b.0.top()));
    assert_eq!(tracks.len(), 3, "页面应有三个实际可见的开关");
    tracks
}

fn click(ctx: &Context, app: &mut ShellApp, style: SettingsStyle, pos: egui::Pos2) {
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    let _ = frame(
        ctx,
        app,
        style,
        vec![Event::PointerMoved(pos), button(true)],
    );
    let _ = frame(ctx, app, style, vec![button(false)]);
}

fn click_back(ctx: &Context, app: &mut ShellApp, style: SettingsStyle) {
    let _ = settled(ctx, app, style);
    click(ctx, app, style, egui::pos2(28.0, 32.0));
}

fn click_text(ctx: &Context, app: &mut ShellApp, style: SettingsStyle, text: &str) {
    let output = settled(ctx, app, style);
    click(ctx, app, style, text_rect(&output, text).center());
}

fn enter(ctx: &Context, app: &mut ShellApp, style: SettingsStyle) {
    assert!(app.subpages.is_empty());
    click_text(ctx, app, style, &resolve_string("mine_widget"));
    assert_eq!(app.subpages.last(), Some(&Subpage::Mine(MineRoute::Widget)));
    let output = settled(ctx, app, style);
    for key in [
        "widget_manage_entry",
        "settings_widget_global_appearance",
        "settings_widget_colorless",
        "settings_widget_separator",
        "settings_widget_shared_display",
        "settings_widget_advanced",
        "settings_widget_vert_punct_experimental",
    ] {
        let _ = text_rect(&output, &resolve_string(key));
    }
}

fn toggle(ctx: &Context, app: &mut ShellApp, style: SettingsStyle, index: usize) {
    let output = settled(ctx, app, style);
    click(ctx, app, style, switches(&output)[index].0.center());
}

fn widget_frame(app: &ShellApp, family: WidgetFamily) -> Vec<Shape> {
    let ctx = context();
    let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
    let courses: Vec<_> = (0..3)
        .map(|index| {
            let mut course = Course {
                id: index + 1,
                group_id: format!("widget-setting-{index}"),
                course_name: "数学（甲）".into(),
                day: 1,
                start_node: index as i32 * 2 + 1,
                step: 2,
                start_week: 1,
                end_week: 20,
                ..Default::default()
            };
            if index == 2 {
                course.color = "#123456".into();
                course.color_mode = sleepy_core::model::course_color_mode::CUSTOM;
            }
            course
        })
        .collect();
    let time_json = sleepy_core::time_table::DEFAULT_TIME_JSON.to_string();
    let day = DayData::new(date, 1, courses.clone(), time_json.clone());
    let mut today = WidgetData::new(date, courses, time_json, true);
    let mut two_day = TwoDayData::new(vec![day.clone()], true);
    let mut week = WeekData::new(vec![day], true);
    // 小组件使用独立主题，避免只用应用默认色掩盖错误的配色来源。
    today.theme_key = KEY_OCEAN.into();
    two_day.theme_key = KEY_OCEAN.into();
    week.theme_key = KEY_OCEAN.into();
    week.visible_days = vec![1];
    week.compact_window = week.days.clone();
    let mut output = None;
    for _ in 0..3 {
        let mut painted = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(600.0, 950.0),
                )),
                ..Default::default()
            },
            |ui| {
                paint_widget_form(
                    ui,
                    &light_scheme(),
                    app.repo.prefs().store(),
                    family,
                    &today,
                    &two_day,
                    &week,
                    date,
                    None,
                    580.0,
                    900.0,
                    |course| {
                        if course.id == 3 {
                            0xFF12_3456
                        } else {
                            0xFFE5_7373
                        }
                    },
                );
            },
        );
        painted.textures_delta.clear();
        output = Some(painted);
    }
    output
        .unwrap()
        .shapes
        .into_iter()
        .map(|shape| shape.shape)
        .collect()
}

fn fill_colors(shapes: &[Shape]) -> Vec<Color32> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Rect(r) => Some(r.fill),
            _ => None,
        })
        .collect()
}

fn separator_count(shapes: &[Shape]) -> usize {
    let color = by_key(Some(KEY_OCEAN)).light.on_surface_variant;
    let color = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 0x66);
    shapes
        .iter()
        .filter(|shape| {
            matches!(shape, Shape::LineSegment { stroke, .. }
        if stroke.color == color && (stroke.width - 1.0).abs() < 0.01)
        })
        .count()
}

fn has_vertical_punctuation(shapes: &[Shape]) -> bool {
    shapes
        .iter()
        .any(|shape| matches!(shape, Shape::Text(t) if t.galley.text() == "︵"))
}

#[test]
fn real_entry_toggles_persist_reopen_and_change_widget_drawing() {
    for style in [
        SettingsStyle::resolve(false, false),
        SettingsStyle::resolve(true, true),
    ] {
        let data = TestDataDir::new();
        let mut app = app(&data);
        let ctx = context();
        assert_eq!(
            (
                app.widget_colorless,
                app.widget_separator,
                app.widget_vert_punct
            ),
            (false, true, false)
        );
        enter(&ctx, &mut app, style);
        let output = settled(&ctx, &mut app, style);
        let values: Vec<_> = switches(&output)
            .iter()
            .map(|(_, fill)| *fill == light_scheme().primary)
            .collect();
        assert_eq!(values, [false, true, false]);
        let families = [
            WidgetFamily::Today,
            WidgetFamily::TwoDay,
            WidgetFamily::WeekList,
            WidgetFamily::WeekGrid,
        ];
        let before: Vec<_> = families
            .iter()
            .map(|family| fill_colors(&widget_frame(&app, *family)))
            .collect();
        let refreshes = app.repo.refresh_widgets_requests();
        toggle(&ctx, &mut app, style, 0);
        assert!(app
            .repo
            .prefs()
            .store()
            .get_bool(KEY_WIDGET_COLORLESS, false));
        let unified = by_key(Some(KEY_OCEAN)).light.secondary_container;
        let after: Vec<_> = families
            .iter()
            .map(|family| fill_colors(&widget_frame(&app, *family)))
            .collect();
        for ((family, before), after) in families.iter().zip(&before).zip(&after) {
            assert_eq!(
                after.iter().filter(|color| **color == unified).count(),
                before.iter().filter(|color| **color == unified).count() + 2,
                "{family:?} 的两张非自定义课程卡应实际改为统一底色"
            );
            assert!(
                after.contains(&Color32::from_rgb(0x12, 0x34, 0x56)),
                "{family:?} 的自定义课程底色应保留"
            );
        }
        assert_eq!(
            separator_count(&widget_frame(&app, WidgetFamily::WeekView)),
            2
        );
        toggle(&ctx, &mut app, style, 1);
        assert!(!app
            .repo
            .prefs()
            .store()
            .get_bool(KEY_WIDGET_SEPARATOR, true));
        assert_eq!(
            separator_count(&widget_frame(&app, WidgetFamily::WeekView)),
            0
        );
        assert!(!has_vertical_punctuation(&widget_frame(
            &app,
            WidgetFamily::WeekGrid
        )));
        toggle(&ctx, &mut app, style, 2);
        assert!(app
            .repo
            .prefs()
            .store()
            .get_bool(KEY_VERT_PUNCT_REPLACE, false));
        assert!(has_vertical_punctuation(&widget_frame(
            &app,
            WidgetFamily::WeekGrid
        )));
        assert_eq!(app.repo.refresh_widgets_requests(), refreshes + 3);
        assert!(app.widget_edits.is_preview_dirty());
        assert_eq!(app.widget_toast, None);
        click_back(&ctx, &mut app, style);
        assert!(app.subpages.is_empty());
        enter(&ctx, &mut app, style);
        drop(app);
        let mut reopened = self::app(&data);
        assert_eq!(
            (
                reopened.widget_colorless,
                reopened.widget_separator,
                reopened.widget_vert_punct
            ),
            (true, false, true)
        );
        let ctx = context();
        enter(&ctx, &mut reopened, style);
        let output = settled(&ctx, &mut reopened, style);
        let values: Vec<_> = switches(&output)
            .iter()
            .map(|(_, fill)| *fill == light_scheme().primary)
            .collect();
        assert_eq!(values, [true, false, true]);
        for (family, expected) in families.iter().zip(&after) {
            assert_eq!(&fill_colors(&widget_frame(&reopened, *family)), expected);
        }
        assert_eq!(
            separator_count(&widget_frame(&reopened, WidgetFamily::WeekView)),
            0
        );
        assert!(has_vertical_punctuation(&widget_frame(
            &reopened,
            WidgetFamily::WeekGrid
        )));
    }
}

#[test]
fn settings_navigation_returns_and_compatibility_route_uses_same_page() {
    let data = TestDataDir::new();
    let mut app = app(&data);
    let ctx = context();
    let style = SettingsStyle::resolve(false, false);
    enter(&ctx, &mut app, style);
    for (key, target) in [
        ("widget_manage_entry", Subpage::WidgetManagement),
        (
            "settings_widget_shared_display",
            Subpage::Mine(MineRoute::ScheduleDisplay),
        ),
    ] {
        click_text(&ctx, &mut app, style, &resolve_string(key));
        assert_eq!(app.subpages.last(), Some(&target));
        click_back(&ctx, &mut app, style);
        assert_eq!(app.subpages.last(), Some(&Subpage::Mine(MineRoute::Widget)));
    }
    click_back(&ctx, &mut app, style);
    app.push_subpage(Subpage::WidgetSettings);
    let output = settled(&ctx, &mut app, style);
    assert_eq!(crate::subpage_title(Subpage::WidgetSettings), "mine_widget");
    let _ = switches(&output);
    assert!(!output
        .shapes
        .iter()
        .any(|shape| matches!(&shape.shape, Shape::Text(t) if t.galley.text().contains("待实现"))));
}
