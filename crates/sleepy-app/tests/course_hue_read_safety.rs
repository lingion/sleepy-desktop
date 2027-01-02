//! G12-041: 色相数据不可读时，真实课表与浮窗仍绘制课程，原数据保持不变。

use std::collections::HashMap;

use egui::{Context, RawInput, Rect, Shape};
use sleepy_app::host::float_runtime::paint_widget_form;
use sleepy_app::host::repo::SqlCourseColorDao;
use sleepy_app::render::pages::{show_schedule_page_dated, ScheduleCardStyle, SchedulePageEnv};
use sleepy_app::theme::course_color::{
    hsl_to_color_int, pick_course_color_int, pick_course_color_int_with_group_rows, stable_hue,
    CourseColorCache, CourseColorDao, CourseHueStore, FakeDao, WriteGlue, L_LIGHT, S_LIGHT,
};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_app::widgets::forms::WidgetFamily;
use sleepy_app::widgets::models::{DayData, TwoDayData, WeekData, WidgetData};
use sleepy_core::db::open_memory;
use sleepy_core::model::{Course, CourseColor};
use sleepy_core::prefs::keys::{COURSE_COLOR_MODE_CLASSIC, COURSE_COLOR_MODE_FOLLOW_THEME};
use sleepy_core::prefs::store::JsonFilePrefs;
use sleepy_core::time_table::DEFAULT_TIME_JSON;

const GLOBAL: &str = CourseColor::GLOBAL_TABLE_KEY;

fn course() -> Course {
    Course {
        id: 1,
        table_id: 1,
        group_id: "math".into(),
        course_name: "高等数学".into(),
        color: String::new(),
        day: 1,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        ..Course::default()
    }
}

fn paints_text(shapes: &[egui::epaint::ClippedShape], expected: &str) -> bool {
    fn contains(shape: &Shape, expected: &str) -> bool {
        match shape {
            Shape::Text(text) => text.galley.job.text.contains(expected),
            Shape::Vec(shapes) => shapes.iter().any(|shape| contains(shape, expected)),
            _ => false,
        }
    }
    shapes.iter().any(|shape| contains(&shape.shape, expected))
}

fn assert_schedule_and_float_render(hues: &HashMap<String, f32>) {
    let course = course();
    let color = pick_course_color_int(
        &course,
        false,
        0xFFCCCCCC,
        false,
        hues.get(&course.group_id).copied(),
        &mut CourseColorCache::new(),
    );
    let fallback = hsl_to_color_int(stable_hue(&course.group_id), S_LIGHT, L_LIGHT);
    assert_eq!(color, fallback, "读取失败后必须使用原有默认取色路径");
    let ctx = Context::default();
    install_fonts(&ctx);
    for _ in 0..2 {
        let mut warm = ctx.run_ui(RawInput::default(), |_| {});
        warm.textures_delta.clear();
    }
    let input = || RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(900.0, 1400.0),
        )),
        ..Default::default()
    };
    let mut snapshot = None;
    let mut schedule = ctx.run_ui(input(), |ui| {
        snapshot = show_schedule_page_dated(
            ui,
            &light_scheme(),
            std::slice::from_ref(&course),
            Some(DEFAULT_TIME_JSON),
            &[1],
            &SchedulePageEnv::default(),
            &ScheduleCardStyle::default(),
            &[],
            false,
            None,
            None,
            |_| color,
        );
    });
    schedule.textures_delta.clear();
    let snapshot = snapshot.expect("色相读取失败不能阻止课表绘制");
    assert_eq!(snapshot.cards.len(), 1);
    assert_eq!(snapshot.cards[0].0.id, course.id);
    assert!(paints_text(&schedule.shapes, &course.course_name));

    let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
    let today_data = WidgetData::new(
        today,
        vec![course.clone()],
        DEFAULT_TIME_JSON.to_string(),
        true,
    );
    let day = DayData::new(
        today,
        1,
        vec![course.clone()],
        DEFAULT_TIME_JSON.to_string(),
    );
    let two_day = TwoDayData::new(vec![day.clone()], true);
    let week = WeekData::new(vec![day], true);
    let float_color = pick_course_color_int_with_group_rows(
        &course,
        std::slice::from_ref(&course),
        false,
        0xFFCCCCCC,
        false,
        hues.get(&course.group_id).copied(),
        &mut CourseColorCache::new(),
    );
    assert_eq!(float_color, fallback);
    let mut floating = ctx.run_ui(input(), |ui| {
        paint_widget_form(
            ui,
            &light_scheme(),
            &JsonFilePrefs::in_memory(),
            WidgetFamily::Today,
            &today_data,
            &two_day,
            &week,
            today,
            Some(420),
            900.0,
            1400.0,
            |_| float_color,
        );
    });
    floating.textures_delta.clear();
    assert!(
        paints_text(&floating.shapes, &course.course_name),
        "浮窗必须画出课程文字，不能仅剩背景"
    );
}

#[test]
fn missing_hue_table_falls_back_for_schedule_and_float() {
    // 注入只有色相表不可用的连接，课程输入保持完整。
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    let mut dao = SqlCourseColorDao::new(&conn);
    let hues: HashMap<String, f32> = dao.get_hue_map(GLOBAL).into_iter().collect();
    assert!(hues.is_empty());
    assert_eq!(dao.get_hue(GLOBAL, "math"), None);
    assert_schedule_and_float_render(&hues);
}

#[test]
fn one_corrupt_row_discards_snapshot_and_preserves_all_database_rows() {
    let conn = open_memory().unwrap();
    conn.execute(
        "INSERT INTO course_colors (tableKey, groupId, hue) VALUES (?1, 'a-valid', 120.0), (?1, 'math', 'broken')",
        [GLOBAL],
    )
    .unwrap();
    let original = || {
        conn.prepare("SELECT groupId, quote(hue) FROM course_colors ORDER BY groupId")
            .unwrap()
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap()
    };
    let before = original();
    let mut dao = SqlCourseColorDao::new(&conn);
    let hues: HashMap<String, f32> = dao.get_hue_map(GLOBAL).into_iter().collect();
    assert!(hues.is_empty(), "不能把部分解码结果交给渲染器");
    assert_eq!(dao.get_hue(GLOBAL, "math"), None);
    assert_eq!(dao.get_hue(GLOBAL, "a-valid"), Some(120.0));
    assert_schedule_and_float_render(&hues);
    assert_eq!(original(), before);

    let plan = WriteGlue::persist_new_group_hues(
        COURSE_COLOR_MODE_FOLLOW_THEME,
        Some(210.0),
        &mut dao,
        &[course()],
    );
    assert!(plan.is_empty(), "读取失败不能把原有课程当作缺色重新写入");
    assert_eq!(original(), before);
}

struct ReadFailure;

impl CourseColorDao for ReadFailure {
    fn upsert_all(&mut self, _rows: &[CourseColor]) {
        panic!("读取回落不能写数据库");
    }

    fn upsert(&mut self, _row: CourseColor) {
        panic!("读取回落不能写数据库");
    }

    fn get_hue_map(&mut self, _table_key: &str) -> Vec<(String, f32)> {
        panic!("必须使用可报告读取失败的入口");
    }

    fn try_get_hue_map(&mut self, _table_key: &str) -> Result<Vec<(String, f32)>, String> {
        Err("injected hue read failure".into())
    }

    fn get_hue(&mut self, _table_key: &str, _group_id: &str) -> Option<f32> {
        None
    }

    fn clear(&mut self, _table_key: &str) {
        panic!("读取回落不能清空数据库");
    }
}

#[test]
fn injected_read_failure_clears_stale_hues_without_blocking_rendering_or_writing() {
    let mut good = FakeDao::new();
    good.upsert(CourseColor {
        table_key: GLOBAL.to_string(),
        group_id: "math".into(),
        hue: 120.0,
    });
    let mut store = CourseHueStore::new();
    store.refresh(COURSE_COLOR_MODE_FOLLOW_THEME, &mut good);
    assert_eq!(store.hue_for("math"), Some(120.0));
    let mut failed = ReadFailure;
    store.refresh(COURSE_COLOR_MODE_FOLLOW_THEME, &mut failed);
    assert_eq!(store.hue_for("math"), None);
    let hues = store
        .hue_for("math")
        .map(|hue| ("math".to_string(), hue))
        .into_iter()
        .collect();
    assert_schedule_and_float_render(&hues);
    assert!(WriteGlue::persist_new_group_hues(
        COURSE_COLOR_MODE_FOLLOW_THEME,
        Some(210.0),
        &mut failed,
        &[course()],
    )
    .is_empty());
    // CLASSIC 仍应完全跳过数据库读取。
    store.refresh(COURSE_COLOR_MODE_CLASSIC, &mut failed);
    assert_eq!(store.hue_for("math"), None);
}
