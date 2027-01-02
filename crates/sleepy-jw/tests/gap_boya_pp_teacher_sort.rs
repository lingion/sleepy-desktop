//! G02-002.S: JwBoyaPpParser.kt courseTeacher 去重排序为 Kotlin 默认 UTF-16
//! code unit 序, 非 Rust String 的 UTF-8 字节序。

use sleepy_jw::parsers::boya_pp;

#[test]
fn boya_pp_sorts_teachers_by_utf16_order() {
    let source = r#"{"rows":[{"courseName":"高数","week":1,"lessonNumber":1,
        "whichWeek":1,"courseTeacher":[{"name":"𠮷"},{"name":"Ａ"}]}]}"#;
    let courses = boya_pp::generate(source);
    assert_eq!(courses.len(), 1);
    assert_eq!(courses[0].teacher, "𠮷、Ａ");
}

/// 重复教师须去重后再按 UTF-16 序拼接。
#[test]
fn boya_pp_dedups_teachers_after_sort() {
    let source = r#"{"rows":[{"courseName":"高数","week":1,"lessonNumber":1,
        "whichWeek":1,"courseTeacher":[{"name":"张三"},{"name":"张三"},{"name":"李四"}]}]}"#;
    let courses = boya_pp::generate(source);
    assert_eq!(courses.len(), 1);
    assert_eq!(courses[0].teacher, "张三、李四");
}
