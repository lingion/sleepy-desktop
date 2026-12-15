//! JwZfRoundTwoVariantTest(6 例, b356e2349)直译: table_tb 嵌套五段 p →
//! qz convert 接缝; table1 纯位置 p 补 title → zf_new 接缝; Table6/table6
//! 重写产物归 jw-4 老正方消费(本批接缝空出口记档)。
//! 基线前两例走 JwOldZfParser 主链经 zf_variant 重写; 桌面端老正方未接线,
//! 锁 zf_variant::parse 的等价出口, Table6 例按接缝记档。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::zf_variant;

fn jc(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    from: i32,
    to: i32,
) -> Course {
    Course::new(name, room, teacher, day, sn, en, from, to)
}

fn typed(mut course: Course, ty: i32) -> Course {
    course.course_type = ty;
    course
}

#[test]
fn generic_zf_replays_the_table_tb_branch_without_weekday_header() {
    let html = r#"
        <table id='table_tb'><tr><td id='td_4-5' rowspan='3'><table><tr><td>
        <p>离散数学</p><p>课程属性</p><p>理科楼305</p><p>陈老师</p><p>1-5周(单),8周</p>
        </td></tr></table></td></tr></table>
    "#;
    assert_eq!(
        vec![
            typed(jc("离散数学", "理科楼305", "陈老师", 4, 5, 7, 1, 5), 1),
            jc("离散数学", "理科楼305", "陈老师", 4, 5, 7, 8, 8)
        ],
        zf_variant::parse(html).expect("table_tb")
    );
}

#[test]
fn generic_zf_replays_positional_p_fields() {
    let html = r#"
        <table id='table1'><tr><td id='3-1' rowspan='2'><div><span class='title'>离散数学</span>
        <p>(1-2,5-6节)1-5周(单)</p><p>理科楼305</p><p>陈老师</p>
        </div></td></tr></table>
    "#;
    assert_eq!(
        vec![
            typed(jc("离散数学", "理科楼305", "陈老师", 3, 1, 2, 1, 5), 1),
            typed(jc("离散数学", "理科楼305", "陈老师", 3, 5, 6, 1, 5), 1)
        ],
        zf_variant::parse(html).expect("table1")
    );
}

// jw-4 接缝已消费: Table6 重写后交 JwOldZfParser 正式链, 锁全字段输出
// (JwZfRoundTwoVariantTest: class table six teacher distinct from room)。
#[test]
fn class_table_six_routes_to_old_zf_seam() {
    let html = r#"
        <table id='Table6'><tr><td>第1节</td><td rowspan='2'>
        <a href='#'>离散数学<br>1-5单(1-2节)<br>陈老师<br>理科楼305</a>
        </td></tr></table>
    "#;
    let expected = vec![typed(
        jc("离散数学", "理科楼305", "陈老师", 1, 1, 2, 1, 5),
        1,
    )];
    assert_eq!(expected, zf_variant::parse_class(html));
    assert_eq!(Some(expected), zf_variant::parse(html));
}
