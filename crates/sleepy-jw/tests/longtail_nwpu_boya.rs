//! jw-5 长尾 NwpuBoya 组: JwNwpuPostParser.kt(228 行)/JwBoyaPpParser.kt(209 行)
//! (b356e2349)直译回归。基线 JwNwpuPostParserTest 7 例 +
//! JwPostgradRoundTwoNwpuTest 2 例 + JwBoyaPpParserTest 12 例 +
//! JwNwpuPostSourceMetadataTest 8 例 + JwSourceTableNameTest 5 例逐字搬入。
//! FrameTraversalTree.findAnchors 宿主层记档, select_best 路由替代。
//! JwSourceTableName 三协议分发(nwpu_post/shu2024/wist)以
//! source_table_name::resolve 对位; shu2024 表名委托 undergrad_b 单点。

use sleepy_jw::course::Course;
use sleepy_jw::periods::{self, Row};
use sleepy_jw::registry::{parser_for, select_best};

fn nwpu_fixture() -> String {
    std::fs::read_to_string(format!(
        "{}/../../tests/fixtures/android/jw/nwpu/sample-table-1.html",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture")
}

fn nwpu(source: &str) -> Vec<Course> {
    parser_for("nwpu_post", source).unwrap().courses
}

/// "08:30-09:15 …" 空格分校钟表 → (index+1, before, after) 行。
fn rows_of(spec: &str) -> Vec<Row> {
    spec.split(' ')
        .enumerate()
        .map(|(i, v)| {
            let (a, b) = v.split_once('-').expect("clock dash");
            (i as i32 + 1, a.to_string(), b.to_string())
        })
        .collect()
}

fn full(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    sw: i32,
    ew: i32,
    ty: i32,
    credit: f32,
    note: &str,
) -> Course {
    let mut c = Course::new(name, room, teacher, day, sn, en, sw, ew);
    c.course_type = ty;
    c.credit = credit;
    c.note = note.into();
    c
}

// ══ NWPU: JwNwpuPostParserTest 7 例 ══

// 基线: parse nwpu graduate schedule sample-table-1 table。
#[test]
fn nwpu_sample_table_five_segments() {
    let courses = nwpu(&nwpu_fixture());
    assert_eq!(5, courses.len());
    let c1 = &courses[0];
    assert_eq!("高等计算机体系结构(2024硕01班)", c1.name);
    assert_eq!(1, c1.day);
    assert_eq!(1, c1.start_node);
    assert_eq!(2, c1.end_node);
    assert_eq!(1, c1.start_week);
    assert_eq!(16, c1.end_week);
    assert_eq!(0, c1.course_type);
    assert_eq!("教学西楼D 101", c1.room);
    assert_eq!("张老师", c1.teacher);
    let c2 = &courses[1];
    assert_eq!("高等计算机体系结构(2024硕01班)", c2.name);
    assert_eq!(3, c2.day);
    assert_eq!(5, c2.start_node);
    assert_eq!(6, c2.end_node);
    assert_eq!("实验大楼B 204", c2.room);
    let c3 = &courses[2];
    assert_eq!("应用密码学(2024硕02班)", c3.name);
    assert_eq!(2, c3.day);
    assert_eq!(7, c3.start_node);
    assert_eq!(8, c3.end_node);
    assert_eq!(2, c3.start_week);
    assert_eq!(17, c3.end_week);
    assert_eq!(2, c3.course_type);
    assert_eq!("长安校区教学东楼A 201", c3.room);
    let c4 = &courses[3];
    assert_eq!("应用密码学(2024硕02班)", c4.name);
    assert_eq!(4, c4.day);
    assert_eq!(11, c4.start_node);
    assert_eq!(13, c4.end_node);
    assert_eq!(1, c4.start_week);
    assert_eq!(15, c4.end_week);
    assert_eq!(1, c4.course_type);
    assert_eq!("友谊校区毅字楼 302", c4.room);
    let c5 = &courses[4];
    assert_eq!("飞行器动力学", c5.name);
    assert_eq!(5, c5.day);
    assert_eq!(3, c5.start_node);
    assert_eq!(4, c5.end_node);
    assert_eq!(5, c5.start_week);
    assert_eq!(5, c5.end_week);
    assert_eq!(0, c5.course_type);
    assert_eq!("新楼 401", c5.room);
    // declared 路由与 draft 往返一致性(接线核验)。
    let fixture = nwpu_fixture();
    assert_eq!(courses, select_best(&fixture, Some("nwpu_post")).0);
    let school = sleepy_jw::catalog::School::new("T", "协议回归", "", Some("nwpu_post"));
    let snapshot = sleepy_jw::draft::JwImportDraftSnapshot {
        school,
        courses: courses.clone(),
        ..Default::default()
    };
    let restored = sleepy_jw::draft::JwImportDraftCodec::from_json(
        &sleepy_jw::draft::JwImportDraftCodec::to_json(&snapshot),
    )
    .unwrap();
    assert_eq!(courses, restored.courses);
}

// 基线: confidence and matched features。
#[test]
fn nwpu_confidence_and_matched_features() {
    let fixture = nwpu_fixture();
    let out = parser_for("nwpu_post", &fixture).unwrap();
    assert!(out.confidence >= 90);
    assert!(out
        .matched_features
        .contains(&"id:sample-table-1".to_string()));
    assert!(out.matched_features.contains(&"col:上课时间".to_string()));
}

// 基线: generic frame capture routes NWPU graduate table(findAnchors 宿主层记档)。
#[test]
fn nwpu_generic_frame_capture_routes() {
    let fixture = nwpu_fixture();
    let (courses, attempts) = select_best(&fixture, None);
    assert_eq!(5, courses.len());
    assert_eq!("高等计算机体系结构(2024硕01班)", courses[0].name);
    assert!(attempts
        .iter()
        .any(|a| a.ty.as_deref() == Some("nwpu_post") && a.course_count == 5));
}

// 基线: invalid weekday and missing weeks never become Monday week one。
#[test]
fn nwpu_invalid_weekday_missing_weeks_never_default() {
    let fixture = nwpu_fixture();
    let anchor = "教学西楼D-101(第1-16周 星期一上1-2节)";
    let bad_day = nwpu(&fixture.replace(anchor, "教学西楼D-101(第1-16周 星期八上1-2节)"));
    assert_eq!(4, bad_day.len());
    let bad_weeks = nwpu(&fixture.replace(anchor, "教学西楼D-101(星期一上1-2节)"));
    assert_eq!(4, bad_weeks.len());
    let expired = "<html><form action='/login'><input type='password'></form></html>";
    assert!(nwpu(expired).is_empty());
}

// 基线: week digits never become nodes and late node cannot exceed day。
#[test]
fn nwpu_week_digits_never_nodes_late_bound() {
    let fixture = nwpu_fixture();
    let anchor = "教学西楼D-101(第1-16周 星期一上1-2节)";
    let mixed = nwpu(&fixture.replace(anchor, "教学西楼D-101(第1-16周 星期一上1-2节 第1-16周)"));
    assert_eq!(5, mixed.len());
    assert_eq!(2, mixed[0].end_node);
    let late = nwpu(&fixture.replace(anchor, "教学西楼D-101(第1-16周 星期一晚4节)"));
    assert_eq!(4, late.len());
}

// 基线: duplicate nodes and blank course name are rejected or deduplicated。
#[test]
fn nwpu_duplicate_nodes_blank_name() {
    let fixture = nwpu_fixture();
    let anchor = "教学西楼D-101(第1-16周 星期一上1-2节)";
    let duplicate = nwpu(&fixture.replace(anchor, "教学西楼D-101(第1-16周 星期一上1节上1节)"));
    assert_eq!(5, duplicate.len());
    assert_eq!(1, duplicate[0].start_node);
    assert_eq!(1, duplicate[0].end_node);
    let blank = nwpu(&fixture.replace("<td>高等计算机体系结构</td>", "<td></td>"));
    assert_eq!(3, blank.len());
}

// 基线: bare numeric continuation remains supported。
#[test]
fn nwpu_bare_numeric_continuation() {
    let fixture = nwpu_fixture();
    let anchor = "教学西楼D-101(第1-16周 星期一上1-2节)";
    let continued = nwpu(&fixture.replace(anchor, "教学西楼D-101(第1-16周 星期一上1节,2节)"));
    assert_eq!(5, continued.len());
    assert_eq!(1, continued[0].start_node);
    assert_eq!(2, continued[0].end_node);
}

// ══ NWPU: JwPostgradRoundTwoNwpuTest 2 例 ══

/// 基线 source(times)(:9-17)。
fn round_two_source(times: &str) -> String {
    format!(
        "<select id=\"xq\"><option selected>2026-2027秋</option></select>\n\
         <table id=\"sample-table-1\">\n\
         <thead><tr><th>院系</th><th>课程编号</th><th>课程名称</th><th>班级名称</th>\n\
         <th>主讲教师</th><th>学分</th><th>班级说明</th><th>上课时间</th></tr></thead>\n\
         <tbody><tr><td>数学</td><td>M501</td><td>数学分析2</td><td>硕一班</td>\n\
         <td>陈老师</td><td>2.5</td><td>限选</td><td>{times}</td></tr></tbody></table>"
    )
}

// 基线: credit and note survive every separated occurrence。
#[test]
fn nwpu_credit_note_survive_every_occurrence() {
    let html = round_two_source(
        "长安-教一(第1-7周 单周 星期一上1节上3节)<br>长安-教二(第2-6周 双周 星期三下1节下2节)",
    );
    let actual = nwpu(&html);
    assert_eq!(
        vec![
            full(
                "数学分析2(硕一班)",
                "长安 教一",
                "陈老师",
                1,
                1,
                1,
                1,
                7,
                1,
                2.5,
                "数学 M501 限选"
            ),
            full(
                "数学分析2(硕一班)",
                "长安 教一",
                "陈老师",
                1,
                3,
                3,
                1,
                7,
                1,
                2.5,
                "数学 M501 限选"
            ),
            full(
                "数学分析2(硕一班)",
                "长安 教二",
                "陈老师",
                3,
                7,
                8,
                2,
                6,
                2,
                2.5,
                "数学 M501 限选"
            ),
        ],
        actual
    );
    let occurrences: i32 = actual
        .iter()
        .map(|c| {
            (c.start_week..=c.end_week)
                .filter(|w| c.course_type == 0 || w % 2 == c.course_type % 2)
                .count() as i32
                * (c.end_node - c.start_node + 1)
        })
        .sum();
    assert_eq!(14, occurrences);
}

// 基线: blank metadata does not create note separators。
#[test]
fn nwpu_blank_metadata_no_note_separators() {
    let html = round_two_source("长安-教一(第5周 星期五上2节)")
        .replace("<td>数学</td>", "<td></td>")
        .replace("<td>限选</td>", "<td></td>");
    let actual = nwpu(&html);
    assert_eq!(1, actual.len());
    assert_eq!("M501", actual[0].note);
    assert_eq!(2.5, actual[0].credit);
    assert_eq!(5, actual[0].start_week);
    assert_eq!(5, actual[0].end_week);
}

// ══ BOYA_PP: JwBoyaPpParserTest 12 例 ══

fn boya_fixture() -> String {
    std::fs::read_to_string(format!(
        "{}/../../tests/fixtures/android/jw/fixtures/boya_pp/ysu-2026-2027-1.json",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture")
}

fn boya(source: &str) -> Vec<Course> {
    parser_for("boya_pp", source).unwrap().courses
}

/// 基线 extractRowsForTest(:141-145): 抽 rows 数组原文。
fn boya_rows_raw() -> String {
    let root: serde_json::Value = serde_json::from_str(&boya_fixture()).expect("fixture json");
    root["rows"].to_string()
}

// 基线: parses 56 rows into 18 course blocks。
#[test]
fn boya_56_rows_18_blocks() {
    let courses = boya(&boya_fixture());
    assert_eq!(18, courses.len());
    // declared 路由与 draft 往返一致性(接线核验)。
    let fixture = boya_fixture();
    assert_eq!(courses, select_best(&fixture, Some("boya_pp")).0);
    let school = sleepy_jw::catalog::School::new("T", "协议回归", "", Some("boya_pp"));
    let snapshot = sleepy_jw::draft::JwImportDraftSnapshot {
        school,
        courses: courses.clone(),
        ..Default::default()
    };
    let restored = sleepy_jw::draft::JwImportDraftCodec::from_json(
        &sleepy_jw::draft::JwImportDraftCodec::to_json(&snapshot),
    )
    .unwrap();
    assert_eq!(courses, restored.courses);
}

// 基线: consecutive single-period rows merge into continuous block。
#[test]
fn boya_consecutive_single_period_merge() {
    let courses = boya(&boya_fixture());
    let c = courses
        .iter()
        .find(|c| c.name == "心理健康教育专题")
        .expect("心理健康");
    assert_eq!(2, c.day);
    assert_eq!(5, c.start_node);
    assert_eq!(8, c.end_node);
    assert_eq!(2, c.start_week);
    assert_eq!(2, c.end_week);
    assert_eq!(0, c.course_type);
    assert_eq!("李亚蕾", c.teacher);
    assert_eq!("西(四)201多媒体", c.room);
}

// 基线: gapped week set splits into two runs of same slot。
#[test]
fn boya_gapped_weeks_two_runs() {
    let courses = boya(&boya_fixture());
    let cs: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "新时代中国特色社会主义理论与实践" && c.day == 1)
        .collect();
    assert_eq!(2, cs.len());
    let cont = cs.iter().find(|c| c.start_week == 2).expect("cont");
    assert_eq!(3, cont.end_week);
    assert_eq!(0, cont.course_type);
    let gap = cs.iter().find(|c| c.start_week == 10).expect("gap");
    assert_eq!(10, gap.end_week);
    assert_eq!((5, 6), (gap.start_node, gap.end_node));
    assert_eq!("何茜曦", cs[0].teacher);
    assert_eq!("（里）J207多媒体", cs[0].room);
}

// 基线: same slot across different weeks stays split when node ranges differ。
#[test]
fn boya_material_five_blocks_split() {
    let courses = boya(&boya_fixture());
    let cs: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "材料与化工现代研究方法" && c.day == 6)
        .collect();
    assert_eq!(5, cs.len());
    assert!(cs
        .iter()
        .any(|c| c.start_node == 3 && c.end_node == 4 && c.start_week == 6 && c.end_week == 6));
    assert!(cs
        .iter()
        .any(|c| c.start_node == 5 && c.end_node == 6 && c.start_week == 2 && c.end_week == 2));
    assert!(cs
        .iter()
        .any(|c| c.start_node == 5 && c.end_node == 6 && c.start_week == 5 && c.end_week == 7));
    assert!(cs
        .iter()
        .any(|c| c.start_node == 7 && c.end_node == 8 && c.start_week == 2 && c.end_week == 2));
    assert!(cs
        .iter()
        .any(|c| c.start_node == 7 && c.end_node == 8 && c.start_week == 5 && c.end_week == 5));
    assert_eq!("田克松", cs[0].teacher);
}

// 基线: same course different rooms stay separate blocks。
#[test]
fn boya_catalysis_rooms_separate() {
    let courses = boya(&boya_fixture());
    let cs: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "高等催化原理")
        .collect();
    assert_eq!(4, cs.len());
    let d3: Vec<&&Course> = cs.iter().filter(|c| c.day == 3).collect();
    assert_eq!(2, d3.len());
    assert!(d3
        .iter()
        .all(|c| c.start_node == 9 && c.end_node == 12 && c.room == "（里）AD401"));
    let d7: Vec<&&Course> = cs.iter().filter(|c| c.day == 7).collect();
    assert_eq!(2, d7.len());
    assert!(d7.iter().all(|c| c.room == "（里）J105"));
    assert_eq!("张亚茹", d3[0].teacher);
}

// 基线: suspension rows are excluded。
#[test]
fn boya_suspension_excluded() {
    assert!(boya(&boya_fixture()).iter().all(|c| c.name != "测试停课课"));
}

// 基线: string whichWeek is tolerated and empty room falls back to classroomCode。
#[test]
fn boya_string_week_room_fallback() {
    let courses = boya(&boya_fixture());
    let c = courses
        .iter()
        .find(|c| c.name == "测试字符串周次课")
        .expect("字符串周次课");
    assert_eq!(4, c.day);
    assert_eq!(3, c.start_node);
    assert_eq!(6, c.start_week);
    assert_eq!("999888", c.room);
    assert_eq!("李四", c.teacher);
}

// 基线: teacher names are joined and deduplicated。
#[test]
fn boya_teacher_dedup() {
    let courses = boya(&boya_fixture());
    let cs: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "学科前沿专题")
        .collect();
    assert!(!cs.is_empty());
    for c in cs {
        assert_eq!("钟金玲", c.teacher);
    }
}

// 基线: raw bare-array form parses like wrapped form。
#[test]
fn boya_bare_array_form() {
    assert_eq!(18, boya(&boya_rows_raw()).len());
}

// 基线: code-envelope form parses like fetch form。
#[test]
fn boya_code_envelope_form() {
    let envelope = format!(
        "{{\"code\":200,\"message\":\"操作成功\",\"data\":{}}}",
        boya_rows_raw()
    );
    assert_eq!(18, boya(&envelope).len());
}

// 基线: non-json garbage yields empty list not crash。
#[test]
fn boya_garbage_empty() {
    assert!(boya("<html>404</html>").is_empty());
    assert!(boya("").is_empty());
    assert!(boya("{\"code\":200,\"data\":[]}").is_empty());
}

// 基线: confidence is high only for boya anchors。
#[test]
fn boya_confidence_anchors() {
    assert!(parser_for("boya_pp", &boya_fixture()).unwrap().confidence >= 80);
    assert_eq!(
        0,
        parser_for("boya_pp", "{\"kbList\":[]}").unwrap().confidence
    );
}

// ══ NWPU SourceMetadata: JwNwpuPostSourceMetadataTest 8 例 ══

/// 基线 source(vararg times, term)(:11-15)。
fn meta_source(times: &[&str], term: &str) -> String {
    format!(
        "<select id=\"xq\"><option>2025-2026春</option><option selected>{term}</option></select>\n\
         <table id=\"sample-table-1\"><thead><tr><th>课程名称</th><th>上课时间</th></tr></thead>\n\
         <tbody>{}</tbody></table>",
        times
            .iter()
            .map(|t| format!("<tr><td>数学分析2</td><td>{t}</td></tr>"))
            .collect::<String>()
    )
}

fn meta_periods(html: &str) -> Vec<Row> {
    periods::resolve(html, Some("nwpu_post"), "西北工业大学 - 研究生", &[])
}

const CHANGAN_SPEC: &str = "08:30-09:15 09:25-10:10 10:30-11:15 11:25-12:10 12:20-13:05 13:05-13:50 14:00-14:45 14:55-15:40 16:00-16:45 16:55-17:40 19:00-19:45 19:55-20:40 20:40-21:25";
const YOUYI_WINTER_SPEC: &str = "08:00-08:50 09:00-09:50 10:10-11:00 11:10-12:00 12:10-13:00 13:10-14:00 14:00-14:50 15:00-15:50 16:10-17:00 17:10-18:00 19:00-19:50 20:00-20:50 20:50-21:25";
const YOUYI_SUMMER_SPEC: &str = "08:00-08:50 09:00-09:50 10:10-11:00 11:10-12:00 12:10-13:10 13:20-14:20 14:30-15:20 15:30-16:20 16:40-17:30 17:40-18:30 19:30-20:20 20:30-21:20 20:40-21:25";

// 基线: changanDefaultRetainsAllThirteenPeriods。
#[test]
fn nwpu_meta_changan_default_thirteen() {
    let actual = meta_periods(&meta_source(
        &["长安-教一(第1-7周 星期一上1节)"],
        "2026-2027秋",
    ));
    assert_eq!(rows_of(CHANGAN_SPEC), actual);
}

// 基线: campusVotesCountRowsAndPreferChanganOnTies。
#[test]
fn nwpu_meta_campus_votes_ties_prefer_changan() {
    let expected = (1, "08:30".to_string(), "09:15".to_string());
    assert_eq!(
        Some(&expected),
        meta_periods(&meta_source(&["长安", "友谊"], "2026-2027秋")).first()
    );
    assert_eq!(
        Some(&expected),
        meta_periods(&meta_source(&["长安<br>友谊<br>友谊"], "2026-2027秋")).first()
    );
    assert_eq!(
        Some(&expected),
        meta_periods(&meta_source(&["无校区"], "2026-2027秋")).first()
    );
}

// 基线: campusTextOutsideTimeColumnDoesNotVote。
#[test]
fn nwpu_meta_outside_time_column_no_vote() {
    let html =
        meta_source(&["长安"], "2026-2027秋").replace("数学分析2", "友谊友谊友谊") + "<p>友谊</p>";
    assert_eq!(
        Some(&(1, "08:30".to_string(), "09:15".to_string())),
        meta_periods(&html).first()
    );
}

// 基线: youyiSeasonUsesCurrentMonthWithBothBoundaries。
#[test]
fn nwpu_meta_youyi_season_month_boundaries() {
    let html = meta_source(&["友谊", "友谊", "长安"], "2026-2027秋");
    for month in 1..=12 {
        let spec = if (5..=9).contains(&month) {
            YOUYI_SUMMER_SPEC
        } else {
            YOUYI_WINTER_SPEC
        };
        assert_eq!(
            rows_of(spec),
            periods::nwpu_post_periods(&html, month),
            "month={month}"
        );
    }
}

// 基线: multipleLinesInOneCellCannotOutvoteMoreCourseRows。
#[test]
fn nwpu_meta_cell_lines_cannot_outvote_rows() {
    let html = meta_source(&["友谊<br>友谊<br>友谊", "长安", "长安"], "2026-2027秋");
    assert_eq!(
        Some(&(1, "08:30".to_string(), "09:15".to_string())),
        periods::nwpu_post_periods(&html, 5).first()
    );
}

// 基线: selectedTermSeedsTheImportedTableName。
#[test]
fn nwpu_meta_selected_term_seeds_table_name() {
    assert_eq!(
        Some("西工大研 2026-2027秋".to_string()),
        sleepy_jw::source_table_name::resolve(
            &meta_source(&["长安"], "2026-2027秋"),
            Some("nwpu_post"),
            "西北工业大学"
        )
    );
    assert_eq!(
        Some("西工大研 2027春".to_string()),
        sleepy_jw::source_table_name::resolve(
            &meta_source(&["友谊"], "2027春"),
            Some("nwpu_post"),
            "西北工业大学"
        )
    );
}

// 基线: unrelatedPageHasNoSourceMetadata。
#[test]
fn nwpu_meta_unrelated_page_none() {
    assert!(meta_periods("<p>长安 友谊</p>").is_empty());
    assert_eq!(
        None,
        sleepy_jw::source_table_name::resolve(
            "<select id='xq'><option selected>2026秋</option></select>",
            Some("nwpu_post"),
            "西北工业大学"
        )
    );
    assert_eq!(
        None,
        sleepy_jw::source_table_name::resolve(
            &meta_source(&["长安"], "2026-2027秋").replace(" selected", ""),
            Some("nwpu_post"),
            "西北工业大学"
        )
    );
}

// 基线: capturedClockAlwaysOverridesDefaults。
#[test]
fn nwpu_meta_captured_clock_overrides() {
    let captured: Vec<Row> = vec![(1, "09:01".into(), "09:46".into())];
    assert_eq!(
        captured,
        periods::resolve(
            &meta_source(&["友谊"], "2026-2027秋"),
            Some("nwpu_post"),
            "西北工业大学",
            &captured
        )
    );
}

// ══ JwSourceTableNameTest 5 例 ══

const WIST_SCHOOL: &str = "武汉船舶职业技术学院";

/// 基线 classes(vararg values)(:9-12)。
fn wist_classes(values: &[&str]) -> String {
    format!(
        "<table><tr>{}</tr></table>",
        values
            .iter()
            .map(|v| format!("<td data-role='item'><div class='mtt_arrange_item'><div class='mtt_item_bjmc'>{v}</div></div></td>"))
            .collect::<String>()
    )
}

// 基线: wistKeepsItsDeclaredTwentyWeeksEvenWithNoLateCourses。
#[test]
fn wist_twenty_weeks_and_bare_table_name() {
    assert_eq!(
        20,
        sleepy_jw::calendar::resolve_week_count("<table></table>", Some("wist"), WIST_SCHOOL)
    );
    assert_eq!(
        Some("武船课表".to_string()),
        sleepy_jw::source_table_name::resolve("<table></table>", Some("wist"), WIST_SCHOOL)
    );
}

// 基线: wistNameUsesDistinctSortedClassNames。
#[test]
fn wist_distinct_sorted_class_names() {
    assert_eq!(
        Some("武船A班,B班课表".to_string()),
        sleepy_jw::source_table_name::resolve(
            &wist_classes(&["B班", "A班", "B班", " "]),
            Some("wist"),
            WIST_SCHOOL
        )
    );
}

// 基线: wistMetadataDoesNotChangeOtherSchoolOrProtocol。
#[test]
fn wist_metadata_scoped_to_school_and_protocol() {
    for (ty, name) in [
        ("wist", "其他学校"),
        ("wisedu", WIST_SCHOOL),
        ("jz", WIST_SCHOOL),
    ] {
        assert_eq!(
            0,
            sleepy_jw::calendar::resolve_week_count(&wist_classes(&["A"]), Some(ty), name),
            "{ty} {name}"
        );
        assert_eq!(
            None,
            sleepy_jw::source_table_name::resolve(&wist_classes(&["A"]), Some(ty), name),
            "{ty} {name}"
        );
    }
}

// 基线: shanghaiQuarterNameIsAvailableToTheImportFlow。
#[test]
fn shu2024_quarter_name_available() {
    let page =
        "<a class='gologin-btn'><span class='el-link--inner'>2026-2027学年秋季学期</span></a>";
    assert_eq!(
        Some("26-27秋".to_string()),
        sleepy_jw::source_table_name::resolve(page, Some("shu2024"), "上海大学")
    );
    assert_eq!(
        None,
        sleepy_jw::source_table_name::resolve(page, Some("unknown"), "上海大学")
    );
}

// 基线: editedDraftNameAndSemesterLengthRemainUserValues。
#[test]
fn wist_edited_draft_name_and_week_count_survive() {
    let school = sleepy_jw::catalog::School::new("W", WIST_SCHOOL, "", Some("wist"));
    let snapshot = sleepy_jw::draft::JwImportDraftSnapshot {
        school,
        table_name: "我的实验课表".into(),
        term_week_count: 20,
        ..Default::default()
    };
    let restored = sleepy_jw::draft::JwImportDraftCodec::from_json(
        &sleepy_jw::draft::JwImportDraftCodec::to_json(&snapshot),
    )
    .unwrap();
    assert_eq!("我的实验课表", restored.table_name);
    assert_eq!(20, restored.term_week_count);
}
