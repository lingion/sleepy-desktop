//! jw-5 oracle 矩阵: JwParserFixtureTest.kt(b356e2349)全 63 例逐字搬入。
//! caseTable 顺序敏感, expected.json 禁重排禁改写; 九字段逐一聚合 failures。
//! 工厂映射: JwOldZfParser→old_zf::generate_result(ty)、JwQzCrazy/Br/WithNode→
//! qz::generate(Variant)、JwOldQzParser→old_qz_super::generate(None)、
//! JwHnustParser→hnust::generate(-1)(工厂默认)、其余同名 generate。
//! 既有 parsers_* 测试锁过 qz/zf_new 子集, 本文件按基线独立单元补全整表
//! (含 cf/pku/bnuz/hnust/urp/wisedu 与 zf-old 全族), 属既有实现回归锁,
//! 首跑即绿合法。第二测试锁 T8 缺表契约: registry attempt.exception =
//! NO_TABLE_CONTAINER_MARKER 且 Err 消息非空。

use serde_json::Value;
use sleepy_jw::course::Course;
use sleepy_jw::parsers::{
    bnuz, cf, hnust, new_urp, old_qz_super, old_zf, peking, qz, urp, wisedu, zf_new,
};
use sleepy_jw::registry::parser_for;

fn res_or_null(rel: &str) -> Option<String> {
    let full = format!(
        "{}/../../tests/fixtures/android/jw_fixtures/{rel}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(full).ok()
}

fn res(rel: &str) -> String {
    res_or_null(rel).unwrap_or_else(|| panic!("missing fixture jw_fixtures/{rel}"))
}

/// 基线 factory(source).generateCourseList(); Err 对位基线 throw。
fn generate(factory: &str, source: &str) -> Result<Vec<Course>, String> {
    Ok(match factory {
        "JwOldZfParser" => old_zf::generate_result(source, 0).map_err(|e| e)?,
        "JwOldZfParser(type=1)" => old_zf::generate_result(source, 1).map_err(|e| e)?,
        "JwNewZfParser" => zf_new::generate(source),
        "JwQzCrazyParser" => {
            qz::generate(qz::Variant::Crazy, source).map_err(|e| format!("{e:?}"))?
        }
        "JwQzBrParser" => qz::generate(qz::Variant::Br, source).map_err(|e| format!("{e:?}"))?,
        "JwQzWithNodeParser" => {
            qz::generate(qz::Variant::WithNode, source).map_err(|e| format!("{e:?}"))?
        }
        "JwOldQzParser" => old_qz_super::generate(source, None),
        "JwChengFangParser" => cf::generate(source),
        "JwPekingParser" => peking::generate(source),
        "JwBnuzParser" => bnuz::generate(source),
        "JwHnustParser" => hnust::generate(source, -1),
        "JwUrpParser" => urp::generate(source),
        "JwNewUrpParser" => new_urp::generate(source),
        "JwWiseduParser" => wisedu::generate(source),
        other => panic!("未知工厂 {other}"),
    })
}

/// 基线 caseTable 63 行, 顺序逐字保留。
const CASE_TABLE: &[(&str, &str, &str)] = &[
    // ---- 老正方 (zf / zf_1) ----
    (
        "zf-old-standard",
        "zf-old-table1/standard_single_course.html",
        "JwOldZfParser",
    ),
    (
        "zf-old-multi",
        "zf-old-table1/standard_multi_course.html",
        "JwOldZfParser",
    ),
    (
        "zf-old-property",
        "zf-old-table1/property_row_extended.html",
        "JwOldZfParser",
    ),
    (
        "zf-old-br3",
        "zf-old-table1/abnormal_br3.html",
        "JwOldZfParser",
    ),
    (
        "zf-old-digit",
        "zf-old-table1/digit_headers.html",
        "JwOldZfParser",
    ),
    (
        "zf-old-node-override",
        "zf-old-variants/course_property_with_node_override.html",
        "JwOldZfParser",
    ),
    (
        "zf-old-blacktab",
        "zf-old-variants/blacktab_merged_node_header.html",
        "JwOldZfParser",
    ),
    // zf_1 必须 type=1
    (
        "zf-old-zf1",
        "zf-old-variants/zf_1_space_separated.html",
        "JwOldZfParser(type=1)",
    ),
    (
        "zf-old-empty",
        "zf-old-table1/empty_table.html",
        "JwOldZfParser",
    ),
    (
        "zf-old-login",
        "zf-old-table1/login_page.html",
        "JwOldZfParser",
    ),
    // ---- 新版正方 (zf_new) ----
    (
        "zf-new-kblist-range",
        "zf-new-kblist/kblist_range_sections.json",
        "JwNewZfParser",
    ),
    (
        "zf-new-kblist-sd",
        "zf-new-kblist/kblist_single_double_weeks.json",
        "JwNewZfParser",
    ),
    (
        "zf-new-kblist-bitmap",
        "zf-new-kblist/kblist_bitmap_and_extremes.json",
        "JwNewZfParser",
    ),
    (
        "zf-new-kblist-sjk",
        "zf-new-kblist/kblist_with_sjklist_and_empty.json",
        "JwNewZfParser",
    ),
    (
        "zf-new-kblist-wrap",
        "zf-new-kblist/kblist_mobile_deeply_wrapped.json",
        "JwNewZfParser",
    ),
    (
        "zf-new-kblist-missing",
        "zf-new-kblist/kblist_missing_fields.json",
        "JwNewZfParser",
    ),
    (
        "zf-new-kblist-none",
        "zf-new-kblist/kblist_no_courses_this_semester.json",
        "JwNewZfParser",
    ),
    (
        "zf-new-t1-festival",
        "zf-new-html/table1_festival_view.html",
        "JwNewZfParser",
    ),
    (
        "zf-new-grid",
        "zf-new-html/grid_dual_view.html",
        "JwNewZfParser",
    ),
    (
        "zf-new-list",
        "zf-new-html/list_dual_view.html",
        "JwNewZfParser",
    ),
    (
        "zf-new-grid-empty",
        "zf-new-html/grid_empty_semester.html",
        "JwNewZfParser",
    ),
    (
        "zf-new-grid-missing",
        "zf-new-html/grid_missing_fields.html",
        "JwNewZfParser",
    ),
    (
        "zf-new-login",
        "zf-new-html/login_page.html",
        "JwNewZfParser",
    ),
    // ---- 强智全家 (qz / qz_crazy / qz_br / qz_with_node / qz_old) ----
    // fixture _doc: edge_teacher_attr 适用 JwQzCrazyParser
    (
        "qz-base-teacher",
        "qz-base-crazy/edge_teacher_attr.html",
        "JwQzCrazyParser",
    ),
    (
        "qz-crazy-normal",
        "qz-base-crazy/normal_grid.html",
        "JwQzCrazyParser",
    ),
    (
        "qz-crazy-nohdr",
        "qz-base-crazy/normal_grid_no_header.html",
        "JwQzCrazyParser",
    ),
    (
        "qz-crazy-comma",
        "qz-base-crazy/edge_comma_weeks.html",
        "JwQzCrazyParser",
    ),
    (
        "qz-crazy-display",
        "qz-base-crazy/edge_display_none.html",
        "JwQzCrazyParser",
    ),
    (
        "qz-empty-kbtable",
        "qz-base-crazy/empty_kbtable.html",
        "JwQzCrazyParser",
    ),
    (
        "qz-br-normal",
        "qz-br-withnode/timetable_qzbr_normal.html",
        "JwQzBrParser",
    ),
    (
        "qz-wn-space",
        "qz-br-withnode/timetable_qzbr_withnode_space.html",
        "JwQzWithNodeParser",
    ),
    (
        "qz-wn-split",
        "qz-br-withnode/timetable_qzbr_withnode_split_title.html",
        "JwQzWithNodeParser",
    ),
    (
        "qz-br-empty",
        "qz-br-withnode/timetable_kbtable_empty.html",
        "JwQzBrParser",
    ),
    (
        "qz-old-normal",
        "qz-old/timetable_kbtable_normal.html",
        "JwOldQzParser",
    ),
    (
        "qz-old-hidden",
        "qz-old/timetable_kbtable_hidden.html",
        "JwOldQzParser",
    ),
    (
        "qz-old-empty",
        "qz-old/timetable_kbtable_empty.html",
        "JwOldQzParser",
    ),
    // ---- 青果/乘方 (cf) ----
    (
        "cf-typical",
        "cf-chengfang/typical_two_courses.html",
        "JwChengFangParser",
    ),
    (
        "cf-sd",
        "cf-chengfang/single_double_weeks.html",
        "JwChengFangParser",
    ),
    (
        "cf-multi",
        "cf-chengfang/multi_segment_weeks.html",
        "JwChengFangParser",
    ),
    (
        "cf-escaped",
        "cf-chengfang/escaped_quotes_multiline.html",
        "JwChengFangParser",
    ),
    (
        "cf-missing",
        "cf-chengfang/missing_fields.html",
        "JwChengFangParser",
    ),
    (
        "cf-empty",
        "cf-chengfang/empty_timetable.html",
        "JwChengFangParser",
    ),
    (
        "cf-login",
        "cf-chengfang/login_page_no_kbxx.html",
        "JwChengFangParser",
    ),
    // ---- 北大 (pku) / 北师珠 (bnuz) ----
    ("pku-normal", "pku-bnuz/pku_normal.html", "JwPekingParser"),
    (
        "pku-sd",
        "pku-bnuz/pku_single_double_week.html",
        "JwPekingParser",
    ),
    (
        "pku-missing",
        "pku-bnuz/pku_missing_fields.html",
        "JwPekingParser",
    ),
    ("pku-empty", "pku-bnuz/pku_empty.html", "JwPekingParser"),
    ("pku-login", "pku-bnuz/pku_login.html", "JwPekingParser"),
    ("bnuz-normal", "pku-bnuz/bnuz_normal.html", "JwBnuzParser"),
    (
        "bnuz-missing",
        "pku-bnuz/bnuz_missing_fields.html",
        "JwBnuzParser",
    ),
    ("bnuz-empty", "pku-bnuz/bnuz_empty.html", "JwBnuzParser"),
    ("bnuz-login", "pku-bnuz/bnuz_login.html", "JwBnuzParser"),
    // ---- 湖南科技大学 (hnust) ----
    (
        "hnust-hidden",
        "hnust-urp/hnust_kbtable_hidden_div.html",
        "JwHnustParser",
    ),
    (
        "hnust-empty",
        "hnust-urp/hnust_empty_kbtable.html",
        "JwHnustParser",
    ),
    (
        "hnust-login",
        "hnust-urp/hnust_login_page.html",
        "JwHnustParser",
    ),
    // ---- URP (urp) / URP Nova (urp_new) ----
    (
        "urp-displaytag",
        "hnust-urp/urp_displayTag_table.html",
        "JwUrpParser",
    ),
    (
        "urp-striped",
        "hnust-urp/urp_striped_table_trimmed_cols.html",
        "JwUrpParser",
    ),
    (
        "urp-grid",
        "hnust-urp/urp_grid_day_node_td_id.html",
        "JwUrpParser",
    ),
    ("urp-empty", "hnust-urp/urp_grid_empty.html", "JwUrpParser"),
    (
        "urp-new-courses",
        "detection-pages/urp-new-schedule-courses.html",
        "JwNewUrpParser",
    ),
    // ---- 金智 (wisedu) ----
    (
        "wisedu-normal",
        "wisedu-json/xskcb_normal.json",
        "JwWiseduParser",
    ),
    (
        "wisedu-missing",
        "wisedu-json/xskcb_missing_fields.json",
        "JwWiseduParser",
    ),
    (
        "wisedu-empty",
        "wisedu-json/xskcb_empty_rows.json",
        "JwWiseduParser",
    ),
];

/// 基线 expectedPath: 三候选(stem.expected.json / base.expected.json / base.json.expected.json)。
fn expected_path(source_rel: &str) -> String {
    let (dir, base) = source_rel.rsplit_once('/').expect("dir/base");
    let stem = base.rsplit_once('.').map(|(s, _)| s).unwrap_or(base);
    let candidates = [
        format!("{dir}/{stem}.expected.json"),
        format!("{dir}/{base}.expected.json"),
        format!("{dir}/{base}.json.expected.json"),
    ];
    for cand in &candidates {
        if res_or_null(cand).is_some() {
            return cand.clone();
        }
    }
    panic!("expected 缺失: {source_rel} (试过 {candidates:?})");
}

/// expected 行(不用 Course 直接比, 避免依赖其默认值语义); 缺字段按
/// optString→"" / getInt 缺省语义取 0, 必填整数字段缺失即 expected 损坏。
struct ExpectedCourse {
    name: String,
    day: i32,
    start_node: i32,
    end_node: i32,
    start_week: i32,
    end_week: i32,
    ty: i32,
    teacher: String,
    room: String,
}

fn expected_courses(json_text: &str) -> Vec<ExpectedCourse> {
    let root: Value = serde_json::from_str(json_text.trim()).expect("expected json");
    let arr = if json_text.trim().starts_with('[') {
        root.as_array().expect("array")
    } else {
        root.get("courses")
            .and_then(|v| v.as_array())
            .map(|a| a as &Vec<Value>)
            .unwrap_or(&EMPTY)
    };
    arr.iter()
        .map(|o| {
            let s = |k: &str| o.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let n = |k: &str| {
                o.get(k)
                    .and_then(|v| v.as_i64())
                    .unwrap_or_else(|| panic!("expected 缺 {k}")) as i32
            };
            ExpectedCourse {
                name: s("name"),
                day: n("day"),
                start_node: n("startNode"),
                end_node: n("endNode"),
                start_week: n("startWeek"),
                end_week: n("endWeek"),
                ty: n("type"),
                teacher: s("teacher"),
                room: s("room"),
            }
        })
        .collect()
}

static EMPTY: Vec<Value> = Vec::new();

// 基线: every fixture matches its nine-field expected contract。
#[test]
fn every_fixture_matches_nine_field_expected_contract() {
    assert!(CASE_TABLE.len() >= 60, "caseTable 应 >= 60 行");
    let mut ids: Vec<&str> = CASE_TABLE.iter().map(|c| c.0).collect();
    let before = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(before, ids.len(), "id 不得重复");
    let mut failures = String::new();
    for &(id, source_rel, factory) in CASE_TABLE {
        let source = res(source_rel);
        let expected = expected_courses(&res(&expected_path(source_rel)));
        let actual = match generate(factory, &source) {
            Ok(a) => a,
            Err(e) => {
                failures.push_str(&format!("{id}: parser threw {e}\n"));
                continue;
            }
        };
        if expected.len() != actual.len() {
            failures.push_str(&format!(
                "{id}: count expected={} actual={}\n",
                expected.len(),
                actual.len()
            ));
            continue;
        }
        for (i, (e, a)) in expected.iter().zip(actual.iter()).enumerate() {
            if a.name != e.name {
                failures.push_str(&format!(
                    "{id}[{i}].name expected={} actual={}\n",
                    e.name, a.name
                ));
            }
            for (k, exp, v) in [
                ("day", e.day, a.day),
                ("startNode", e.start_node, a.start_node),
                ("endNode", e.end_node, a.end_node),
                ("startWeek", e.start_week, a.start_week),
                ("endWeek", e.end_week, a.end_week),
                ("type", e.ty, a.course_type),
            ] {
                if exp != v {
                    failures.push_str(&format!("{id}[{i}].{k} expected={exp} actual={v}\n"));
                }
            }
            if a.teacher != e.teacher {
                failures.push_str(&format!(
                    "{id}[{i}].teacher expected={} actual={}\n",
                    e.teacher, a.teacher
                ));
            }
            if a.room != e.room {
                failures.push_str(&format!(
                    "{id}[{i}].room expected={} actual={}\n",
                    e.room, a.room
                ));
            }
        }
    }
    assert!(failures.trim().is_empty(), "契约不符:\n{failures}");
}

// 基线: qz missing kbtable throws recognizable parse exception。
// T8 契约: #kbtable 不存在 → Err(消息非空), attempt.exception =
// NO_TABLE_CONTAINER_MARKER, 不再静默空成功。
#[test]
fn qz_missing_kbtable_throws_recognizable_parse_exception() {
    let missing = [
        "qz-base-crazy/missing_kbtable.html",
        "qz-base-crazy/no_kbtable_login.html",
        "qz-br-withnode/login_page.html",
        "qz-old/login_page.html",
    ];
    for path in missing {
        let html = res(path);
        let err = qz::generate(qz::Variant::Base, &html)
            .err()
            .unwrap_or_else(|| panic!("{path}: 缺表必须 Err"));
        assert_eq!(Some("NO_TABLE_CONTAINER_MARKER"), err.exception, "{path}");
        assert!(
            !err.message.trim().is_empty(),
            "{path}: 异常 message 不得为空"
        );
        let out = parser_for("qz", &html).unwrap_or_else(|e| panic!("{path}: registry Err {e}"));
        assert_eq!(
            Some("NO_TABLE_CONTAINER_MARKER".to_string()),
            out.exception,
            "{path} registry exception"
        );
        assert!(out.courses.is_empty(), "{path}: 缺表不得产课");
    }
}
