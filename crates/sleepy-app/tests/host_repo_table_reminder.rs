//! Android ScheduleRepository.kt:310-325：提醒选择事务与真实 SQLite 回读。
use sleepy_app::host::repo::Repo;
use sleepy_core::db::{open, open_memory};
use sleepy_core::model::TimeTable;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

fn repo() -> Repo<JsonFilePrefs, impl Fn() -> i64 + Clone> {
    Repo::new(
        open_memory().unwrap(),
        AppPrefs::new(JsonFilePrefs::in_memory()),
        || 1_700_000_000_000,
    )
}

fn seed(repo: &mut Repo<JsonFilePrefs, impl Fn() -> i64 + Clone>) -> (i64, i64) {
    let first = repo
        .insert_table(TimeTable {
            name: "First".into(),
            ..TimeTable::default()
        })
        .unwrap();
    let second = repo
        .insert_table(TimeTable {
            name: "Second".into(),
            ..TimeTable::default()
        })
        .unwrap();
    repo.prefs_mut().set_current_table_id(first);
    (first, second)
}

fn enabled(repo: &Repo<JsonFilePrefs, impl Fn() -> i64 + Clone>, id: i64) -> bool {
    repo.get_reminder_tables()
        .iter()
        .find(|table| table.id == id)
        .unwrap()
        .reminder_enabled
}

#[test]
fn first_manual_change_freezes_selection_and_preserves_metadata() {
    let mut repo = repo();
    let (first, second) = seed(&mut repo);
    assert!(enabled(&repo, first));
    assert!(!enabled(&repo, second));
    let before = repo.get_table(second).unwrap();
    let refreshes = repo.refresh_widgets_requests();
    assert!(repo.set_table_reminder_enabled(second, true).unwrap());
    let after = repo.get_table(second).unwrap();
    assert_eq!(
        after,
        TimeTable {
            reminder_enabled: true,
            reminder_override: Some(true),
            ..before
        }
    );
    assert_eq!(repo.get_table(first).unwrap().reminder_override, Some(true));
    assert_eq!(repo.refresh_widgets_requests(), refreshes + 1);
    repo.prefs_mut().set_current_table_id(second);
    assert!(enabled(&repo, first));
    assert!(enabled(&repo, second));
}

#[test]
fn all_off_selection_survives_switch_and_noop_does_not_notify() {
    let mut repo = repo();
    let (first, second) = seed(&mut repo);
    assert!(repo.set_table_reminder_enabled(first, false).unwrap());
    assert_eq!(
        repo.get_table(first).unwrap().reminder_override,
        Some(false)
    );
    assert_eq!(
        repo.get_table(second).unwrap().reminder_override,
        Some(false)
    );
    repo.prefs_mut().set_current_table_id(second);
    assert!(!enabled(&repo, first));
    assert!(!enabled(&repo, second));
    let refreshes = repo.refresh_widgets_requests();
    assert!(!repo.set_table_reminder_enabled(first, false).unwrap());
    assert!(!repo.set_table_reminder_enabled(i64::MAX, true).unwrap());
    assert_eq!(repo.refresh_widgets_requests(), refreshes);
}

#[test]
fn failed_target_write_rolls_back_first_selection_freeze() {
    let mut repo = repo();
    let (first, second) = seed(&mut repo);
    let before = repo.get_all_tables();
    let refreshes = repo.refresh_widgets_requests();
    repo.connection()
        .execute_batch(&format!(
            "CREATE TRIGGER reject_reminder BEFORE UPDATE OF reminderEnabled ON time_tables \
         WHEN NEW.id = {second} AND NEW.reminderEnabled = 1 \
         BEGIN SELECT RAISE(ABORT, 'write rejected'); END;"
        ))
        .unwrap();
    assert!(repo.set_table_reminder_enabled(second, true).is_err());
    assert_eq!(repo.get_all_tables(), before);
    assert!(enabled(&repo, first));
    assert!(!enabled(&repo, second));
    assert_eq!(repo.refresh_widgets_requests(), refreshes);
    repo.connection()
        .execute_batch("DROP TRIGGER reject_reminder")
        .unwrap();
    assert!(repo.set_table_reminder_enabled(second, true).unwrap());
    assert!(enabled(&repo, second));
}

#[test]
fn reminder_selection_is_still_present_after_database_reopen() {
    let path =
        std::env::temp_dir().join(format!("sleepy-table-reminder-{}.db", uuid::Uuid::new_v4()));
    let (first, second);
    {
        let mut repo = Repo::new(
            open(&path).unwrap(),
            AppPrefs::new(JsonFilePrefs::in_memory()),
            || 0,
        );
        (first, second) = seed(&mut repo);
        repo.set_table_reminder_enabled(first, false).unwrap();
    }
    {
        let mut repo = Repo::new(
            open(&path).unwrap(),
            AppPrefs::new(JsonFilePrefs::in_memory()),
            || 0,
        );
        repo.prefs_mut().set_current_table_id(second);
        assert!(!enabled(&repo, first));
        assert!(!enabled(&repo, second));
        assert_eq!(
            repo.get_table(second).unwrap().reminder_override,
            Some(false)
        );
    }
    std::fs::remove_file(path).unwrap();
}
