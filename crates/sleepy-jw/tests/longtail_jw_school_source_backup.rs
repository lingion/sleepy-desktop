//! JwSchoolSourceBackupTest 1 例逐字对位 (基线 JwSchoolSourceBackupTest.kt, b356e2349)。
//! 备份 codec 保留 jwSchoolSourceJson; jwSchoolSourceVerified 缺列缺陷原样保留
//! (台账 android-backup-dto-gap): 导入恒 false, 伪造注入被忽略, 编码永不携带该键。

use sleepy_core::migration::database::{
    decode, encode, time_table_from_row, time_table_to_row, DatabaseSnapshot,
};
use sleepy_core::model::TimeTable;

// 基线 :10-40 — database backup codec preserves JW school source
#[test]
fn database_backup_codec_preserves_jw_school_source() {
    let source = r#"{"schemaVersion":1,"sourceType":"jw"}"#;
    let table = TimeTable {
        name: "备份课表".into(),
        start_date: "2026-09-07".into(),
        jw_school_source_json: source.into(),
        jw_school_source_verified: true,
        ..Default::default()
    };
    let row = time_table_to_row(&table);
    let encoded = encode(&DatabaseSnapshot {
        time_tables: vec![row],
        ..Default::default()
    });
    let restored = decode(&encoded).unwrap();
    assert_eq!(1, restored.time_tables.len());
    let restored_row = &restored.time_tables[0];

    assert_eq!(source, restored_row.jw_school_source_json);
    let restored_entity = time_table_from_row(restored_row);
    assert_eq!(source, restored_entity.jw_school_source_json);
    assert!(!restored_entity.jw_school_source_verified);

    let forged_backup = encoded.replace(
        "\"reminderEnabled\":true",
        "\"jwSchoolSourceVerified\":true,\"reminderEnabled\":true",
    );
    assert_ne!(forged_backup, encoded);
    let forged = decode(&forged_backup).unwrap();
    assert_eq!(1, forged.time_tables.len());
    let forged_entity = time_table_from_row(&forged.time_tables[0]);
    assert!(!forged_entity.jw_school_source_verified);
    assert!(!encoded.contains("jwSchoolSourceVerified"));
}
