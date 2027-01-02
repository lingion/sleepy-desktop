//! JwThuparser.kt(145 行, b356e2349)直译: 清华 zhjwxk.cic.tsinghua.edu.cn 壳。
//! capture envelope 解包(htmlOrOriginal/semesterJson)后交 thu_script;
//! confidence = coordinate schema 95 或六锚 hits 阶梯;
//! matchedFeatures 依赖 generate 先行(Kotlin skippedCourseCount 实例态,
//! registry 消费顺序 courses → confidence → features, 直译保持)。
//! 上游协议参考 Starrah/THUCourseHelper(MIT); 大节映射与 14 节作息表来自
//! 固定版本反编译 WakeUp v6.1.06 副本核对, 未复用 wakeup-mod 源码。

use std::cell::RefCell;

use crate::course::Course;

use super::thu_script;

/// START_NODE_MAP(:34): big(0-6) → 起课节点, big=0 占位。
pub const START_NODE_MAP: [i32; 7] = [0, 1, 3, 6, 8, 10, 12];

/// END_NODE_MAP(:40): big(0-6) → 结课节点。
pub const END_NODE_MAP: [i32; 7] = [0, 2, 5, 7, 9, 11, 14];

/// THU_TIME_SLOTS(:47-62): 反编译副本 14 节作息表, 非官方作息保证。
pub const THU_TIME_SLOTS: [(&str, &str); 14] = [
    ("08:00", "08:45"),
    ("08:50", "09:35"),
    ("09:50", "10:35"),
    ("10:40", "11:25"),
    ("11:30", "12:15"),
    ("13:30", "14:15"),
    ("14:20", "15:05"),
    ("15:20", "16:05"),
    ("16:10", "16:55"),
    ("17:05", "17:50"),
    ("17:55", "18:40"),
    ("19:20", "20:05"),
    ("20:10", "20:55"),
    ("21:00", "21:45"),
];

const RE_C1_LINK: &str = r#"strHTML \+= "<a class='mainHref' href='.*?;([0-9A-Z]{8})'.*?>""#;
const RE_C1_TITLE: &str = r#"strHTML \+= "<b>(.*)</b>""#;
const RE_C1_DATA: &str = r#"strHTML1 \+= ?"；(.*)""#;
const RE_C1_WEEKBIG: &str = r#"getElementById\('a(\d)_(\d)'\).innerHTML \+= strHTML"#;
const RE_SEMESTER: &str = r#"name="p_xnxq" value="([\d\-]+?)""#;
const RE_SET_INIT_VALUE: &str = r"function setInitValue\(\)";

const XK_TYPE_LIST: [&str; 3] = ["必修", "限选", "任选"];

/// generateCourseList + skippedCourseCount 快照(测试直消费)。
pub fn generate_counted(source: &str) -> (Vec<Course>, i32) {
    let html = crate::calendar::thu::html_or_original(source);
    let semester_json = crate::calendar::thu::semester_json(source);
    thu_script::generate_counted(&html, semester_json.as_deref())
}

/// generateCourseList(:104-109)。
pub fn generate(source: &str) -> Vec<Course> {
    let (courses, skipped) = generate_counted(source);
    LAST_SKIPPED.with(|cell| *cell.borrow_mut() = skipped);
    courses
}

thread_local! {
    /// Kotlin skippedCourseCount 实例态的 registry 单线程消费对位:
    /// generate 先行写入, matched_features 随后读取。
    static LAST_SKIPPED: RefCell<i32> = const { RefCell::new(0) };
}

/// confidence(:111-129): coordinate schema 95; 否则六锚 hits 阶梯。
pub fn confidence(source: &str) -> i32 {
    let html = crate::calendar::thu::html_or_original(source);
    if thu_script::has_coordinate_schema(&html) {
        return 95;
    }
    let mut hits = 0;
    for pattern in [
        RE_SEMESTER,
        RE_SET_INIT_VALUE,
        RE_C1_LINK,
        RE_C1_TITLE,
        RE_C1_WEEKBIG,
        RE_C1_DATA,
    ] {
        if c_regex(pattern).is_match(&html).unwrap_or(false) {
            hits += 1;
        }
    }
    match hits {
        h if h >= 6 => 95,
        h if h >= 5 => 80,
        h if h >= 4 => 70,
        h if h >= 3 => 50,
        h if h >= 2 => 30,
        h if h >= 1 => 10,
        _ => 0,
    }
}

fn c_regex(pattern: &'static str) -> &'static fancy_regex::Regex {
    super::common::java_regex(pattern)
}

/// matchedFeatures(:131-144): 十锚 + guard; skipped 计数依赖 generate 先行。
pub fn matched_features(source: &str) -> Vec<String> {
    let html = crate::calendar::thu::html_or_original(source);
    let mut out = Vec::new();
    if thu_script::has_coordinate_schema(&html) {
        out.push("thu:coordinate-schema".to_string());
    }
    let skipped = LAST_SKIPPED.with(|cell| *cell.borrow());
    if skipped > 0 {
        out.push(format!("thu:skipped-unsupported={skipped}"));
    }
    if html.contains("zhjwxk") || html.contains("cic.tsinghua") {
        out.push("thu:login-or-sso-marker".to_string());
    }
    if c_regex(RE_SEMESTER).is_match(&html).unwrap_or(false) {
        out.push("thu:p_xnxq-form".to_string());
    }
    if c_regex(RE_SET_INIT_VALUE).is_match(&html).unwrap_or(false) {
        out.push("thu:setInitValue-block".to_string());
    }
    if c_regex(RE_C1_LINK).is_match(&html).unwrap_or(false) {
        out.push("thu:strHTML-course-link".to_string());
    }
    if c_regex(RE_C1_WEEKBIG).is_match(&html).unwrap_or(false) {
        out.push("thu:aN_M-innerHTML".to_string());
    }
    if XK_TYPE_LIST.iter().any(|k| html.contains(k)) {
        out.push("thu:xktype-必修/限选/任选".to_string());
    }
    if c_regex(RE_C1_DATA).is_match(&html).unwrap_or(false) {
        out.push("thu:week-text-grammar".to_string());
    }
    if out.is_empty() {
        out.push("guard:login-only-no-setInitValue".to_string());
    }
    out
}
