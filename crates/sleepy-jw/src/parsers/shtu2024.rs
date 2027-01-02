//! JwShtu2024Parser.kt(20 行, b356e2349)直译: 声明版上科大研究生 2024
//! 布局, 13 节官方钟表。WakeUpCompat.parseJzPost 单点消费 core
//! compat::jz::parse_jz_post(core-4 已收口, 禁重复翻译); 节次越界整条拒。

use scraper::Html;

use sleepy_core::wakeup::compat::html as ch;
use sleepy_core::wakeup::compat::jz as core_jz;

use crate::course::Course;

use super::kingo::from_core;

/// periods(:5-9): 13 节官方钟表。
const PERIODS: [(&str, &str); 13] = [
    ("08:15", "09:00"),
    ("09:10", "09:55"),
    ("10:15", "11:00"),
    ("11:10", "11:55"),
    ("13:00", "13:45"),
    ("13:55", "14:40"),
    ("15:00", "15:45"),
    ("15:55", "16:40"),
    ("16:50", "17:35"),
    ("18:00", "18:45"),
    ("18:55", "19:40"),
    ("19:50", "20:35"),
    ("20:45", "21:30"),
];

/// generateCourseList(:11-16)。
pub fn generate(source: &str) -> Vec<Course> {
    core_jz::parse_jz_post(source)
        .iter()
        .filter_map(|core| {
            let first = PERIODS.get((core.start_node - 1) as usize)?;
            let last = PERIODS.get((core.end_node - 1) as usize)?;
            let mut course = from_core(core);
            course.start_time = first.0.to_string();
            course.end_time = last.1.to_string();
            Some(course)
        })
        .collect()
}

/// confidence(:18-19)。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    if ch::select_first(
        &doc,
        "[id^=jsTbl_] .arrage, table.MsoNormalTable.mtt_table .arrage",
    )
    .is_some()
    {
        100
    } else {
        0
    }
}

/// matchedFeatures(:20)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["declared-shtu-post-2024".to_string(), "arrage".to_string()]
    } else {
        Vec::new()
    }
}
