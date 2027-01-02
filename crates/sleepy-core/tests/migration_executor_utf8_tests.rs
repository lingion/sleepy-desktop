//! M-148 / FMT-04 + FMT-06: 导入链路的非法 UTF-8 容错与 decode 异常原样冒泡。
//! 安卓 `MigrationExecutor.import` 只校验包容器, 模块文本以 U+FFFD 进入
//! `MigrationDatabaseCodec.decode` / `MigrationPrefsCodec.decode`, 解码失败不包新异常。

use indexmap::IndexMap;
use sleepy_core::migration::database::{CourseDao, ImportDraftDao, PeriodTableDao, TimeTableDao};
use sleepy_core::migration::executor::{
    self, ImportMode, MigrationImportError, MigrationPrefsStore,
};
use sleepy_core::migration::{package, Manifest, MigrationModule, MigrationPackageException};
use sleepy_core::model::{Course, ImportDraft, PeriodTable, TimeTable};
use sleepy_core::prefs::codec::PrefValue;

const REPLACEMENT: &str = "\u{FFFD}";

#[derive(Default)]
struct MemoryPrefsStore {
    files: IndexMap<String, IndexMap<String, PrefValue>>,
}

impl MigrationPrefsStore for MemoryPrefsStore {
    fn entries(&self, file_name: &str) -> IndexMap<String, PrefValue> {
        self.files.get(file_name).cloned().unwrap_or_default()
    }
    fn entries_mut(&mut self, file_name: &str) -> &mut IndexMap<String, PrefValue> {
        self.files.entry(file_name.to_string()).or_default()
    }
}

fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
    use std::io::Write;
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, data) in entries {
        w.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(data).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn manifest_bytes(modules: &[&str]) -> Vec<u8> {
    let manifest = Manifest {
        created_at: 1,
        modules: modules.iter().map(|m| m.to_string()).collect(),
        ..Default::default()
    };
    package::encode_manifest(&manifest).into_bytes()
}

#[derive(Default)]
struct EmptyCourses;
impl CourseDao for EmptyCourses {
    fn insert(&mut self, _course: Course) -> i64 {
        0
    }
    fn insert_keep_id(&mut self, _course: Course) -> i64 {
        0
    }
    fn delete_all(&mut self) {}
    fn get_all(&self) -> Vec<Course> {
        Vec::new()
    }
}

#[derive(Default)]
struct EmptyTimeTables;
impl TimeTableDao for EmptyTimeTables {
    fn insert(&mut self, _table: TimeTable) -> i64 {
        0
    }
    fn insert_all(&mut self, _tables: Vec<TimeTable>) {}
    fn delete_all(&mut self) {}
    fn get_all(&self) -> Vec<TimeTable> {
        Vec::new()
    }
}

#[derive(Default)]
struct EmptyPeriodTables;
impl PeriodTableDao for EmptyPeriodTables {
    fn insert(&mut self, _table: PeriodTable) -> i64 {
        0
    }
    fn insert_all(&mut self, _tables: Vec<PeriodTable>) {}
    fn delete_all(&mut self) {}
    fn get_all(&self) -> Vec<PeriodTable> {
        Vec::new()
    }
}

#[derive(Default)]
struct EmptyDrafts;
impl ImportDraftDao for EmptyDrafts {
    fn upsert(&mut self, _draft: ImportDraft) {}
    fn delete_all(&mut self) {}
    fn get_all(&self) -> Vec<ImportDraft> {
        Vec::new()
    }
}

fn run_import(
    bytes: &[u8],
    store: &mut MemoryPrefsStore,
) -> Result<executor::ImportReport, MigrationImportError> {
    let mut courses = EmptyCourses;
    let mut time_tables = EmptyTimeTables;
    let mut period_tables = EmptyPeriodTables;
    let mut drafts = EmptyDrafts;
    executor::import(
        bytes,
        ImportMode::Overwrite,
        store,
        &mut courses,
        &mut time_tables,
        &mut period_tables,
        &mut drafts,
    )
}

#[test]
fn prefs_module_with_illegal_bytes_is_imported_with_fffd() {
    // FMT-04: 0xFF 在 prefs 模块文本里 → U+FFFD 进入字符串值, 导入成功。
    let mut payload =
        b"{\"files\":{\"sleepy_prefs\":{\"entries\":{\"title\":{\"type\":\"STRING\",\"string\":\"A"
            .to_vec();
    payload.push(0xFF);
    payload.extend_from_slice(b"B\"}}}}}");
    let bytes = zip_bytes(&[
        ("manifest.json", &manifest_bytes(&["preferences"])),
        ("modules/preferences.json", &payload),
    ]);

    let mut store = MemoryPrefsStore::default();
    let report = run_import(&bytes, &mut store).unwrap();
    assert_eq!(report.applied_modules, vec![MigrationModule::Preferences]);
    assert_eq!(report.counts.pref_files, 1);
    assert_eq!(report.counts.pref_keys, 1);
    assert_eq!(
        store.entries("sleepy_prefs")["title"],
        PrefValue::string(format!("A{REPLACEMENT}B"))
    );
}

#[test]
fn prefs_decode_failure_is_raw_serde_error() {
    // FMT-06: decode 失败原样抛出 serde 错误, 不再包成 prefs module unreadable。
    let bytes = zip_bytes(&[
        ("manifest.json", &manifest_bytes(&["preferences"])),
        ("modules/preferences.json", b"{not json"),
    ]);

    let mut store = MemoryPrefsStore::default();
    let error = run_import(&bytes, &mut store).unwrap_err();
    let MigrationImportError::Decode(source) = &error else {
        panic!("expected raw decode error, got {error:?}");
    };
    assert_eq!(source.line(), 1);
    assert!(store.entries("sleepy_prefs").is_empty());
}

#[test]
fn database_decode_failure_is_raw_serde_error() {
    let bytes = zip_bytes(&[
        ("manifest.json", &manifest_bytes(&["database"])),
        ("modules/database.json", b"{not json"),
    ]);

    let mut store = MemoryPrefsStore::default();
    let error = run_import(&bytes, &mut store).unwrap_err();
    let MigrationImportError::Decode(source) = &error else {
        panic!("expected raw decode error, got {error:?}");
    };
    let expected = sleepy_core::migration::database::decode("{not json").unwrap_err();
    assert_eq!(source.line(), expected.line());
    assert_eq!(error.to_string(), expected.to_string());
}

#[test]
fn package_errors_keep_package_variant_and_message() {
    let mut store = MemoryPrefsStore::default();
    let error = run_import(b"not a zip", &mut store).unwrap_err();
    let MigrationImportError::Package(package_error) = error else {
        panic!("expected package error");
    };
    assert_eq!(package_error.message(), "backup ZIP unreadable");
    let _: &MigrationPackageException = &package_error;
}
