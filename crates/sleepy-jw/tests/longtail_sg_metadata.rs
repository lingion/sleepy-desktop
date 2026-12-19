//! JwSgMetadataPersistence 携带 2 例(brief 增补, 控制器裁决归 jw-5 解析面):
//! 基线 JwSgMetadataPersistenceTest.kt(b356e2349)第 5/6 例逐字搬入 ——
//! "invalid source config is rejected at the draft boundary" 与
//! "native and JSON exports retain provenance through real parsers"。
//! 归属链: jw-3 记档 → jw-4 移交 → sg-bridge 批 grep 确认 → jw-5 落地。
//! 语义已由 draft codec(JwSgSourceMetadata::read 闸门)与 core format
//! 导出/分发单点承载, 本文件是跨批携带回归锁, 不新增行为。

use sleepy_core::format::{native_exporter, schedule_exporter, schedule_parser};
use sleepy_core::model::{Course, TimeTable};
use sleepy_jw::catalog::School;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot, JwSgSourceMetadata};

fn base_draft_json() -> serde_json::Value {
    let snapshot = JwImportDraftSnapshot {
        school: School {
            sort_key: "U".into(),
            name: "旧课表".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    serde_json::from_str(&JwImportDraftCodec::to_json(&snapshot)).unwrap()
}

// ─── 第 5 例: 非法来源 config 在草稿边界被拒 ──────────────

#[test]
fn invalid_source_config_is_rejected_at_the_draft_boundary() {
    let base = base_draft_json();
    for config in [
        "[]",
        r#"{"firstDayOfWeek":8}"#,
        r#"{"semesterStartDate":"2026-02-30"}"#,
        r#"{"defaultClassDuration":0}"#,
        r#"{"defaultBreakDuration":null}"#,
        r#"{"semesterTotalWeeks":"24"}"#,
    ] {
        let source = format!(r#"{{"schemaVersion":1,"config":{config}}}"#);
        assert!(JwSgSourceMetadata::read(&source).is_none(), "{config}");
        let mut draft = base.clone();
        draft
            .as_object_mut()
            .unwrap()
            .insert("importSourceJson".into(), serde_json::json!(source));
        assert!(
            JwImportDraftCodec::from_json(&draft.to_string()).is_none(),
            "{config}"
        );
    }
}

// ─── 第 6 例: 四路导出经真实解析器保留来源元数据 ────────────

#[test]
fn native_and_json_exports_retain_provenance_through_real_parsers() {
    // 基线 metadata + adapter.name/importUrl 全角与竖线换行压力串。
    let mut metadata: serde_json::Value = serde_json::from_str(
        r#"{"schemaVersion":1,"adapter":{"schoolId":"UJS","adapterId":"UJS_02","name":"研究生","category":"研究生","importUrl":"https://example.edu.cn/yjs"},"config":{"semesterStartDate":null,"semesterTotalWeeks":24,"defaultClassDuration":50,"defaultBreakDuration":0,"firstDayOfWeek":7}}"#,
    ).unwrap();
    let adapter = metadata
        .get_mut("adapter")
        .unwrap()
        .as_object_mut()
        .unwrap();
    adapter.insert(
        "name".into(),
        serde_json::json!("研究生|入口\n二 Ａ１－～　𠮷"),
    );
    adapter.insert(
        "importUrl".into(),
        serde_json::json!("https://example.edu.cn/Ａ１?name=～"),
    );
    let source = metadata.to_string();

    let table = TimeTable {
        name: "回归".into(),
        start_date: "2026-09-07".into(),
        max_week: 24,
        nodes_per_day: 12,
        time_json: String::new(),
        import_source_json: source.clone(),
        ..Default::default()
    };
    let course = Course {
        group_id: "regression".into(),
        table_id: 0,
        course_name: "离散数学".into(),
        teacher: "甲".into(),
        room: "A".into(),
        day: 3,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 4,
        color: "#FF6750A4".into(),
        ..Default::default()
    };
    let courses = vec![course];
    let exported = [
        native_exporter::export_file(
            &table.name,
            &table.start_date,
            24,
            12,
            &table.time_json,
            &courses,
            None,
            &source,
            "",
        ),
        native_exporter::export_share_text(
            &table.name,
            &table.start_date,
            24,
            12,
            &table.time_json,
            &courses,
            None,
            &source,
            "",
        ),
        schedule_exporter::export_wakeup_json(&table, &courses),
        schedule_exporter::export_wakeup_share_text(&table, &courses),
    ];
    for (i, text) in exported.iter().enumerate() {
        let result = schedule_parser::parse(text, 0, "#FF6750A4")
            .unwrap_or_else(|e| panic!("导出形 {i} 解析失败: {e}\n{text}"));
        assert_eq!(source, result.import_source_json, "导出形 {i}");
        assert_eq!(1, result.courses.len(), "导出形 {i}");
        assert_eq!("离散数学", result.courses[0].course_name, "导出形 {i}");
        assert!(
            !result.warnings.iter().any(|w| w.contains("完整性校验")),
            "未篡改导出不得报完整性警告(导出形 {i}): {:?}",
            result.warnings
        );
    }
}
