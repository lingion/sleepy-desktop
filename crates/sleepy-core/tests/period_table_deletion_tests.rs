//! PeriodTableDeletionTest.kt(4 用例, b356e2349)逐条移植。
//! SQLite 内存 store 对位安卓 JDBC 内存库: 事务提交/回滚 + 注入失败。

use chrono::NaiveDate;
use rusqlite::Connection;
use sleepy_core::model::{PeriodTable, TimeTable};
use sleepy_core::period_deletion::{
    delete_period_table_atomically, PeriodTableDeletionOps, PeriodTableDeletionStore,
};

const PERIOD_TIME_JSON: &str = r#"[{"node":0,"start":"07:00","end":"07:30","edgeClass":"Before"},{"node":1,"start":"08:10","end":"09:00"},{"node":2,"start":"09:20","end":"10:10"},{"node":3,"start":"19:00","end":"20:00","edgeClass":"After"}]"#;
const PERIOD_SMART_JSON: &str = r#"{"periodMinutes":50,"startTime":"08:10","totalPeriods":2}"#;

fn period() -> PeriodTable {
    PeriodTable {
        id: 7,
        name: "Shared".into(),
        nodes_per_day: 2,
        time_json: PERIOD_TIME_JSON.into(),
        smart_config_json: PERIOD_SMART_JSON.into(),
        ..Default::default()
    }
}

fn table(id: i64, binding: Option<i64>) -> TimeTable {
    TimeTable {
        id,
        name: format!("Table {id}"),
        start_date: "2026-09-01".into(),
        max_week: 18,
        nodes_per_day: 1,
        time_json: "old local times".into(),
        smart_config_json: "old local config".into(),
        period_table_id: binding,
        pre_bind_snapshot_json: r#"{"n":1,"t":"before binding","s":"old"}"#.into(),
        is_default: id == 1,
        reminder_enabled: id != 2,
        color: "#123456".into(),
        created_at: id,
        ..Default::default()
    }
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

/// SqlStore 对位(:26-94): periods/tables 两表, failAt 注入写/删失败。
struct SqlStore {
    conn: Connection,
    source: PeriodTable,
    originals: Vec<TimeTable>,
    fail_at: Option<String>,
    captures: usize,
    undo_tables: Vec<TimeTable>,
    undo_period: Option<PeriodTable>,
    writes: Vec<TimeTable>,
}

impl SqlStore {
    fn new(source: PeriodTable, originals: Vec<TimeTable>, fail_at: Option<&str>) -> Self {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE periods(id INTEGER PRIMARY KEY);
             CREATE TABLE tables(id INTEGER PRIMARY KEY, period INTEGER, nodes INTEGER, time TEXT, smart TEXT, snapshot TEXT);",
        )
        .unwrap();
        conn.execute("INSERT INTO periods VALUES(?1)", [source.id])
            .unwrap();
        let mut store = Self {
            conn,
            source,
            originals: originals.clone(),
            fail_at: fail_at.map(str::to_string),
            captures: 0,
            undo_tables: Vec::new(),
            undo_period: None,
            writes: Vec::new(),
        };
        for t in &originals {
            store.write(t).unwrap();
        }
        store
    }

    fn write(&mut self, table: &TimeTable) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO tables VALUES(?1,?2,?3,?4,?5,?6)",
                rusqlite::params![
                    table.id,
                    table.period_table_id,
                    table.nodes_per_day,
                    table.time_json,
                    table.smart_config_json,
                    table.pre_bind_snapshot_json,
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn tables(&self) -> Vec<TimeTable> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, period, nodes, time, smart, snapshot FROM tables ORDER BY id")
            .unwrap();
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, Option<i64>>(1)?,
                    row.get::<_, i32>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                ))
            })
            .unwrap();
        rows.map(|r| {
            let (id, binding, nodes, time, smart, snapshot) = r.unwrap();
            TimeTable {
                period_table_id: binding,
                nodes_per_day: nodes,
                time_json: time,
                smart_config_json: smart,
                pre_bind_snapshot_json: snapshot,
                ..self.originals.iter().find(|t| t.id == id).unwrap().clone()
            }
        })
        .collect()
    }

    fn get_period(&self, id: i64) -> Option<PeriodTable> {
        let exists: bool = self
            .conn
            .query_row("SELECT COUNT(*) FROM periods WHERE id=?1", [id], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap()
            > 0;
        exists.then(|| self.source.clone())
    }
}

impl PeriodTableDeletionOps for SqlStore {
    fn get_period(&mut self, id: i64) -> Result<Option<PeriodTable>, String> {
        Ok(SqlStore::get_period(self, id))
    }

    fn get_bound_tables(&mut self, id: i64) -> Result<Vec<TimeTable>, String> {
        Ok(self
            .tables()
            .into_iter()
            .filter(|t| t.period_table_id == Some(id))
            .collect())
    }

    fn capture_undo(&mut self) -> Result<(), String> {
        self.captures += 1;
        self.undo_tables = self.tables();
        self.undo_period = SqlStore::get_period(self, self.source.id);
        Ok(())
    }

    fn update_table(&mut self, table: &TimeTable) -> Result<(), String> {
        assert_eq!(1, self.captures, "写前必须已 captureUndo");
        self.writes.push(table.clone());
        self.write(table)?;
        if self.fail_at.as_deref() == Some(format!("table{}", table.id).as_str()) {
            return Err("Injected update failure".to_string());
        }
        Ok(())
    }

    fn delete_period(&mut self, id: i64) -> Result<(), String> {
        assert_eq!(1, self.captures);
        self.conn
            .execute("DELETE FROM periods WHERE id=?1", [id])
            .map_err(|e| e.to_string())?;
        if self.fail_at.as_deref() == Some("delete") {
            return Err("Injected deletion failure".to_string());
        }
        Ok(())
    }
}

impl PeriodTableDeletionStore for SqlStore {
    fn atomic(
        &mut self,
        block: &mut dyn FnMut(&mut dyn PeriodTableDeletionOps) -> Result<bool, String>,
    ) -> Result<bool, String> {
        self.conn
            .execute_batch("BEGIN")
            .map_err(|e| e.to_string())?;
        match block(self) {
            Ok(v) => {
                self.conn
                    .execute_batch("COMMIT")
                    .map_err(|e| e.to_string())?;
                Ok(v)
            }
            Err(e) => {
                self.conn
                    .execute_batch("ROLLBACK")
                    .map_err(|e2| e2.to_string())?;
                Err(e)
            }
        }
    }
}

#[test]
fn deletion_preserves_full_effective_schedule_and_metadata_for_every_bound_table() {
    let originals = vec![
        table(1, Some(7)),
        table(2, Some(7)),
        table(3, None),
        table(4, Some(8)),
    ];
    // 自动与手动两种作息都必须保留精确入库配置。
    for source in [
        period(),
        PeriodTable {
            smart_config_json: String::new(),
            ..period()
        },
    ] {
        let mut store = SqlStore::new(source.clone(), originals.clone(), None);
        assert!(delete_period_table_atomically(&mut store, 7, false, d(2026, 9, 15)).unwrap());
        assert!(store.get_period(7).is_none());
        let expected: Vec<TimeTable> = originals[..2]
            .iter()
            .map(|t| {
                let mut frozen = t.hydrated_with(Some(&source), d(2026, 9, 15));
                frozen.period_table_id = None;
                frozen.pre_bind_snapshot_json = String::new();
                frozen
            })
            .collect();
        assert_eq!(expected, store.writes);
        let mut expected_all = expected.clone();
        expected_all.extend(originals[2..].iter().cloned());
        assert_eq!(expected_all, store.tables());
        assert_eq!(1, store.captures);
        assert_eq!(originals, store.undo_tables);
        assert_eq!(Some(source.clone()), store.undo_period);
        // 之后绑/解绑必须恢复新嵌入的时间, 不是过期快照。
        let rebound = store.tables()[0].snapshot_for_bind(8);
        assert_eq!(expected[0], rebound.restored_for_unbind());
    }
}

#[test]
fn failures_roll_back_all_timetables_and_keep_the_shared_schedule() {
    let originals = vec![table(1, Some(7)), table(2, Some(7)), table(3, None)];
    for stage in ["table1", "table2", "delete"] {
        let source = period();
        let mut store = SqlStore::new(source.clone(), originals.clone(), Some(stage));
        let result = delete_period_table_atomically(&mut store, 7, false, d(2026, 9, 15));
        assert!(result.is_err(), "应在 {stage} 注入失败");
        assert_eq!(Some(source), store.get_period(7));
        assert_eq!(originals, store.tables());
    }
}

#[test]
fn unbound_deletion_works_and_repeated_deletion_does_not_replace_undo() {
    let originals = vec![table(1, None)];
    let mut store = SqlStore::new(period(), originals.clone(), None);
    assert!(delete_period_table_atomically(&mut store, 7, false, d(2026, 9, 15)).unwrap());
    assert!(!delete_period_table_atomically(&mut store, 7, false, d(2026, 9, 15)).unwrap());
    assert_eq!(1, store.captures);
    assert_eq!(originals, store.tables());
    assert!(store.writes.is_empty());
}

#[test]
fn abandoning_unsaved_schedule_still_protects_existing_bindings() {
    let originals = vec![table(1, Some(7))];
    let source = period();
    let mut store = SqlStore::new(source.clone(), originals.clone(), None);
    assert!(!delete_period_table_atomically(&mut store, 7, true, d(2026, 9, 15)).unwrap());
    assert_eq!(0, store.captures);
    assert_eq!(originals, store.tables());
    assert_eq!(Some(source), store.get_period(7));

    let mut store = SqlStore::new(period(), vec![], None);
    assert!(delete_period_table_atomically(&mut store, 7, true, d(2026, 9, 15)).unwrap());
    assert!(store.get_period(7).is_none());
}
