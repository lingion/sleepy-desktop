//! G12-004: 冷启动直接恢复置顶，详情与真实网格共用同一份磁盘偏好。

use std::collections::HashMap;
use std::path::PathBuf;

use egui::{Context, RawInput, Rect};
use sleepy_app::render::conflict_paint::{ConflictHitKind, ConflictPaintConfig};
use sleepy_app::render::pages::{show_schedule_page_dated, ScheduleCardStyle, SchedulePageEnv};
use sleepy_app::screens::schedule::conflict::default_layer_id_order;
use sleepy_app::screens::schedule::ScheduleOverrideSession;
use sleepy_app::screens::today::detail::course_detail_with_saved;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::model::Course;
use sleepy_core::prefs::keys::KEY_CONFLICT_DEFAULT_TOP;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs, PrefsStore};
use sleepy_core::time_table::DEFAULT_TIME_JSON;

struct PrefsDir(PathBuf);

impl PrefsDir {
    fn new() -> Self {
        let dir =
            std::env::temp_dir().join(format!("sleepy-conflict-restart-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> PathBuf {
        self.0.join("prefs.json")
    }
}

impl Drop for PrefsDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn reopened_file_restores_detail_selection_and_grid_front_layer() {
    let dir = PrefsDir::new();
    let courses: Vec<Course> = (1..=3)
        .map(|id| Course {
            id,
            table_id: 1,
            group_id: format!("group-{id}"),
            course_name: format!("课程{id}"),
            day: 1,
            start_node: 1,
            step: 2,
            start_week: 1,
            end_week: 16,
            ..Course::default()
        })
        .collect();
    let baseline = default_layer_id_order(&courses);
    let selected = baseline[2];
    assert_ne!(baseline[0], selected, "必须选择非系统默认的图层");
    {
        let mut prefs = AppPrefs::new(JsonFilePrefs::open(dir.path()).unwrap());
        prefs.put_conflict_default_top("1:1:2", Some(selected));
        prefs.store().persist().unwrap();
    }
    let original = std::fs::read(dir.path()).unwrap();
    let mut reopened = AppPrefs::new(JsonFilePrefs::open(dir.path()).unwrap());
    assert_eq!(
        reopened.get_conflict_default_top().get("1:1:2"),
        Some(&selected),
        "构造后立即可用，不再依赖额外 prime 调用"
    );
    assert!(!reopened.store().has_pending_changes());
    reopened.store().persist_if_changed().unwrap();
    assert_eq!(std::fs::read(dir.path()).unwrap(), original);

    let saved: HashMap<String, i64> = reopened
        .get_conflict_default_top()
        .iter()
        .map(|(key, id)| (key.clone(), *id))
        .collect();
    let detail = course_detail_with_saved(
        &courses[0],
        None,
        &courses,
        Some(DEFAULT_TIME_JSON),
        true,
        Some(&saved),
    );
    let section = detail.default_top.expect("冲突课程应显示置顶选择区");
    assert_eq!(section.cluster_key, "1:1:2");
    let checked: Vec<i64> = section
        .rows
        .iter()
        .filter(|row| row.selected)
        .map(|row| row.rep_id)
        .collect();
    assert_eq!(checked, vec![selected]);

    let cfg = ConflictPaintConfig {
        style: reopened.get_conflict_style(),
        stack_inset: reopened.get_conflict_stack_inset(),
        rail_inset: reopened.get_conflict_rail_inset(),
        fold_size: reopened.get_conflict_fold_size(),
        session: ScheduleOverrideSession::default(),
        default_top: saved,
    };
    let ctx = Context::default();
    install_fonts(&ctx);
    for _ in 0..2 {
        let mut warm = ctx.run_ui(RawInput::default(), |_| {});
        warm.textures_delta.clear();
    }
    let mut snapshot = None;
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        },
        |ui| {
            snapshot = show_schedule_page_dated(
                ui,
                &light_scheme(),
                &courses,
                Some(DEFAULT_TIME_JSON),
                &[1],
                &SchedulePageEnv::default(),
                &ScheduleCardStyle::default(),
                &[],
                false,
                None,
                Some(&cfg),
                |_| 0xFFE57373,
            );
        },
    );
    output.textures_delta.clear();
    let front: Vec<i64> = snapshot
        .expect("课表应完成绘制")
        .conflict_hits
        .iter()
        .filter(|hit| hit.kind == ConflictHitKind::FrontCard)
        .map(|hit| hit.layer_rep_id)
        .collect();
    assert_eq!(front, vec![selected]);
}

#[test]
fn missing_file_stays_missing_after_read_only_startup() {
    let dir = PrefsDir::new();
    let prefs = AppPrefs::new(JsonFilePrefs::open(dir.path()).unwrap());
    assert!(prefs.get_conflict_default_top().is_empty());
    assert!(!prefs.store().has_pending_changes());
    prefs.store().persist_if_changed().unwrap();
    assert!(!dir.path().exists());
}

#[test]
fn damaged_file_or_top_map_falls_back_without_rewriting_original() {
    for top_map in [None, Some("not json"), Some("[1,2]"), Some("")] {
        let dir = PrefsDir::new();
        if let Some(text) = top_map {
            let mut store = JsonFilePrefs::open(dir.path()).unwrap();
            store.put_string(KEY_CONFLICT_DEFAULT_TOP, text);
            store.persist().unwrap();
        } else {
            std::fs::write(dir.path(), b"{broken document").unwrap();
        }
        let original = std::fs::read(dir.path()).unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::open(dir.path()).unwrap());
        assert!(prefs.get_conflict_default_top().is_empty());
        assert!(!prefs.store().has_pending_changes());
        prefs.store().persist_if_changed().unwrap();
        assert_eq!(std::fs::read(dir.path()).unwrap(), original);
    }
}

#[test]
fn wrong_type_top_map_falls_back_without_rewriting_original() {
    let dir = PrefsDir::new();
    {
        let mut store = JsonFilePrefs::open(dir.path()).unwrap();
        store.put_int(KEY_CONFLICT_DEFAULT_TOP, 42);
        store.persist().unwrap();
    }
    let original = std::fs::read(dir.path()).unwrap();
    let prefs = AppPrefs::new(JsonFilePrefs::open(dir.path()).unwrap());
    assert!(prefs.get_conflict_default_top().is_empty());
    assert!(!prefs.store().has_pending_changes());
    prefs.store().persist_if_changed().unwrap();
    assert_eq!(std::fs::read(dir.path()).unwrap(), original);
}
