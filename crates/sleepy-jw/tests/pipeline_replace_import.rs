//! 覆盖导入数据层: CourseUpdateRepositoryTest.kt(仓储用例) 与 ImportPreviewTest.kt(预填用例)
//! 逐条移植到 replace_table_with_import / replace_prefill / replaced_max_week。
//! 仓储替身沿用 pipeline_preview.rs 的 MemStore: 失败回滚由快照保证, 撤销快照只计数。

use chrono::NaiveDate;

use sleepy_core::format::native_parser::ParseResult;
use sleepy_core::format::schedule_parser::{self, AUTO_COLOR};
use sleepy_core::model::{Course, PeriodTable, TimeTable};
use sleepy_core::time_table::{build_time_json_from_rows, parse_time_slot_rows, TimeSlotRow};
use sleepy_jw::pipeline::preview::{
    effective_period_table, replace_prefill, replace_table_with_import, replaced_max_week,
    ScheduleImportStore,
};

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 9, 7).unwrap()
}

fn slot(node: i32, start: &str, end: &str) -> TimeSlotRow {
    TimeSlotRow {
        node,
        start: start.to_string(),
        end: end.to_string(),
        edge_class: None,
    }
}

fn slots() -> String {
    build_time_json_from_rows(&[slot(1, "08:00", "08:45"), slot(2, "09:00", "09:45")])
}

fn day_slots() -> String {
    let rows: Vec<TimeSlotRow> = (1..=14)
        .map(|node| {
            slot(
                node,
                &format!("{:02}:00", node + 7),
                &format!("{:02}:45", node + 7),
            )
        })
        .collect();
    build_time_json_from_rows(&rows)
}

fn other_slots() -> String {
    let rows: Vec<TimeSlotRow> = (1..=14)
        .map(|node| {
            slot(
                node,
                &format!("{:02}:05", node + 7),
                &format!("{:02}:50", node + 7),
            )
        })
        .collect();
    build_time_json_from_rows(&rows)
}

fn course(name: &str, group: &str, day: i32) -> Course {
    Course {
        group_id: group.to_string(),
        table_id: 0,
        course_name: name.to_string(),
        day,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        color: String::new(),
        ..Course::default()
    }
}

fn table(id: i64, name: &str) -> TimeTable {
    TimeTable {
        id,
        name: name.to_string(),
        start_date: "2026-09-07".to_string(),
        max_week: 20,
        nodes_per_day: 2,
        time_json: slots(),
        ..TimeTable::default()
    }
}

fn imported() -> TimeTable {
    TimeTable {
        name: "Imported".to_string(),
        start_date: "2027-03-01".to_string(),
        max_week: 18,
        nodes_per_day: 2,
        time_json: slots(),
        ..TimeTable::default()
    }
}

// ---- 内存 Store(测试替身: 真实 Vec 状态 + 事务快照回滚) ----

#[derive(Default)]
struct MemStore {
    tables: Vec<TimeTable>,
    courses: Vec<Course>,
    periods: Vec<PeriodTable>,
    next_id: i64,
    undo_captured: usize,
}

impl MemStore {
    fn new() -> Self {
        Self {
            next_id: 100,
            ..Self::default()
        }
    }
    fn alloc(&mut self) -> i64 {
        self.next_id += 1;
        self.next_id
    }
}

impl ScheduleImportStore for MemStore {
    fn atomic<T>(&mut self, block: impl FnOnce(&mut Self) -> Result<T, String>) -> Result<T, String>
    where
        Self: Sized,
    {
        let snapshot = (
            self.tables.clone(),
            self.courses.clone(),
            self.periods.clone(),
            self.next_id,
        );
        let result = block(self);
        if result.is_err() {
            self.tables = snapshot.0;
            self.courses = snapshot.1;
            self.periods = snapshot.2;
            self.next_id = snapshot.3;
        }
        result
    }
    fn capture_undo(&mut self) {
        self.undo_captured += 1;
    }
    fn get_table(&mut self, id: i64) -> Option<TimeTable> {
        self.tables.iter().find(|t| t.id == id).cloned()
    }
    fn get_courses(&mut self, table_id: i64) -> Vec<Course> {
        self.courses
            .iter()
            .filter(|c| c.table_id == table_id)
            .cloned()
            .collect()
    }
    fn get_all_courses(&mut self) -> Vec<Course> {
        self.courses.clone()
    }
    fn get_all_tables(&mut self) -> Vec<TimeTable> {
        self.tables.clone()
    }
    fn get_all_period_tables(&mut self) -> Vec<PeriodTable> {
        self.periods.clone()
    }
    fn get_period(&mut self, id: i64) -> Option<PeriodTable> {
        self.periods.iter().find(|p| p.id == id).cloned()
    }
    fn insert_table(&mut self, mut table: TimeTable) -> Result<i64, String> {
        table.id = self.alloc();
        self.tables.push(table.clone());
        Ok(table.id)
    }
    fn insert_courses(&mut self, courses: &[Course]) -> Result<(), String> {
        for c in courses {
            let mut c = c.clone();
            c.id = self.alloc();
            self.courses.push(c);
        }
        Ok(())
    }
    fn insert_period_table(&mut self, mut period: PeriodTable) -> Result<i64, String> {
        period.id = self.alloc();
        self.periods.push(period.clone());
        Ok(period.id)
    }
    fn update_table(&mut self, table: TimeTable) -> Result<(), String> {
        if let Some(t) = self.tables.iter_mut().find(|t| t.id == table.id) {
            *t = table;
        }
        Ok(())
    }
    fn update_period(&mut self, period: PeriodTable) -> Result<(), String> {
        if let Some(p) = self.periods.iter_mut().find(|p| p.id == period.id) {
            *p = period;
        }
        Ok(())
    }
    fn delete_courses(&mut self, ids: &[i64]) -> Result<(), String> {
        self.courses.retain(|c| !ids.contains(&c.id));
        Ok(())
    }
    fn update_courses(&mut self, courses: &[Course]) -> Result<(), String> {
        for c in courses {
            if let Some(row) = self.courses.iter_mut().find(|r| r.id == c.id) {
                *row = c.clone();
            }
        }
        Ok(())
    }
    fn set_default(&mut self, id: i64) -> Result<(), String> {
        for t in &mut self.tables {
            t.is_default = t.id == id;
        }
        Ok(())
    }
    fn now_millis(&mut self) -> i64 {
        1_700_000_000_000
    }
}

/// 表 1 是要被覆盖的课表(含一门 Math, 组 math); 表 2 是默认表, 覆盖后默认应切到表 1。
fn seeded() -> MemStore {
    let mut store = MemStore::new();
    store.tables.push(table(1, "Local"));
    store.tables.push(TimeTable {
        is_default: true,
        ..table(2, "Other")
    });
    store.courses.push(Course {
        id: 10,
        table_id: 1,
        ..course("Math", "math", 1)
    });
    store.courses.push(Course {
        id: 20,
        table_id: 2,
        ..course("Physics", "physics", 2)
    });
    store
}

fn replace(
    store: &mut MemStore,
    imported: TimeTable,
    courses: Vec<Course>,
    period: Option<PeriodTable>,
    bind: Option<i64>,
    backup: Option<&str>,
) -> Result<(), String> {
    replace_table_with_import(
        store,
        1,
        imported,
        courses,
        period,
        bind,
        false,
        backup,
        today(),
    )
}

fn table_named<'a>(store: &'a MemStore, id: i64) -> &'a TimeTable {
    store.tables.iter().find(|t| t.id == id).unwrap()
}

fn course_names(store: &MemStore, table_id: i64) -> Vec<String> {
    let mut names: Vec<String> = store
        .courses
        .iter()
        .filter(|c| c.table_id == table_id)
        .map(|c| c.course_name.clone())
        .collect();
    names.sort();
    names
}

#[test]
fn replacing_import_swaps_contents_and_keeps_identity() {
    let mut store = seeded();
    store.tables[0].color = "#FF123456".to_string();
    store.tables[0].reminder_enabled = true;
    store.tables[0].jw_school_source_json = "school".to_string();
    store.tables[0].jw_school_source_verified = true;
    let period = PeriodTable {
        name: "Imported".to_string(),
        time_json: slots(),
        nodes_per_day: 2,
        ..PeriodTable::default()
    };
    replace(
        &mut store,
        imported(),
        vec![course("Math", "", 4), course("Art", "", 1)],
        Some(period),
        None,
        Some("Before import"),
    )
    .unwrap();

    let after = table_named(&store, 1).clone();
    assert_eq!("Imported", after.name);
    assert_eq!("2027-03-01", after.start_date);
    assert_eq!(18, after.max_week);
    assert_eq!("#FF123456", after.color);
    assert!(after.reminder_enabled);
    assert!(!after.jw_school_source_verified, "覆盖后的课程不再来自学校");
    let bound = effective_period_table(&mut store, 1).unwrap();
    assert_eq!(slots(), bound.time_json);
    assert!(table_named(&store, 1).is_default);
    assert!(!table_named(&store, 2).is_default);

    let courses = store
        .courses
        .iter()
        .filter(|c| c.table_id == 1)
        .collect::<Vec<_>>();
    let mut names: Vec<&str> = courses.iter().map(|c| c.course_name.as_str()).collect();
    names.sort();
    assert_eq!(vec!["Art", "Math"], names);
    let math = courses.iter().find(|c| c.course_name == "Math").unwrap();
    assert_eq!("math", math.group_id, "同名课程沿用原来的组");

    let backups: Vec<&TimeTable> = store
        .tables
        .iter()
        .filter(|t| t.name.starts_with("Before import"))
        .collect();
    assert_eq!(1, backups.len());
    assert_eq!(vec!["Math".to_string()], {
        store
            .courses
            .iter()
            .filter(|c| c.table_id == backups[0].id)
            .map(|c| c.course_name.clone())
            .collect::<Vec<_>>()
    });
    assert_eq!("2026-09-07", backups[0].start_date);
    assert_eq!(1, store.undo_captured);
}

#[test]
fn replacing_import_rebinds_without_editing_the_shared_schedule() {
    let mut store = seeded();
    let shared = PeriodTable {
        id: 7,
        name: "Shared".to_string(),
        time_json: slots(),
        nodes_per_day: 2,
        ..PeriodTable::default()
    };
    store.periods.push(shared.clone());
    store.tables[0].period_table_id = Some(7);

    let local = TimeTable {
        name: "Local".to_string(),
        period_table_id: Some(7),
        ..imported()
    };
    replace(
        &mut store,
        local,
        vec![course("Math", "", 1)],
        None,
        Some(7),
        None,
    )
    .unwrap();
    assert_eq!("名称没变时不加后缀", "Local", table_named(&store, 1).name);
    assert_eq!(vec![shared.clone()], store.periods);

    let other_period = PeriodTable {
        name: "Imported".to_string(),
        time_json: slots(),
        nodes_per_day: 2,
        ..PeriodTable::default()
    };
    replace(
        &mut store,
        imported(),
        vec![course("Math", "", 1)],
        Some(other_period),
        None,
        None,
    )
    .unwrap();
    assert_eq!(
        shared,
        store.periods.iter().find(|p| p.id == 7).unwrap().clone()
    );
    assert_ne!(Some(7), table_named(&store, 1).period_table_id);
    assert_eq!("没有选备份就不留副本", 2, store.tables.len());
}

#[test]
fn rejected_replacement_leaves_the_timetable_untouched() {
    let rejected: Vec<Vec<Course>> = vec![
        Vec::new(),
        vec![Course {
            start_node: 9,
            step: 1,
            ..course("Math", "", 1)
        }],
    ];
    for courses in rejected {
        let mut store = seeded();
        let before_courses = store.courses.clone();
        let before_name = table_named(&store, 1).name.clone();
        let result = replace(
            &mut store,
            imported(),
            courses,
            None,
            None,
            Some("Before import"),
        );
        assert!(
            result.is_err(),
            "An import without courses or class times must be rejected"
        );
        assert_eq!(before_name, table_named(&store, 1).name);
        assert_eq!(before_courses, store.courses);
        assert_eq!(2, store.tables.len());
        assert_eq!(0, store.undo_captured);
    }
}

// ---- ImportPreviewTest: 覆盖预填 ----

fn parsed(courses: Vec<Course>) -> ParseResult {
    ParseResult {
        table_name: "Imported".to_string(),
        start_date: "2026-09-07".to_string(),
        courses,
        time_json: String::new(),
        nodes_per_day: 0,
        dropped_lines: Vec::new(),
        warnings: Vec::new(),
        max_week: 0,
        group_ids_authoritative: false,
        period_table: None,
        import_source_json: String::new(),
        combo_schedule_json: String::new(),
        jw_school_source_json: String::new(),
        undeclared: Default::default(),
    }
}

fn current() -> TimeTable {
    TimeTable {
        id: 42,
        name: "Mine".to_string(),
        start_date: "2026-09-07".to_string(),
        time_json: day_slots(),
        ..TimeTable::default()
    }
}

#[test]
fn replacing_keeps_whatever_the_import_does_not_declare() {
    let prefill = replace_prefill(
        &parsed(vec![course("New", "", 1)]),
        &current(),
        None,
        today(),
    );
    assert_eq!(
        parse_time_slot_rows(&day_slots()),
        parse_time_slot_rows(&prefill.time_json)
    );
    assert_eq!(None, prefill.bind_period_table_id);
}

#[test]
fn placeholders_filled_in_by_the_parser_never_replace_the_timetables_own_values() {
    let target = TimeTable {
        start_date: "2020-02-17".to_string(),
        ..current()
    };
    let row = r#"{"name":"高数","day":1,"startNode":1,"step":2,"startWeek":1,"endWeek":8}"#;
    let formats: Vec<(&str, String)> = vec![
        ("文本", "高数\t张三\tA101\t1\t1-2\t1-8\t0".to_string()),
        (
            "CSV",
            "课程,教师,教室,星期,节次,周次\n高数,张三,A101,1,1-2,1-8".to_string(),
        ),
        (
            "HTML",
            "<table><tr><td>课程</td><td>教师</td><td>教室</td><td>星期</td><td>节次</td><td>周次</td></tr>\
             <tr><td>高数</td><td>张三</td><td>A101</td><td>1</td><td>1-2</td><td>1-8</td></tr></table>"
                .to_string(),
        ),
        ("JSON", format!(r#"{{"courses":[{row}]}}"#)),
        ("sleepy-v1", "#sleepy-v1\nC高数|1|0|1-8".to_string()),
    ];
    for (format, text) in formats {
        let incoming = schedule_parser::parse(&text, 0, AUTO_COLOR).unwrap();
        assert_eq!(8, incoming.courses.last().unwrap().end_week, "{format}");
        let prefill = replace_prefill(&incoming, &target, None, today());
        assert_eq!(
            ("Mine".to_string(), "2020-02-17".to_string()),
            (prefill.table_name.clone(), prefill.start_date.clone()),
            "{format}"
        );
        assert_eq!(25, replaced_max_week(&incoming, 25), "{format}");
        assert_eq!(
            8,
            replaced_max_week(&incoming, 5),
            "{format}: 课程更长时仍要延长"
        );
    }

    let declared = schedule_parser::parse(
        &format!(r#"{{"name":"新学期","startDate":"2027-03-01","tableInfo":{{"maxWeek":18}},"courses":[{row}]}}"#),
        0,
        AUTO_COLOR,
    )
    .unwrap();
    let prefill = replace_prefill(&declared, &target, None, today());
    assert_eq!(
        ("新学期".to_string(), "2027-03-01".to_string()),
        (prefill.table_name, prefill.start_date)
    );
    assert_eq!(18, replaced_max_week(&declared, 25));
}

#[test]
fn a_calendar_file_keeps_the_start_date_its_week_numbers_are_counted_from() {
    let ics = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:高数\nDTSTART;TZID=Asia/Shanghai:20260907T080000\n\
               DTEND;TZID=Asia/Shanghai:20260907T094500\nRRULE:FREQ=WEEKLY;UNTIL=20261026T160000Z;INTERVAL=1\n\
               LOCATION:A101 张三\nDESCRIPTION:第1-2节\\nA101\\n张三\nEND:VEVENT\nEND:VCALENDAR";
    let incoming = schedule_parser::parse(ics, 0, AUTO_COLOR).unwrap();
    let target = TimeTable {
        start_date: "2020-02-17".to_string(),
        ..current()
    };
    let prefill = replace_prefill(&incoming, &target, None, today());
    assert_eq!(
        ("Mine".to_string(), "2026-09-07".to_string()),
        (prefill.table_name, prefill.start_date)
    );
}

#[test]
fn replacing_unbinds_the_shared_schedule_only_for_different_class_times() {
    let shared = PeriodTable {
        id: 7,
        name: "Shared".to_string(),
        time_json: slots(),
        nodes_per_day: 14,
        ..PeriodTable::default()
    };
    let incoming = parsed(vec![course("New", "", 1)]);

    assert_eq!(
        Some(7),
        replace_prefill(&incoming, &current(), Some(&shared), today()).bind_period_table_id
    );
    let same_times = ParseResult {
        time_json: slots(),
        ..incoming.clone()
    };
    assert_eq!(
        Some(7),
        replace_prefill(&same_times, &current(), Some(&shared), today()).bind_period_table_id
    );
    let changed_times = ParseResult {
        time_json: other_slots(),
        ..incoming.clone()
    };
    let changed = replace_prefill(&changed_times, &current(), Some(&shared), today());
    assert_eq!(None, changed.bind_period_table_id);
    assert_eq!(
        "08:05",
        parse_time_slot_rows(&changed.time_json)
            .first()
            .unwrap()
            .start
    );
    assert_eq!("Imported", changed.table_name);
}

#[test]
fn replacing_keeps_a_seasonal_schedule_bound_when_the_import_carries_todays_times() {
    let seasonal = PeriodTable {
        id: 7,
        name: "Seasonal".to_string(),
        time_json: slots(),
        nodes_per_day: 14,
        combo_schedule_json: r#"{"name":"s","publicSchedules":[{"name":"all","startDate":"2000-01-01","endDate":"2099-12-31","timeSlots":[{"number":1,"startTime":"08:10","endTime":"08:50"}]}]}"#
            .to_string(),
        ..PeriodTable::default()
    };
    let today_json = seasonal.effective_time_json(today());
    assert_eq!(
        "08:10",
        parse_time_slot_rows(&today_json).first().unwrap().start
    );
    let incoming = ParseResult {
        time_json: today_json,
        ..parsed(vec![course("New", "", 1)])
    };

    let kept = replace_prefill(&incoming, &current(), Some(&seasonal), today());
    assert_eq!(Some(7), kept.bind_period_table_id);
    assert_eq!(slots(), kept.time_json, "基础作息不能被当季时间顶掉");
    let other = ParseResult {
        time_json: other_slots(),
        ..parsed(vec![course("New", "", 1)])
    };
    assert_eq!(
        None,
        replace_prefill(&other, &current(), Some(&seasonal), today()).bind_period_table_id
    );
}
