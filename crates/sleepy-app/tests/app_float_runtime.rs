//! D5 悬浮小窗运行面(修复批 B2 单元 9): 实例注册 / 视口构建 / 五形态帧分发。
//! 基线锚: DESIGN.md:135-141(用户裁决 6 小窗复刻) + float_shell 命令单点 +
//! render/widgets_paint.rs 五形态生产消费。纯 CPU 探针; 真窗口行为归 CI 冒烟。

use egui::{Context, RawInput, Rect, Shape};
use sleepy_app::desktop::window_memory::WindowGeometry;
use sleepy_app::host::float_runtime::{
    family_for_receiver, float_drag_area, paint_widget_form, paint_widget_form_with_policy,
    viewport_builder, FloatWidgetRuntime, PositionState,
};
use sleepy_app::screens::widgets::create::CreateRequest;
use sleepy_app::screens::widgets::settings::DesktopWidgetSettings;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_app::widgets::forms::{all_widget_variants, WidgetFamily, WidgetScrollPolicy};
use sleepy_app::widgets::models::{DayData, TwoDayData, WeekData, WidgetData};
use sleepy_core::model::Course;

fn request(receiver: &'static str) -> CreateRequest {
    CreateRequest {
        receiver_name: receiver,
        width_dp: 300.0,
        height_dp: 250.0,
        borderless: true,
        settings: DesktopWidgetSettings::default(),
        binding_table_id: None,
    }
}

fn dt(s: &str) -> chrono::NaiveDate {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn data() -> (WidgetData, TwoDayData, WeekData) {
    let today = dt("2026-12-07");
    let course = Course {
        id: 1,
        day: 1,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 20,
        course_name: "高等数学".into(),
        ..Course::default()
    };
    let tj = sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned();
    let today_data = WidgetData::new(today, vec![course.clone()], tj.clone(), true);
    let days: Vec<DayData> = (0..7i32)
        .map(|i| {
            DayData::new(
                today + chrono::Duration::days(i as i64),
                i + 1,
                if i == 0 { vec![course.clone()] } else { vec![] },
                tj.clone(),
            )
        })
        .collect();
    let week = WeekData::new(days.clone(), true);
    let two_day = TwoDayData::new(days[..2].to_vec(), true);
    (today_data, two_day, week)
}

#[test]
fn registry_allocates_monotonic_ids_and_removes() {
    let mut rt = FloatWidgetRuntime::new();
    let a = rt.register(request("TodayWidgetReceiver"));
    let b = rt.register(request("WeekGridWidgetProvider"));
    assert_eq!((a, b), (1, 2), "appWidgetId 单调分配");
    assert_eq!(rt.instances().len(), 2);
    assert!(rt.remove(a));
    assert!(!rt.remove(a), "重复移除 no-op");
    assert_eq!(rt.instances().len(), 1);
    assert_eq!(rt.instances()[0].widget_id, b);
}

#[test]
fn viewport_builder_consumes_request_settings_single_source() {
    let mut req = request("TodayWidgetReceiver");
    req.settings.always_on_top = false;
    req.settings.click_through = true;
    let geometry = sleepy_app::desktop::window_memory::WindowGeometry {
        x: Some(10.0),
        y: Some(20.0),
        width: 300.0,
        height: 250.0,
    };
    let b = viewport_builder(&req, 2.0, geometry);
    assert_eq!(b.decorations, Some(false), "无边框");
    assert_eq!(
        b.inner_size,
        Some(egui::vec2(600.0, 500.0)),
        "尺寸 = dp × density"
    );
    assert_eq!(b.window_level, Some(egui::WindowLevel::Normal));
    assert_eq!(b.mouse_passthrough, Some(true));
    assert_eq!(b.position, Some(egui::pos2(10.0, 20.0)));
    // float_shell 命令列表为唯一真源: 首帧命令与 builder 参数同源可核。
    let cmds = sleepy_app::host::float_shell::create_widget_viewport_commands(&req, 2.0, geometry);
    assert!(cmds
        .iter()
        .any(|c| matches!(c, egui::ViewportCommand::Decorations(false))));
    assert!(cmds
        .iter()
        .any(|c| matches!(c, egui::ViewportCommand::MousePassthrough(true))));
}

#[test]
fn every_registered_receiver_maps_to_a_family() {
    assert_eq!(all_widget_variants().len(), 15);
    for variant in all_widget_variants() {
        assert!(
            family_for_receiver(variant.receiver_name).is_some(),
            "{} 无 family 映射",
            variant.receiver_name
        );
    }
    assert_eq!(family_for_receiver("unknown"), None);
    assert_eq!(
        family_for_receiver("TodayWidgetReceiver"),
        Some(WidgetFamily::Today)
    );
    assert_eq!(
        family_for_receiver("WeekGridWidgetProvider"),
        Some(WidgetFamily::WeekGrid)
    );
}

#[test]
fn five_form_frames_paint_nonempty_shapes() {
    let (today_data, two_day, week) = data();
    let scheme = light_scheme();
    for family in [
        WidgetFamily::Today,
        WidgetFamily::TwoDay,
        WidgetFamily::WeekList,
        WidgetFamily::WeekView,
        WidgetFamily::WeekGrid,
    ] {
        let ctx = Context::default();
        install_fonts(&ctx);
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(300.0, 250.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            paint_widget_form(
                ui,
                &scheme,
                &sleepy_core::prefs::store::JsonFilePrefs::in_memory(),
                family,
                &today_data,
                &two_day,
                &week,
                dt("2026-12-07"),
                Some(600),
                300.0,
                250.0,
                |_| 0xFFE57373,
            );
        });
        output.textures_delta.clear();
        assert!(
            !output.shapes.is_empty(),
            "{family:?} 帧无任何图元(生产消费未接通)"
        );
        // 五形态均有文本或矩形(卡片/行文本), 防仅背景色块假绿。
        let has_content = output
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, Shape::Text(_) | Shape::Rect(_)));
        assert!(has_content, "{family:?} 帧缺少文本/矩形内容");
    }
}

/// 三帧: 先登记, 再按下并移动, 再移动; 返回是否发出过 StartDrag。
fn drag_commands(settings: &DesktopWidgetSettings) -> bool {
    let ctx = Context::default();
    let frames: [Vec<egui::Event>; 3] = [
        Vec::new(),
        vec![
            egui::Event::PointerMoved(egui::pos2(100.0, 100.0)),
            egui::Event::PointerButton {
                pos: egui::pos2(100.0, 100.0),
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
        ],
        vec![egui::Event::PointerMoved(egui::pos2(130.0, 130.0))],
    ];
    let mut found = false;
    for events in frames {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(300.0, 250.0),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            float_drag_area(ui, 1, settings);
        });
        found |= output.viewport_output.values().any(|v| {
            v.commands
                .iter()
                .any(|c| matches!(c, egui::ViewportCommand::StartDrag))
        });
        output.textures_delta.clear();
    }
    found
}

#[test]
fn drag_area_starts_window_drag_unless_locked() {
    let settings = DesktopWidgetSettings::default();
    assert!(drag_commands(&settings), "默认应可拖动");
    let locked = DesktopWidgetSettings {
        position_locked: true,
        ..DesktopWidgetSettings::default()
    };
    assert!(!drag_commands(&locked), "锁定位置后不应拖动");
    let through = DesktopWidgetSettings {
        click_through: true,
        ..DesktopWidgetSettings::default()
    };
    assert!(!drag_commands(&through), "点击穿透时不应拖动");
}

#[test]
fn initial_geometry_is_fixed_until_removed() {
    let mut rt = FloatWidgetRuntime::new();
    let id = rt.register(request("TodayWidgetReceiver"));
    let at = |x: f32| WindowGeometry {
        x: Some(x),
        y: Some(20.0),
        width: 300.0,
        height: 250.0,
    };
    assert_eq!(rt.initial_geometry(id, || at(10.0)).x, Some(10.0));
    assert_eq!(rt.initial_geometry(id, || at(99.0)).x, Some(10.0));
    rt.remove(id);
    assert_eq!(rt.initial_geometry(id, || at(99.0)).x, Some(99.0));
}

#[test]
fn position_is_saved_once_after_it_settles() {
    let mut rt = FloatWidgetRuntime::new();
    let p = |x: f32| egui::pos2(x, 10.0);
    assert_eq!(rt.track_position(1, p(10.0), 0.0), PositionState::Idle);
    assert_eq!(rt.track_position(1, p(50.0), 1.0), PositionState::Moving);
    assert_eq!(rt.track_position(1, p(50.0), 1.1), PositionState::Moving);
    assert_eq!(rt.track_position(1, p(50.0), 1.4), PositionState::Settled);
    assert_eq!(rt.track_position(1, p(50.0), 1.5), PositionState::Idle);
}

#[test]
fn scroll_policy_reaches_today_form() {
    let (mut today_data, two_day, week) = data();
    today_data.courses = (1..=10)
        .map(|i| Course {
            id: i64::from(i),
            day: 1,
            start_node: i,
            step: 1,
            start_week: 1,
            end_week: 20,
            course_name: format!("课程{i}"),
            ..Course::default()
        })
        .collect();
    let count_courses = |policy: WidgetScrollPolicy| -> usize {
        let ctx = Context::default();
        install_fonts(&ctx);
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(300.0, 160.0),
            )),
            ..Default::default()
        };
        let scheme = light_scheme();
        let mut output = ctx.run_ui(input, |ui| {
            paint_widget_form_with_policy(
                ui,
                &scheme,
                &sleepy_core::prefs::store::JsonFilePrefs::in_memory(),
                WidgetFamily::Today,
                &today_data,
                &two_day,
                &week,
                dt("2026-12-07"),
                Some(600),
                300.0,
                160.0,
                policy,
                |_| 0xFFE57373,
            );
        });
        output.textures_delta.clear();
        output
            .shapes
            .iter()
            .filter(|s| match &s.shape {
                Shape::Text(t) => t.galley.job.text.starts_with("课程"),
                _ => false,
            })
            .count()
    };
    assert_eq!(count_courses(WidgetScrollPolicy::Scroll), 10);
    assert!(count_courses(WidgetScrollPolicy::Fixed) < 10);
}
