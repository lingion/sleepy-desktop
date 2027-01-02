//! host-runtime 义务 11 (数据管线之备份恢复链): BackupScreen 宿主装配。
//! 冻结基线 b356e2349 BackupScreen.kt:
//! - :79-81 migrationPrefsStore = PrefsStore { name -> getSharedPreferences(name) }
//!   (每文件一文档; 桌面 = 每文件一个 JsonFilePrefs 信封, core-2 同构)。
//! - :116-121 exportCompleteBackup: {DATABASE, PREFERENCES, WIDGETS} 三模块。
//! - :122-150 runMigrationImport: pending null → return; webDavBusy → return;
//!   busy=true → IO import → done toast(counts.timeTables, counts.courses) +
//!   refreshWidgets; catch → import_fail toast; finally busy=false + pending=null。
//! - :186-195 importLauncher: 读失败 → import_fail; 成功 → pending + 弹窗。
//! - :198-215 export 点击闸(双 busy) + launcher(uri null 静默 / 写成功 ok /
//!   写失败 fail; finally busy=false)。
//!   prefs 文件清单消费 core codec 常量单点; executor import/export 消费 core 单点。

use std::cell::Cell;
use std::rc::Rc;

use indexmap::IndexMap;
use sleepy_app::host::backup_chain::{BackupChain, PrefsFiles};
use sleepy_app::host::repo::Repo;
use sleepy_app::render::strings::{resolve_string, resolve_string_locale};
use sleepy_core::db::open_memory;
use sleepy_core::migration::database::{CourseDao, SqliteDaos};
use sleepy_core::migration::executor::ImportMode;
use sleepy_core::migration::{database, package, MigrationFailureReason, MigrationModule};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::codec::PrefValue;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

fn clock() -> (Rc<Cell<i64>>, impl Fn() -> i64 + Clone) {
    let cell = Rc::new(Cell::new(1_700_000_000_000_i64));
    let c = cell.clone();
    (cell, move || c.get())
}

fn repo() -> Repo<JsonFilePrefs, impl Fn() -> i64 + Clone> {
    let (_t, now) = clock();
    Repo::new(
        open_memory().unwrap(),
        AppPrefs::new(JsonFilePrefs::in_memory()),
        now,
    )
}

fn seed<F: Fn() -> i64 + Clone>(r: &mut Repo<JsonFilePrefs, F>) -> i64 {
    let id = r
        .insert_table(TimeTable {
            name: "甲".to_owned(),
            created_at: 100,
            ..TimeTable::default()
        })
        .unwrap();
    let mut daos = SqliteDaos::new(r.connection());
    CourseDao::insert(
        &mut daos,
        Course {
            table_id: id,
            course_name: "数学".to_owned(),
            group_id: "g1".to_owned(),
            ..Course::default()
        },
    );
    CourseDao::insert(
        &mut daos,
        Course {
            table_id: id,
            course_name: "物理".to_owned(),
            group_id: "g2".to_owned(),
            day: 2,
            ..Course::default()
        },
    );
    id
}

#[test]
fn prefs_files_bridge_roundtrips_entries_and_creates_on_demand() {
    use sleepy_core::migration::executor::MigrationPrefsStore;
    let mut files = PrefsFiles::in_memory();
    assert!(files.entries("sleepy_prefs").is_empty());
    files
        .entries_mut("sleepy_prefs")
        .insert("k".to_owned(), PrefValue::int(7));
    files
        .entries_mut("widget_bindings")
        .insert("w".to_owned(), PrefValue::bool(true));
    assert_eq!(
        files.entries("sleepy_prefs").get("k"),
        Some(&PrefValue::int(7))
    );
    assert_eq!(
        files.entries("widget_bindings").get("w"),
        Some(&PrefValue::bool(true))
    );
    assert!(
        files.entries("custom_themes").is_empty(),
        "按需建文档, 未触不存在"
    );
}

#[test]
fn export_import_roundtrip_overwrite_restores_db_and_prefs() {
    let mut src = repo();
    seed(&mut src);
    let mut src_files = PrefsFiles::in_memory();
    use sleepy_core::migration::executor::MigrationPrefsStore;
    src_files
        .entries_mut("sleepy_prefs")
        .insert("theme_key".to_owned(), PrefValue::string("aurora"));
    let bytes = BackupChain::export_complete_backup(&src, &src_files, 1_700_000_000_000).unwrap();

    let mut dst = repo();
    dst.insert_table(TimeTable {
        name: "本地旧表".to_owned(),
        created_at: 1,
        ..TimeTable::default()
    })
    .unwrap();
    let mut dst_files = PrefsFiles::in_memory();
    dst_files
        .entries_mut("sleepy_prefs")
        .insert("local_only".to_owned(), PrefValue::bool(true));
    let mut chain = BackupChain::default();
    chain.stage_import_bytes(bytes);
    assert!(chain.show_import_dialog());
    let toast = chain
        .run_import(ImportMode::Overwrite, &mut dst, &mut dst_files)
        .map(|outcome| outcome.message);
    assert_eq!(
        toast,
        Some(
            resolve_string("settings_migration_import_done")
                .replacen("%1$d", "1", 1)
                .replacen("%2$d", "2", 1)
        )
    );
    assert_eq!(dst.get_all_tables().len(), 1);
    assert_eq!(dst.get_all_tables()[0].name, "甲");
    assert_eq!(dst.get_all_courses().len(), 2);
    assert_eq!(
        dst_files.entries("sleepy_prefs").get("theme_key"),
        Some(&PrefValue::string("aurora"))
    );
    assert!(
        !dst_files.entries("sleepy_prefs").contains_key("local_only"),
        "整文件替换"
    );
    assert!(!chain.migration_busy());
    assert!(
        chain.pending_import_bytes().is_none(),
        "finally 恒清 pending"
    );
    assert_eq!(chain.refresh_widgets_requests(), 1, "导入成功统一刷小组件");
}

#[test]
fn merge_import_keeps_local_only_keys() {
    let mut src = repo();
    seed(&mut src);
    let mut src_files = PrefsFiles::in_memory();
    use sleepy_core::migration::executor::MigrationPrefsStore;
    src_files
        .entries_mut("sleepy_prefs")
        .insert("theme_key".to_owned(), PrefValue::string("aurora"));
    let bytes = BackupChain::export_complete_backup(&src, &src_files, 1).unwrap();
    let mut dst = repo();
    let mut dst_files = PrefsFiles::in_memory();
    dst_files
        .entries_mut("sleepy_prefs")
        .insert("local_only".to_owned(), PrefValue::bool(true));
    let mut chain = BackupChain::default();
    chain.stage_import_bytes(bytes);
    let toast = chain.run_import(ImportMode::Merge, &mut dst, &mut dst_files);
    assert!(toast.is_some());
    assert!(
        dst_files.entries("sleepy_prefs").contains_key("local_only"),
        "Merge 同名覆盖不整替"
    );
    assert_eq!(
        dst_files.entries("sleepy_prefs").get("theme_key"),
        Some(&PrefValue::string("aurora"))
    );
}

#[test]
fn run_import_without_pending_is_noop() {
    let mut dst = repo();
    let mut files = PrefsFiles::in_memory();
    let mut chain = BackupChain::default();
    assert_eq!(
        chain
            .run_import(ImportMode::Overwrite, &mut dst, &mut files)
            .map(|outcome| outcome.message),
        None
    );
    assert!(!chain.migration_busy());
    assert_eq!(chain.refresh_widgets_requests(), 0);
}

#[test]
fn run_import_blocked_by_webdav_busy_keeps_pending() {
    let mut src = repo();
    seed(&mut src);
    let bytes = BackupChain::export_complete_backup(&src, &PrefsFiles::in_memory(), 1).unwrap();
    let mut dst = repo();
    let mut files = PrefsFiles::in_memory();
    let mut chain = BackupChain::default();
    chain.stage_import_bytes(bytes);
    chain.set_webdav_busy(true);
    assert_eq!(
        chain
            .run_import(ImportMode::Overwrite, &mut dst, &mut files)
            .map(|outcome| outcome.message),
        None
    );
    assert!(
        chain.pending_import_bytes().is_some(),
        "闸门拒绝不清 pending"
    );
    assert!(dst.get_all_tables().is_empty(), "库零触碰");
}

#[test]
fn corrupt_package_reports_fail_toast_and_clears_pending() {
    let mut dst = repo();
    seed(&mut dst);
    let before = dst.get_all_tables();
    let mut files = PrefsFiles::in_memory();
    let mut chain = BackupChain::default();
    chain.stage_import_bytes(b"not a backup package".to_vec());
    let toast = chain
        .run_import(ImportMode::Overwrite, &mut dst, &mut files)
        .map(|outcome| outcome.message);
    assert_eq!(
        toast,
        Some(resolve_string("settings_migration_import_fail"))
    );
    assert!(!chain.migration_busy());
    assert!(
        chain.pending_import_bytes().is_none(),
        "失败同样 finally 清 pending"
    );
    assert_eq!(chain.refresh_widgets_requests(), 0, "失败不刷小组件");
    assert_eq!(dst.get_all_tables(), before, "坏包在触碰本机数据之前失败");
}

#[test]
fn import_read_failure_toasts_fail_without_dialog() {
    let mut chain = BackupChain::default();
    chain.import_read_failed();
    assert_eq!(
        chain.take_toast(),
        Some(resolve_string("settings_migration_import_fail"))
    );
    assert!(!chain.show_import_dialog());
    assert!(chain.pending_import_bytes().is_none());
}

#[test]
fn export_click_gate_and_launcher_results() {
    let mut r = repo();
    seed(&mut r);
    let files = PrefsFiles::in_memory();
    let mut chain = BackupChain::default();
    // 双 busy 闸: 任一真 → 无产物。
    chain.set_webdav_busy(true);
    assert!(chain.on_export_click(&r, &files, 1).is_none());
    chain.set_webdav_busy(false);
    let bytes = chain
        .on_export_click(&r, &files, 1)
        .expect("闸门放行应产出字节");
    assert!(!bytes.is_empty());
    assert!(
        chain.migration_busy(),
        "export 进行中 busy=true 直到 launcher 回调"
    );
    // 再点被 migrationBusy 闸住。
    assert!(chain.on_export_click(&r, &files, 1).is_none());
    // uri null → 静默, busy=false 无 toast。
    chain.export_launcher_result(false, true);
    assert!(!chain.migration_busy());
    assert_eq!(chain.take_toast(), None);
    // 写成功 → export_ok。
    chain.on_export_click(&r, &files, 1).unwrap();
    chain.export_launcher_result(true, true);
    assert_eq!(
        chain.take_toast(),
        Some(resolve_string("settings_migration_export_ok"))
    );
    assert!(!chain.migration_busy());
    // 写失败 → export_fail。
    chain.on_export_click(&r, &files, 1).unwrap();
    chain.export_launcher_result(true, false);
    assert_eq!(
        chain.take_toast(),
        Some(resolve_string("settings_migration_export_fail"))
    );
    assert!(!chain.migration_busy());
}

#[test]
fn migration_toast_strings_are_verbatim_zh_and_en() {
    assert_eq!(
        resolve_string_locale("settings_migration_import_done", "zh"),
        "导入完成：%1$d 张课表、%2$d 门课程"
    );
    assert_eq!(
        resolve_string_locale("settings_migration_import_fail", "zh"),
        "导入失败：备份文件无法读取"
    );
    assert_eq!(
        resolve_string_locale("settings_migration_export_ok", "zh"),
        "已导出 .sleepybackup"
    );
    assert_eq!(
        resolve_string_locale("settings_migration_export_fail", "zh"),
        "导出失败"
    );
    assert_eq!(
        resolve_string_locale("settings_migration_import_done", "en"),
        "Imported %1$d timetables and %2$d courses"
    );
    assert_eq!(
        resolve_string_locale("settings_migration_import_fail", "en"),
        "Import failed: backup file could not be read"
    );
    assert_eq!(
        resolve_string_locale("settings_migration_export_ok", "en"),
        ".sleepybackup exported"
    );
    assert_eq!(
        resolve_string_locale("settings_migration_export_fail", "en"),
        "Export failed"
    );
}

fn course_names<F: Fn() -> i64 + Clone>(r: &Repo<JsonFilePrefs, F>) -> Vec<String> {
    r.get_all_courses()
        .into_iter()
        .map(|course| course.course_name)
        .collect()
}

#[test]
fn corrupt_prefs_module_leaves_database_and_prefs_untouched() {
    use sleepy_core::migration::executor::MigrationPrefsStore;
    let mut src = repo();
    seed(&mut src);
    let snapshot = {
        let daos = SqliteDaos::new(src.connection());
        database::collect(&daos, &daos, &daos, &daos)
    };
    let bytes = package::write(
        &IndexMap::from([
            (MigrationModule::Database, database::encode(&snapshot)),
            (MigrationModule::Preferences, "not json".to_owned()),
        ]),
        1,
    )
    .unwrap();

    let mut dst = repo();
    seed(&mut dst);
    let tables_before = dst.get_all_tables();
    let courses_before = course_names(&dst);
    let mut dst_files = PrefsFiles::in_memory();
    dst_files
        .entries_mut("sleepy_prefs")
        .insert("keep".to_owned(), PrefValue::bool(true));
    let mut chain = BackupChain::default();
    chain.stage_import_bytes(bytes);
    let outcome = chain
        .run_import(ImportMode::Overwrite, &mut dst, &mut dst_files)
        .expect("待导入字节已暂存");
    assert!(!outcome.succeeded);
    assert_eq!(outcome.failure, Some(MigrationFailureReason::Damaged));
    assert_eq!(
        outcome.message,
        resolve_string("settings_migration_import_fail")
    );
    assert_eq!(dst.get_all_tables(), tables_before);
    assert_eq!(course_names(&dst), courses_before);
    assert_eq!(
        dst_files.entries("sleepy_prefs").get("keep"),
        Some(&PrefValue::bool(true))
    );
    assert_eq!(chain.refresh_widgets_requests(), 0);
}
