//! chaoxing parity 1 例携带项(控制器裁决: 解析面归 jw-5, 不属桥执行面)。
//! 基线 JwProtocolOccurrenceParityTest.kt(b356e2349)超星段逐字搬入:
//! "chaoxing bare array and parenthesized week annotation preserve schedule"。
//! 归属链: jw-3 记档 → jw-4 移交 → sg-bridge 批 grep 确认 → jw-5 落地。
//! 语义由既有 chaoxing legacy 通路承载, 本文件是跨批携带回归锁。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::chaoxing::legacy_generate;
use sleepy_jw::registry::{parser_for, select_best};

fn weeks(courses: &[Course]) -> std::collections::BTreeSet<i32> {
    courses
        .iter()
        .flat_map(|c| {
            (c.start_week..=c.end_week).filter(move |week| {
                c.course_type == 0
                    || (c.course_type == 1 && week % 2 == 1)
                    || (c.course_type == 2 && week % 2 == 0)
            })
        })
        .collect()
}

#[test]
fn chaoxing_bare_array_and_parenthesized_week_annotation_preserve_schedule() {
    let source = r#"[{"kcmc":"<b>数学</b>","xq":"4","djc":5,"tmc":"教师","croommc":"A101","zc":"1(调整2),3-5","zctype":"0"}]"#;
    let actual = legacy_generate(source);
    assert!(!actual.is_empty());
    assert_eq!(
        std::collections::BTreeSet::from([1, 3, 4, 5]),
        weeks(&actual)
    );
    assert!(actual.iter().all(|c| c.day == 4));
    assert!(actual.iter().all(|c| c.start_node == 5));
    // registry 路由(login_chaoxing 键 = 基线 JwChaoxingLegacyParser 通路)。
    assert_eq!(
        actual,
        parser_for("login_chaoxing", source).unwrap().courses
    );
    assert_eq!(actual, select_best(source, Some("login_chaoxing")).0);
}
