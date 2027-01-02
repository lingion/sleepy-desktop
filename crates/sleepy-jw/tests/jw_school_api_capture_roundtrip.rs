//! jw-school-api-script 批次: `JwSuesCaptureScript` 回传数据形状与桌面
//! `parsers::sues::generate` 入口对齐回归。样例取自安卓 v1.1.0 自带脚本
//! 测试 `test_sues_capture.cjs` 里的离线载荷(即脚本 `finish()` 回调的
//! `data` 字段原文), 断言课程名/星期/节次/周次。
//!
//! ccibe/cppu/jlu_post 三校的离线信封(`tests/fixtures/android/jw/fixtures/
//! school-api/*-offline-envelope.json`)到课程的回归已在
//! `longtail_ccibe_cppu_shcc.rs`(`production_collector_envelopes_preserve_
//! occurrences_and_draft_persistence`)与
//! `longtail_ahmu_gdei_jlu.rs`(`jlu_production_collector_feeds_exact_
//! fields_to_parser_and_draft`)覆盖, 本文件不重复断言, 只补 sues。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::sues;

#[test]
fn sues_offline_sample_parses_two_week_occurrences() {
    // test_sues_capture.cjs 第二个离线样例载荷, 即脚本 finish() 的
    // data 字段原文(JwSuesCaptureScript 不做任何信封改写)。
    let source = r#"{"studentTableVms":[{"activities":[{"courseName":"数学","weekIndexes":[1,9],"weekday":2,"startUnit":3,"endUnit":4}]}]}"#;
    let mut expected_week1 = Course::new("数学", "", "", 2, 3, 4, 1, 1);
    expected_week1.start_time = "09:55".to_string();
    expected_week1.end_time = "11:15".to_string();
    let mut expected_week9 = Course::new("数学", "", "", 2, 3, 4, 9, 9);
    expected_week9.start_time = "09:55".to_string();
    expected_week9.end_time = "11:15".to_string();
    assert_eq!(vec![expected_week1, expected_week9], sues::generate(source));
}
