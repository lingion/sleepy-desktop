//! ZF JsonBinding 2 例携带项(控制器裁决: 解析面归 jw-5, 不属桥执行面)。
//! 基线 JwJsonBindingResilienceTest.kt(b356e2349) ZF 段逐字搬入:
//! "ZF arbitrary bindings and nested wrappers preserve full fields" 与
//! "ZF examples and comments cannot override actual schedule"。
//! 归属链: jw-3 记档 → jw-4 移交 → sg-bridge 批 grep 确认 → jw-5 落地。
//! 语义在 jw-3 的 zf_new 直译(crate::script::json::find + 掩码)里已存在,
//! 本文件是跨批携带的回归锁, 不新增行为。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::zf_new;
use sleepy_jw::registry::{parser_for, select_best};

fn zf_json() -> &'static str {
    r#"[{"kcmc":"专题","xm":"张/李","cdmc":"A101","xqj":7,"jc":"13-14","zcd":"1,3,5周"}]"#
}

/// 基线 JSONObject.quote: 包裹双引号并转义内部引号。
fn json_quote(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\\\""))
}

fn occurrences(courses: &[Course]) -> Vec<String> {
    let mut out = Vec::new();
    for c in courses {
        for week in c.start_week..=c.end_week {
            if c.course_type == 0 || week % 2 == c.course_type % 2 {
                for node in c.start_node..=c.end_node {
                    out.push(format!(
                        "{}|{}|{}|{}|{node}|{week}",
                        c.name, c.teacher, c.room, c.day
                    ));
                }
            }
        }
    }
    out.sort();
    out
}

fn expected_occurrences(with_fake_name: bool) -> Vec<String> {
    let name = if with_fake_name {
        "假数据"
    } else {
        "专题"
    };
    let mut out = Vec::new();
    for week in [1, 3, 5] {
        for node in 13..=14 {
            out.push(format!("{name}|张/李|A101|7|{node}|{week}"));
        }
    }
    out.sort();
    out
}

// ─── JwJsonBindingResilienceTest: ZF arbitrary bindings ──

#[test]
fn zf_arbitrary_bindings_and_nested_wrappers_preserve_full_fields() {
    let expected = zf_new::generate(zf_json());
    assert!(!expected.is_empty());
    assert_eq!(expected_occurrences(false), occurrences(&expected));
    let wrappers = [
        format!("<script>let renamed={};</script>", zf_json()),
        format!(
            "<script>window.state={{payload:{{renamed:{}}}}};</script>",
            zf_json()
        ),
        format!("{{\"payload\":{{\"renamed\":{}}}}}", zf_json()),
    ];
    for source in wrappers {
        assert_eq!(expected, zf_new::generate(&source), "{source}");
        assert_eq!(
            expected,
            parser_for("zf_new", &source).unwrap().courses,
            "{source}"
        );
        assert_eq!(expected, select_best(&source, Some("zf_new")).0, "{source}");
    }
}

// ─── JwJsonBindingResilienceTest: 示例与注释不得覆盖真实课表 ──

#[test]
fn zf_examples_and_comments_cannot_override_actual_schedule() {
    let fake = zf_json().replace("专题", "假数据");
    let source = format!(
        "<pre>var kbList={fake};</pre><script>/*var kbList={fake};*/const example={};let renamed={};</script>",
        json_quote(&fake),
        zf_json()
    );
    assert_eq!(
        expected_occurrences(false),
        occurrences(&zf_new::generate(&source))
    );
    assert_eq!(
        expected_occurrences(false),
        occurrences(&zf_new::generate(zf_json()))
    );
    assert!(zf_new::generate(&format!("<script>/*var kbList={fake};*/</script>")).is_empty());
}
