use egui::{Context, RawInput, Rect};
use sleepy_app::host::float_runtime::paint_widget_form;
use sleepy_app::render::widgets_paint::show_today_widget;
use sleepy_app::widgets::appearance::TodayWidgetAppearance;
use sleepy_app::widgets::forms::{WidgetFamily, WidgetScrollPolicy};
use sleepy_app::widgets::geometry::week_grid_minimum_today_data;
use sleepy_app::widgets::models::{DayData, TwoDayData, WeekData, WeekDisplayStatus, WidgetData};
use sleepy_core::model::Course;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

#[test]
fn week_grid_small_paints_same_shapes_as_minimum_today_with_live_appearance() {
    let today = chrono::NaiveDate::from_ymd_opt(2026, 9, 7).unwrap();
    let target = today + chrono::Duration::days(2);
    let mut week = WeekData::new(
        vec![
            DayData::new(
                today,
                1,
                Vec::new(),
                sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ),
            DayData::new(
                target,
                3,
                vec![Course {
                    id: 3,
                    course_name: "Selected real day".to_owned(),
                    room: "Room 13".to_owned(),
                    start_node: 1,
                    step: 2,
                    ..Default::default()
                }],
                sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ),
        ],
        true,
    );
    week.week_display_status = WeekDisplayStatus::NearestBusyDay;
    week.nearest_busy_target_date = Some(target);
    week.appearance = Some(TodayWidgetAppearance {
        opacity: 42,
        background_color_hex: Some("#112233".to_owned()),
        ..Default::default()
    });
    let scheme = sleepy_app::theme::palette::light_scheme();
    let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    let render = |direct: bool| {
        let ctx = Context::default();
        sleepy_app::theme::fonts::install_fonts(&ctx);
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(160.0, 160.0),
                )),
                ..Default::default()
            },
            |ui| {
                if direct {
                    let mut minimum = week_grid_minimum_today_data(&week, today);
                    minimum.appearance = week.appearance.clone();
                    let painter = ui.painter().clone();
                    let measure = |text: &str| {
                        painter
                            .layout_no_wrap(
                                text.to_owned(),
                                egui::FontId::new(11.0, egui::FontFamily::Proportional),
                                egui::Color32::WHITE,
                            )
                            .size()
                            .x
                    };
                    let _ = show_today_widget(
                        ui,
                        &scheme,
                        prefs.store(),
                        &minimum,
                        WidgetFamily::TodaySmall,
                        160.0,
                        Some(600),
                        true,
                        false,
                        true,
                        WidgetScrollPolicy::Fixed,
                        true,
                        &measure,
                        &|_| 0xFF6750A4,
                    );
                } else {
                    // 与今日模型故意不同，确保分支从 WeekData 取数。
                    let decoy = WidgetData::new(today, Vec::new(), String::new(), false);
                    paint_widget_form(
                        ui,
                        &scheme,
                        prefs.store(),
                        WidgetFamily::WeekGridSmall,
                        &decoy,
                        &TwoDayData::new(Vec::new(), false),
                        &week,
                        today,
                        Some(600),
                        160.0,
                        160.0,
                        |_| 0xFF6750A4,
                    );
                }
            },
        );
        output.textures_delta.clear();
        output.shapes
    };
    assert_eq!(render(false), render(true));
}
