//! 共享测试工具: 读安卓 Room 导出 schema 夹具, 对 rusqlite 连接做逐列结构断言。
//! 夹具真源: tests/fixtures/android/schemas/com.lingion.sleepy.data.AppDatabase/{10..19}.json
//! (安卓 b356e2349 导出, commit 0351bbc 入库)。

#![allow(dead_code)]

use rusqlite::Connection;
use serde_json::Value;

pub fn fixture(version: u32) -> Value {
    let path = format!(
        "{}/../../tests/fixtures/android/schemas/com.lingion.sleepy.data.AppDatabase/{}.json",
        env!("CARGO_MANIFEST_DIR"),
        version
    );
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("schema fixture {version}.json must exist: {e}"));
    serde_json::from_str::<Value>(&text).unwrap()["database"].clone()
}

#[derive(Debug, PartialEq)]
pub struct ColumnInfo {
    pub name: String,
    pub ty: String,
    pub notnull: bool,
    pub dflt: Option<String>,
    pub pk: i64,
}

pub fn table_info(conn: &Connection, table: &str) -> Vec<ColumnInfo> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .unwrap();
    let rows = stmt
        .query_map([], |r| {
            Ok(ColumnInfo {
                name: r.get(1)?,
                ty: r.get(2)?,
                notnull: r.get::<_, i64>(3)? != 0,
                dflt: r.get(4)?,
                pk: r.get(5)?,
            })
        })
        .unwrap();
    rows.map(|r| r.unwrap()).collect()
}

pub fn table_sql(conn: &Connection, table: &str) -> String {
    conn.query_row(
        "SELECT sql FROM sqlite_master WHERE type='table' AND name=?1",
        [table],
        |r| r.get(0),
    )
    .unwrap()
}

pub fn user_tables(conn: &Connection) -> Vec<String> {
    let mut stmt = conn
        .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .unwrap();
    let rows = stmt.query_map([], |r| r.get::<_, String>(0)).unwrap();
    rows.map(|r| r.unwrap()).collect()
}

/// 逐表断言: 列名/类型亲和/NOT NULL/默认值/主键(含复合顺序)/AUTOINCREMENT/索引(名/唯一/列序)/外键。
pub fn assert_schema_matches(conn: &Connection, db: &Value) {
    let entities = db["entities"].as_array().unwrap();
    let mut expected_tables: Vec<String> = entities
        .iter()
        .map(|e| e["tableName"].as_str().unwrap().to_string())
        .collect();
    expected_tables.sort();
    let mut actual = user_tables(conn);
    actual.retain(|t| t != "room_master_table");
    assert_eq!(
        actual, expected_tables,
        "entity table set must match fixture"
    );

    for entity in entities {
        let table = entity["tableName"].as_str().unwrap();
        let fields = entity["fields"].as_array().unwrap();
        let cols = table_info(conn, table);
        assert_eq!(
            cols.len(),
            fields.len(),
            "{table}: column count must match fixture"
        );
        // Room TableInfo 校验不比较列顺序(迁移追加列在表尾, 如 period_tables.comboScheduleJson);
        // 按列名对齐, 逐列比较亲和/NOT NULL/默认值。
        for field in fields {
            let name = field["columnName"].as_str().unwrap();
            let col = cols
                .iter()
                .find(|c| c.name == name)
                .unwrap_or_else(|| panic!("{table}: missing column {name}"));
            assert_eq!(
                col.ty,
                field["affinity"].as_str().unwrap(),
                "{table}.{name}: affinity"
            );
            let notnull = field
                .get("notNull")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            assert_eq!(col.notnull, notnull, "{table}.{name}: NOT NULL");
            let dflt = field
                .get("defaultValue")
                .and_then(Value::as_str)
                .map(str::to_string);
            assert_eq!(col.dflt, dflt, "{table}.{name}: DEFAULT");
        }

        // 主键列与顺序
        let mut pk_cols: Vec<&ColumnInfo> = cols.iter().filter(|c| c.pk > 0).collect();
        pk_cols.sort_by_key(|c| c.pk);
        let expected_pk: Vec<String> = entity["primaryKey"]["columnNames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        let actual_pk: Vec<String> = pk_cols.iter().map(|c| c.name.clone()).collect();
        assert_eq!(actual_pk, expected_pk, "{table}: primary key columns/order");
        let auto = entity["primaryKey"]["autoGenerate"].as_bool().unwrap();
        let sql = table_sql(conn, table);
        assert_eq!(
            sql.contains("AUTOINCREMENT"),
            auto,
            "{table}: AUTOINCREMENT presence"
        );

        // 索引(排除 PK 自动索引 origin='pk'/'u' 中由 PRIMARY KEY 约束生成的无名索引)
        let mut stmt = conn
            .prepare(&format!("PRAGMA index_list({table})"))
            .unwrap();
        let idx_rows: Vec<(String, bool, String)> = stmt
            .query_map([], |r| {
                Ok((r.get::<_, String>(1)?, r.get::<_, i64>(2)? != 0, r.get(3)?))
            })
            .unwrap()
            .map(|r| r.unwrap())
            .filter(|(_, _, origin)| origin == "c")
            .collect();
        let expected_indices = entity
            .get("indices")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        assert_eq!(
            idx_rows.len(),
            expected_indices.len(),
            "{table}: index count"
        );
        for expected in &expected_indices {
            let name = expected["name"].as_str().unwrap();
            let unique = expected["unique"].as_bool().unwrap();
            let row = idx_rows
                .iter()
                .find(|(n, _, _)| n == name)
                .unwrap_or_else(|| panic!("{table}: missing index {name}"));
            assert_eq!(row.1, unique, "{table}.{name}: uniqueness");
            let mut istmt = conn.prepare(&format!("PRAGMA index_info({name})")).unwrap();
            let icols: Vec<String> = istmt
                .query_map([], |r| r.get::<_, String>(2))
                .unwrap()
                .map(|r| r.unwrap())
                .collect();
            let expected_cols: Vec<String> = expected["columnNames"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_string())
                .collect();
            assert_eq!(icols, expected_cols, "{table}.{name}: index columns/order");
        }

        // 外键
        let mut fstmt = conn
            .prepare(&format!("PRAGMA foreign_key_list({table})"))
            .unwrap();
        let fks: Vec<(String, String, String, String, String)> = fstmt
            .query_map([], |r| {
                Ok((r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?))
            })
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        let expected_fks = entity
            .get("foreignKeys")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        assert_eq!(fks.len(), expected_fks.len(), "{table}: foreign key count");
        for expected in &expected_fks {
            let fks_for_table: Vec<&(String, String, String, String, String)> = fks
                .iter()
                .filter(|f| f.0 == expected["table"].as_str().unwrap())
                .collect();
            assert!(!fks_for_table.is_empty(), "{table}: FK target");
            let f = fks_for_table[0];
            assert_eq!(
                f.1,
                expected["columns"][0].as_str().unwrap(),
                "{table}: FK child column"
            );
            assert_eq!(
                f.2,
                expected["referencedColumns"][0].as_str().unwrap(),
                "{table}: FK parent column"
            );
            assert_eq!(
                f.4,
                expected["onDelete"].as_str().unwrap(),
                "{table}: FK ON DELETE"
            );
            assert_eq!(
                f.3,
                expected["onUpdate"].as_str().unwrap(),
                "{table}: FK ON UPDATE"
            );
        }
    }
}
