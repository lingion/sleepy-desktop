//! MigrationExecutorTest.kt 直译 (基线 b356e2349)。
//! 文件名→信封键值 的内存版 PrefsStore; 未预置文件名按 Android 语义返回空 prefs。

use indexmap::IndexMap;

use sleepy_core::migration::executor::{self, ImportMode, MigrationPrefsStore};
use sleepy_core::migration::{package, MigrationModule};
use sleepy_core::model::{Course, ImportDraft, PeriodTable, TimeTable};
use sleepy_core::prefs::codec::{PrefValue, PrefsFileSnapshot};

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
