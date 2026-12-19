//! host-runtime 义务 11 (数据管线之课表状态机): ScheduleViewModel 宿主装配。
//! 冻结基线 b356e2349 ScheduleViewModel.kt:
//! - :40-88 ScheduleState/displayMaxWeek(在学期内调休目标周扩张 ?: maxWeek,
//!   无表 20)/withWeekRange(coerceIn 1..displayMaxWeek)。
//! - :345-394 loadTables: 空表清选中+clearCurrentTableId+周上下文清空;
//!   !manualSelectDone && pref 命中 → pref; 否则 resolveSelectedTableId;
//!   changed → initialWeekSettled/weekSelectionManual/weekDisplayContext 复位。
//! - :397-465 loadCourses: 水合 → resolve(schedule/today 双开关) →
//!   currentWeek=actualWeek?:1; selectedWeek 三分支(未settled/非manual →
//!   targetWeek?:week, manual 保持); nodesPerDay=table?:12。
//! - :469-489 selectTable: manualSelectDone=true + setCurrentTableId +
//!   周语境复位 + loadCourses + repo.setDefault。
//! - :719-724 changeWeek 越界拒绝 + weekSelectionManual=true。
//!   SchedulePresentationCache.kt:112-148 weekGreyDays: startDate blank 空集;
//!   双灰开关全关空集; dateOfWeek 1..7 → fastComputeGreyDays。
//!   MineScreen.kt:149-151 课程数 distinctBy 键映射(screens-4 模型消费)。

use chrono::{NaiveDate, NaiveDateTime};
use sleepy_app::host::repo::Repo;
use sleepy_app::host::schedule_pipeline::{
    mine_input_courses, schedule_card_style, SchedulePipeline,
};
use sleepy_core::db::open_memory;
use sleepy_core::model::TimeTable;
use sleepy_core::prefs::holiday::HolidayTransferEntry;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

fn repo() -> Repo<JsonFilePrefs, impl Fn() -> i64 + Clone> {
    Repo::new(
        open_memory().unwrap(),
        AppPrefs::new(JsonFilePrefs::in_memory()),
        || 1_700_000_000_000,
    )
}

fn table(name: &str, start: &str, max_week: i32, created: i64) -> TimeTable {
    TimeTable {
        name: name.to_owned(),
        start_date: start.to_owned(),
        max_week,
        created_at: created,
        ..TimeTable::default()
    }
}

fn now() -> NaiveDateTime {
    // 2026-09-21 是 startDate 2026-09-07 的第 3 周周一。
    NaiveDate::from_ymd_opt(2026, 9, 21)
        .unwrap()
        .and_hms_opt(10, 0, 0)
        .unwrap()
}

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

#[test]
fn undo_last_change_resets_manual_selection_and_reloads_default_table() {
    // 基线 undoLastChange(:773-777): restoreLastSnapshot 成功后
    // manualSelectDone=false, 选中态交回 default 表(宿主重跑 loadTables)。
    let mut r = repo();
    let a = r.insert_table(table("甲", "2026-09-07", 20, 100)).unwrap();
    let b = r.insert_table(table("乙", "2026-09-07", 20, 200)).unwrap();
    let mut p = SchedulePipeline::new();
    p.load_tables(&mut r);
    p.load_courses(&mut r, now());
    p.select_table(&mut r, b, now());
    assert_eq!(p.selected_table_id(), Some(b));
    assert!(p.undo_last_change(&mut r, now()), "有快照应撤回成功");
    assert_eq!(
        p.selected_table_id(),
        Some(a),
        "撤回后选中态交回 default 表"
    );
    assert!(!p.week_selection_manual());
}

#[test]
fn undo_without_snapshot_returns_false_and_keeps_selection() {
    // insert_table 自带 capture_for_undo, 无快照场景须裸 DAO 插入绕开捕获。
    let mut r = repo();
    use sleepy_core::migration::database::{SqliteDaos, TimeTableDao};
    let a = TimeTableDao::insert(
        &mut SqliteDaos::new(r.connection()),
        table("甲", "2026-09-07", 20, 100),
    );
    let mut p = SchedulePipeline::new();
    p.load_tables(&mut r);
    p.load_courses(&mut r, now());
    assert!(!p.undo_last_change(&mut r, now()), "无快照 false");
    assert_eq!(p.selected_table_id(), Some(a), "失败不动选中态");
}

#[test]
fn redo_last_undo_reverses_restore_and_reloads() {
    // 基线 redoLastUndo(:783-787): redoLastUndo 成功同 reset manual。
    let mut r = repo();
    let a = r.insert_table(table("甲", "2026-09-07", 20, 100)).unwrap();
    let b = r.insert_table(table("乙", "2026-09-07", 20, 200)).unwrap();
    let mut p = SchedulePipeline::new();
    p.load_tables(&mut r);
    p.load_courses(&mut r, now());
    p.select_table(&mut r, b, now());
    assert!(p.undo_last_change(&mut r, now()));
    assert_eq!(p.selected_table_id(), Some(a));
    assert!(p.redo_last_undo(&mut r, now()), "有已撤回快照应可取消撤回");
    assert_eq!(p.selected_table_id(), Some(b), "redo 恢复撤回前选中表");
}

#[test]
fn load_tables_empty_clears_selection_prefs_and_week_context() {
    let mut r = repo();
    let mut p = SchedulePipeline::new();
    r.prefs_mut().set_current_table_id(42);
    p.load_tables(&mut r);
    assert_eq!(p.selected_table_id(), None);
    assert_eq!(
        r.prefs().get_current_table_id(),
        None,
        "clearCurrentTableId"
    );
    assert!(p.week_display_context().is_none());
    assert!(!p.week_selection_manual());
}

#[test]
fn load_tables_pref_id_wins_before_manual_selection() {
    let mut r = repo();
    let a = r.insert_table(table("甲", "2026-09-07", 20, 100)).unwrap();
    let b = r.insert_table(table("乙", "2026-09-07", 20, 200)).unwrap();
    r.prefs_mut().set_current_table_id(b);
    let mut p = SchedulePipeline::new();
    p.load_tables(&mut r);
    p.load_courses(&mut r, now());
    assert_eq!(
        p.selected_table_id(),
        Some(b),
        "未手动选表时 prefs 命中优先于默认表"
    );
    assert_ne!(a, b);
}

#[test]
fn load_tables_new_default_overrides_after_manual_selection() {
    let mut r = repo();
    let a = r.insert_table(table("甲", "2026-09-07", 20, 100)).unwrap();
    let b = r.insert_table(table("乙", "2026-09-07", 20, 200)).unwrap();
    let mut p = SchedulePipeline::new();
    p.load_tables(&mut r);
    p.select_table(&mut r, a, now());
    // 外部导入把默认切到乙: 新默认优先于手动选择。
    r.set_default(b).unwrap();
    p.load_tables(&mut r);
    assert_eq!(p.selected_table_id(), Some(b));
    assert!(!p.week_selection_manual(), "changed → 周手动标志复位");
    assert!(!p.initial_week_settled());
}

#[test]
fn load_tables_preserves_manual_selection_when_default_unchanged() {
    let mut r = repo();
    let a = r.insert_table(table("甲", "2026-09-07", 20, 100)).unwrap();
    let b = r.insert_table(table("乙", "2026-09-07", 20, 200)).unwrap();
    let mut p = SchedulePipeline::new();
    p.load_tables(&mut r);
    p.select_table(&mut r, b, now());
    // 无关新表发射(非默认): 手动选择不得被撤销。
    r.insert_table(table("丙", "2026-09-07", 20, 300)).unwrap();
    p.load_tables(&mut r);
    assert_eq!(p.selected_table_id(), Some(b));
    assert_ne!(a, b);
}

#[test]
fn load_courses_first_settle_lands_target_week_and_hydrates() {
    let mut r = repo();
    let id = r.insert_table(table("甲", "2026-09-07", 20, 100)).unwrap();
    let mut p = SchedulePipeline::new();
    p.load_tables(&mut r);
    p.load_courses(&mut r, now());
    assert_eq!(p.selected_table_id(), Some(id));
    assert_eq!(p.current_week(), 3, "currentWeek = actualWeek");
    assert_eq!(
        p.selected_week(),
        3,
        "未开最近有课日: targetWeek = actualWeek"
    );
    assert!(p.initial_week_settled());
    assert_eq!(p.nodes_per_day(), 12);
    assert!(p.week_display_context().is_some());
    assert!(p.today_display_context().is_some());
}

#[test]
fn load_courses_keeps_manual_week_on_reload() {
    let mut r = repo();
    r.insert_table(table("甲", "2026-09-07", 20, 100)).unwrap();
    let mut p = SchedulePipeline::new();
    p.load_tables(&mut r);
    p.load_courses(&mut r, now());
    assert!(p.change_week(5), "5 在 1..20 内");
    p.load_courses(&mut r, now());
    assert_eq!(p.selected_week(), 5, "v7.10.16s 手动周不被拽回");
    assert_eq!(p.current_week(), 3, "真实周仍然更新");
}

#[test]
fn change_week_rejects_out_of_range() {
    let mut r = repo();
    r.insert_table(table("甲", "2026-09-07", 4, 100)).unwrap();
    let mut p = SchedulePipeline::new();
    p.load_tables(&mut r);
    p.load_courses(&mut r, now());
    assert!(!p.change_week(0));
    assert!(!p.change_week(5), "上限 displayMaxWeek=4");
    assert_eq!(p.selected_week(), 3);
    assert!(!p.week_selection_manual());
}

#[test]
fn display_max_week_extends_with_in_range_transfer_target() {
    let mut r = repo();
    let id = r.insert_table(table("甲", "2026-09-07", 20, 100)).unwrap();
    r.prefs_mut().set_holiday_transfers(
        id,
        vec![HolidayTransferEntry {
            source_date: d("2026-10-01"),
            target_date: d("2027-02-01"),
            segment_id: "seg".to_owned(),
        }],
    );
    let mut p = SchedulePipeline::new();
    p.load_tables(&mut r);
    assert_eq!(
        p.display_max_week(),
        22,
        "在学期内调休目标周扩张 displayMaxWeek"
    );
    assert!(p.change_week(22));
}

#[test]
fn display_max_week_without_table_is_20() {
    let mut r = repo();
    let p = {
        let mut p = SchedulePipeline::new();
        p.load_tables(&mut r);
        p
    };
    assert_eq!(p.display_max_week(), 20);
}

#[test]
fn select_table_resets_week_prefs_and_default() {
    let mut r = repo();
    let a = r.insert_table(table("甲", "2026-09-07", 20, 100)).unwrap();
    let b = r.insert_table(table("乙", "2026-10-05", 20, 200)).unwrap();
    let mut p = SchedulePipeline::new();
    p.load_tables(&mut r);
    p.load_courses(&mut r, now());
    p.select_table(&mut r, b, now());
    assert_eq!(r.prefs().get_current_table_id(), Some(b));
    assert_eq!(
        r.get_default_table().map(|t| t.id),
        Some(b),
        "切表同步 isDefault"
    );
    // 乙表 startDate 2026-10-05: 2026-09-21 在其第 -2 周 → clamp 1。
    assert_eq!(p.selected_week(), 1, "切表回该表真实周(clamp)");
    assert_eq!(p.selected_table_id(), Some(b));
    assert_ne!(a, b);
}

#[test]
fn with_week_range_clamps_on_table_switch() {
    let mut r = repo();
    r.insert_table(table("甲", "2026-09-07", 20, 100)).unwrap();
    let b = r.insert_table(table("乙", "2026-09-07", 4, 200)).unwrap();
    let mut p = SchedulePipeline::new();
    p.load_tables(&mut r);
    p.load_courses(&mut r, now());
    p.change_week(10);
    p.select_table(&mut r, b, now());
    assert!(
        p.selected_week() <= 4,
        "withWeekRange coerceIn(1, displayMaxWeek)"
    );
}

#[test]
fn week_grey_days_marks_weekend_when_enabled() {
    let mut r = repo();
    r.insert_table(table("甲", "2026-09-07", 20, 100)).unwrap();
    r.prefs_mut().set_holiday_grey_weekend(true);
    let mut p = SchedulePipeline::new();
    p.load_tables(&mut r);
    p.load_courses(&mut r, now());
    let grey = p.week_grey_days(&mut r, 1);
    assert!(grey.contains(&6) && grey.contains(&7), "周六周日灰");
    assert!(!grey.contains(&1));
}

#[test]
fn week_grey_days_empty_when_both_switches_off_or_no_start_date() {
    let mut r = repo();
    r.insert_table(table("甲", "2026-09-07", 20, 100)).unwrap();
    // 基线默认双灰开关均 true, 显式全关才走空集短路。
    r.prefs_mut().set_holiday_grey_holiday(false);
    r.prefs_mut().set_holiday_grey_weekend(false);
    let mut p = SchedulePipeline::new();
    p.load_tables(&mut r);
    p.load_courses(&mut r, now());
    assert!(p.week_grey_days(&mut r, 1).is_empty(), "双灰开关全关空集");
    let mut r2 = repo();
    r2.prefs_mut().set_holiday_grey_weekend(true);
    r2.insert_table(table("无日期", "", 20, 100)).unwrap();
    let mut p2 = SchedulePipeline::new();
    p2.load_tables(&mut r2);
    p2.load_courses(&mut r2, now());
    assert!(
        p2.week_grey_days(&mut r2, 1).is_empty(),
        "startDate blank 空集"
    );
}

#[test]
fn mine_input_courses_maps_group_ids_stably_for_dedup() {
    use sleepy_core::model::Course;
    let c = |name: &str, group: &str| Course {
        course_name: name.to_owned(),
        group_id: group.to_owned(),
        ..Course::default()
    };
    let rows = vec![
        c("数学", "g-a"),
        c("数学", "g-a"),
        c("", "g-b"),
        c("", "g-c"),
        c("", "g-b"),
    ];
    let mapped = mine_input_courses(&rows);
    assert_eq!(mapped[0].group_id, mapped[1].group_id, "同组串稳定同索引");
    assert_ne!(mapped[2].group_id, mapped[3].group_id);
    assert_eq!(mapped[2].group_id, mapped[4].group_id);
    let count = sleepy_app::screens::mine::model::distinct_course_count(&mapped);
    assert_eq!(count, 3, "数学 + 两个空白名不同组");
}

#[test]
fn schedule_card_style_reads_prefs_single_point() {
    let mut r = repo();
    r.prefs_mut().set_grid_sub_info("teacher");
    r.prefs_mut().set_holiday_style("strikethrough");
    let style = schedule_card_style(r.prefs_mut());
    assert_eq!(style.sub_info, "teacher");
    assert_eq!(style.holiday_style, "strikethrough");
}
