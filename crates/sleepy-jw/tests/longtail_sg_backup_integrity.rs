//! JwSgMetadataPersistenceTest 方法 2/7 逐字对位 (基线 JwSgMetadataPersistenceTest.kt,
//! b356e2349, :33-44 与 :94-102)。其余 5 方法已由 jw-5/sjw-2/screens-5 收口, 禁重复。
//! 消费面: 数据库备份实体转换走 sleepy-core migration::database 既有 pub 面,
//! native 完整性走 core format 既有 pub 面。本文件是收口回归锁, 不新增行为。

use sleepy_core::format::{native_exporter, schedule_parser};
use sleepy_core::migration::database::{
    decode, encode, time_table_from_row, time_table_to_row, DatabaseSnapshot,
};

/// 基线 :15 metadata 原样 (合成数据, 须经真实 draft/backup codec 存活且不得沾染默认值)。
const METADATA: &str = r#"{"schemaVersion":1,"adapter":{"schoolId":"UJS","adapterId":"UJS_02","name":"研究生","category":"研究生","importUrl":"https://example.edu.cn/yjs"},"config":{"semesterStartDate":null,"semesterTotalWeeks":24,"defaultClassDuration":50,"defaultBreakDuration":0,"firstDayOfWeek":7}}"#;

// 基线 :33-44 — database backup and entity conversion preserve source metadata
#[test]
fn database_backup_and_entity_conversion_preserve_source_metadata() {
    let backup = serde_json::json!({
        "timeTables": [{
            "id": 5,
            "name": "回归课表",
            "startDate": "2026-09-07",
            "timeJson": "[]",
            "createdAt": 1,
            "importSourceJson": METADATA,
        }],
    });
    let decoded = decode(&backup.to_string()).unwrap();
    assert_eq!(1, decoded.time_tables.len());
    let mut entity = time_table_from_row(&decoded.time_tables[0]);
    entity.name = "副本".into();
    let entity_roundtrip = time_table_to_row(&entity);
    let encoded_text = encode(&DatabaseSnapshot {
        time_tables: vec![entity_roundtrip],
        ..Default::default()
    });
    let encoded: serde_json::Value = serde_json::from_str(&encoded_text).unwrap();
    let table = &encoded["timeTables"][0];
    assert_eq!("副本", table["name"].as_str().unwrap());
    assert_eq!(METADATA, table["importSourceJson"].as_str().unwrap());
}

// 基线 :94-102 — native integrity still detects a changed provenance record
#[test]
fn native_integrity_still_detects_a_changed_provenance_record() {
    let mut metadata: serde_json::Value = serde_json::from_str(METADATA).unwrap();
    metadata["adapter"]["name"] = serde_json::json!("入口Ａ");
    let source = metadata.to_string();
    let exported =
        native_exporter::export_file("回归", "2026-09-07", 24, 12, "", &[], None, &source, "");
    let modified = exported.replace("入口Ａ", "入口A");
    assert_ne!(exported, modified);
    let result = schedule_parser::parse(&modified, 0, "#FF6750A4").unwrap();
    assert!(
        result.warnings.iter().any(|w| w.contains("完整性校验")),
        "篡改 provenance 后必须报完整性警告: {:?}",
        result.warnings
    );
}
