//! JwJluPostParser.kt(28 行, b356e2349)直译: JLU 研究生行内分号
//! 分隔的多会面, 每会面独立周/节/教室; 星期七归日。
//! JSONObject 构造失败对位空结果(registry 捕获口径)。

use serde_json::{Map, Value};

use crate::course::Course;
use crate::orgjson;
use crate::week_ranges::{school_node_ranges, school_week_ranges};

use super::common as c;

/// (row.opt(key) as? String) — 非字符串(含 NULL)返回 None。
fn raw_string<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    map.get(key).and_then(Value::as_str)
}

/// generateCourseList(:7-24)。
pub fn generate(source: &str) -> Vec<Course> {
    let Some(root) = orgjson::strict_object(source) else {
        return Vec::new();
    };
    let Some(datas) = c::opt_object(&root, "datas") else {
        return Vec::new();
    };
    let Some(xsjxrwcx) = c::opt_object(datas, "xsjxrwcx") else {
        return Vec::new();
    };
    let Some(rows) = c::opt_array(xsjxrwcx, "rows") else {
        return Vec::new();
    };
    let mut out: Vec<Course> = Vec::new();
    for row in rows {
        let Some(row) = row.as_object() else { continue };
        let name = c::trim(raw_string(row, "KCMC").unwrap_or("")).to_string();
        if name.is_empty() {
            continue;
        }
        let Some(schedule) = raw_string(row, "PKSJDD") else {
            continue;
        };
        let teacher = c::trim(raw_string(row, "RKJS").unwrap_or("")).to_string();
        for meeting in c::split_chars(schedule, &[';', '；']) {
            let Some(m) = c::match_entire(
                r"\[?(.+?)\]?\s*星期([一二三四五六日七])\s*\[?([^\[\]]+)节\](.*)",
                c::trim(&meeting),
            ) else {
                continue;
            };
            let weeks = school_week_ranges(c::trim(&m[1]), false);
            let marker = m[2].replace('七', "日");
            let Some(pos) = "一二三四五六日".find(&marker) else {
                continue;
            };
            let day = ("一二三四五六日"[..pos].chars().count() + 1) as i32;
            let room = c::trim(&m[4]).to_string();
            for (first, last) in school_node_ranges(&m[3]) {
                for (from, to, parity) in &weeks {
                    let mut course =
                        Course::new(&name, &room, &teacher, day, first, last, *from, *to);
                    course.course_type = *parity;
                    if !out.contains(&course) {
                        out.push(course);
                    }
                }
            }
        }
    }
    out
}

/// confidence(:25)。
pub fn confidence(source: &str) -> i32 {
    if source.contains("\"xsjxrwcx\"") && source.contains("\"PKSJDD\"") {
        100
    } else {
        0
    }
}

/// matchedFeatures(:26)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["datas/xsjxrwcx/rows/PKSJDD".to_string()]
    } else {
        Vec::new()
    }
}
