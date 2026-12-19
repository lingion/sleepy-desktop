//! 逐条移植安卓 `SleepyNativeExporterTest`(b356e2349:SleepyNativeExporterTest.kt:11-250), 14 用例一一对应。
//! 另加 T11 作息表单独导出(share/JSON)与 exportRawBody 无私有元数据的补锁(标注 added)。

use sleepy_core::format::native::AUTO_COLOR;
use sleepy_core::format::native_exporter::{
    export_file, export_raw_body, export_share_text, PeriodTableExport,
};
use sleepy_core::format::native_parser::parse;
use sleepy_core::model::Course;
use sleepy_core::time_table::{parse_nodes, DEFAULT_TIME_JSON};

fn p(text: &str) -> sleepy_core::format::native_parser::ParseResult {
    parse(text, 1, AUTO_COLOR).unwrap()
}

#[allow(clippy::too_many_arguments)]
fn course(
    name: &str,
    day: i32,
    start_node: i32,
    step: i32,
    start_week: i32,
    end_week: i32,
    week_type: i32,
    teacher: &str,
    room: &str,
    note: &str,
    color: &str,
    group_id: &str,
    own_time: bool,
    start_time: &str,
    end_time: &str,
) -> Course {
    Course {
        group_id: group_id.to_string(),
        table_id: 1,
        course_name: name.to_string(),
        teacher: teacher.to_string(),
        room: room.to_string(),
        note: note.to_string(),
        day,
        start_node,
        step,
        start_week,
        end_week,
        week_type,
        color: color.to_string(),
        own_time,
        start_time: start_time.to_string(),
        end_time: end_time.to_string(),
        ..Course::default()
    }
}

fn simple(name: &str, group_id: &str) -> Course {
    course(
        name, 1, 1, 2, 1, 16, 0, "", "", "", AUTO_COLOR, group_id, false, "", "",
    )
}

const SPARSE_JSON: &str = r#"[{"node":1,"start":"08:30","end":"09:15"},{"node":3,"start":"10:00","end":"10:45"},{"node":4,"start":"10:55","end":"11:40"},{"node":5,"start":"14:00","end":"14:45"},{"node":7,"start":"16:00","end":"16:45"},{"node":8,"start":"16:55","end":"17:40"},{"node":9,"start":"19:00","end":"19:45"},{"node":10,"start":"19:55","end":"20:40"},{"node":11,"start":"20:50","end":"21:35"},{"node":12,"start":"21:45","end":"22:30"}]"#;

// ---- 字段级往返 (§8.2) ----

#[test]
fn round_trip_minimal() {
    let doc = "#sleepy-v1\nC高数|2|1-2";
    let r = p(doc);
    let out = export_file(
        &r.table_name,
        &r.start_date,
        r.max_week,
        r.nodes_per_day,
        &r.time_json,
        &r.courses,
        None,
        "",
        "",
    );
    let r2 = p(&out);
    assert_eq!(1, r2.courses.len());
    let (a, b) = (&r.courses[0], &r2.courses[0]);
    assert_eq!(a.course_name, b.course_name);
    assert_eq!(a.day, b.day);
    assert_eq!(a.start_node, b.start_node);
    assert_eq!(a.step, b.step);
    assert_eq!(a.start_week, b.start_week);
    assert_eq!(a.end_week, b.end_week);
    assert_eq!(a.week_type, b.week_type);
}

#[test]
fn round_trip_full_table_example3() {
    let courses = vec![
        course(
            "高等数学A",
            1,
            1,
            2,
            1,
            16,
            0,
            "张三",
            "A101",
            "",
            "#FFEADDFF",
            "g1",
            false,
            "",
            "",
        ),
        course(
            "高等数学A",
            3,
            3,
            2,
            1,
            16,
            0,
            "张三",
            "B202",
            "",
            AUTO_COLOR,
            "g1",
            false,
            "",
            "",
        ),
        course(
            "大学英语",
            2,
            3,
            2,
            1,
            15,
            1,
            "李四",
            "C301",
            "",
            AUTO_COLOR,
            "g2",
            false,
            "",
            "",
        ),
        course(
            "数据结构",
            2,
            3,
            2,
            2,
            16,
            2,
            "王五",
            "C302",
            "",
            "#FF388E3C",
            "g3",
            false,
            "",
            "",
        ),
        course(
            "体育",
            4,
            5,
            2,
            3,
            4,
            3,
            "赵六",
            "田径场",
            "",
            AUTO_COLOR,
            "g4",
            false,
            "",
            "",
        ),
        course(
            "物理实验",
            5,
            8,
            2,
            8,
            8,
            3,
            "钱七",
            "实验楼501",
            "穿实验服",
            AUTO_COLOR,
            "g5",
            false,
            "",
            "",
        ),
        course(
            "Java实战",
            4,
            9,
            3,
            1,
            16,
            0,
            "孙八",
            "机房",
            "",
            AUTO_COLOR,
            "g6",
            true,
            "19:00",
            "21:30",
        ),
        course(
            "电磁场",
            2,
            6,
            2,
            1,
            8,
            0,
            "周九",
            "F405",
            "",
            AUTO_COLOR,
            "g7",
            false,
            "",
            "",
        ),
        course(
            "电磁场",
            2,
            6,
            2,
            11,
            16,
            0,
            "周九",
            "F405",
            "",
            AUTO_COLOR,
            "g7",
            false,
            "",
            "",
        ),
        course(
            "影视鉴赏",
            7,
            6,
            1,
            10,
            16,
            2,
            "",
            "D001",
            "A|B候选",
            AUTO_COLOR,
            "g8",
            false,
            "",
            "",
        ),
    ];
    let out = export_file(
        "软件工程2026春",
        "2026-03-02",
        20,
        12,
        SPARSE_JSON,
        &courses,
        None,
        "",
        "",
    );
    let r = p(&out);
    assert!(r.dropped_lines.is_empty(), "dropped={:?}", r.dropped_lines);
    assert!(r.warnings.is_empty(), "warnings={:?}", r.warnings);
    assert_eq!(courses.len(), r.courses.len());
    let key = |c: &Course| {
        format!(
            "{}|{}|{}|{}-{}",
            c.course_name, c.day, c.start_node, c.start_week, c.end_week
        )
    };
    for c in &courses {
        let outs: Vec<&Course> = r.courses.iter().filter(|o| key(o) == key(c)).collect();
        assert_eq!(1, outs.len(), "key {}", key(c));
        let o = outs[0];
        assert_eq!(c.course_name, o.course_name);
        assert_eq!(c.teacher, o.teacher);
        assert_eq!(c.room, o.room);
        assert_eq!(c.note, o.note);
        assert_eq!(c.day, o.day);
        assert_eq!(c.start_node, o.start_node);
        assert_eq!(c.step, o.step);
        assert_eq!(c.start_week, o.start_week);
        assert_eq!(c.end_week, o.end_week);
        assert_eq!(c.week_type, o.week_type);
        assert_eq!(
            c.color.to_uppercase(),
            o.color.to_uppercase(),
            "key={}",
            key(c)
        );
    }
    // 分组保真: 输入同组 → 输出同组; 输入异组 → 输出异组
    let mut group_map: std::collections::HashMap<String, String> = Default::default();
    for c in &courses {
        let oc = r
            .courses
            .iter()
            .find(|o| key(o) == key(c) && o.note == c.note)
            .unwrap();
        if let Some(prev) = group_map.get(&c.group_id) {
            assert_eq!(prev, &oc.group_id, "group drift for {}", c.group_id);
        }
        group_map.insert(c.group_id.clone(), oc.group_id.clone());
    }
    let distinct: std::collections::HashSet<&String> = group_map.values().collect();
    assert_eq!(group_map.len(), distinct.len(), "异组塌缩");
    let java = r
        .courses
        .iter()
        .find(|c| c.course_name == "Java实战")
        .unwrap();
    assert!(java.own_time);
    assert_eq!(
        ("19:00", "21:30"),
        (java.start_time.as_str(), java.end_time.as_str())
    );
    let movie = r
        .courses
        .iter()
        .find(|c| c.course_name == "影视鉴赏")
        .unwrap();
    assert_eq!("A|B候选", movie.note);
}

// ---- 字节级往返 (§8.2) ----

#[test]
fn byte_level_round_trip() {
    let cs = vec![
        course(
            "高数",
            1,
            1,
            2,
            1,
            16,
            0,
            "张三",
            "A101",
            "",
            "#FFEADDFF",
            "g1",
            false,
            "",
            "",
        ),
        course(
            "英语", 2, 3, 2, 1, 15, 1, "李四", "C301", "", AUTO_COLOR, "g2", false, "", "",
        ),
    ];
    let first = export_file(
        "测试表",
        "2026-03-02",
        20,
        12,
        DEFAULT_TIME_JSON,
        &cs,
        None,
        "",
        "",
    );
    let parsed = p(&first);
    let second = export_file(
        &parsed.table_name,
        &parsed.start_date,
        parsed.max_week,
        parsed.nodes_per_day,
        &parsed.time_json,
        &parsed.courses,
        None,
        "",
        "",
    );
    let strip_chk = |s: &str| {
        s.lines()
            .filter(|l| !l.starts_with("z|"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(strip_chk(&first), strip_chk(&second));
}

// ---- 散周 partition (§4) ----

#[test]
fn scattered_week_partition() {
    let courses = vec![
        course(
            "散课", 1, 1, 2, 1, 16, 3, "", "", "", AUTO_COLOR, "g1", false, "", "",
        ),
        course(
            "散课", 1, 1, 2, 11, 16, 3, "", "", "", AUTO_COLOR, "g1", false, "", "",
        ),
    ];
    let out = export_file("t", "2026-03-02", 20, 12, "", &courses, None, "", "");
    assert!(out.contains("\nC散课|1|1-2|1-16定|"), "out={out}");
    let parsed = p(&out);
    assert_eq!(2, parsed.courses.len());
    assert_eq!(parsed.courses[0].group_id, parsed.courses[1].group_id);
}

// ---- 同名异组强制 token (§3.4 契约二) ----

#[test]
fn same_name_different_groups_must_emit_token() {
    let courses = vec![
        course(
            "同名", 1, 1, 1, 1, 16, 0, "", "", "", AUTO_COLOR, "g1", false, "", "",
        ),
        course(
            "同名", 2, 1, 1, 1, 16, 0, "", "", "", AUTO_COLOR, "g2", false, "", "",
        ),
    ];
    let out = export_file("t", "2026-03-02", 20, 12, "", &courses, None, "", "");
    let lines: Vec<&str> = out.lines().filter(|l| l.starts_with("C同名")).collect();
    assert_eq!(2, lines.len());
    for l in lines {
        let token = l.split('|').next_back().unwrap();
        assert!(!token.is_empty(), "empty token in: {l}");
    }
}

// ---- Nd 折叠 (§5) ----

#[test]
fn nd_preset_collapsed() {
    let out = export_file(
        "t",
        "2026-03-02",
        20,
        12,
        DEFAULT_TIME_JSON,
        &[],
        None,
        "",
        "",
    );
    assert!(out.contains("\nNd\n") || out.ends_with("Nd"), "out={out}");
    let parsed = p(&out);
    assert_eq!(12, parse_nodes(&parsed.time_json).len());
}

#[test]
fn sparse_time_table_not_collapsed_to_nd() {
    let custom = r#"[{"node":1,"start":"08:00","end":"08:45"}]"#;
    let out = export_file("t", "2026-03-02", 20, 12, custom, &[], None, "", "");
    assert!(out.contains("N1|"), "out={out}");
    assert!(!(out.contains("\nNd\n") || out.ends_with("Nd")));
}

// ---- chk 写入 (§8.1) ----

#[test]
fn chk_written_in_file_mode() {
    let out = export_file(
        "t",
        "2026-03-02",
        20,
        12,
        "",
        &[simple("高数", "")],
        None,
        "",
        "",
    );
    assert!(out.contains("z|chk=crc32:"));
    let re = fancy_regex::Regex::new(r"chk=crc32:([0-9a-f]{8})").unwrap();
    assert!(re.is_match(&out).unwrap());
}

// ---- share 形态 (§1.1) ----

#[test]
fn share_text_wrapped_no_chk() {
    let out = export_share_text(
        "t",
        "2026-03-02",
        20,
        12,
        "",
        &[simple("高数", "")],
        None,
        "",
        "",
    );
    assert!(out.starts_with("【来自Sleepy】"));
    assert!(out.contains("<<<SLEEPY-BEGIN>>>"));
    assert!(out.contains("<<<SLEEPY-END>>>"));
    assert!(!out.contains("z|chk="));
}

// ---- 调色板输出 (§3.2) ----

#[test]
fn palette_output_compact_index() {
    let c = course(
        "课",
        1,
        1,
        2,
        1,
        16,
        0,
        "",
        "",
        "",
        "#FFEADDFF",
        "",
        false,
        "",
        "",
    );
    let out = export_file("t", "2026-03-02", 20, 12, "", &[c], None, "", "");
    assert!(out.contains("\nC课|1|1-2|1-16|||1|||"), "out={out}");
}

#[test]
fn custom_hex_output_6_digit() {
    let c = course(
        "课",
        1,
        1,
        2,
        1,
        16,
        0,
        "",
        "",
        "",
        "#FF388E3C",
        "",
        false,
        "",
        "",
    );
    let out = export_file("t", "2026-03-02", 20, 12, "", &[c], None, "", "");
    assert!(out.contains("|#388E3C|"), "out={out}");
}

#[test]
fn custom_hex_output_9_digit_kept_for_transparency() {
    let c = course(
        "课",
        1,
        1,
        2,
        1,
        16,
        0,
        "",
        "",
        "",
        "#80388E3C",
        "",
        false,
        "",
        "",
    );
    let out = export_file("t", "2026-03-02", 20, 12, "", &[c], None, "", "");
    assert!(out.contains("|#80388E3C|"), "out={out}");
}

#[test]
fn auto_color_empty() {
    let c = course(
        "课", 1, 1, 2, 1, 16, 0, "", "", "", AUTO_COLOR, "", false, "", "",
    );
    let out = export_file("t", "2026-03-02", 20, 12, "", &[c], None, "", "");
    assert!(out.contains("\nC课|1|1-2|1-16||||||"), "out={out}");
}

// ---- 密度锚 (§10) ----

#[test]
fn byte_level_density_anchor() {
    let c = course(
        "高数", 2, 1, 2, 1, 16, 0, "", "", "", AUTO_COLOR, "", false, "", "",
    );
    let out = export_file("t", "2026-03-02", 20, 12, "", &[c], None, "", "");
    let len = out.encode_utf16().count();
    assert!(len <= 100, "len={len} out={out}");
}

// ---- added: T11 作息表单独导出 + raw body 无元数据(基线 Exporter.kt:144-205/46-57) ----

#[test]
fn added_period_table_share_text_and_json() {
    use sleepy_core::format::native_exporter::{
        export_period_table_json, export_period_table_share_text,
    };
    use sleepy_core::model::PeriodTable;
    let pt = PeriodTable {
        id: 5,
        name: "作息表".to_string(),
        nodes_per_day: 12,
        time_json: DEFAULT_TIME_JSON.to_string(),
        ..PeriodTable::default()
    };
    let share = export_period_table_share_text(&pt);
    assert!(share.starts_with("【来自Sleepy】\n作息分享："));
    assert!(
        share.contains("<<<SLEEPY-BEGIN>>>\n#sleepy-v1\nP作息表|5|12\nPd\n<<<SLEEPY-END>>>"),
        "share={share}"
    );
    assert!(!share.contains("\nT"));
    assert!(!share.contains("\nC"));
    let json = export_period_table_json(&pt);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!("作息表", v["name"]);
    assert_eq!(12, v["tableInfo"]["nodesPerDay"]);
    let list = v["tableInfo"]["timeList"].as_array().unwrap();
    assert_eq!(12, list.len());
    assert_eq!("08:00", list[0]["startTime"]);
    assert_eq!("08:45", list[0]["endTime"]);
    assert_eq!(1, list[0]["node"]);
    // 非预设作息 → 逐节 Pn; nodesPerDay 下限 1
    let pt2 = PeriodTable {
        id: 2,
        name: "自定义".into(),
        nodes_per_day: 0,
        time_json: r#"[{"node":1,"start":"09:00","end":"09:45"}]"#.into(),
        ..PeriodTable::default()
    };
    let share2 = export_period_table_share_text(&pt2);
    assert!(
        share2.contains("P自定义|2|1\nPn1|09:00|09:45"),
        "share2={share2}"
    );
    let json2: serde_json::Value = serde_json::from_str(&export_period_table_json(&pt2)).unwrap();
    assert_eq!(1, json2["tableInfo"]["nodesPerDay"]);
}

#[test]
fn added_raw_body_carries_no_private_metadata() {
    let cs = vec![simple("高数", "")];
    let raw = export_raw_body("t", "2026-03-02", 20, 12, "", &cs, None);
    assert!(!raw.contains("source="));
    assert!(!raw.contains("jw="));
    assert!(!raw.contains("z|chk="));
    assert!(!raw.contains("SLEEPY-BEGIN"));
    let file = export_file(
        "t",
        "2026-03-02",
        20,
        12,
        "",
        &cs,
        None,
        "{\"k\":1}",
        "{\"s\":2}",
    );
    assert!(
        file.contains("|source={\\{...") || file.contains("|source="),
        "file={file}"
    );
    assert!(file.contains("|jw="));
    // P 区块携带绑定关系时输出(基线 :89-107)
    let pt = PeriodTableExport {
        id: 9,
        name: "共享作息".into(),
        nodes_per_day: 12,
        time_json: DEFAULT_TIME_JSON.into(),
    };
    let with_p = export_file("t", "2026-03-02", 20, 12, "", &cs, Some(&pt), "", "");
    assert!(with_p.contains("\nP共享作息|9|12\nPd\n"), "with_p={with_p}");
    let parsed = p(&with_p);
    let restored = parsed.period_table.unwrap();
    assert_eq!(9, restored.source_id);
    assert_eq!("共享作息", restored.name);
}
