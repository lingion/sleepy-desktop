//! JwBannerParser.kt(158 行)直译: Ellucian Banner 自助服务课表(课程明细表 + 会议时间表)。
//! 两类表按文档序遍历: 课程明细表更新当前课程(解析失败置空), 会议表只读直属行的 td。
//! 日期/时钟/周次按 Kotlin 严格规则手写(三字母英文缩写, 严格校验, 年份 1..9999)。

use chrono::{Datelike, Duration, NaiveDate};
use scraper::{ElementRef, Html};

use sleepy_core::wakeup::compat::html as ch;

use crate::clock::monday_of;
use crate::course::Course;
use crate::script::grammar;

use super::common as c;

const MAX_WEEKS: i64 = 366;
const WEEKDAYS: &str = "MTWRFSU";
const COURSE_DETAIL_SUMMARY: &str = "schedule course detail";
const MEETING_TIMES_SUMMARY: &str = "scheduled meeting times";
const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

#[derive(Clone)]
struct CourseDetail {
    title: String,
    teacher: String,
    credits: f32,
}

#[derive(Clone)]
struct Meeting {
    course: CourseDetail,
    range_start: NaiveDate,
    range_end: NaiveDate,
    first: NaiveDate,
    last: NaiveDate,
    start_time: String,
    end_time: String,
    location: String,
    meeting_type: String,
    teacher: String,
}

pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let meetings = read_meetings(&doc);
    let Some(monday) = reference_monday(&meetings) else {
        return Vec::new();
    };
    let mut result: Vec<Course> = Vec::new();
    for meeting in &meetings {
        let mut course = Course::new(
            &meeting.course.title,
            &meeting.location,
            &meeting.teacher,
            meeting.first.weekday().number_from_monday() as i32,
            1,
            2,
            weeks_between(monday, meeting.first) + 1,
            weeks_between(monday, meeting.last) + 1,
        );
        course.start_time = meeting.start_time.clone();
        course.end_time = meeting.end_time.clone();
        course.credit = meeting.course.credits;
        course.note = meeting.meeting_type.clone();
        if !result.contains(&course) {
            result.push(course);
        }
    }
    result
}

pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    match (has_course_detail(&doc), has_meeting_times(&doc)) {
        (true, true) => 90,
        (false, false) => 0,
        _ => 55,
    }
}

pub fn matched_features(source: &str) -> Vec<String> {
    let doc = Html::parse_document(source);
    let mut out: Vec<String> = Vec::new();
    if has_course_detail(&doc) {
        out.push("banner:course-detail-table".to_string());
    }
    if has_meeting_times(&doc) {
        out.push("banner:meeting-times-table".to_string());
    }
    out
}

pub fn term_start_date(source: &str) -> Option<NaiveDate> {
    let doc = Html::parse_document(source);
    reference_monday(&read_meetings(&doc))
}

fn has_course_detail(doc: &Html) -> bool {
    ch::select(doc, "table").into_iter().any(is_course_detail)
}

fn has_meeting_times(doc: &Html) -> bool {
    ch::select(doc, "table").into_iter().any(is_meeting_times)
}

fn is_course_detail(table: ElementRef<'_>) -> bool {
    ch::attr(table, "summary")
        .to_lowercase()
        .contains(COURSE_DETAIL_SUMMARY)
}

fn is_meeting_times(table: ElementRef<'_>) -> bool {
    ch::attr(table, "summary")
        .to_lowercase()
        .contains(MEETING_TIMES_SUMMARY)
}

fn read_meetings(doc: &Html) -> Vec<Meeting> {
    let mut meetings: Vec<Meeting> = Vec::new();
    let mut current: Option<CourseDetail> = None;
    for table in ch::select(doc, "table") {
        if is_course_detail(table) {
            current = parse_detail(table);
            continue;
        }
        if !is_meeting_times(table) {
            continue;
        }
        let Some(course) = current.clone() else {
            continue;
        };
        for row in ch::element_select(table, "tr") {
            if owner_table(row).map(|owner| owner.id()) != Some(table.id()) {
                continue;
            }
            let cells: Vec<String> = ch::children_tagged(row, &["td"])
                .into_iter()
                .map(cell_text)
                .collect();
            meetings.extend(parse_row(&course, &cells));
        }
    }
    meetings
}

fn owner_table(el: ElementRef<'_>) -> Option<ElementRef<'_>> {
    ch::parents(el)
        .into_iter()
        .find(|ancestor| ancestor.value().name() == "table")
}

fn cell_text(el: ElementRef<'_>) -> String {
    c::trim(&ch::text(el)).to_string()
}

fn parse_detail(table: ElementRef<'_>) -> Option<CourseDetail> {
    let caption = ch::element_select_first(table, "caption")
        .map(cell_text)
        .unwrap_or_default();
    let head = caption
        .split_once(" - ")
        .map_or(caption.as_str(), |(before, _)| before);
    let trimmed = c::trim(head);
    let title = c::trim(trimmed.strip_suffix('.').unwrap_or(trimmed)).to_string();
    if title.is_empty() {
        return None;
    }
    let cells: Vec<ElementRef<'_>> = ch::element_select(table, "td")
        .into_iter()
        .filter(|td| owner_table(*td).map(|owner| owner.id()) == Some(table.id()))
        .collect();
    if cells.len() != 8 && cells.len() != 10 {
        return None;
    }
    let status_text = cell_text(cells[2]);
    let status_head = status_text
        .split_once(" on ")
        .map_or(status_text.as_str(), |(before, _)| before);
    let status = status_head.trim_matches(|x: char| x == '*' || x == ' ');
    if !status.eq_ignore_ascii_case("Registered") && !status.eq_ignore_ascii_case("Web Registered")
    {
        return None;
    }
    let count = cells.len();
    Some(CourseDetail {
        title,
        teacher: cell_text(cells[count - 5]),
        credits: c::to_float(&cell_text(cells[count - 3])).unwrap_or(0.0),
    })
}

fn parse_row(course: &CourseDetail, cells: &[String]) -> Vec<Meeting> {
    if !(6..=7).contains(&cells.len()) {
        return Vec::new();
    }
    let offset = cells.len() - 6;
    let times: Vec<&str> = cells[offset].split('-').collect();
    if times.len() != 2 {
        return Vec::new();
    }
    let (Some(start_time), Some(end_time)) = (parse_clock(times[0]), parse_clock(times[1])) else {
        return Vec::new();
    };
    if !Course::is_valid_time_range(&start_time, &end_time) {
        return Vec::new();
    }
    let days: String = cells[offset + 1]
        .to_uppercase()
        .chars()
        .filter(|day| !grammar::kotlin_whitespace_char(*day))
        .collect();
    if days.chars().any(|day| !WEEKDAYS.contains(day)) {
        return Vec::new();
    }
    let dates: Vec<&str> = cells[offset + 3].split(" - ").collect();
    if dates.len() != 2 {
        return Vec::new();
    }
    let (Some(start), Some(end)) = (parse_date(dates[0]), parse_date(dates[1])) else {
        return Vec::new();
    };
    let Some(limit) = monday_of(start).checked_add_signed(Duration::weeks(MAX_WEEKS)) else {
        return Vec::new();
    };
    if end < start || end >= limit {
        return Vec::new();
    }
    let raw_teacher = cells[offset + 5].as_str();
    let teacher_source = if c::is_blank(raw_teacher) {
        course.teacher.as_str()
    } else {
        raw_teacher
    };
    let teacher = c::trim(&teacher_source.replace("(P)", "")).to_string();
    days.chars()
        .filter_map(|day| {
            let target = WEEKDAYS.find(day)? as i64;
            let from_start = (target - start.weekday().num_days_from_monday() as i64).rem_euclid(7);
            let first = start.checked_add_signed(Duration::days(from_start))?;
            if first > end {
                return None;
            }
            let back = (end.weekday().num_days_from_monday() as i64 - target).rem_euclid(7);
            let last = end.checked_sub_signed(Duration::days(back))?;
            Some(Meeting {
                course: course.clone(),
                range_start: start,
                range_end: end,
                first,
                last,
                start_time: start_time.clone(),
                end_time: end_time.clone(),
                location: cells[offset + 2].clone(),
                meeting_type: cells[offset + 4].clone(),
                teacher: teacher.clone(),
            })
        })
        .collect()
}

fn parse_clock(raw: &str) -> Option<String> {
    let text = c::trim(raw);
    let split = text.len().checked_sub(2)?;
    let suffix = text.get(split..)?;
    let pm = if suffix.eq_ignore_ascii_case("pm") {
        true
    } else if suffix.eq_ignore_ascii_case("am") {
        false
    } else {
        return None;
    };
    let head = text
        .get(..split)?
        .trim_end_matches(|x: char| matches!(x, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r'));
    let (hour_text, minute_text) = head.split_once(':')?;
    if !(1..=2).contains(&hour_text.len()) || !hour_text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if minute_text.len() != 2
        || !minute_text.bytes().all(|b| b.is_ascii_digit())
        || !matches!(minute_text.as_bytes()[0], b'0'..=b'5')
    {
        return None;
    }
    let hour: u32 = hour_text.parse().ok()?;
    if !(1..=12).contains(&hour) {
        return None;
    }
    let hour24 = hour % 12 + if pm { 12 } else { 0 };
    Some(format!("{:02}:{}", hour24, minute_text))
}

fn parse_date(raw: &str) -> Option<NaiveDate> {
    let text = c::trim(raw);
    let (day_text, month_text, year_text) = if raw.contains('-') {
        let parts: Vec<&str> = text.split('-').collect();
        if parts.len() != 3 {
            return None;
        }
        (parts[0], parts[1], parts[2])
    } else {
        let (month_text, rest) = text.split_once(' ')?;
        let (day_text, year_text) = rest.split_once(", ")?;
        (day_text, month_text, year_text)
    };
    let month = month_index(month_text)?;
    if day_text.is_empty() || day_text.len() > 19 || !day_text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let day: u32 = day_text.parse().ok()?;
    if year_text.len() != 4 || !year_text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let year: i32 = year_text.parse().ok()?;
    if !(1..=9999).contains(&year) {
        return None;
    }
    NaiveDate::from_ymd_opt(year, month, day)
}

fn month_index(text: &str) -> Option<u32> {
    let lower = text.to_ascii_lowercase();
    MONTHS
        .iter()
        .position(|name| *name == lower)
        .map(|index| index as u32 + 1)
}

fn reference_monday(meetings: &[Meeting]) -> Option<NaiveDate> {
    let earliest = meetings.iter().map(|meeting| meeting.range_start).min()?;
    let monday = monday_of(earliest);
    let limit = monday.checked_add_signed(Duration::weeks(MAX_WEEKS))?;
    meetings
        .iter()
        .all(|meeting| meeting.range_end < limit)
        .then_some(monday)
}

fn weeks_between(from: NaiveDate, to: NaiveDate) -> i32 {
    ((to - from).num_days() / 7) as i32
}
