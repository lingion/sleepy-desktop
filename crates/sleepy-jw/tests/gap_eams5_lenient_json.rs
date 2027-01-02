//! JW-PARSER-02c: JwEams5Parser.kt isLenient 入口, 未加引号的对象键不应
//! 使整条活动丢失。
//!
//! 基线 HFUT 形态(JwEams5Parser.kt:50-131)固定为双层: result.lessonList[]
//! 只提供 id→courseName 映射, 真正的课程字段(weekday/startTime/endTime/
//! room/personName/weekIndex)全部在 result.scheduleList[] 里按 lessonId
//! 关联。早先版本把 startSection/endSection/startWeek/endWeek 等字段直接
//! 塞进 lessonList 且 scheduleList 留空, 这不是 HFUT 的任何已知形态——
//! 对这种输入安卓同样会在 scheduleArr 为空时直接返回空列表, 不是产 1 条
//! 活动, 因此改为按真实双层形态验证裸键不丢活动。

use sleepy_jw::parsers::eams5;

#[test]
fn eams5_accepts_unquoted_object_keys() {
    let source = r#"{result:{lessonList:[{id:1,courseName:"高数"}],
        scheduleList:[{lessonId:1,room:{nameZh:"A101"},personName:"张三",
        weekday:1,weekIndex:1,startTime:800,endTime:940,periods:2}]}}"#;
    let courses = eams5::generate(source);
    assert_eq!(courses.len(), 1, "{courses:?}");
    assert_eq!(courses[0].name, "高数");
    assert_eq!(courses[0].room, "A101");
    assert_eq!(courses[0].teacher, "张三");
}

#[test]
fn eams5_rejects_invalid_json() {
    assert!(eams5::generate("not json at all").is_empty());
}
