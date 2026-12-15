//! jw-5 修复轮 1 P1-3: JwJsonBindingResilienceTest.kt(b356e2349):47-64 XMU 两例。
//! "XMU renamed bindings need no trailing declaration and keep week one":
//! let/const/window.payload 三绑定经 WakeUpCompat.parseJzXmu 与
//! selectBest("jz") 均保持 1/3/5 周, JwJzParser.confidence() > 0。
//! "XMU comments strings and split schema are not schedules": pre 变体/
//! 注释/quote 示例/拆裂 schema 四负例一律空。
//! 语义承载 = core wakeup compat::jz parse_jz_xmu(单点, jw 侧薄接缝),
//! 本文件是点名悬空项的回归锁。

use sleepy_core::wakeup::compat::jz::parse_jz_xmu;
use sleepy_jw::course::Course;
use sleepy_jw::parsers::jz;
use sleepy_jw::registry::select_best;

fn xmu_json() -> &'static str {
    r#"[{"KCM":"专题","SKJS":"张/李","SKDD":"A101","SKXQ":7,"KSJC":13,"JSJC":14,"SKZC":"10101"}]"#
}

/// 基线 JSONObject.quote: 包裹双引号并转义内部引号。
fn json_quote(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\\\""))
}

fn typed(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    sw: i32,
    ew: i32,
) -> Course {
    Course::new(name, room, teacher, day, sn, en, sw, ew)
}

#[test]
fn xmu_renamed_bindings_need_no_trailing_declaration_and_keep_week_one() {
    let xmu = xmu_json();
    let expected = vec![
        typed("专题", "A101", "张/李", 7, 13, 14, 1, 1),
        typed("专题", "A101", "张/李", 7, 13, 14, 3, 3),
        typed("专题", "A101", "张/李", 7, 13, 14, 5, 5),
    ];
    for binding in ["let renamed", "const renamed", "window.payload"] {
        let source = format!("<script>{binding}={xmu};</script>");
        let parsed: Vec<Course> = parse_jz_xmu(&source)
            .iter()
            .map(|c| {
                typed(
                    &c.name,
                    &c.room,
                    &c.teacher,
                    c.day,
                    c.start_node,
                    c.end_node,
                    c.start_week,
                    c.end_week,
                )
            })
            .collect();
        assert_eq!(
            expected, parsed,
            "{binding}: parseJzXmu 三绑定保持 1/3/5 周"
        );
        assert_eq!(
            expected,
            select_best(&source, Some("jz")).0,
            "{binding}: selectBest(\"jz\")"
        );
        assert!(jz::confidence(&source) > 0, "{binding}: confidence > 0");
    }
}

#[test]
fn xmu_comments_strings_and_split_schema_are_not_schedules() {
    let xmu = xmu_json();
    let sources = [
        format!("<pre>var scheduleList={xmu};var notArrangedList=[];</pre>"),
        format!("<script>/*var scheduleList={xmu};var notArrangedList=[];*/</script>"),
        format!("<script>var example={};</script>", json_quote(xmu)),
        "<script>const rows=[{\"KCM\":\"专题\"},{\"SKXQ\":7,\"KSJC\":13,\"JSJC\":14,\"SKZC\":\"10101\"}];</script>".to_string(),
    ];
    for source in &sources {
        assert!(parse_jz_xmu(source).is_empty(), "{source}");
    }
}
