//! G02-031.B: JwUndergradLegacyParser.kt parseBjtuLegacy 回退分支,
//! table.table.table-bordered 逐格正则抽块, 首个非空格(日标签)跳过且
//! 不计 day 自增, 其余格无论是否命中均自增。

use sleepy_jw::parsers::undergrad_legacy;

// JwUndergradLegacyParser.kt:12 与 82: generateCourseList 的公共过滤器要求
// `course.startNode in 1..EXPLICIT_SCHEDULE_RESOURCE_BOUND`, 而
// parseBjtuLegacy 把 `node` 直接取作 table.select("tr") 的 0 基行号(第 82
// 行 withIndex), 二者在安卓源码里都没有为 bjtu 分支做特殊豁免。因此课程表格
// 的首行(行号 0)永远被过滤掉, 命中块必须落在第二行(行号 1)及以后才会真正
// 产出课程; 夹具改为在课程行前加一个空行, 让课程落在行号 1, 核对行号过滤
// 行为而非只核对块正则。
#[test]
fn undergrad_legacy_parses_bjtu_html_blocks() {
    let html = r#"<table class="table table-bordered">
        <tr>
            <td></td>
        </tr>
        <tr>
            <td>第1节</td>
            <td></td>
            <td>3012345 [2019040] 课程名称说明 [K] 第1周 09周 张三老师 教室信息AB101</td>
        </tr>
    </table>"#;
    let courses = undergrad_legacy::generate(html, "bjtu");
    assert_eq!(courses.len(), 1, "{courses:?}");
    let c = &courses[0];
    assert_eq!(c.day, 2);
    assert_eq!(c.start_node, 1);
    assert_eq!(c.start_week, 1);
    assert_eq!(c.end_week, 1);
    assert_eq!(c.name, "课程名称说明");
    assert_eq!(c.room, "AB101");
    assert_eq!(c.teacher, "张三老师");
}

// 同一首行过滤规律的反向覆盖: 命中块落在行号 0 时, 公共过滤器必须整条剔除。
#[test]
fn undergrad_legacy_bjtu_first_row_is_filtered_by_start_node_bound() {
    let html = r#"<table class="table table-bordered">
        <tr>
            <td>第1节</td>
            <td></td>
            <td>3012345 [2019040] 课程名称说明 [K] 第1周 09周 张三老师 教室信息AB101</td>
        </tr>
    </table>"#;
    let courses = undergrad_legacy::generate(html, "bjtu");
    assert!(courses.is_empty(), "{courses:?}");
}

/// 未命中路由协议键时维持恒空(保持既有 jnu/swust 行为不受影响)。
#[test]
fn undergrad_legacy_bjtu_without_table_is_empty() {
    let courses = undergrad_legacy::generate("<html><body>no table here</body></html>", "bjtu");
    assert!(courses.is_empty());
}
