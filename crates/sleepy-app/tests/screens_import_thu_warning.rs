//! host-runtime 义务 3: ParserWarning 宿主生产端接线。
//! 基线 JwImportActivity.kt:1161-1164(lastAttempts 首个 thu 尝试的
//! matchedFeatures 取 "thu:skipped-unsupported=" 前缀, substringAfter('=')
//! toIntOrNull ?: 0) + :821-822(TYPE_THU && count>0 → jw_thu_skipped_courses
//! 格式文案, 否则 null) + :1179-1181(空课程分支同文案优先于诊断)。
//! 消费端 preview_sections_with_warning 红条已由 screens-5 锁定,
//! 本批只落宿主生产函数与文案键。

use sleepy_app::screens::import::preview_ui::PreviewSectionKind;
use sleepy_app::screens::import::thu_warning::{thu_parser_warning, thu_skipped_count};
use sleepy_jw::registry::ParserOutput;

fn thu_attempt(features: &[&str]) -> ParserOutput {
    ParserOutput {
        courses: Vec::new(),
        confidence: 0,
        matched_features: features.iter().map(|s| s.to_string()).collect(),
        exception: None,
    }
}

#[test]
fn skipped_count_reads_first_thu_attempt_feature() {
    let attempts = vec![
        ("qz", thu_attempt(&["qz-2024-tooltip"])),
        (
            "thu",
            thu_attempt(&["thu:grid", "thu:skipped-unsupported=3"]),
        ),
        ("thu", thu_attempt(&["thu:skipped-unsupported=99"])),
    ];
    assert_eq!(3, thu_skipped_count(Some("thu"), &attempts));
}

#[test]
fn skipped_count_zero_when_type_not_thu_or_feature_absent_or_bad_int() {
    let with_feature = vec![("thu", thu_attempt(&["thu:skipped-unsupported=2"]))];
    assert_eq!(0, thu_skipped_count(Some("qz"), &with_feature));
    assert_eq!(0, thu_skipped_count(None, &with_feature));
    let absent = vec![("thu", thu_attempt(&["thu:grid"]))];
    assert_eq!(0, thu_skipped_count(Some("thu"), &absent));
    let bad = vec![("thu", thu_attempt(&["thu:skipped-unsupported=abc"]))];
    assert_eq!(0, thu_skipped_count(Some("thu"), &bad));
    assert_eq!(0, thu_skipped_count(Some("thu"), &[]));
}

#[test]
fn warning_text_formats_verbatim_zh_and_gates_on_type_and_count() {
    // 修复轮 1 F2: 文案经 strings.rs jw_thu_skipped_courses 键 %1$d 槽
    // 格式化(values-zh-rCN strings.xml:1149 逐字), 禁模块内硬编码常量。
    let attempts = vec![("thu", thu_attempt(&["thu:skipped-unsupported=3"]))];
    let warning =
        thu_parser_warning(Some("thu"), &attempts, "zh-CN").expect("THU 且 count>0 必产红条文案");
    assert_eq!(
        warning,
        "有 3 条清华课程安排因信息不完整或周次、时段格式不受支持而跳过。请核对教务课表并手动补录。"
    );
    assert_eq!(None, thu_parser_warning(Some("qz"), &attempts, "zh-CN"));
    let zero = vec![("thu", thu_attempt(&["thu:skipped-unsupported=0"]))];
    assert_eq!(None, thu_parser_warning(Some("thu"), &zero, "zh-CN"));
}

#[test]
fn warning_text_en_locale_formats_english_single_point() {
    // 修复轮 1 F2: en locale 路径生效(values-en strings.xml:1195 逐字)。
    let attempts = vec![("thu", thu_attempt(&["thu:skipped-unsupported=2"]))];
    let warning = thu_parser_warning(Some("thu"), &attempts, "en").expect("en 路径同判据产文案");
    assert_eq!(
        warning,
        "2 THU course entries were skipped because details were incomplete or the weeks or times are unsupported. Check the official timetable and add them manually."
    );
    assert!(
        sleepy_app::render::strings::resolve_string_locale("jw_thu_skipped_courses", "en")
            .starts_with("%1$d THU course entries"),
        "英文真源 = strings.rs 单点 en_table"
    );
}

#[test]
fn strings_single_point_resolves_thu_skipped_key_verbatim() {
    assert_eq!(
        sleepy_app::render::strings::resolve_string("jw_thu_skipped_courses"),
        "有 %1$d 条清华课程安排因信息不完整或周次、时段格式不受支持而跳过。请核对教务课表并手动补录。"
    );
}

#[test]
fn red_banner_section_consumes_host_warning_first_in_order() {
    // 消费链贯通: 宿主文案 → screens-5 已锁 preview_sections_with_warning
    // 红条首位(errorContainer/onErrorContainer)。preview 用最小合法构造。
    let parsed = sleepy_core::format::schedule_parser::parse(
        r#"{"name":"T","courses":[{"name":"C","day":1,"startNode":1,"step":1,"startWeek":1,"endWeek":2,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"}],"nodesPerDay":1}}"#,
        0,
        "#FF6750A4",
    )
    .unwrap();
    let preview =
        sleepy_jw::pipeline::preview::create_import_preview(parsed, 0, "", &[], Vec::new(), "");
    let attempts = vec![("thu", thu_attempt(&["thu:skipped-unsupported=2"]))];
    let warning = thu_parser_warning(Some("thu"), &attempts, "zh-CN").unwrap();
    let sections = sleepy_app::screens::import::preview_ui::preview_sections_with_warning(
        &preview,
        Some(&warning),
    );
    assert_eq!(PreviewSectionKind::ParserWarning, sections[0].kind);
    assert_eq!("errorContainer", sections[0].container);
    assert_eq!(Some("onErrorContainer"), sections[0].fg);
    assert_eq!(vec![warning], sections[0].items);
}
