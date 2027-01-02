//! MigrationExecutorTest.kt 直译 (基线 b356e2349)。
//! 文件名→信封键值 的内存版 PrefsStore; 未预置文件名按 Android 语义返回空 prefs。

use indexmap::IndexMap;

use sleepy_core::migration::executor::{self, ImportMode, MigrationPrefsStore};
use sleepy_core::migration::{
    database, package, MigrationFailureReason, MigrationImportError, MigrationModule,
};
use sleepy_core::model::{Course, ImportDraft, PeriodTable, TimeTable};
use sleepy_core::prefs::codec::{self, PrefValue, PrefsFileSnapshot};

use sleepy_core::migration::database::{CourseDao, ImportDraftDao, PeriodTableDao, TimeTableDao};

#[derive(Default)]
struct MemoryDao<T> {
    rows: IndexMap<i64, T>,
    next_id: i64,
}

impl<T> MemoryDao<T> {
    fn new() -> Self {
        Self {
            rows: IndexMap::new(),
            next_id: 1,
        }
    }
}

impl CourseDao for MemoryDao<Course> {
    fn insert(&mut self, course: Course) -> i64 {
        let id = if course.id == 0 {
            let id = self.next_id;
            self.next_id += 1;
            id
        } else {
            course.id
        };
        self.rows.insert(id, Course { id, ..course });
        id
    }
    fn insert_keep_id(&mut self, course: Course) -> i64 {
        let id = course.id;
        self.rows.insert(id, course);
        id
    }
    fn delete_all(&mut self) {
        self.rows.clear();
    }
    fn get_all(&self) -> Vec<Course> {
        self.rows.values().cloned().collect()
    }
}

impl TimeTableDao for MemoryDao<TimeTable> {
    fn insert(&mut self, table: TimeTable) -> i64 {
        let id = if table.id == 0 {
            let id = self.next_id;
            self.next_id += 1;
            id
        } else {
            table.id
        };
        self.rows.insert(id, TimeTable { id, ..table });
        id
    }
    fn insert_all(&mut self, tables: Vec<TimeTable>) {
        for t in tables {
            self.insert(t);
        }
    }
    fn delete_all(&mut self) {
        self.rows.clear();
    }
    fn get_all(&self) -> Vec<TimeTable> {
        self.rows.values().cloned().collect()
    }
}

impl PeriodTableDao for MemoryDao<PeriodTable> {
    fn insert(&mut self, table: PeriodTable) -> i64 {
        let id = if table.id == 0 {
            let id = self.next_id;
            self.next_id += 1;
            id
        } else {
            table.id
        };
        self.rows.insert(id, PeriodTable { id, ..table });
        id
    }
    fn insert_all(&mut self, tables: Vec<PeriodTable>) {
        for t in tables {
            self.insert(t);
        }
    }
    fn delete_all(&mut self) {
        self.rows.clear();
    }
    fn get_all(&self) -> Vec<PeriodTable> {
        self.rows.values().cloned().collect()
    }
}

#[derive(Default)]
struct MemoryDraftDao {
    rows: IndexMap<String, ImportDraft>,
}

impl ImportDraftDao for MemoryDraftDao {
    fn upsert(&mut self, draft: ImportDraft) {
        self.rows.insert(draft.id.clone(), draft);
    }
    fn delete_all(&mut self) {
        self.rows.clear();
    }
    fn get_all(&self) -> Vec<ImportDraft> {
        self.rows.values().cloned().collect()
    }
}

struct Daos {
    course: MemoryDao<Course>,
    time: MemoryDao<TimeTable>,
    period: MemoryDao<PeriodTable>,
    draft: MemoryDraftDao,
}

impl Daos {
    fn new() -> Self {
        Self {
            course: MemoryDao::new(),
            time: MemoryDao::new(),
            period: MemoryDao::new(),
            draft: MemoryDraftDao::default(),
        }
    }
}

/// 内存版 PrefsStore (FakePrefsStore 对位)。
#[derive(Default)]
struct FakePrefsStore {
    files: IndexMap<String, IndexMap<String, PrefValue>>,
}

impl FakePrefsStore {
    fn new(names: &[&str]) -> Self {
        let mut s = Self::default();
        for name in names {
            s.files.insert(name.to_string(), IndexMap::new());
        }
        s
    }
    fn put_string(&mut self, file: &str, key: &str, value: &str) {
        self.files
            .entry(file.to_string())
            .or_default()
            .insert(key.to_string(), PrefValue::string(value));
    }
    fn put_bool(&mut self, file: &str, key: &str, value: bool) {
        self.files
            .entry(file.to_string())
            .or_default()
            .insert(key.to_string(), PrefValue::bool(value));
    }
    fn get_string(&self, file: &str, key: &str) -> Option<String> {
        self.files.get(file)?.get(key).map(|v| v.string.clone())
    }
    fn get_bool(&self, file: &str, key: &str) -> Option<bool> {
        self.files.get(file)?.get(key).map(|v| v.bool)
    }
}

impl MigrationPrefsStore for FakePrefsStore {
    fn entries(&self, file_name: &str) -> IndexMap<String, PrefValue> {
        self.files.get(file_name).cloned().unwrap_or_default()
    }
    fn entries_mut(&mut self, file_name: &str) -> &mut IndexMap<String, PrefValue> {
        self.files.entry(file_name.to_string()).or_default()
    }
}

fn base_course(table_id: i64, name: &str) -> Course {
    Course {
        group_id: "g".into(),
        table_id,
        course_name: name.into(),
        day: 1,
        start_node: 1,
        step: 1,
        start_week: 1,
        end_week: 1,
        color: "#FF6750A4".into(),
        ..Default::default()
    }
}

#[test]
fn export_with_database_pulls_persisted_state_dependency_into_package() {
    let mut daos = Daos::new();
    let store = FakePrefsStore::new(&["sleepy_prefs", "custom_themes", "widget_bindings"]);

    let result = executor::export(
        &[MigrationModule::Database].into_iter().collect(),
        &store,
        &daos.course,
        &daos.time,
        &daos.period,
        &daos.draft,
        1234,
    )
    .unwrap();
    let _ = &mut daos;

    assert_eq!(result.manifest.modules, vec!["database", "persisted_state"]);
    let content = package::read(&result.bytes).unwrap();
    let persisted = sleepy_core::prefs::codec::decode(
        content
            .modules
            .get(&MigrationModule::PersistedState)
            .unwrap(),
    )
    .unwrap();
    assert!(persisted.files.is_empty()); // persisted_state 空集仍是合法空快照
    assert!(!content.modules.contains_key(&MigrationModule::Preferences));
    assert!(!content.modules.contains_key(&MigrationModule::Widgets));
}

#[test]
fn export_without_database_keeps_selected_modules_only() {
    let daos = Daos::new();
    let mut store =
        FakePrefsStore::new(&["sleepy_prefs", "widget_bindings", "widget_scroll_prefs"]);
    store.put_string("widget_scroll_prefs", "marker", "v");

    let result = executor::export(
        &[MigrationModule::Widgets].into_iter().collect(),
        &store,
        &daos.course,
        &daos.time,
        &daos.period,
        &daos.draft,
        0,
    )
    .unwrap();

    let content = package::read(&result.bytes).unwrap();
    assert_eq!(
        content.modules.keys().copied().collect::<Vec<_>>(),
        vec![MigrationModule::Widgets]
    );
    let widget_files =
        sleepy_core::prefs::codec::decode(content.modules.get(&MigrationModule::Widgets).unwrap())
            .unwrap();
    assert!(widget_files.files.contains_key("widget_scroll_prefs"));
    assert!(!widget_files.files.contains_key("sleepy_prefs"));
    assert_eq!(
        widget_files.files["widget_scroll_prefs"].entries["marker"].string,
        "v"
    );
}

#[test]
fn overwrite_import_replaces_prefs_files_present_in_package_and_leaves_absent_files_untouched() {
    let daos = Daos::new();
    let mut store = FakePrefsStore::new(&["sleepy_prefs", "custom_themes", "widget_bindings"]);
    store.put_string("sleepy_prefs", "stale", "old");
    store.put_string("widget_bindings", "localBinding", "keep-me");

    let mut source = FakePrefsStore::new(&["sleepy_prefs", "widget_scroll_prefs"]);
    source.put_string("sleepy_prefs", "weekCount", "20");
    source.put_bool("widget_scroll_prefs", "scrollOn", true);

    let exported = executor::export(
        &[MigrationModule::Preferences, MigrationModule::Widgets]
            .into_iter()
            .collect(),
        &source,
        &daos.course,
        &daos.time,
        &daos.period,
        &daos.draft,
        0,
    )
    .unwrap();

    let mut target = Daos::new();
    let report = executor::import(
        &exported.bytes,
        ImportMode::Overwrite,
        &mut store,
        &mut target.course,
        &mut target.time,
        &mut target.period,
        &mut target.draft,
    )
    .unwrap();

    assert_eq!(
        store.get_string("sleepy_prefs", "weekCount"),
        Some("20".into())
    );
    assert_eq!(store.get_string("sleepy_prefs", "stale"), None); // 全量替换: stale 消失
    assert_eq!(
        store.get_string("widget_bindings", "localBinding"),
        Some("keep-me".into())
    ); // 包内缺失文件不动
    assert_eq!(
        store.get_bool("widget_scroll_prefs", "scrollOn"),
        Some(true)
    );
    assert_eq!(
        report.applied_modules,
        vec![MigrationModule::Preferences, MigrationModule::Widgets]
    );
    assert_eq!(report.counts.pref_files, 2);
    assert_eq!(report.counts.pref_keys, 2);
}

#[test]
fn overwrite_import_restores_database_rows_with_original_ids() {
    let mut daos = Daos::new();
    PeriodTableDao::insert(
        &mut daos.period,
        PeriodTable {
            id: 9,
            name: "p".into(),
            time_json: "[]".into(),
            created_at: 1,
            updated_at: 1,
            ..Default::default()
        },
    );
    TimeTableDao::insert(
        &mut daos.time,
        TimeTable {
            id: 5,
            name: "t".into(),
            start_date: String::new(),
            time_json: "[]".into(),
            created_at: 1,
            period_table_id: Some(9),
            ..Default::default()
        },
    );
    CourseDao::insert(
        &mut daos.course,
        Course {
            id: 101,
            ..base_course(5, "课")
        },
    );

    let store = FakePrefsStore::new(&["sleepy_prefs"]);
    let exported = executor::export(
        &[MigrationModule::Database].into_iter().collect(),
        &store,
        &daos.course,
        &daos.time,
        &daos.period,
        &daos.draft,
        0,
    )
    .unwrap();

    let mut target = Daos::new();
    CourseDao::insert(
        &mut target.course,
        Course {
            id: 999,
            ..base_course(1, "脏数据")
        },
    );
    let mut target_store = FakePrefsStore::new(&["sleepy_prefs"]);
    let report = executor::import(
        &exported.bytes,
        ImportMode::Overwrite,
        &mut target_store,
        &mut target.course,
        &mut target.time,
        &mut target.period,
        &mut target.draft,
    )
    .unwrap();

    assert_eq!(
        target.period.rows.keys().copied().collect::<Vec<_>>(),
        vec![9]
    );
    assert_eq!(
        target.time.rows.keys().copied().collect::<Vec<_>>(),
        vec![5]
    );
    assert_eq!(
        target.course.rows.keys().copied().collect::<Vec<_>>(),
        vec![101]
    );
    assert_eq!(report.counts.courses, 1);
}

#[test]
fn merge_import_keeps_local_prefs_keys_not_present_in_package() {
    let mut source = FakePrefsStore::new(&["sleepy_prefs"]);
    source.put_string("sleepy_prefs", "shared", "from-package");
    let daos = Daos::new();
    let exported = executor::export(
        &[MigrationModule::Preferences].into_iter().collect(),
        &source,
        &daos.course,
        &daos.time,
        &daos.period,
        &daos.draft,
        0,
    )
    .unwrap();

    let mut store = FakePrefsStore::new(&["sleepy_prefs"]);
    store.put_string("sleepy_prefs", "shared", "local");
    store.put_string("sleepy_prefs", "localOnly", "mine");
    let mut target = Daos::new();
    let report = executor::import(
        &exported.bytes,
        ImportMode::Merge,
        &mut store,
        &mut target.course,
        &mut target.time,
        &mut target.period,
        &mut target.draft,
    )
    .unwrap();

    assert_eq!(
        store.get_string("sleepy_prefs", "shared"),
        Some("from-package".into())
    );
    assert_eq!(
        store.get_string("sleepy_prefs", "localOnly"),
        Some("mine".into())
    );
    assert_eq!(report.mode, ImportMode::Merge);
}

#[test]
fn corrupt_package_is_rejected_before_touching_local_data() {
    let mut store = FakePrefsStore::new(&["sleepy_prefs"]);
    store.put_string("sleepy_prefs", "safe", "untouched");
    let mut daos = Daos::new();
    CourseDao::insert(&mut daos.course, base_course(1, "本机课"));

    let result = executor::import(
        b"not a zip",
        ImportMode::Overwrite,
        &mut store,
        &mut daos.course,
        &mut daos.time,
        &mut daos.period,
        &mut daos.draft,
    );
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().message(), "backup ZIP unreadable");
    assert_eq!(
        store.get_string("sleepy_prefs", "safe"),
        Some("untouched".into())
    );
    assert_eq!(daos.course.rows.len(), 1);
}

#[test]
fn credentials_module_is_never_exported() {
    let daos = Daos::new();
    let store = FakePrefsStore::new(&[]);
    // widgets 空文件集仍是合法空快照模块 (安卓只跳空文件, 不跳空模块); credentials 剔除。
    let result = executor::export(
        &[MigrationModule::Credentials, MigrationModule::Widgets]
            .into_iter()
            .collect(),
        &store,
        &daos.course,
        &daos.time,
        &daos.period,
        &daos.draft,
        0,
    )
    .unwrap();
    assert_eq!(result.modules, vec![MigrationModule::Widgets]);
    assert!(!result.manifest.modules.contains(&"credentials".to_string()));
    let mut store2 = FakePrefsStore::new(&["widget_bindings"]);
    store2.put_string("widget_bindings", "k", "v");
    let result2 = executor::export(
        &[MigrationModule::Credentials, MigrationModule::Widgets]
            .into_iter()
            .collect(),
        &store2,
        &daos.course,
        &daos.time,
        &daos.period,
        &daos.draft,
        0,
    )
    .unwrap();
    assert!(!result2
        .manifest
        .modules
        .contains(&"credentials".to_string()));
    assert_eq!(result2.modules, vec![MigrationModule::Widgets]);
}

#[test]
fn import_counts_reflect_snapshot_sizes_and_applied_order_is_ordinal() {
    let mut daos = Daos::new();
    PeriodTableDao::insert(
        &mut daos.period,
        PeriodTable {
            id: 9,
            name: "p".into(),
            time_json: "[]".into(),
            created_at: 1,
            updated_at: 1,
            ..Default::default()
        },
    );
    TimeTableDao::insert(
        &mut daos.time,
        TimeTable {
            id: 5,
            name: "t".into(),
            time_json: "[]".into(),
            created_at: 1,
            period_table_id: Some(9),
            ..Default::default()
        },
    );
    CourseDao::insert(
        &mut daos.course,
        Course {
            id: 101,
            ..base_course(5, "课")
        },
    );
    ImportDraftDao::upsert(
        &mut daos.draft,
        ImportDraft {
            id: "d".into(),
            payload_json: "{}".into(),
            created_at: 1,
            updated_at: 1,
            source_type: String::new(),
            source_url: String::new(),
        },
    );
    let mut store = FakePrefsStore::new(&["sleepy_prefs"]);
    store.put_string("sleepy_prefs", "k", "v");
    let exported = executor::export(
        &[
            MigrationModule::Widgets,
            MigrationModule::Preferences,
            MigrationModule::Database,
        ]
        .into_iter()
        .collect(),
        &store,
        &daos.course,
        &daos.time,
        &daos.period,
        &daos.draft,
        0,
    )
    .unwrap();

    let mut target = Daos::new();
    let mut target_store = FakePrefsStore::new(&[]);
    let report = executor::import(
        &exported.bytes,
        ImportMode::Overwrite,
        &mut target_store,
        &mut target.course,
        &mut target.time,
        &mut target.period,
        &mut target.draft,
    )
    .unwrap();
    assert_eq!(
        report.applied_modules,
        vec![
            MigrationModule::Database,
            MigrationModule::Preferences,
            MigrationModule::Widgets,
            MigrationModule::PersistedState
        ]
    );
    assert_eq!(report.counts.period_tables, 1);
    assert_eq!(report.counts.time_tables, 1);
    assert_eq!(report.counts.courses, 1);
    assert_eq!(report.counts.import_drafts, 1);
    assert_eq!(report.counts.pref_files, 1);
    assert_eq!(report.counts.pref_keys, 1);
    assert!(report.unknown_modules.is_empty());
}

#[test]
fn empty_prefs_files_do_not_enter_package() {
    // 空 prefs 文件不进包: 无信息量, 接收端保留自有设置。
    let daos = Daos::new();
    let mut store = FakePrefsStore::new(&["sleepy_prefs", "custom_themes"]);
    store.put_string("sleepy_prefs", "k", "v");
    let exported = executor::export(
        &[MigrationModule::Preferences].into_iter().collect(),
        &store,
        &daos.course,
        &daos.time,
        &daos.period,
        &daos.draft,
        0,
    )
    .unwrap();
    let content = package::read(&exported.bytes).unwrap();
    let files = sleepy_core::prefs::codec::decode(
        content.modules.get(&MigrationModule::Preferences).unwrap(),
    )
    .unwrap();
    assert!(files.files.contains_key("sleepy_prefs"));
    assert!(!files.files.contains_key("custom_themes"));
    let _: Option<&PrefsFileSnapshot> = files.files.get("sleepy_prefs");
}

fn zip_with_entries(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, text) in entries {
        writer
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut writer, text.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn import_failure(bytes: &[u8]) -> MigrationImportError {
    let mut store = FakePrefsStore::new(&["sleepy_prefs"]);
    let mut daos = Daos::new();
    executor::import(
        bytes,
        ImportMode::Overwrite,
        &mut store,
        &mut daos.course,
        &mut daos.time,
        &mut daos.period,
        &mut daos.draft,
    )
    .unwrap_err()
}

fn pref(store: &FakePrefsStore, key: &str) -> Option<PrefValue> {
    store.files.get("sleepy_prefs")?.get(key).cloned()
}

#[test]
fn package_without_manifest_reports_not_backup() {
    let bytes = zip_with_entries(&[("modules/database.json", "{}")]);
    assert_eq!(
        import_failure(&bytes).reason(),
        MigrationFailureReason::NotBackup
    );
}

#[test]
fn package_with_foreign_format_reports_not_backup() {
    let bytes = zip_with_entries(&[(
        "manifest.json",
        r#"{"format":"other-app","version":1,"createdAt":0,"modules":[]}"#,
    )]);
    assert_eq!(
        import_failure(&bytes).reason(),
        MigrationFailureReason::NotBackup
    );
}

#[test]
fn package_from_newer_sleepy_reports_newer_version() {
    let bytes = zip_with_entries(&[(
        "manifest.json",
        r#"{"format":"sleepy-migration","version":2,"createdAt":0,"modules":[]}"#,
    )]);
    let error = import_failure(&bytes);
    assert_eq!(error.reason(), MigrationFailureReason::NewerVersion);
    assert_eq!(error.message(), "backup made by newer Sleepy (v2)");
}

#[test]
fn unreadable_zip_and_undecodable_module_report_damaged() {
    assert_eq!(
        import_failure(b"not a zip").reason(),
        MigrationFailureReason::Damaged
    );
    let bytes = package::write(
        &IndexMap::from([(MigrationModule::Preferences, "not json".to_owned())]),
        1,
    )
    .unwrap();
    assert_eq!(
        import_failure(&bytes).reason(),
        MigrationFailureReason::Damaged
    );
}

#[test]
fn corrupt_prefs_module_leaves_database_and_prefs_untouched() {
    let mut source = Daos::new();
    TimeTableDao::insert(
        &mut source.time,
        TimeTable {
            id: 5,
            name: "t".into(),
            time_json: "[]".into(),
            created_at: 1,
            ..Default::default()
        },
    );
    CourseDao::insert(
        &mut source.course,
        Course {
            id: 101,
            ..base_course(5, "课")
        },
    );
    let snapshot = database::collect(&source.course, &source.time, &source.period, &source.draft);
    let bytes = package::write(
        &IndexMap::from([
            (MigrationModule::Database, database::encode(&snapshot)),
            (MigrationModule::Preferences, "not json".to_owned()),
        ]),
        1,
    )
    .unwrap();

    let mut target = Daos::new();
    TimeTableDao::insert(
        &mut target.time,
        TimeTable {
            name: "本机".into(),
            time_json: "[]".into(),
            created_at: 1,
            ..Default::default()
        },
    );
    CourseDao::insert(&mut target.course, base_course(1, "本机课"));
    let mut store = FakePrefsStore::new(&["sleepy_prefs"]);
    store.put_string("sleepy_prefs", "keep", "yes");

    let error = executor::import(
        &bytes,
        ImportMode::Overwrite,
        &mut store,
        &mut target.course,
        &mut target.time,
        &mut target.period,
        &mut target.draft,
    )
    .unwrap_err();
    assert_eq!(error.reason(), MigrationFailureReason::Damaged);
    assert_eq!(
        target
            .time
            .rows
            .values()
            .map(|t| t.name.clone())
            .collect::<Vec<_>>(),
        vec!["本机".to_owned()]
    );
    assert_eq!(
        target
            .course
            .rows
            .values()
            .map(|c| c.course_name.clone())
            .collect::<Vec<_>>(),
        vec!["本机课".to_owned()]
    );
    assert_eq!(store.get_string("sleepy_prefs", "keep"), Some("yes".into()));
}

#[test]
fn overwrite_import_skips_orphan_courses_and_counts_only_restorable() {
    let mut source = Daos::new();
    TimeTableDao::insert(
        &mut source.time,
        TimeTable {
            id: 5,
            name: "t".into(),
            time_json: "[]".into(),
            created_at: 1,
            ..Default::default()
        },
    );
    CourseDao::insert(
        &mut source.course,
        Course {
            id: 101,
            ..base_course(5, "课")
        },
    );
    CourseDao::insert(
        &mut source.course,
        Course {
            id: 102,
            ..base_course(77, "孤儿")
        },
    );
    let store = FakePrefsStore::new(&[]);
    let exported = executor::export(
        &[MigrationModule::Database].into_iter().collect(),
        &store,
        &source.course,
        &source.time,
        &source.period,
        &source.draft,
        0,
    )
    .unwrap();

    let mut target = Daos::new();
    let mut target_store = FakePrefsStore::new(&["sleepy_prefs"]);
    let report = executor::import(
        &exported.bytes,
        ImportMode::Overwrite,
        &mut target_store,
        &mut target.course,
        &mut target.time,
        &mut target.period,
        &mut target.draft,
    )
    .unwrap();
    assert_eq!(
        target.course.rows.keys().copied().collect::<Vec<_>>(),
        vec![101]
    );
    assert_eq!(report.counts.courses, 1);
}

#[test]
fn merge_import_remaps_table_id_keys_and_drops_unmapped_ones() {
    let mut source = Daos::new();
    TimeTableDao::insert(
        &mut source.time,
        TimeTable {
            id: 5,
            name: "t".into(),
            time_json: "[]".into(),
            created_at: 1,
            ..Default::default()
        },
    );
    let mut source_store = FakePrefsStore::new(&["sleepy_prefs"]);
    source_store.entries_mut("sleepy_prefs").extend([
        ("current_selected_table_id".to_owned(), PrefValue::long(5)),
        ("app_widget_7".to_owned(), PrefValue::long(5)),
        ("app_widget_8".to_owned(), PrefValue::long(999)),
        ("holiday_transfer_5".to_owned(), PrefValue::string("shift")),
        ("holiday_transfer_999".to_owned(), PrefValue::string("drop")),
    ]);
    let exported = executor::export(
        &[MigrationModule::Database, MigrationModule::Preferences]
            .into_iter()
            .collect(),
        &source_store,
        &source.course,
        &source.time,
        &source.period,
        &source.draft,
        0,
    )
    .unwrap();

    let mut target = Daos::new();
    let mut store = FakePrefsStore::new(&["sleepy_prefs"]);
    executor::import(
        &exported.bytes,
        ImportMode::Merge,
        &mut store,
        &mut target.course,
        &mut target.time,
        &mut target.period,
        &mut target.draft,
    )
    .unwrap();
    let new_id = *target.time.rows.keys().next().unwrap();
    assert_eq!(
        pref(&store, "current_selected_table_id"),
        Some(PrefValue::long(new_id))
    );
    assert_eq!(pref(&store, "app_widget_7"), Some(PrefValue::long(new_id)));
    assert_eq!(pref(&store, "app_widget_8"), None);
    assert_eq!(
        pref(&store, &format!("holiday_transfer_{new_id}")),
        Some(PrefValue::string("shift"))
    );
    assert_eq!(pref(&store, "holiday_transfer_5"), None);
    assert_eq!(pref(&store, "holiday_transfer_999"), None);
}

#[test]
fn merge_import_keeps_local_current_table_selection() {
    let mut source = Daos::new();
    TimeTableDao::insert(
        &mut source.time,
        TimeTable {
            id: 5,
            name: "t".into(),
            time_json: "[]".into(),
            created_at: 1,
            ..Default::default()
        },
    );
    let mut source_store = FakePrefsStore::new(&["sleepy_prefs"]);
    source_store
        .entries_mut("sleepy_prefs")
        .insert("current_selected_table_id".to_owned(), PrefValue::long(5));
    let exported = executor::export(
        &[MigrationModule::Database, MigrationModule::Preferences]
            .into_iter()
            .collect(),
        &source_store,
        &source.course,
        &source.time,
        &source.period,
        &source.draft,
        0,
    )
    .unwrap();

    let mut target = Daos::new();
    let mut store = FakePrefsStore::new(&["sleepy_prefs"]);
    store
        .entries_mut("sleepy_prefs")
        .insert("current_selected_table_id".to_owned(), PrefValue::long(42));
    executor::import(
        &exported.bytes,
        ImportMode::Merge,
        &mut store,
        &mut target.course,
        &mut target.time,
        &mut target.period,
        &mut target.draft,
    )
    .unwrap();
    assert_eq!(
        pref(&store, "current_selected_table_id"),
        Some(PrefValue::long(42))
    );
}

#[test]
fn int_keys_take_int_envelope_and_skip_values_outside_i32() {
    let incoming = PrefsFileSnapshot {
        entries: IndexMap::from([
            ("course_color_mode".to_owned(), PrefValue::long(3)),
            (
                "undo_depth".to_owned(),
                PrefValue::long(i64::from(i32::MAX) + 1),
            ),
        ]),
    };
    let mut local = IndexMap::new();
    codec::apply(&mut local, &incoming, false);
    assert_eq!(local.get("course_color_mode"), Some(&PrefValue::int(3)));
    assert!(!local.contains_key("undo_depth"));
}

#[test]
fn long_keys_take_long_envelope_from_int_input() {
    let incoming = PrefsFileSnapshot {
        entries: IndexMap::from([
            ("current_selected_table_id".to_owned(), PrefValue::int(5)),
            ("app_widget_3".to_owned(), PrefValue::int(5)),
        ]),
    };
    let mut local = IndexMap::new();
    codec::apply(&mut local, &incoming, false);
    assert_eq!(
        local.get("current_selected_table_id"),
        Some(&PrefValue::long(5))
    );
    assert_eq!(local.get("app_widget_3"), Some(&PrefValue::long(5)));
}

#[test]
fn widget_file_manifest_lists_six_files() {
    assert_eq!(codec::WIDGETS.len(), 6);
    assert!(codec::WIDGETS.contains(&"widget_today_appearance"));
    assert!(codec::WIDGETS.contains(&"widget_wide_grid"));
}
