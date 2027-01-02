//! MigrationPackageCodecTest.kt + MigrationBackup manifest 契约直译 (基线 b356e2349)。
//! 失败消息逐字锁: illegal zip entry / duplicate zip entry / manifest unreadable /
//! backup ZIP unreadable / manifest.json missing / unknown backup format / backup made by newer Sleepy。

use std::io::Write;

use sleepy_core::migration::package;
use sleepy_core::migration::{Manifest, MigrationModule, MigrationModuleDeps, FORMAT, VERSION};

fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, data) in entries {
        w.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(data).unwrap();
    }
    w.finish().unwrap().into_inner()
}

/// 手工 Stored ZIP: zip 写入器会预先拒绝重名, 这里保留重名条目供读取器契约测试。
fn duplicate_entry_zip(name: &str, first: &[u8], second: &[u8]) -> Vec<u8> {
    fn u16le(out: &mut Vec<u8>, value: u16) {
        out.extend_from_slice(&value.to_le_bytes());
    }
    fn u32le(out: &mut Vec<u8>, value: u32) {
        out.extend_from_slice(&value.to_le_bytes());
    }
    let mut out = Vec::new();
    let mut central = Vec::new();
    for data in [first, second] {
        let offset = out.len() as u32;
        let crc = crc32fast::hash(data);
        u32le(&mut out, 0x0403_4b50);
        u16le(&mut out, 20);
        u16le(&mut out, 0);
        u16le(&mut out, 0);
        u16le(&mut out, 0);
        u16le(&mut out, 0);
        u32le(&mut out, crc);
        u32le(&mut out, data.len() as u32);
        u32le(&mut out, data.len() as u32);
        u16le(&mut out, name.len() as u16);
        u16le(&mut out, 0);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        u32le(&mut central, 0x0201_4b50);
        u16le(&mut central, 20);
        u16le(&mut central, 20);
        u16le(&mut central, 0);
        u16le(&mut central, 0);
        u16le(&mut central, 0);
        u16le(&mut central, 0);
        u32le(&mut central, crc);
        u32le(&mut central, data.len() as u32);
        u32le(&mut central, data.len() as u32);
        u16le(&mut central, name.len() as u16);
        u16le(&mut central, 0);
        u16le(&mut central, 0);
        u16le(&mut central, 0);
        u16le(&mut central, 0);
        u32le(&mut central, 0);
        u32le(&mut central, offset);
        central.extend_from_slice(name.as_bytes());
    }
    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    u32le(&mut out, 0x0605_4b50);
    u16le(&mut out, 0);
    u16le(&mut out, 0);
    u16le(&mut out, 2);
    u16le(&mut out, 2);
    u32le(&mut out, central_size);
    u32le(&mut out, central_offset);
    u16le(&mut out, 0);
    out
}

#[test]
fn write_and_read_preserves_manifest_and_module_json() {
    let modules = indexmap::IndexMap::from([
        (
            MigrationModule::Preferences,
            "{\"theme\":\"dark\"}".to_string(),
        ),
        (MigrationModule::Database, "{\"tables\":[]}".to_string()),
        (
            MigrationModule::PersistedState,
            "{\"drafts\":[]}".to_string(),
        ),
    ]);
    let bytes = package::write(&modules, 1234).unwrap();
    let result = package::read(&bytes).unwrap();
    assert_eq!(result.manifest.format, FORMAT);
    assert_eq!(result.manifest.version, 1);
    assert_eq!(result.manifest.created_at, 1234);
    assert_eq!(
        result.modules[&MigrationModule::Preferences],
        "{\"theme\":\"dark\"}"
    );
    assert_eq!(
        result.manifest.modules,
        vec!["database", "persisted_state", "preferences"]
    );
}

#[test]
fn unknown_module_is_reported_and_ignored() {
    let manifest = Manifest {
        created_at: 1,
        modules: vec!["future_settings".into()],
        ..Default::default()
    };
    let bytes = zip_bytes(&[
        (
            "manifest.json",
            package::encode_manifest(&manifest).as_bytes(),
        ),
        ("modules/future_settings.json", b"{\"value\":true}"),
    ]);
    let result = package::read(&bytes).unwrap();
    assert_eq!(result.unknown_modules, vec!["future_settings".to_string()]);
    assert!(result.modules.is_empty());
}

#[test]
fn invalid_bytes_are_rejected_before_import() {
    let err = package::read(b"not a zip").unwrap_err();
    assert_eq!(err.message(), "backup ZIP unreadable");
}

#[test]
fn database_selection_receives_persisted_state_dependency() {
    let resolved = MigrationModuleDeps::resolve(&[MigrationModule::Database].into_iter().collect());
    assert_eq!(
        resolved,
        [MigrationModule::Database, MigrationModule::PersistedState]
            .into_iter()
            .collect()
    );
}

#[test]
fn write_requires_at_least_one_module() {
    let err = package::write(&indexmap::IndexMap::new(), 0).unwrap_err();
    assert_eq!(err.message(), "migration package needs at least one module");
}

#[test]
fn absolute_entry_name_is_illegal() {
    let bytes = zip_bytes(&[("/manifest.json", b"{}")]);
    let err = package::read(&bytes).unwrap_err();
    assert_eq!(err.message(), "illegal zip entry: /manifest.json");
}

#[test]
fn dotdot_entry_name_is_illegal() {
    let bytes = zip_bytes(&[("modules/../evil.json", b"{}")]);
    let err = package::read(&bytes).unwrap_err();
    assert_eq!(err.message(), "illegal zip entry: modules/../evil.json");
}

#[test]
fn duplicate_entry_is_rejected() {
    // 手工容器保留重名条目: 写入器预检不能吞掉读取器的 duplicate 契约。
    let bytes = duplicate_entry_zip("modules/preferences.json", b"{}", b"{}");
    let err = package::read(&bytes).unwrap_err();
    assert_eq!(
        err.message(),
        "duplicate zip entry: modules/preferences.json"
    );
}

#[test]
fn missing_manifest_is_rejected() {
    let bytes = zip_bytes(&[("modules/preferences.json", b"{}")]);
    let err = package::read(&bytes).unwrap_err();
    assert_eq!(err.message(), "manifest.json missing");
}

#[test]
fn unreadable_manifest_is_rejected() {
    let bytes = zip_bytes(&[("manifest.json", b"not json")]);
    let err = package::read(&bytes).unwrap_err();
    assert_eq!(err.message(), "manifest unreadable");
}

#[test]
fn unknown_format_is_rejected() {
    let manifest = Manifest {
        format: "sleepy-v1".into(),
        created_at: 1,
        modules: vec![],
        ..Default::default()
    };
    let bytes = zip_bytes(&[(
        "manifest.json",
        package::encode_manifest(&manifest).as_bytes(),
    )]);
    let err = package::read(&bytes).unwrap_err();
    assert_eq!(err.message(), "unknown backup format: sleepy-v1");
}

#[test]
fn newer_version_is_rejected() {
    let manifest = Manifest {
        version: VERSION + 1,
        created_at: 1,
        modules: vec![],
        ..Default::default()
    };
    let bytes = zip_bytes(&[(
        "manifest.json",
        package::encode_manifest(&manifest).as_bytes(),
    )]);
    let err = package::read(&bytes).unwrap_err();
    assert_eq!(err.message(), "backup made by newer Sleepy (v2)");
}

#[test]
fn older_version_is_accepted() {
    let manifest = Manifest {
        version: 0,
        created_at: 1,
        modules: vec![],
        ..Default::default()
    };
    let bytes = zip_bytes(&[(
        "manifest.json",
        package::encode_manifest(&manifest).as_bytes(),
    )]);
    assert!(package::read(&bytes).is_ok());
}

#[test]
fn manifest_json_encodes_defaults_and_ignores_unknown_keys() {
    // kotlinx encodeDefaults=true: format/version 永远在文本里。
    let m = Manifest {
        created_at: 9,
        modules: vec!["database".into()],
        ..Default::default()
    };
    let text = package::encode_manifest(&m);
    assert!(text.contains("\"format\":\"sleepy-migration\""));
    assert!(text.contains("\"version\":1"));
    let decoded =
        package::decode_manifest("{\"format\":\"sleepy-migration\",\"version\":1,\"createdAt\":9,\"modules\":[\"database\"],\"future\":true}")
            .unwrap();
    assert_eq!(decoded.created_at, 9);
    assert_eq!(decoded.modules, vec!["database".to_string()]);
}

#[test]
fn module_entry_names_match_android() {
    assert_eq!(MigrationModule::Database.entry_name(), "database");
    assert_eq!(MigrationModule::Preferences.entry_name(), "preferences");
    assert_eq!(MigrationModule::Widgets.entry_name(), "widgets");
    assert_eq!(
        MigrationModule::PersistedState.entry_name(),
        "persisted_state"
    );
    assert_eq!(MigrationModule::Credentials.entry_name(), "credentials");
    assert_eq!(
        MigrationModule::from_entry_name("persisted_state"),
        Some(MigrationModule::PersistedState)
    );
    assert_eq!(MigrationModule::from_entry_name("future"), None);
    assert_eq!(
        package::module_entry_name(MigrationModule::Database),
        "modules/database.json"
    );
}

#[test]
fn manifest_module_list_in_zip_is_sorted_by_entry_name() {
    // write 的 manifest.modules 与条目写入序 = entryName 字典序 (非枚举序)。
    let modules = indexmap::IndexMap::from([
        (MigrationModule::Widgets, "{}".to_string()),
        (MigrationModule::Database, "{}".to_string()),
    ]);
    let bytes = package::write(&modules, 1).unwrap();
    let result = package::read(&bytes).unwrap();
    assert_eq!(result.manifest.modules, vec!["database", "widgets"]);
}
