//! JwShsmuDraftOriginTest 3 例逐字对位 (基线 JwShsmuDraftOriginTest.kt, b356e2349, 全文 31 行)。
//! 草稿 codec 面: datedCourseOrigin 校验已在 src/draft.rs 落地 (jw-5 记档),
//! 本文件是收口回归锁, 生产预期零改动。

use serde_json::Value;
use sleepy_jw::catalog::School;
use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};

fn snapshot() -> JwImportDraftSnapshot {
    JwImportDraftSnapshot {
        school: School {
            sort_key: "S".into(),
            name: "上海交通大学医学院".into(),
            ty: Some("shsmu".into()),
            ..Default::default()
        },
        courses: vec![Course::new("解剖学", "", "", 2, 1, 2, 6, 6)],
        periods: Vec::new(),
        term_start_date: "2026-09-14".into(),
        ..Default::default()
    }
}

// 基线 :13-20 — originalCalendarSurvivesEditedDateAndDraftRoundTrip
#[test]
fn original_calendar_survives_edited_date_and_draft_round_trip() {
    let mut json: Value = serde_json::from_str(&JwImportDraftCodec::to_json(&snapshot())).unwrap();
    json.as_object_mut()
        .unwrap()
        .insert("datedCourseOrigin".into(), Value::from("2026-09-07"));
    let restored = JwImportDraftCodec::from_json(&json.to_string()).unwrap();
    let saved: Value = serde_json::from_str(&JwImportDraftCodec::to_json(&restored)).unwrap();
    assert_eq!(
        "2026-09-07",
        saved
            .get("datedCourseOrigin")
            .and_then(Value::as_str)
            .unwrap()
    );
    assert_eq!("2026-09-14", restored.term_start_date);
    assert_eq!(1, restored.courses.len());
    assert_eq!(6, restored.courses[0].start_week);
}

// 基线 :21-26 — invalidDatedOriginIsNotSilentlyLoadedAsOrdinaryCourseWeeks
#[test]
fn invalid_dated_origin_is_not_silently_loaded_as_ordinary_course_weeks() {
    for value in ["2026-02-30", "2026-09-08", "bad"] {
        let mut json: Value =
            serde_json::from_str(&JwImportDraftCodec::to_json(&snapshot())).unwrap();
        json.as_object_mut()
            .unwrap()
            .insert("datedCourseOrigin".into(), Value::from(value));
        assert!(
            JwImportDraftCodec::from_json(&json.to_string()).is_none(),
            "datedCourseOrigin={value} 必须拒包"
        );
    }
}

// 基线 :27-30 — oldDraftWithoutDatedOriginRemainsReadable
#[test]
fn old_draft_without_dated_origin_remains_readable() {
    let mut json: Value = serde_json::from_str(&JwImportDraftCodec::to_json(&snapshot())).unwrap();
    json.as_object_mut().unwrap().remove("datedCourseOrigin");
    assert!(JwImportDraftCodec::from_json(&json.to_string()).is_some());
}
