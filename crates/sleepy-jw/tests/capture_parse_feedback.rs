//! Android b356e2349f2faa35fb760a9d76a66e573ba207dc:
//! ui/screen/imports/JwImportActivity.kt:1161-1185 读取第一个 THU 跳过计数,
//! 空课按 THU 专用提示、页面诊断、普通空学期的顺序分流。
//! :1175 使用抓取原文 html, :1187 返回只在空课分支发生。

use sleepy_jw::catalog::School;
use sleepy_jw::diagnostics::{capture_parse_feedback, CaptureParseOutcome};
use sleepy_jw::draft::DiagCategory;
use sleepy_jw::registry::ParserAttempt;

fn attempt(ty: Option<&str>, features: &[&str]) -> ParserAttempt {
    ParserAttempt {
        parser_name: "capture-test-parser".to_string(),
        ty: ty.map(str::to_string),
        course_count: 0,
        confidence: 95,
        matched_features: features.iter().map(|feature| feature.to_string()).collect(),
        exception: None,
    }
}

#[test]
fn empty_thu_result_prioritizes_skipped_hint_and_keeps_raw_diagnosis() {
    let attempts = [
        attempt(Some("qz"), &["thu:skipped-unsupported=99"]),
        attempt(Some("thu"), &["thu:skipped-unsupported=2"]),
    ];
    // :1175 诊断原始登录页, 不能改用详情补全或日期绑定后的内容。
    let raw_html = "<html><body><form action='/login'></form>暂无课程</body></html>";
    let feedback = capture_parse_feedback(raw_html, "", None, Some("thu"), 0, &attempts);
    assert_eq!(feedback.outcome, CaptureParseOutcome::ThuUnsupported);
    assert_eq!(feedback.thu_skipped_count, 2);
    let diagnostic = feedback.diagnostic.unwrap();
    assert_eq!(diagnostic.category, DiagCategory::SessionExpired);
    assert_eq!(diagnostic.course_count, 0);
    assert_eq!(diagnostic.attempts, attempts);
}

#[test]
fn supported_courses_continue_import_with_nonblocking_thu_warning() {
    // :1166-1187 只阻断空课, 已解析课程保留供确认页消费的跳过计数。
    let feedback = capture_parse_feedback(
        "<html><body>请重新登录</body></html>",
        "",
        None,
        Some("thu"),
        1,
        &[attempt(Some("thu"), &["thu:skipped-unsupported=3"])],
    );
    assert_eq!(feedback.outcome, CaptureParseOutcome::ContinueImport);
    assert_eq!(feedback.thu_skipped_count, 3);
    assert!(feedback.diagnostic.is_none());
}

#[test]
fn other_effective_protocols_ignore_thu_attempt_warning() {
    for ty in [None, Some("ucas"), Some("shsmu"), Some("qz"), Some("THU")] {
        let feedback = capture_parse_feedback(
            "<html><body>请重新登录</body></html>",
            "",
            None,
            ty,
            0,
            &[attempt(Some("thu"), &["thu:skipped-unsupported=2"])],
        );
        assert_eq!(feedback.outcome, CaptureParseOutcome::ClassifiedEmpty);
        assert_eq!(feedback.thu_skipped_count, 0);
        assert_eq!(
            feedback.diagnostic.unwrap().category,
            DiagCategory::SessionExpired
        );
    }
}

#[test]
fn thu_skip_count_uses_kotlin_integer_rules_without_trimming() {
    // :1164 toIntOrNull 接受符号和 i32 边界, 空白或溢出则后备为零。
    for (raw, expected) in [
        ("2", 2),
        ("+2", 2),
        ("0", 0),
        ("-2", -2),
        ("2147483647", i32::MAX),
        ("-2147483648", i32::MIN),
        ("2147483648", 0),
        ("-2147483649", 0),
        (" 2", 0),
        ("2 ", 0),
        ("", 0),
        ("bad", 0),
    ] {
        let feature = format!("thu:skipped-unsupported={raw}");
        let feedback = capture_parse_feedback(
            "",
            "",
            None,
            Some("thu"),
            0,
            &[attempt(Some("thu"), &[&feature])],
        );
        assert_eq!(feedback.thu_skipped_count, expected, "raw={raw:?}");
        assert_eq!(
            feedback.outcome,
            if expected > 0 {
                CaptureParseOutcome::ThuUnsupported
            } else {
                CaptureParseOutcome::EmptySemester
            },
            "raw={raw:?}"
        );
        assert!(feedback.diagnostic.is_none());
    }
}

#[test]
fn thu_skip_count_never_falls_through_first_matching_attempt_or_feature() {
    for attempts in [
        vec![
            attempt(
                Some("thu"),
                &["thu:skipped-unsupported=bad", "thu:skipped-unsupported=2"],
            ),
            attempt(Some("thu"), &["thu:skipped-unsupported=3"]),
        ],
        vec![
            attempt(Some("thu"), &[]),
            attempt(Some("thu"), &["thu:skipped-unsupported=3"]),
        ],
        vec![attempt(None, &["thu:skipped-unsupported=3"])],
    ] {
        let feedback = capture_parse_feedback("", "", None, Some("thu"), 0, &attempts);
        assert_eq!(feedback.thu_skipped_count, 0);
        assert_eq!(feedback.outcome, CaptureParseOutcome::EmptySemester);
        assert!(feedback.diagnostic.is_none());
    }

    let feedback = capture_parse_feedback(
        "",
        "",
        None,
        Some("thu"),
        0,
        &[attempt(
            Some("thu"),
            &[
                "thu:skipped-unsupported-other=9",
                "thu:skipped-unsupported=2",
                "thu:skipped-unsupported=3",
            ],
        )],
    );
    assert_eq!(feedback.thu_skipped_count, 2);
    assert_eq!(feedback.outcome, CaptureParseOutcome::ThuUnsupported);
}

#[test]
fn empty_courses_without_thu_skip_follow_page_diagnosis() {
    // :1181-1182 有诊断就交给诊断映射, 包括明确空学期, 不退回普通文案。
    for (raw_html, category) in [
        (
            "<html><body>请重新登录</body></html>",
            DiagCategory::SessionExpired,
        ),
        (
            "<html><body>本学期暂无课程</body></html>",
            DiagCategory::EmptySemester,
        ),
        (
            "<html><body>个人首页</body></html>",
            DiagCategory::NoTableContainer,
        ),
    ] {
        let feedback = capture_parse_feedback(
            raw_html,
            "",
            None,
            Some("thu"),
            0,
            &[attempt(Some("thu"), &["thu:skipped-unsupported=0"])],
        );
        assert_eq!(feedback.outcome, CaptureParseOutcome::ClassifiedEmpty);
        assert_eq!(feedback.thu_skipped_count, 0);
        assert_eq!(feedback.diagnostic.unwrap().category, category);
    }
}

#[test]
fn empty_capture_passes_school_protocol_to_page_diagnosis() {
    // :1175 school=sch; JwParseDiagnostics.kt:204-222 比较配置协议与页面容器。
    let school = School::new("Q", "测试学校", "https://jw.example.edu.cn", Some("qz"));
    let feedback = capture_parse_feedback(
        "<html><body><table id='Table1'><tr><td>第1节</td></tr></table></body></html>",
        "",
        Some(&school),
        Some("qz"),
        0,
        &[],
    );
    assert_eq!(feedback.outcome, CaptureParseOutcome::ClassifiedEmpty);
    assert_eq!(feedback.thu_skipped_count, 0);
    assert_eq!(
        feedback.diagnostic.unwrap().category,
        DiagCategory::WrongProtocol
    );
}

#[test]
fn blank_raw_capture_uses_android_fallback_unless_thu_has_skipped_courses() {
    // :1173-1178 classify 对空白抛异常, catch 后 diag=null, :1184 普通空学期。
    for raw_html in ["", " ", "\t\r\n"] {
        for (count, outcome) in [
            ("0", CaptureParseOutcome::EmptySemester),
            ("2", CaptureParseOutcome::ThuUnsupported),
        ] {
            let feature = format!("thu:skipped-unsupported={count}");
            let feedback = capture_parse_feedback(
                raw_html,
                "",
                None,
                Some("thu"),
                0,
                &[attempt(Some("thu"), &[&feature])],
            );
            assert_eq!(feedback.outcome, outcome);
            assert!(feedback.diagnostic.is_none());
        }
    }
}
