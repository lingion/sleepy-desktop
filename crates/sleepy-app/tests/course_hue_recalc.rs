//! 跟随主题的课程色相重算: 换主题/深浅时整体重排, 经典档零写入。
//! 基线 AppearanceScreen.kt:150 recalcAllCourses 与 :161-163 的触发处。

use sleepy_app::host::repo::{Repo, SqlCourseColorDao};
use sleepy_app::theme::course_color::{CourseColorDao, FakeDao, WriteGlue};
use sleepy_app::theme::mode::{resolve_anchor_from_prefs, OsTheme};
use sleepy_app::theme::palette::{KEY_DEFAULT, KEY_SPRING};
use sleepy_core::db::open_memory;
use sleepy_core::migration::database::{CourseDao, SqliteDaos};
use sleepy_core::model::{Course, CourseColor, TimeTable};
use sleepy_core::prefs::keys::{COURSE_COLOR_MODE_CLASSIC, COURSE_COLOR_MODE_FOLLOW_THEME};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

struct Light;

impl OsTheme for Light {
    fn is_dark(&self) -> bool {
        false
    }
}

fn repo() -> Repo<JsonFilePrefs, impl Fn() -> i64 + Clone> {
    Repo::new(
        open_memory().unwrap(),
        AppPrefs::new(JsonFilePrefs::in_memory()),
        || 1_760_000_000_000_i64,
    )
}

fn table() -> TimeTable {
    TimeTable {
        id: 1,
        name: "Table".into(),
        start_date: "2026-09-07".into(),
        max_week: 16,
        created_at: 0,
        ..TimeTable::default()
    }
}

fn course(id: i64, group: &str) -> Course {
    Course {
        id,
        table_id: 1,
        group_id: group.into(),
        course_name: "Course".into(),
        day: 1,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        color: "#FF6750A4".into(),
        ..Course::default()
    }
}

fn seed(r: &mut Repo<JsonFilePrefs, impl Fn() -> i64 + Clone>, courses: &[Course]) {
    r.insert_table(table()).unwrap();
    let mut daos = SqliteDaos::new(r.connection());
    for c in courses {
        CourseDao::insert_keep_id(&mut daos, c.clone());
    }
}

fn named_courses() -> [Course; 3] {
    [course(9, "b"), course(7, "a"), course(8, "")]
}

fn write_hue(r: &Repo<JsonFilePrefs, impl Fn() -> i64 + Clone>, group: &str, hue: f32) {
    SqlCourseColorDao::new(r.connection()).upsert(CourseColor {
        table_key: CourseColor::GLOBAL_TABLE_KEY.to_owned(),
        group_id: group.to_owned(),
        hue,
    });
}

fn hue_of(r: &Repo<JsonFilePrefs, impl Fn() -> i64 + Clone>, group: &str) -> Option<f32> {
    SqlCourseColorDao::new(r.connection()).get_hue(CourseColor::GLOBAL_TABLE_KEY, group)
}

#[test]
fn follow_theme_recalculates_every_named_group() {
    let mut r = repo();
    seed(&mut r, &named_courses());
    r.prefs_mut()
        .set_course_color_mode(COURSE_COLOR_MODE_FOLLOW_THEME);
    write_hue(&r, "a", 1.0);
    write_hue(&r, "b", 1.0);

    assert_eq!(r.recalc_all_course_hues(), 2);

    let a = hue_of(&r, "a").expect("a 组色相");
    let b = hue_of(&r, "b").expect("b 组色相");
    assert_ne!(a, 1.0);
    assert_ne!(b, 1.0);
    assert_ne!(a, b);
    assert_eq!(hue_of(&r, ""), None);

    let anchor = resolve_anchor_from_prefs(r.prefs(), &Light);
    let mut fake = FakeDao::new();
    let plan = WriteGlue::recalc_with_anchor(anchor, &mut fake, &["a".to_owned(), "b".to_owned()]);
    let expected = plan
        .iter()
        .find(|(group, _)| group == "a")
        .map(|(_, hue)| *hue)
        .expect("FakeDao 计划含 a 组");
    assert_eq!(a, expected);
}

#[test]
fn classic_mode_writes_nothing() {
    let mut r = repo();
    seed(&mut r, &named_courses());
    r.prefs_mut()
        .set_course_color_mode(COURSE_COLOR_MODE_CLASSIC);
    write_hue(&r, "a", 1.0);
    write_hue(&r, "b", 1.0);

    assert_eq!(r.recalc_all_course_hues(), 0);

    assert_eq!(hue_of(&r, "a"), Some(1.0));
    assert_eq!(hue_of(&r, "b"), Some(1.0));
}

#[test]
fn theme_change_moves_the_anchor() {
    let mut r = repo();
    seed(&mut r, &named_courses());
    r.prefs_mut()
        .set_course_color_mode(COURSE_COLOR_MODE_FOLLOW_THEME);
    r.prefs_mut().set_theme_key(KEY_DEFAULT);
    r.recalc_all_course_hues();
    let before = hue_of(&r, "a").expect("默认主题下的 a 组色相");

    r.prefs_mut().set_theme_key(KEY_SPRING);
    r.recalc_all_course_hues();
    let after = hue_of(&r, "a").expect("换成绿色预设后的 a 组色相");

    assert_ne!(before, after);
}
