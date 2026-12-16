//! screens-5 草稿箱状态契约 (基线 b356e2349):
//! - ImportDraftDao.kt observeAll ORDER BY updatedAt DESC;
//! - ImportDraftRepository.kt get = getById + Codec.fromJson (缺失/坏载荷同为 null);
//! - JwImportActivity.kt:659-662 恢复失败 → import_drafts_empty 文案;
//! - strings.xml:1098-1102 草稿箱文案五串;
//! - jw-1 已落 draft codec/restore_draft_config/退出三键 reducer, 本层只消费。
//!
//! ImportFieldIntegrity 用例 1 全链: eams5 generate → draft codec → to_course_entities。

use sleepy_app::screens::import::draft_box::{
    saved_at_text, DraftBox, DRAFT_BOX_EMPTY, DRAFT_BOX_TITLE, DRAFT_DELETE_LABEL,
    DRAFT_RESTORE_LABEL,
};
use sleepy_jw::catalog::School;
use sleepy_jw::course::Course;
use sleepy_jw::draft::{
    to_course_entities, ImportStage, JwImportDraftCodec, JwImportDraftSnapshot,
};
use sleepy_jw::parsers::eams5;

fn school() -> School {
    School {
        sort_key: "T".into(),
        name: "字段回归".into(),
        ..School::default()
    }
}

fn snapshot() -> JwImportDraftSnapshot {
    JwImportDraftSnapshot {
        school: school(),
        courses: vec![Course::new("课", "A101", "甲", 3, 5, 6, 2, 8)],
        ..JwImportDraftSnapshot::default()
    }
}

#[test]
fn strings_are_byte_exact_to_strings_xml_1098_1102() {
    assert_eq!(DRAFT_BOX_TITLE, "导入草稿");
    assert_eq!(DRAFT_BOX_EMPTY, "暂无保存的导入草稿");
    assert_eq!(DRAFT_RESTORE_LABEL, "恢复草稿");
    assert_eq!(DRAFT_DELETE_LABEL, "删除草稿");
    assert_eq!(saved_at_text("2026-12-13 10:00"), "保存于 2026-12-13 10:00");
}

#[test]
fn empty_box_reports_empty_state_message() {
    let box_ = DraftBox::new();
    assert!(box_.is_empty());
    assert!(box_.rows().is_empty());
    assert_eq!(box_.empty_message(), Some(DRAFT_BOX_EMPTY));
    assert_eq!(box_.restore("missing"), None);
    assert_eq!(box_.restore_error("missing"), Some(DRAFT_BOX_EMPTY));
}

#[test]
fn rows_follow_updated_at_desc_with_stable_ties() {
    let mut box_ = DraftBox::new();
    box_.save("a", &snapshot(), "", "", 100);
    box_.save("b", &snapshot(), "", "", 300);
    box_.save("c", &snapshot(), "", "", 200);
    box_.save("d", &snapshot(), "", "", 300);
    let rows = box_.rows();
    let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
    // ORDER BY updatedAt DESC; 同刻平票保持插入顺序 (确定性模型)。
    assert_eq!(ids, vec!["b", "d", "c", "a"]);
    assert_eq!(box_.rows()[0].updated_at, 300);
    assert_eq!(box_.rows()[0].restore_label, "恢复草稿");
    assert_eq!(box_.rows()[0].delete_label, "删除草稿");
}

#[test]
fn save_round_trips_through_codec_and_restore_config() {
    let mut box_ = DraftBox::new();
    box_.save("id-1", &snapshot(), "jw", "https://jw.example", 10);
    let restored = box_.restore("id-1").expect("存活草稿");
    // 空白表名 → 教务导入 - {school.name}; bindPeriodTableId=-1; activeImport=true。
    assert_eq!(restored.table_name, "教务导入 - 字段回归");
    assert_eq!(restored.bind_period_table_id, -1);
    assert!(restored.active_import);
    assert_eq!(restored.stage, ImportStage::ConfigureConfirm);
    assert_eq!(restored.term_week_text, "8");
    assert_eq!(restored.term_week_count, 8);
    assert_eq!(box_.empty_message(), None);
}

#[test]
fn update_missing_is_noop_and_existing_bumps_order() {
    let mut box_ = DraftBox::new();
    box_.save("a", &snapshot(), "", "", 100);
    box_.save("b", &snapshot(), "", "", 200);
    assert!(!box_.update("ghost", &snapshot(), 999));
    let mut newer = snapshot();
    newer.table_name = "改名后".into();
    assert!(box_.update("a", &newer, 500));
    let rows = box_.rows();
    let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b"]);
    assert_eq!(box_.rows()[0].updated_at, 500);
    assert_eq!(box_.restore("a").unwrap().table_name, "改名后");
}

#[test]
fn save_with_same_id_replaces_row() {
    let mut box_ = DraftBox::new();
    box_.save("dup", &snapshot(), "first", "", 100);
    let mut second = snapshot();
    second.table_name = "第二份".into();
    box_.save("dup", &second, "second", "", 200);
    assert_eq!(box_.rows().len(), 1);
    assert_eq!(box_.rows()[0].source_type, "second");
    assert_eq!(box_.restore("dup").unwrap().table_name, "第二份");
}

#[test]
fn delete_removes_row_and_restore_turns_into_empty_state() {
    let mut box_ = DraftBox::new();
    box_.save("gone", &snapshot(), "", "", 100);
    box_.delete("gone");
    assert!(box_.is_empty());
    assert_eq!(box_.restore("gone"), None);
    assert_eq!(box_.restore_error("gone"), Some(DRAFT_BOX_EMPTY));
    // 删除不存在 id 幂等。
    box_.delete("gone");
}

#[test]
fn corrupt_payload_maps_to_same_empty_state_message() {
    let mut box_ = DraftBox::new();
    // Repository.get: getById 命中但 fromJson 失败同样返回 null (:22)。
    box_.insert_raw("bad".into(), "{not json".into(), 100);
    assert!(!box_.is_empty());
    assert_eq!(box_.rows().len(), 1);
    assert_eq!(box_.restore("bad"), None);
    assert_eq!(box_.restore_error("bad"), Some(DRAFT_BOX_EMPTY));
}

#[test]
fn import_field_integrity_case1_survives_draft_and_entity_mapping() {
    // JwImportFieldIntegrityTest 用例 1 逐字夹具 (b356e2349)。
    let source = r#"{"studentTableVm":{"activities":[
            {"courseName":"实验","weekday":3,"startUnit":5,"endUnit":6,"weekIndexes":[2,6],
             "teachers":["甲","乙"],"room":"A101","credits":2.5,"lessonCode":"LAB01","lessonRemark":"分组教学"}
        ]}}"#;
    let parsed = eams5::generate(source);
    let snap = JwImportDraftSnapshot {
        school: school(),
        courses: parsed,
        ..JwImportDraftSnapshot::default()
    };
    let decoded =
        JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snap)).expect("草稿往返");
    let entities = to_course_entities(&decoded.courses, 3, "#FF123456").expect("实体映射");
    assert_eq!(
        entities.iter().map(|c| c.start_week).collect::<Vec<_>>(),
        vec![2, 6]
    );
    for c in &entities {
        assert_eq!(c.credit as f32, 2.5f32);
        assert_eq!(c.note, "LAB01分组教学");
        assert_eq!(c.teacher, "甲/乙");
        assert_eq!(c.room, "A101");
        assert_eq!(c.table_id, 3);
        assert_eq!(c.color, "#FF123456");
        assert_eq!(c.day, 3);
        assert_eq!(c.start_node, 5);
        assert_eq!(c.step, 2);
    }
}
