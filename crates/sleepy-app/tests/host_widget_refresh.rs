//! host-runtime 修复轮 1 F5: 课表变更路径小组件刷新请求契约。
//! 冻结基线 b356e2349:
//! - ScheduleRepository.kt onDataChanged(:901-903) 调用面: :82/:100
//!   (restore/redo 仅成功), :332 updateTable, :363 updateTableMetadata
//!   (merged==current 也无条件通知), :391/:441 复合保存, :488 remapping,
//!   :504 deleteTable, :512 setDefault, :620 bindPeriodTable(仅真实变更,
//!   悬空/无效动作先行返回), :630 updatePeriodTable。
//! - insertTable(:253-261) 与 insertPeriodTable(:559-565) 不通知。
//! - ScheduleViewModel.kt:461 loadCourses 发射面通知; :488 selectTable 在
//!   repo.setDefault 之后再通知(切表链合计三次: :461+:512+:488);
//!   :527 duplicateTable 通知(宿主 confirm_copy 消费点对位, bin 锁)。
//!   请求形态沿用 backup_chain.refresh_widgets_requests 先例: 私有计数 +
//!   pub getter, 桌面小组件平台批消费(平台面归 CI, 本批只产请求)。

use chrono::{NaiveDate, NaiveDateTime};
use sleepy_app::host::repo::Repo;
use sleepy_app::host::schedule_pipeline::SchedulePipeline;
use sleepy_core::db::open_memory;
use sleepy_core::model::{PeriodTable, TimeTable};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
use sleepy_core::time_table::DEFAULT_TIME_JSON;

fn repo() -> Repo<JsonFilePrefs, impl Fn() -> i64 + Clone> {
    Repo::new(
        open_memory().unwrap(),
        AppPrefs::new(JsonFilePrefs::in_memory()),
        || 1_700_000_000_000,
    )
}

fn table(name: &str, created_at: i64) -> TimeTable {
    TimeTable {
        name: name.to_owned(),
        start_date: "2026-09-07".to_owned(),
        max_week: 20,
        created_at,
        time_json: DEFAULT_TIME_JSON.to_owned(),
        ..TimeTable::default()
    }
}

fn period(name: &str) -> PeriodTable {
    PeriodTable {
        name: name.to_owned(),
        nodes_per_day: 12,
        time_json: DEFAULT_TIME_JSON.to_owned(),
        ..PeriodTable::default()
    }
}

fn now() -> NaiveDateTime {
    // 2026-09-21 是 startDate 2026-09-07 的第 3 周周一。
    NaiveDate::from_ymd_opt(2026, 9, 21)
        .unwrap()
        .and_hms_opt(10, 0, 0)
        .unwrap()
}

#[test]
fn insert_table_and_insert_period_do_not_request_refresh() {
    // 基线 insertTable(:253-261)/insertPeriodTable(:559-565) 无 onDataChanged。
    let mut r = repo();
    r.insert_table(table("甲", 100)).unwrap();
    r.insert_period_table_stamped(period("作息"));
    assert_eq!(0, r.refresh_widgets_requests(), "插入面基线不通知");
}

#[test]
fn set_default_requests_one_refresh() {
    // :507-514 setDefault → :512 onDataChanged。
    let mut r = repo();
    let id = r.insert_table(table("甲", 100)).unwrap();
    r.set_default(id).unwrap();
    assert_eq!(1, r.refresh_widgets_requests());
}

#[test]
fn delete_table_requests_one_refresh() {
    // :491-505 deleteTable → :504 onDataChanged。
    let mut r = repo();
    let id = r.insert_table(table("甲", 100)).unwrap();
    r.delete_table(id);
    assert_eq!(1, r.refresh_widgets_requests());
}

#[test]
fn restore_and_redo_request_refresh_only_on_success() {
    // :82/:100 仅恢复成功才 onDataChanged; 空栈失败零请求。
    let mut r = repo();
    assert!(!r.restore_last_snapshot());
    assert!(!r.redo_last_undo());
    assert_eq!(0, r.refresh_widgets_requests(), "失败不通知");
    let id = r.insert_table(table("甲", 100)).unwrap();
    r.delete_table(id);
    let before = r.refresh_widgets_requests();
    assert!(r.restore_last_snapshot());
    assert_eq!(before + 1, r.refresh_widgets_requests(), "restore 成功 +1");
    assert!(r.redo_last_undo());
    assert_eq!(before + 2, r.refresh_widgets_requests(), "redo 成功 +1");
}

#[test]
fn update_table_checked_requests_one_refresh() {
    // :328-333 updateTable → :332 onDataChanged。
    let mut r = repo();
    let id = r.insert_table(table("甲", 100)).unwrap();
    let edited = TimeTable {
        name: "新名".into(),
        ..r.get_table(id).unwrap()
    };
    r.update_table_checked(&edited);
    assert_eq!(1, r.refresh_widgets_requests());
}

#[test]
fn update_table_remapping_requests_one_refresh() {
    // :453-489 updateTableRemappingCourses → :488 onDataChanged。
    let mut r = repo();
    let id = r.insert_table(table("甲", 100)).unwrap();
    let edited = TimeTable {
        name: "改".into(),
        ..r.get_table(id).unwrap()
    };
    r.update_table_remapping_courses(&edited, None);
    assert_eq!(1, r.refresh_widgets_requests());
}

#[test]
fn bind_period_requests_refresh_only_on_real_change() {
    // :605-621 bindPeriodTable: 悬空目标/同值绑定先行返回零通知,
    // 真实变更(首绑/解绑)才 :620 onDataChanged。
    let mut r = repo();
    let id = r.insert_table(table("甲", 100)).unwrap();
    r.bind_period_table(id, Some(999));
    assert_eq!(0, r.refresh_widgets_requests(), "悬空目标拒绝零通知");
    r.bind_period_table(id, None);
    assert_eq!(0, r.refresh_widgets_requests(), "未绑定再解绑=无效动作");
    let pid = r.insert_period_table_stamped(period("作息"));
    r.bind_period_table(id, Some(pid));
    assert_eq!(1, r.refresh_widgets_requests(), "首绑真实变更 +1");
    r.bind_period_table(id, Some(pid));
    assert_eq!(1, r.refresh_widgets_requests(), "同值换绑无效动作");
    r.bind_period_table(id, None);
    assert_eq!(2, r.refresh_widgets_requests(), "解绑真实变更 +1");
}

#[test]
fn update_period_content_requests_one_refresh() {
    // :627-631 updatePeriodTable → :630 onDataChanged。
    let mut r = repo();
    let pid = r.insert_period_table_stamped(period("作息"));
    let edited = PeriodTable {
        name: "作息改".into(),
        ..r.get_period(pid).unwrap()
    };
    r.update_period_table_content(&edited);
    assert_eq!(1, r.refresh_widgets_requests());
}

#[test]
fn metadata_requests_refresh_even_when_unchanged() {
    // :347-364 updateTableMetadata: merged==current 不写行但仍 :363
    // onDataChanged(无条件); 查无表先行返回零通知。
    let mut r = repo();
    let id = r.insert_table(table("甲", 100)).unwrap();
    let current = r.get_table(id).unwrap();
    r.update_table_metadata(&current, false);
    assert_eq!(1, r.refresh_widgets_requests(), "无变化也无条件通知");
    r.update_table_metadata(&TimeTable { id: 999, ..current }, false);
    assert_eq!(1, r.refresh_widgets_requests(), "查无表零通知");
}

#[test]
fn metadata_with_period_requests_one_refresh() {
    // :373-392 复合保存单事务 → :391 onDataChanged 一次。
    let mut r = repo();
    let id = r.insert_table(table("甲", 100)).unwrap();
    let pid = r.insert_period_table_stamped(period("作息"));
    let edited = TimeTable {
        name: "改".into(),
        ..r.get_table(id).unwrap()
    };
    r.update_table_metadata_with_period_table(&edited, &r.get_period(pid).unwrap());
    assert_eq!(1, r.refresh_widgets_requests());
}

#[test]
fn metadata_and_bind_degenerate_counts_once() {
    // :402-442: 绑定与内容都没变 → 退化转调 updateTableMetadata(:363
    // 通知一次), 严禁双计; 真实换绑走 :441 一次。
    let mut r = repo();
    let id = r.insert_table(table("甲", 100)).unwrap();
    let current = r.get_table(id).unwrap();
    r.update_table_metadata_and_bind(&current, None, None);
    assert_eq!(1, r.refresh_widgets_requests(), "退化路径恰一次");
    let pid = r.insert_period_table_stamped(period("作息"));
    let edited = TimeTable {
        name: "绑".into(),
        ..r.get_table(id).unwrap()
    };
    r.update_table_metadata_and_bind(&edited, Some(pid), None);
    assert_eq!(2, r.refresh_widgets_requests(), "真实换绑 +1");
}

#[test]
fn load_courses_requests_one_refresh_per_emission() {
    // VM :461: loadCourses 每次发射通知; 无选中表先行返回零通知。
    let mut r = repo();
    let mut p = SchedulePipeline::new();
    p.load_courses(&mut r, now());
    assert_eq!(0, p.refresh_widgets_requests(), "无选中表不发射");
    r.insert_table(table("甲", 100)).unwrap();
    p.load_tables(&mut r);
    p.load_courses(&mut r, now());
    assert_eq!(1, p.refresh_widgets_requests());
    p.load_courses(&mut r, now());
    assert_eq!(2, p.refresh_widgets_requests(), "每次发射各一次");
    assert_eq!(0, r.refresh_widgets_requests(), "装载链不写库零 repo 请求");
}

#[test]
fn select_table_matches_baseline_three_notifications() {
    // 切表链基线三次通知: loadCourses(:461) + repo.setDefault(:512) +
    // VM selectTable(:488)。宿主对位: pipeline +2, repo +1。
    let mut r = repo();
    r.insert_table(table("甲", 100)).unwrap();
    let b = r.insert_table(table("乙", 200)).unwrap();
    let mut p = SchedulePipeline::new();
    p.load_tables(&mut r);
    p.load_courses(&mut r, now());
    let pipe_before = p.refresh_widgets_requests();
    let repo_before = r.refresh_widgets_requests();
    p.select_table(&mut r, b, now());
    assert_eq!(pipe_before + 2, p.refresh_widgets_requests(), ":461 + :488");
    assert_eq!(repo_before + 1, r.refresh_widgets_requests(), ":512");
}

#[test]
fn undo_redo_chain_counts_repo_and_pipeline_once_each_on_success() {
    // VM undoLastChange/redoLastUndo 本身不通知; repo 恢复成功 :82/:100
    // 各一次, 宿主重跑装载链 load_courses 再各一次。失败全零。
    let mut r = repo();
    let a = r.insert_table(table("甲", 100)).unwrap();
    r.insert_table(table("乙", 200)).unwrap();
    let mut p = SchedulePipeline::new();
    p.load_tables(&mut r);
    p.load_courses(&mut r, now());
    let pipe_before = p.refresh_widgets_requests();
    let repo_before = r.refresh_widgets_requests();
    assert!(p.undo_last_change(&mut r, now()));
    assert_eq!(repo_before + 1, r.refresh_widgets_requests(), "restore :82");
    assert_eq!(pipe_before + 1, p.refresh_widgets_requests(), "装载链 :461");
    assert_eq!(Some(a), p.selected_table_id());
    assert!(p.redo_last_undo(&mut r, now()));
    assert_eq!(repo_before + 2, r.refresh_widgets_requests(), "redo :100");
    assert_eq!(pipe_before + 2, p.refresh_widgets_requests());
    let repo_now = r.refresh_widgets_requests();
    let pipe_now = p.refresh_widgets_requests();
    assert!(!p.redo_last_undo(&mut r, now()), "redo 槽已空");
    assert_eq!(repo_now, r.refresh_widgets_requests(), "失败零请求");
    assert_eq!(pipe_now, p.refresh_widgets_requests());
}
