//! host-runtime 义务 4: 实例数据管线 — WidgetTableResolver/WidgetWeekDataLoader/
//! TodayWidgetReceiver.loadDataSync/toggleNearestBusyDay 宿主装配 +
//! WidePreview :95/:110 位图产出有无分支 + :157 周期边界调度 desktop_new 契约。
//! 基线(b356e2349): WidgetTableResolver.kt(选中表→默认有课表→课最多表,
//! createdAt DESC 序), WidgetWeekDataLoader.kt(resolve 单点), TodayWidget.kt
//! :149-171(toggle)/:524-592(loadDataSync/loadDataForDate),
//! WeekGridWidePreviewLoader.kt:76-111(帧产出), WidgetBoundaryScheduler.kt
//! :40-105(BOUNDARY_FAMILIES + Vertical 专属周期边界)。
//! WidgetAppearancePreviewTest 案例 6-9 逐例落位(导航拨动往返/全局与今日
//! 双闸/午夜过期回自动/自动最近日切显式今天不回弹)。

use std::collections::{BTreeMap, HashMap};

use chrono::{NaiveDate, NaiveDateTime};
use sleepy_app::theme::course_color::{CourseColorDao, FakeDao};
use sleepy_app::widgets::forms::WidgetFamily;
use sleepy_app::widgets::geometry::WeekGridWideMode;
use sleepy_app::widgets::instance_data::{
    boundary_families, load_data_for_date, load_data_sync, period_boundary_armed,
    resolve_bound_table, resolve_current_table, resolve_week_source, toggle_nearest_busy_day,
    wide_courses_for_date, wide_data_for_source, InstanceDataEnv,
};
use sleepy_app::widgets::models::WeekDisplayStatus;
use sleepy_app::widgets::preview::WidePreviewStatus;
use sleepy_app::widgets::today_nav::{NavStore, PrefValue};
use sleepy_core::model::{Course, PeriodTable, TimeTable};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn dt(s: &str, h: u32, m: u32) -> NaiveDateTime {
    d(s).and_hms_opt(h, m, 0).unwrap()
}

fn table(id: i64, name: &str, is_default: bool, created_at: i64) -> TimeTable {
    TimeTable {
        id,
        name: name.to_string(),
        start_date: "2026-12-07".to_string(),
        max_week: 16,
        is_default,
        created_at,
        ..TimeTable::default()
    }
}

fn course(id: i64, table_id: i64, name: &str, day: i32) -> Course {
    Course {
        id,
        table_id,
        group_id: "real".to_string(),
        course_name: name.to_string(),
        room: "Real room".to_string(),
        day,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        color: "#FF6750A4".to_string(),
        ..Course::default()
    }
}

/// 测试环境: 2026-12-10(周四) 07:00, 双闸全开(对位基线 @Before)。
fn env() -> InstanceDataEnv {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    prefs.set_nearest_busy_day(true);
    prefs.set_nearest_busy_day_widget_today(true);
    InstanceDataEnv {
        prefs,
        nav: NavStore::default(),
        bindings: HashMap::new(),
        appearances: BTreeMap::new(),
        hue: Default::default(),
        hue_dao: Box::new(FakeDao::default()),
        tables: vec![table(1, "Preview", true, 100)],
        courses: vec![course(1, 1, "Real course", 6)],
        period_tables: Vec::new(),
        holiday_entries: Vec::new(),
        now: dt("2026-12-10", 7, 0),
        os_dark: false,
    }
}

// ==================== WidgetTableResolver ====================

#[test]
fn current_table_prefers_selected_then_default_with_courses_then_most_courses() {
    let mut e = env();
    // 选中表命中优先(即使无课)。
    e.prefs.set_current_table_id(2);
    e.tables.push(table(2, "Selected", false, 200));
    assert_eq!(resolve_current_table(&e).map(|t| t.id), Some(2));
    // 无选中 → 默认且有课。
    e.prefs.clear_current_table_id();
    assert_eq!(resolve_current_table(&e).map(|t| t.id), Some(1));
    // 默认表无课 → 课最多的表。
    e.courses.clear();
    e.courses.push(course(2, 2, "B1", 1));
    e.courses.push(course(3, 2, "B2", 2));
    e.tables.push(table(3, "C", false, 300));
    e.courses.push(course(4, 3, "C1", 1));
    assert_eq!(resolve_current_table(&e).map(|t| t.id), Some(2));
    // 全部无课 → None。
    e.courses.clear();
    assert_eq!(resolve_current_table(&e), None);
}

#[test]
fn current_table_default_hit_takes_first_in_created_at_desc_order() {
    let mut e = env();
    // createdAt DESC(基线 TimeTableDao.getAll ORDER BY createdAt DESC):
    // 供给方按 DESC 序给快照, 更新的默认表在前, defaultHit 取第一个命中。
    e.tables = vec![
        table(2, "NewDefault", true, 200),
        table(1, "OldDefault", true, 100),
    ];
    e.courses = vec![course(1, 1, "A", 1), course(2, 2, "B", 1)];
    assert_eq!(resolve_current_table(&e).map(|t| t.id), Some(2));
}

#[test]
fn bound_table_wins_over_default_and_deleted_binding_falls_back_lazily() {
    let mut e = env();
    e.tables.push(table(2, "Bound", false, 200));
    sleepy_app::widgets::cores::binding::write(&mut e.bindings, 81, 2);
    let source = resolve_week_source(&mut e, 81, true).expect("绑定表命中");
    assert_eq!(source.table.id, 2);
    // 绑定表已删 → 回退 current, 绑定条目不被改写(懒失效)。
    e.tables.retain(|t| t.id != 2);
    assert_eq!(resolve_bound_table(&e, 81), None);
    let source = resolve_week_source(&mut e, 81, true).expect("回退默认表");
    assert_eq!(source.table.id, 1);
    assert_eq!(
        e.bindings.get("app_widget_81"),
        Some(&2),
        "懒失效禁改写绑定"
    );
}

#[test]
fn bound_and_current_tables_hydrate_period_table_and_dangling_reference_falls_back() {
    let mut e = env();
    e.period_tables.push(PeriodTable {
        id: 9,
        name: "作息".to_string(),
        nodes_per_day: 8,
        time_json: "{\"periods\":[]}".to_string(),
        ..PeriodTable::default()
    });
    e.tables[0].period_table_id = Some(9);
    let t = resolve_current_table(&e).expect("表存在");
    assert_eq!(t.nodes_per_day, 8, "出口水合覆盖 nodesPerDay");
    // 悬空引用静默回退兼容列。
    e.tables[0].period_table_id = Some(404);
    let t = resolve_current_table(&e).expect("表存在");
    assert_eq!(t.nodes_per_day, TimeTable::default().nodes_per_day);
}

// ==================== loadDataForDate / loadDataSync ====================

#[test]
fn load_data_for_date_auto_nearest_jumps_to_busy_day_and_marks_fields() {
    let mut e = env();
    let data = load_data_for_date(&mut e, 81, d("2026-12-10"), d("2026-12-10"), true);
    assert_eq!(
        data.date,
        d("2026-12-12"),
        "今天空课 → 自动跳最近有课日(周六)"
    );
    assert!(data.has_table);
    assert_eq!(data.courses.len(), 1);
    assert_eq!(data.week_display_status, WeekDisplayStatus::NearestBusyDay);
    assert_eq!(data.nearest_busy_target_date, Some(d("2026-12-12")));
    assert!(!data.is_today);
    assert!(
        data.appearance.is_some(),
        "appearance 恒经 store read(缺省值)"
    );
}

#[test]
fn load_data_for_date_no_source_yields_honest_empty_with_default_time_json() {
    let mut e = env();
    e.tables.clear();
    e.courses.clear();
    let data = load_data_for_date(&mut e, 81, d("2026-12-10"), d("2026-12-10"), true);
    assert!(!data.has_table);
    assert!(data.courses.is_empty());
    assert_eq!(data.time_json, sleepy_core::time_table::DEFAULT_TIME_JSON);
    assert!(data.is_today);
    assert_eq!(data.nearest_busy_target_date, None);
}

#[test]
fn load_data_for_date_manual_target_keeps_date_but_nearest_hint_stays() {
    let mut e = env();
    // 手动导航(auto=false): 目标日不被自动跳转改写, nearest 提示仍给出。
    let data = load_data_for_date(&mut e, 81, d("2026-12-10"), d("2026-12-10"), false);
    assert_eq!(data.date, d("2026-12-10"));
    assert!(data.courses.is_empty(), "周四无课");
    assert_eq!(data.week_display_status, WeekDisplayStatus::Normal);
    assert_eq!(data.nearest_busy_target_date, Some(d("2026-12-12")));
}

// ==================== AppearancePreviewTest 案例 6-9 ====================

#[test]
fn case6_refresh_round_trip_persists_explicit_nearest_then_clears_back_to_today() {
    let mut e = env();
    let today = d("2026-12-10");
    e.nav.select(81, today, today);
    assert!(e.nav.has_navigation(81, today));
    assert_eq!(e.nav.target(81, today), today);
    assert_eq!(load_data_sync(&mut e, 81).date, today);

    toggle_nearest_busy_day(&mut e, 81);
    assert!(e.nav.has_navigation(81, today));
    assert_eq!(e.nav.target(81, today), d("2026-12-12"));
    assert_eq!(load_data_sync(&mut e, 81).date, d("2026-12-12"));

    toggle_nearest_busy_day(&mut e, 81);
    assert!(e.nav.has_navigation(81, today));
    assert_eq!(e.nav.target(81, today), today);
    assert_eq!(load_data_sync(&mut e, 81).date, today);

    toggle_nearest_busy_day(&mut e, 81);
    assert!(e.nav.has_navigation(81, today));
    assert_eq!(load_data_sync(&mut e, 81).date, d("2026-12-12"));
}

#[test]
fn case7_nearest_day_toggle_respects_global_and_today_switches() {
    let mut e = env();
    let today = d("2026-12-10");
    e.prefs.set_nearest_busy_day(false);
    assert_eq!(load_data_sync(&mut e, 81).nearest_busy_target_date, None);
    toggle_nearest_busy_day(&mut e, 81);
    assert!(
        !e.nav.has_navigation(81, today),
        "全局闸关 → toggle 走 remove 不建导航"
    );

    e.prefs.set_nearest_busy_day(true);
    e.prefs.set_nearest_busy_day_widget_today(false);
    assert_eq!(load_data_sync(&mut e, 81).nearest_busy_target_date, None);
    toggle_nearest_busy_day(&mut e, 81);
    assert!(!e.nav.has_navigation(81, today));
}

#[test]
fn case8_explicit_today_expires_at_midnight_and_restores_automatic_nearest_day() {
    let mut e = env();
    let today = d("2026-12-10");
    e.nav.select(81, today, today);
    assert_eq!(load_data_sync(&mut e, 81).date, today);

    // 时钟拨到次日零点: 锚点过期, 自动最近有课日回归(次日周五仍空课)。
    e.now = dt("2026-12-11", 0, 0);
    assert!(!e.nav.has_navigation(81, d("2026-12-11")));
    assert_eq!(load_data_sync(&mut e, 81).date, d("2026-12-12"));
}

#[test]
fn case9_automatic_nearest_day_returns_to_explicit_today_without_bouncing_back() {
    let mut e = env();
    let today = d("2026-12-10");
    assert_eq!(load_data_sync(&mut e, 81).date, d("2026-12-12"));
    toggle_nearest_busy_day(&mut e, 81);
    assert!(e.nav.has_navigation(81, today));
    assert_eq!(load_data_sync(&mut e, 81).date, today, "显式今天不回弹");
}

#[test]
fn appearance_store_values_flow_into_loaded_data() {
    let mut e = env();
    e.appearances.insert("81".to_string(), PrefValue::Int(40));
    e.appearances.insert(
        "bg_color_81".to_string(),
        PrefValue::String("#262a30".to_string()),
    );
    let data = load_data_sync(&mut e, 81);
    let appearance = data.appearance.expect("appearance 恒在");
    assert_eq!(appearance.opacity, 40);
    assert_eq!(appearance.background_color_hex.as_deref(), Some("#262A30"));
}

// ==================== WidePreview :95/:110 产出分支 ====================

#[test]
fn case95_following_default_is_resolved_again_and_empty_never_injects_sample_courses() {
    let mut e = env();
    // 跟随默认(哨兵 0 绑定): 每次刷新重解 displayBinding → 默认表。
    sleepy_app::widgets::cores::binding::write(&mut e.bindings, 51, 0);
    e.tables.push(table(2, "Default B", false, 200));
    e.courses.push(course(2, 2, "B course", 4));
    let source = resolve_week_source(&mut e, 51, true).expect("默认表");
    let frame = wide_data_for_source(&mut e, Some(&source), WeekGridWideMode::Vertical);
    let names: Vec<&str> = frame
        .days
        .iter()
        .flat_map(|d| d.courses.iter())
        .map(|c| c.course_name.as_str())
        .collect();
    assert_eq!(names, vec!["Real course"], "默认表 A 的课");
    // setDefault(B): 再解 → B。
    e.tables[0].is_default = false;
    e.tables[1].is_default = true;
    let source = resolve_week_source(&mut e, 51, true).expect("新默认表");
    let frame = wide_data_for_source(&mut e, Some(&source), WeekGridWideMode::Vertical);
    let names: Vec<&str> = frame
        .days
        .iter()
        .flat_map(|d| d.courses.iter())
        .map(|c| c.course_name.as_str())
        .collect();
    assert_eq!(names, vec!["B course"]);
    // 显式绑定空表 → 诚实空图: 1 帧, hasTable=true, 全天空课, 绝不注样本。
    e.tables.push(table(3, "Empty", false, 300));
    sleepy_app::widgets::cores::binding::write(&mut e.bindings, 51, 3);
    let source = resolve_week_source(&mut e, 51, true).expect("空表也是源");
    let frame = wide_data_for_source(&mut e, Some(&source), WeekGridWideMode::Vertical);
    assert!(frame.has_table);
    assert!(
        frame.days.iter().all(|d| d.courses.is_empty()),
        "空态永不注样本课"
    );
    assert_eq!(frame.days.len(), 7, "VERTICAL 一帧七天");
}

#[test]
fn case110_missing_table_has_one_honest_empty_frame_but_unknown_receiver_has_none() {
    let mut e = env();
    e.tables.clear();
    e.courses.clear();
    let source = resolve_week_source(&mut e, 51, true);
    assert!(source.is_none());
    let frame = wide_data_for_source(&mut e, None, WeekGridWideMode::Vertical);
    assert!(!frame.has_table);
    assert!(frame.days.is_empty(), "NO_TABLE 一帧诚实空图: days 空");
    // 帧产出有无契约: NO_TABLE/EMPTY/READY 各 1 帧, UNAVAILABLE 0 帧。
    assert!(sleepy_app::widgets::preview::status_has_frames(
        WidePreviewStatus::NoTable
    ));
    assert!(sleepy_app::widgets::preview::status_has_frames(
        WidePreviewStatus::Empty
    ));
    assert!(sleepy_app::widgets::preview::status_has_frames(
        WidePreviewStatus::Ready
    ));
    assert!(!sleepy_app::widgets::preview::status_has_frames(
        WidePreviewStatus::Unavailable
    ));
}

#[test]
fn wide_courses_before_start_previews_week_one_and_after_end_stays_honest() {
    let mut e = env();
    // 学期前(2026-09-20): 宽预览注第一周同 dow 课(previewBeforeStart=true)。
    let source = resolve_week_source(&mut e, 51, true).expect("表在");
    let before = d("2026-09-26"); // 周六, 第一周同 dow 有课
    let courses = wide_courses_for_date(&source, before);
    assert_eq!(courses.len(), 1, "学期前预览第一周课");
    // 学期后(2027-09): 不注课。
    let after = d("2027-09-25");
    assert!(
        wide_courses_for_date(&source, after).is_empty(),
        "学期后诚实空"
    );
}

// ==================== :157 周期边界调度 desktop_new ====================

#[test]
fn desktop_new_boundary_families_match_baseline_and_period_boundary_only_vertical() {
    // BOUNDARY_FAMILIES 五族(WidgetBoundaryScheduler.kt:41-47)。
    assert_eq!(
        boundary_families(),
        vec![
            WidgetFamily::Today,
            WidgetFamily::TodaySmall,
            WidgetFamily::TwoDay,
            WidgetFamily::TwoDaySmall,
            WidgetFamily::WeekGridSmall,
        ]
    );
    // desktop_new: 周期边界闹钟仅竖直形态挂; 横向/其余族恒不挂。
    assert!(period_boundary_armed(WidgetFamily::WeekGridVertical));
    assert!(!period_boundary_armed(WidgetFamily::WeekGridHorizontal));
    for family in boundary_families() {
        assert!(!period_boundary_armed(family), "行边界族不挂周期边界");
    }
    assert!(!period_boundary_armed(WidgetFamily::WeekGrid));
}

// ===== P1-3(修复轮1): 小窗实例数据装配五项 — env-free 单点锁 =====

mod p13_float_assembly {
    use chrono::{NaiveDate, NaiveDateTime};
    use sleepy_app::widgets::forms::WidgetFamily;
    use sleepy_app::widgets::instance_data::{
        assemble_widget_forms, nearest_busy_enabled_for_family, WidgetWeekSource,
    };
    use sleepy_app::widgets::models::WeekDisplayStatus;
    use sleepy_app::widgets::week_display::{resolve as resolve_display, WeekDisplayContext};
    use sleepy_core::model::{Course, TimeTable};
    use sleepy_core::prefs::holiday::HolidayTransferEntry;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn course(id: i64, day: i32, start_week: i32, end_week: i32) -> Course {
        Course {
            id,
            table_id: 1,
            group_id: format!("g{id}"),
            course_name: format!("课{id}"),
            day,
            start_node: 1,
            step: 2,
            start_week,
            end_week,
            ..Course::default()
        }
    }

    fn table() -> TimeTable {
        // 2026-12-07 = 周一; now 2026-12-15(周二) = 第 2 周第 2 天。
        TimeTable {
            id: 1,
            name: "T".into(),
            start_date: "2026-12-07".into(),
            max_week: 16,
            ..TimeTable::default()
        }
    }

    fn source(courses: Vec<Course>, display: WeekDisplayContext) -> WidgetWeekSource {
        WidgetWeekSource {
            table: table(),
            courses,
            display,
            transfers: Vec::new(),
            period_table: None,
        }
    }

    fn display(now: NaiveDateTime, courses: &[Course]) -> WeekDisplayContext {
        resolve_display(
            "2026-12-07",
            16,
            now,
            courses,
            sleepy_core::time_table::DEFAULT_TIME_JSON,
            false,
            &[],
            sleepy_app::widgets::week_display::NearestBusyDayTrigger::AfterClasses,
        )
    }

    #[test]
    fn week_family_uses_target_week_not_week_one() {
        // 基线 WeekListWidget.loadDataSync(:186-192): week = display.targetWeek,
        // 逐日 dateFor + coursesOn(preview=true)。当前第 2 周, 第 1 周独占课
        // 不得出现, 第 2 周课必须出现。
        let now = d("2026-12-15").and_hms_opt(7, 0, 0).unwrap();
        let courses = vec![course(1, 2, 1, 1), course(2, 2, 2, 2)];
        let disp = display(now, &courses);
        assert_eq!(disp.target_week, 2, "第 2 周");
        let src = source(courses, disp);
        let forms = assemble_widget_forms(&src, now);
        let day2 = forms.week.days.iter().find(|x| x.day_of_week == 2).unwrap();
        assert_eq!(
            day2.courses.iter().map(|c| c.id).collect::<Vec<_>>(),
            vec![2],
            "targetWeek 投影: 只第 2 周课"
        );
        assert_eq!(day2.date, d("2026-12-15"), "dateFor 真实日期");
    }

    #[test]
    fn transfer_day_projects_courses() {
        // 基线 coursesOn 走 HolidayTransferOps.coursesForDate: 调休目标日投影
        // source 日的课。周二(12-15)放假 → 周一课投影到该日? 用 target/source
        // 对: source=12-16(周三) target=12-15(周二): 周三课出现在周二。
        let now = d("2026-12-15").and_hms_opt(7, 0, 0).unwrap();
        let courses = vec![course(9, 3, 1, 16)];
        let mut disp = display(now, &courses);
        let transfer = HolidayTransferEntry {
            source_date: d("2026-12-16"),
            target_date: d("2026-12-15"),
            segment_id: "seg".into(),
        };
        disp = resolve_display(
            "2026-12-07",
            16,
            now,
            &courses,
            sleepy_core::time_table::DEFAULT_TIME_JSON,
            false,
            &[transfer.clone()],
            sleepy_app::widgets::week_display::NearestBusyDayTrigger::AfterClasses,
        );
        let mut src = source(courses, disp);
        src.transfers = vec![transfer];
        let forms = assemble_widget_forms(&src, now);
        let day2 = forms.week.days.iter().find(|x| x.day_of_week == 2).unwrap();
        assert!(
            day2.courses.iter().any(|c| c.id == 9),
            "调休日投影 source 日课"
        );
        let day3 = forms.week.days.iter().find(|x| x.day_of_week == 3).unwrap();
        assert!(day3.courses.is_empty(), "被调走的 source 日无课");
    }

    #[test]
    fn day_time_json_hydrated_from_period_table() {
        // 基线 tableFor(date) = table.hydratedWith(periodTable, date)(:31):
        // 绑定作息表后当日 timeJson 来自作息表, 不是表原始列。
        let now = d("2026-12-15").and_hms_opt(7, 0, 0).unwrap();
        let courses = vec![course(1, 2, 1, 16)];
        let disp = display(now, &courses);
        let mut src = source(courses, disp);
        let period_json = sleepy_core::time_table::DEFAULT_TIME_JSON.replace("08:00", "09:30");
        src.period_table = Some(sleepy_core::model::PeriodTable {
            id: 7,
            name: "P".into(),
            time_json: period_json.clone(),
            ..sleepy_core::model::PeriodTable::default()
        });
        src.table.period_table_id = Some(7);
        let forms = assemble_widget_forms(&src, now);
        let day2 = forms.week.days.iter().find(|x| x.day_of_week == 2).unwrap();
        assert!(
            day2.time_json.contains("09:30"),
            "当日作息水合: {}",
            day2.time_json
        );
    }

    #[test]
    fn nearest_busy_day_resolves_today_and_anchor() {
        // 基线 resolvedToday(:60-66): NEAREST_BUSY_DAY 档 = display.targetDate。
        // 今天(周二)无课, 周三有课 → 开关开时跳到周三。
        let now = d("2026-12-15").and_hms_opt(23, 0, 0).unwrap();
        let courses = vec![course(3, 3, 1, 16)];
        let disp = resolve_display(
            "2026-12-07",
            16,
            now,
            &courses,
            sleepy_core::time_table::DEFAULT_TIME_JSON,
            true,
            &[],
            sleepy_app::widgets::week_display::NearestBusyDayTrigger::AfterClasses,
        );
        assert_eq!(disp.status, WeekDisplayStatus::NearestBusyDay);
        let src = source(courses, disp);
        assert_eq!(
            src.resolved_today(now.date()),
            d("2026-12-16"),
            "resolvedToday = targetDate"
        );
        let forms = assemble_widget_forms(&src, now);
        assert_eq!(forms.today.date, d("2026-12-16"), "今日卡锚 targetDate");
        assert!(!forms.today.is_today, "跳到的不是真实今天");
    }

    #[test]
    fn family_gates_match_baseline_per_widget_switches() {
        use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
        let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        // 基线默认: 全局闸 false, 四个 widget 分闸 true(AppPrefs.kt:131 等)。
        // 全局闸关 → 各族恒 false(分闸再开也不生效)。
        assert!(!nearest_busy_enabled_for_family(
            &prefs,
            WidgetFamily::Today
        ));
        assert!(!nearest_busy_enabled_for_family(
            &prefs,
            WidgetFamily::TwoDay
        ));
        assert!(!nearest_busy_enabled_for_family(
            &prefs,
            WidgetFamily::WeekList
        ));
        assert!(!nearest_busy_enabled_for_family(
            &prefs,
            WidgetFamily::WeekGrid
        ));
        prefs.set_nearest_busy_day(true);
        // 分闸全关: 各族 false。
        prefs.set_nearest_busy_day_widget_today(false);
        prefs.set_nearest_busy_day_widget_two_day(false);
        prefs.set_nearest_busy_day_widget_week_list(false);
        prefs.set_nearest_busy_day_widget_week_grid(false);
        assert!(!nearest_busy_enabled_for_family(
            &prefs,
            WidgetFamily::Today
        ));
        assert!(!nearest_busy_enabled_for_family(
            &prefs,
            WidgetFamily::TwoDay
        ));
        assert!(!nearest_busy_enabled_for_family(
            &prefs,
            WidgetFamily::WeekList
        ));
        assert!(!nearest_busy_enabled_for_family(
            &prefs,
            WidgetFamily::WeekGrid
        ));
        // 只开今日: 仅 Today 族 true(WeekView 与 WeekList 同闸, TwoDaySmall 与 TwoDay 同闸)。
        prefs.set_nearest_busy_day_widget_today(true);
        assert!(nearest_busy_enabled_for_family(
            &prefs,
            WidgetFamily::TodaySmall
        ));
        assert!(!nearest_busy_enabled_for_family(
            &prefs,
            WidgetFamily::TwoDay
        ));
        assert!(!nearest_busy_enabled_for_family(
            &prefs,
            WidgetFamily::WeekView
        ));
        prefs.set_nearest_busy_day_widget_week_list(true);
        assert!(nearest_busy_enabled_for_family(
            &prefs,
            WidgetFamily::WeekView
        ));
        assert!(nearest_busy_enabled_for_family(
            &prefs,
            WidgetFamily::WeekListWide
        ));
        assert!(!nearest_busy_enabled_for_family(
            &prefs,
            WidgetFamily::WeekGridVertical
        ));
        prefs.set_nearest_busy_day_widget_week_grid(true);
        assert!(nearest_busy_enabled_for_family(
            &prefs,
            WidgetFamily::WeekGridVertical
        ));
        prefs.set_nearest_busy_day_widget_two_day(true);
        assert!(nearest_busy_enabled_for_family(
            &prefs,
            WidgetFamily::TwoDayWide
        ));
    }
}
