//! JwImportReportTest.kt(8)+ JwImportViewModelBridgeTest.kt(1)+
//! JwImportFieldIntegrityTest.kt 用例 3(映射器拒绝非法坐标; 用例 1/2/4/5 依赖
//! JwEams5Parser/JwJzParser, 记档 jw-2/jw-3)逐条移植。

use chrono::NaiveDate;
use sleepy_jw::catalog::{School, STATUS_GRAD_UNVERIFIED, STATUS_UNVERIFIED};
use sleepy_jw::course::Course;
use sleepy_jw::draft::{to_course_entities, JwImportReport, NEU_FETCH_JS};

fn school() -> School {
    School {
        sort_key: "测".into(),
        name: "测试大学".into(),
        url: "https://jw.example.edu.cn/index".into(),
        ty: Some("zf_new".into()),
        status: STATUS_UNVERIFIED.into(),
        sort_key_full: "ceshidaxue".into(),
        catalog_id: "MOE-12345".into(),
        ..School::default()
    }
}

fn date() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 10, 18).unwrap()
}

// ---- JwImportReportTest ----

#[test]
fn report_carries_every_field_the_maintainer_registry_needs() {
    let text = JwImportReport::build(&school(), 37, "1.0.62", 10062, date());
    assert!(text.contains("测试大学"));
    assert!(text.contains("MOE-12345"));
    assert!(text.contains("zf_new"));
    assert!(text.contains("https://jw.example.edu.cn/index"));
    assert!(text.contains("37"));
    assert!(text.contains("1.0.62"));
    assert!(text.contains("10062"));
    assert!(text.contains("2026-10-18"));
}

#[test]
fn report_is_headed_with_a_paste_marker_for_the_qq_group() {
    let text = JwImportReport::build(&school(), 37, "1.0.62", 10062, date());
    assert!(text.starts_with(JwImportReport::PASTE_MARKER));
    assert_eq!(JwImportReport::PASTE_MARKER, "[Sleepy导入成功]");
}

#[test]
fn report_never_contains_user_credentials_or_account_values() {
    let text = JwImportReport::build(&school(), 37, "1.0.62", 10062, date()).to_lowercase();
    for word in ["password", "token", "session", "cookie", "jsessionid"] {
        assert!(!text.contains(word), "报告泄漏敏感词 {word}");
    }
}

#[test]
fn protocol_falls_back_to_raw_type_when_display_name_has_no_entry() {
    let weird = School {
        ty: Some("brand_new_protocol".into()),
        ..school()
    };
    let text = JwImportReport::build(&weird, 5, "1.0.62", 10062, date());
    assert!(text.contains("brand_new_protocol"));
}

#[test]
fn null_protocol_renders_as_unknown_placeholder() {
    let no_type = School {
        ty: None,
        ..school()
    };
    let text = JwImportReport::build(&no_type, 5, "1.0.62", 10062, date());
    assert!(text.contains(JwImportReport::UNKNOWN));
    assert!(text.contains("unknown (unknown)"));
}

#[test]
fn grad_unverified_school_keeps_its_status_in_the_report() {
    let grad = School {
        status: STATUS_GRAD_UNVERIFIED.into(),
        ..school()
    };
    let text = JwImportReport::build(&grad, 12, "1.0.62", 10062, date());
    assert!(text.contains(STATUS_GRAD_UNVERIFIED));
    assert!(text.contains("grad_unverified"));
}

#[test]
fn course_count_zero_still_produces_a_valid_report_line() {
    let text = JwImportReport::build(&school(), 0, "1.0.62", 10062, date());
    assert!(text.contains("courses=0"));
}

#[test]
fn build_is_pure_across_repeated_calls() {
    let a = JwImportReport::build(&school(), 37, "1.0.62", 10062, date());
    let b = JwImportReport::build(&school(), 37, "1.0.62", 10062, date());
    assert_eq!(a, b);
}

// ---- JwImportViewModelBridgeTest ----

#[test]
fn neu_fetch_js_follows_the_mobile_schedule_api_sequence() {
    assert!(NEU_FETCH_JS.contains("/jwapp/sys/homeapp/api/home/currentUser.do"));
    assert!(NEU_FETCH_JS.contains("getMyScheduledCampus.do?termCode="));
    assert!(NEU_FETCH_JS.contains("getMyScheduleDetail.do"));
    assert!(NEU_FETCH_JS.contains("termCode="));
    assert!(NEU_FETCH_JS.contains("campusCode="));
    assert!(NEU_FETCH_JS.contains("type=term"));
    assert!(NEU_FETCH_JS.contains("arrangedList"));
    assert!(NEU_FETCH_JS.contains("onWiseduResult"));
    assert!(
        NEU_FETCH_JS.contains("NEU_HOSTS = ['jwxt.neu.edu.cn', 'byxt.buaa.edu.cn']"),
        "host 闸必须为 NEU_HOSTS 白名单 (NEU + byxt)"
    );
    assert!(NEU_FETCH_JS.contains("isSupportedHost"));
}

// ---- JwImportFieldIntegrityTest 用例 3 ----

#[test]
fn entity_mapper_must_reject_invalid_coordinates_rather_than_move_courses() {
    let valid = Course::new("课", "", "", 3, 5, 6, 2, 8);
    let invalid = [
        Course {
            day: 0,
            ..valid.clone()
        },
        Course {
            day: 8,
            ..valid.clone()
        },
        Course {
            start_node: 0,
            ..valid.clone()
        },
        Course {
            end_node: 4,
            ..valid.clone()
        },
        Course {
            start_week: 0,
            ..valid.clone()
        },
        Course {
            end_week: 1,
            ..valid.clone()
        },
        Course {
            course_type: 3,
            ..valid.clone()
        },
    ];
    for course in &invalid {
        let err = to_course_entities(std::slice::from_ref(course), 1, "#FF123456")
            .expect_err(&format!("{course:?} 必须被拒绝"));
        assert_eq!(err, "课程的星期、节次或周次无效：课");
    }
    // 合法坐标照常映射: step = end-start+1, ownTime 派生。
    let ok = to_course_entities(&[valid], 3, "#FF123456").unwrap();
    assert_eq!(ok[0].step, 2);
    assert_eq!(ok[0].table_id, 3);
    assert_eq!(ok[0].color, "#FF123456");
    assert!(!ok[0].own_time);
}

#[test]
fn actual_time_import_does_not_mark_regular_nodes_as_edge_nodes() {
    // Android b356e2349 JwImportViewModel.kt:660-680 只给 ownTime 与
    // isIrregularTime 赋 hasActualTime, isIrregularNode 沿用 CourseEntity.kt:104
    // 的 false 默认值。两种导入都保留原节次和跨度。
    for (start, end, expected_actual) in [("", "", false), ("08:15", "09:50", true)] {
        let jw = Course {
            start_time: start.into(),
            end_time: end.into(),
            ..Course::new("实验", "A101", "王老师", 3, 5, 6, 2, 8)
        };
        let entities = to_course_entities(&[jw], 9, "#FF6750A4").unwrap();
        assert_eq!(entities.len(), 1);
        let entity = &entities[0];
        assert_eq!(entity.own_time, expected_actual);
        assert_eq!(entity.is_irregular_time(), expected_actual);
        assert!(!entity.is_irregular_node);
        assert_eq!((entity.start_node, entity.step), (5, 2));
        assert_eq!(entity.start_time, start);
        assert_eq!(entity.end_time, end);
    }
}

#[test]
fn existing_course_edge_flags_stay_readable_in_database_and_entity_json() {
    // 映射器只影响新导入。旧记录的边缘标志仍由原列和原 JSON 字段读取,
    // 不因 ownTime=true 被重算、清零或触发 schema 迁移。
    let conn = sleepy_core::db::open_memory().unwrap();
    let table_id =
        sleepy_core::db::insert_time_table(&conn, &sleepy_core::model::TimeTable::default())
            .unwrap();
    for edge in [true, false] {
        let existing = sleepy_core::model::Course {
            table_id,
            group_id: "legacy".into(),
            course_name: "旧课".into(),
            own_time: true,
            is_irregular_node: edge,
            start_time: "08:15".into(),
            end_time: "09:50".into(),
            ..sleepy_core::model::Course::default()
        };
        let id = sleepy_core::db::insert_course(&conn, &existing).unwrap();
        let expected = sleepy_core::model::Course { id, ..existing };
        assert_eq!(sleepy_core::db::get_course(&conn, id).unwrap(), expected);
        let json = serde_json::to_string(&expected).unwrap();
        let restored: sleepy_core::model::Course = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, expected);
    }
}
