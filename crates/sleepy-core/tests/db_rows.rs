//! 实体 DB 行往返契约(core-1): 单字段派生写双列、全列无损。
//! 契约锚: CourseEntity.kt:96-98 同步契约 + 19.json 列集。

use sleepy_core::model::{Course, TimeTable};

fn course(start_week: i32, end_week: i32, ty: i32) -> Course {
    Course {
        id: 0,
        group_id: String::new(),
        table_id: 0,
        course_name: "test".into(),
        day: 1,
        start_node: 1,
        step: 1,
        start_week,
        end_week,
        week_type: ty,
        color: "#FF6750A4".into(),
        ..Course::default()
    }
}

// ---- DB 行往返 ----

#[test]
fn course_row_round_trip_preserves_every_column() {
    let conn = sleepy_core::db::open_memory().unwrap();
    conn.execute(
        "INSERT INTO time_tables (id, name, startDate, maxWeek, nodesPerDay, timeJson, color, isDefault, smartConfigJson, createdAt)
         VALUES (1, 'T', '2026-09-07', 20, 12, '[]', '#FF6750A4', 0, '', 0)",
        [],
    )
    .unwrap();
    let mut c = course(3, 9, 3);
    c.table_id = 1;
    c.group_id = "g1".into();
    c.course_name = "高等数学".into();
    c.teacher = "王老师".into();
    c.room = "教3-101".into();
    c.note = "备注".into();
    c.alias = "高数".into();
    c.start_node = 3;
    c.step = 2;
    c.color_mode = 2;
    c.own_time = true;
    c.is_irregular_node = true;
    c.start_time = "08:00".into();
    c.end_time = "09:40".into();
    c.credit = 4.0;
    c.level = 1;
    c.fixed_date = Some("2026-10-11".into());
    c.selected_weeks = "3,5,7,8,9".into();
    let id = sleepy_core::db::insert_course(&conn, &c).unwrap();
    let back = sleepy_core::db::get_course(&conn, id).unwrap();
    assert_eq!(back.id, id);
    assert_eq!(back.group_id, c.group_id);
    assert_eq!(back.course_name, c.course_name);
    assert_eq!(back.teacher, c.teacher);
    assert_eq!(back.room, c.room);
    assert_eq!(back.note, c.note);
    assert_eq!(back.alias, c.alias);
    assert_eq!(back.start_node, c.start_node);
    assert_eq!(back.step, c.step);
    assert_eq!(back.week_type, c.week_type);
    assert_eq!(back.color_mode, c.color_mode);
    assert_eq!(back.own_time, c.own_time);
    assert_eq!(back.is_irregular_node, c.is_irregular_node);
    assert_eq!(back.start_time, c.start_time);
    assert_eq!(back.end_time, c.end_time);
    assert_eq!(back.credit, c.credit);
    assert_eq!(back.level, c.level);
    assert_eq!(back.fixed_date, c.fixed_date);
    assert_eq!(back.selected_weeks, c.selected_weeks);
    // 写库时 ownTime/isIrregularTime 同值落列
    let irr: i64 = conn
        .query_row(
            "SELECT isIrregularTime FROM courses WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(irr, 1, "单字段派生写双列, 永不漂移");
}

#[test]
fn time_table_row_round_trip_preserves_binding_columns() {
    let conn = sleepy_core::db::open_memory().unwrap();
    let mut t = TimeTable {
        name: "正式课表".into(),
        start_date: "2026-02-23".into(),
        created_at: 42,
        ..TimeTable::default()
    };
    t.period_table_id = Some(9);
    t.pre_bind_snapshot_json = "{\"t\":\"[]\",\"n\":12,\"s\":\"\"}".into();
    t.reminder_override = Some(false);
    t.jw_school_source_verified = true;
    let id = sleepy_core::db::insert_time_table(&conn, &t).unwrap();
    let back = sleepy_core::db::get_time_table(&conn, id).unwrap();
    assert_eq!(back.id, id);
    assert_eq!(back.name, t.name);
    assert_eq!(back.max_week, t.max_week);
    assert_eq!(back.period_table_id, Some(9));
    assert_eq!(back.pre_bind_snapshot_json, t.pre_bind_snapshot_json);
    assert_eq!(back.reminder_enabled, t.reminder_enabled);
    assert_eq!(back.reminder_override, Some(false));
    assert_eq!(back.jw_school_source_verified, true);
}
