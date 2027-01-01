//! NewTableImportTest.kt(5 用例)逐条移植。
//! rusqlite 内存 SqlStore 复刻基线测试替身: BEGIN/COMMIT/ROLLBACK 事务 +
//! failAt 故障注入(period/table/courses/default 四个写入点)+ captureUndo 先于写入。

use indexmap::IndexMap;
use sleepy_core::model::{Course, PeriodTable, TimeTable};
use sleepy_jw::pipeline::new_table::{
    import_name_key, import_new_table_atomically, known_name_to_group_id, normalized_import_groups,
    NewTableImportStore,
};

struct SqlStore {
    conn: rusqlite::Connection,
    fail_at: Option<&'static str>,
    captured: bool,
}

impl SqlStore {
    fn new(fail_at: Option<&'static str>) -> Self {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE periods(id INTEGER PRIMARY KEY, time TEXT);
             CREATE TABLE tables(id INTEGER PRIMARY KEY, period INTEGER, selected INTEGER);
             CREATE TABLE courses(id INTEGER PRIMARY KEY, tableId INTEGER, groupId TEXT);
             INSERT INTO periods VALUES(7,'original');
             INSERT INTO tables VALUES(1,7,1);
             INSERT INTO courses VALUES(1,1,'old');",
        )
        .unwrap();
        Self {
            conn,
            fail_at,
            captured: false,
        }
    }
    fn scalar(&self, sql: &str) -> String {
        // 对位安卓 cursor.getString(0): SQLite 把 INTEGER 列值转文本返回。
        self.conn
            .query_row(sql, [], |r| match r.get::<_, String>(0) {
                Ok(s) => Ok(s),
                Err(rusqlite::Error::InvalidColumnType(_, _, rusqlite::types::Type::Integer)) => {
                    r.get::<_, i64>(0).map(|v| v.to_string())
                }
                Err(e) => Err(e),
            })
            .unwrap()
    }
    fn injected(&self, stage: &str) -> Result<(), String> {
        if self.fail_at == Some(stage) {
            Err("injected".to_string())
        } else {
            Ok(())
        }
    }
}

impl NewTableImportStore for SqlStore {
    fn atomic<T>(&mut self, block: impl FnOnce(&mut Self) -> Result<T, String>) -> Result<T, String>
    where
        Self: Sized,
    {
        self.conn.execute_batch("BEGIN").unwrap();
        match block(self) {
            Ok(v) => {
                self.conn.execute_batch("COMMIT").unwrap();
                Ok(v)
            }
            Err(e) => {
                self.conn.execute_batch("ROLLBACK").unwrap();
                Err(e)
            }
        }
    }
    fn period_exists(&mut self, id: i64) -> bool {
        self.scalar(&format!("SELECT COUNT(*) FROM periods WHERE id={id}")) == "1"
    }
    fn capture_undo(&mut self) {
        self.captured = true;
    }
    fn insert_period(&mut self, period: PeriodTable, _table_name: &str) -> Result<i64, String> {
        assert!(self.captured, "Undo must precede the first period write");
        self.conn
            .execute("INSERT INTO periods(time) VALUES(?1)", [&period.time_json])
            .unwrap();
        self.injected("period")?;
        Ok(self.conn.last_insert_rowid())
    }
    fn insert_table(&mut self, table: TimeTable) -> Result<i64, String> {
        assert!(self.captured, "Undo must precede the first timetable write");
        let period = table.period_table_id.expect("insertTable 必须携带作息绑定");
        self.conn
            .execute("INSERT INTO tables(period,selected) VALUES(?1,0)", [period])
            .unwrap();
        self.injected("table")?;
        Ok(self.conn.last_insert_rowid())
    }
    fn insert_courses(&mut self, courses: Vec<Course>) -> Result<(), String> {
        for c in &courses {
            self.conn
                .execute(
                    "INSERT INTO courses(tableId,groupId) VALUES(?1,?2)",
                    rusqlite::params![c.table_id, c.group_id],
                )
                .unwrap();
        }
        self.injected("courses")
    }
    fn set_default(&mut self, id: i64) -> Result<(), String> {
        self.conn
            .execute_batch(&format!(
                "UPDATE tables SET selected=CASE WHEN id={id} THEN 1 ELSE 0 END"
            ))
            .unwrap();
        self.injected("default")
    }
    // 基线 SqlStore 不覆写 tableCount() — 走接口默认 0(isFirst=true), 此处同构。
}

fn course(group: &str) -> Course {
    Course {
        group_id: group.to_string(),
        table_id: 1,
        course_name: " Same  Name ".to_string(),
        day: 1,
        start_node: 1,
        step: 1,
        start_week: 1,
        end_week: 20,
        color: "#123456".to_string(),
        ..Course::default()
    }
}

fn apply(store: &mut SqlStore, binding: Option<i64>, keep: bool) -> Result<i64, String> {
    import_new_table_atomically(
        store,
        TimeTable {
            name: "new".into(),
            start_date: "2026-09-07".into(),
            ..TimeTable::default()
        },
        vec![course("a"), course("b")],
        Some(PeriodTable {
            name: "new".into(),
            time_json: "confirmed".into(),
            ..PeriodTable::default()
        }),
        binding,
        keep,
    )
}

#[test]
fn capture_runs_before_first_write_for_private_and_shared_schedules() {
    for binding in [None, Some(7)] {
        let mut s = SqlStore::new(None);
        apply(&mut s, binding, false).unwrap();
        assert!(s.captured);
    }
}

#[test]
fn rollback_after_every_write_preserves_all_tables_and_default() {
    for stage in ["period", "table", "courses", "default"] {
        let mut s = SqlStore::new(Some(stage));
        assert!(apply(&mut s, None, false).is_err(), "必须在 {stage} 失败");
        assert_eq!(s.scalar("SELECT COUNT(*) FROM periods"), "1");
        assert_eq!(s.scalar("SELECT COUNT(*) FROM tables"), "1");
        assert_eq!(s.scalar("SELECT COUNT(*) FROM courses"), "1");
        assert_eq!(s.scalar("SELECT id FROM tables WHERE selected=1"), "1");
    }
}

#[test]
fn explicit_binding_is_not_copied_or_overwritten() {
    let mut s = SqlStore::new(None);
    let id = apply(&mut s, Some(7), false).unwrap();
    assert_eq!(s.scalar("SELECT COUNT(*) FROM periods"), "1");
    assert_eq!(s.scalar("SELECT time FROM periods WHERE id=7"), "original");
    assert_eq!(
        s.scalar(&format!("SELECT period FROM tables WHERE id={id}")),
        "7"
    );
    assert_eq!(
        s.scalar("SELECT id FROM tables WHERE selected=1"),
        id.to_string()
    );
}

#[test]
fn confirmed_private_schedule_and_group_policy_are_preserved() {
    for keep in [false, true] {
        let mut s = SqlStore::new(None);
        let id = apply(&mut s, None, keep).unwrap();
        assert_eq!(
            s.scalar(&format!(
                "SELECT time FROM periods WHERE id=(SELECT period FROM tables WHERE id={id})"
            )),
            "confirmed"
        );
        assert_eq!(
            s.scalar(&format!(
                "SELECT COUNT(DISTINCT groupId) FROM courses WHERE tableId={id}"
            )),
            if keep { "2" } else { "1" }
        );
    }
}

#[test]
fn deleted_explicit_binding_fails_before_any_write() {
    let mut s = SqlStore::new(None);
    assert!(apply(&mut s, Some(99), false).is_err());
    assert_eq!(s.scalar("SELECT COUNT(*) FROM periods"), "1");
    assert_eq!(s.scalar("SELECT COUNT(*) FROM tables"), "1");
}

// ---- importNameKey / normalizedImportGroups / knownNameToGroupId 附加契约 ----

#[test]
fn import_name_key_trims_collapses_whitespace_and_casefolds() {
    assert_eq!(import_name_key(" Same  Name "), "same name");
    assert_ne!(import_name_key("Same Name"), import_name_key("Other"));
}

#[test]
fn roster_group_id_wins_over_row_group_id_and_uuid_fills_blank() {
    let mut roster = IndexMap::new();
    roster.insert("same name".to_string(), "roster-g".to_string());
    let rows = vec![
        course("a"),
        course("b"),
        Course {
            course_name: "Other".into(),
            group_id: "  ".into(),
            ..Course::default()
        },
    ];
    let out = normalized_import_groups(&rows, &roster);
    assert_eq!(out[0].group_id, "roster-g");
    assert_eq!(out[1].group_id, "roster-g");
    assert!(
        !out[2].group_id.trim().is_empty(),
        "空白组 id 必须补新 UUID"
    );
    // 无 roster 时行自带组 id 优先且同名共享。
    let out2 = normalized_import_groups(&rows, &IndexMap::new());
    assert_eq!(out2[0].group_id, "a");
    assert_eq!(out2[1].group_id, "a");
}

#[test]
fn known_name_map_is_first_wins_by_feed_order_and_skips_blank_groups() {
    let rows = vec![
        course("first"),
        course("second"),
        Course {
            course_name: "Blank".into(),
            group_id: " ".into(),
            ..Course::default()
        },
    ];
    let map = known_name_to_group_id(&rows);
    assert_eq!(map.get("same name").map(String::as_str), Some("first"));
    assert!(!map.contains_key("blank"));
}
