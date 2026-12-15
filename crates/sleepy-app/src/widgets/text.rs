//! 文本纯函数直译(b356e2349): CourseDisplayUtil.displayName(issue 26 别名) +
//! WidgetBitmapRenderers 的紧凑档文本/标题三元组/meta 行/截断/两行折行。
//! 资源访问以 resolver 注入(基线同款纯 JVM 可测重载), 别名以布尔参数注入
//! (调用方从 core prefs widget_use_alias 单点读取后传入)。
//! 度量/断行以闭包注入: 契约测试锁算法, 真实 egui 度量在渲染接线批换入。

use sleepy_core::model::Course;
use sleepy_core::wakeup::compat::grammar::kotlin_trim;

use crate::theme::course_color::kotlin_is_blank;
use crate::widgets::models::{SemesterStatus, TwoDayData, WeekDisplayStatus, WidgetData};

/// CourseDisplayUtil.displayName(util/CourseDisplayUtil.kt:18-22)。
/// 别名只是展示名, 不参与身份场景; 开 → trim 别名空回退原名, 关 → 原名。
/// screens 批各自持有同款直译, 渲染合流时统一收敛到单一事实来源。
pub fn display_name(course: &Course, use_alias: bool) -> String {
    if !use_alias {
        return course.course_name.clone();
    }
    let trimmed = kotlin_trim(&course.alias);
    if trimmed.is_empty() {
        course.course_name.clone()
    } else {
        trimmed.to_string()
    }
}

/// isTodayStatusContent(WidgetBitmapRenderers.kt:305-308):
/// 无课表 / 学期外 / 无课 → 状态行内容(无可翻页行轴, 强制静止)。
pub fn is_today_status_content(data: &WidgetData) -> bool {
    !data.has_table || data.semester_status != SemesterStatus::InRange || data.courses.is_empty()
}

/// todayCompactTexts(:322-331): 分支顺序 无课表 → 学期外 → 无课 → 全课程展示名。
pub fn today_compact_texts(
    resolve: impl Fn(&str) -> String,
    use_alias: bool,
    data: &WidgetData,
) -> Vec<String> {
    if !data.has_table {
        return vec![resolve("widget_create_schedule")];
    }
    if data.semester_status != SemesterStatus::InRange {
        let status_res = if data.semester_status == SemesterStatus::BeforeStart {
            "semester_not_started"
        } else {
            "semester_ended"
        };
        return vec![resolve(status_res)];
    }
    if data.courses.is_empty() {
        return vec![resolve("today_no_course")];
    }
    data.courses
        .iter()
        .map(|c| display_name(c, use_alias))
        .collect()
}

/// twoDayCompactTexts(:734-744): 无课表或零天 → 建课表; 学期外 → 状态;
/// 首日无课 → no_course(与 regular 空列同资源); 否则两天全部课程展平。
pub fn two_day_compact_texts(
    resolve: impl Fn(&str) -> String,
    use_alias: bool,
    data: &TwoDayData,
) -> Vec<String> {
    if !data.has_table || data.days.is_empty() {
        return vec![resolve("widget_create_schedule")];
    }
    if data.semester_status != SemesterStatus::InRange {
        let status_res = if data.semester_status == SemesterStatus::BeforeStart {
            "semester_not_started"
        } else {
            "semester_ended"
        };
        return vec![resolve(status_res)];
    }
    if data.days[0].courses.is_empty() {
        return vec![resolve("no_course")];
    }
    data.days
        .iter()
        .flat_map(|day| day.courses.iter())
        .map(|c| display_name(c, use_alias))
        .collect()
}

/// TodayHeaderParts(:334-338)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodayHeaderParts {
    pub title: String,
    pub right_text: Option<String>,
    pub right_is_action: bool,
}

/// todayHeaderParts(:345-368): 最近有课日状态覆盖标题;
/// 今日态标题「今天 · 周X」+ 可选右侧日期; 导航态「M/D · 周X」+「回到今天」action;
/// showBackToToday=false 时导航态右侧为空(日期不得画第二份)。
pub fn today_header_parts(
    data: &WidgetData,
    day_name: &str,
    show_date: bool,
    resolve: impl Fn(&str) -> String,
    show_back_to_today: bool,
    week_display_status: WeekDisplayStatus,
) -> TodayHeaderParts {
    let status_text = match week_display_status {
        WeekDisplayStatus::NearestBusyDay => Some(resolve("schedule_nearest_busy_day")),
        WeekDisplayStatus::Normal => None,
    };
    let title = if data.is_today {
        format!("{} · {}", resolve("today_today"), day_name)
    } else {
        format!("{} · {}", data.date_label(), day_name)
    };
    let display_title = match status_text {
        Some(s) => format!("{s} · {day_name}"),
        None => title,
    };
    if !data.is_today && show_back_to_today {
        TodayHeaderParts {
            title: display_title,
            right_text: Some(resolve("today_nav_back_to_today")),
            right_is_action: true,
        }
    } else if show_date && data.is_today {
        TodayHeaderParts {
            title: display_title,
            right_text: Some(data.date_label()),
            right_is_action: false,
        }
    } else {
        TodayHeaderParts {
            title: display_title,
            right_text: None,
            right_is_action: false,
        }
    }
}

/// ellipsizeBy(:377-382): 放得下原样返回; 否则贪心逐字尾删直到加省略号放得下;
/// 删空仍返回裸省略号(不检查裸省略号本身宽度, 基线行为照搬)。
pub fn ellipsize_by(measure: impl Fn(&str) -> f32, text: &str, max_w: f32) -> String {
    if measure(text) <= max_w {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        let candidate: String = chars.iter().chain(std::iter::once(&'…')).collect();
        if measure(&candidate) <= max_w {
            break;
        }
        chars.pop();
    }
    let mut out: String = chars.into_iter().collect();
    out.push('…');
    out
}

/// courseMetaLines(:1159-1180): 恒单行 — 时间地点各占半宽各自截断,
/// 分隔符宽度对半摊; 双空 → 空; 单空 → 另一项原样(trim 后)。
pub fn course_meta_lines(
    measure: impl Fn(&str) -> f32,
    max_width: f32,
    time_str: &str,
    room: &str,
) -> Vec<String> {
    let time = kotlin_trim(time_str);
    let place = kotlin_trim(room);
    if kotlin_is_blank(time) && kotlin_is_blank(place) {
        return Vec::new();
    }
    if kotlin_is_blank(place) {
        return vec![time.to_string()];
    }
    if kotlin_is_blank(time) {
        return vec![place.to_string()];
    }
    let combined = format!("{time} · {place}");
    if measure(&combined) <= max_width {
        return vec![combined];
    }
    let sep_w = measure(" · ");
    let half_w = ((max_width - sep_w) / 2.0).max(0.0);
    vec![format!(
        "{} · {}",
        ellipsize_by(&measure, time, half_w),
        ellipsize_by(&measure, place, half_w)
    )]
}

/// wrapMax2Lines(:1583-1618): Canvas 手动换行, 最多 2 行超出截断。
/// CJK 按字符断行, Latin 空格断行(空格须落在行1末尾五分之一区间内);
/// 行2 超宽 → 二分找最长可加省略号前缀, 一个字符都放不下 → 裸省略号。
/// break_text(text, max_width) 为 Paint.breakText 注入位(返回放得下的字符数);
/// 基线索引按 UTF-16 码元, 本域文案 BMP 内 char 与码元一一对应。
pub fn wrap_max_2_lines(
    text: &str,
    break_text: impl Fn(&str, f32) -> usize,
    measure: impl Fn(&str) -> f32,
    max_width: f32,
) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let chars_fit = break_text(text, max_width);
    if chars_fit == 0 {
        return vec!["…".to_string()];
    }
    if chars_fit >= chars.len() {
        return vec![text.to_string()];
    }

    // lastIndexOf(' ', charsFit): 从 charsFit(含)向前找最近空格。
    let last_space = (0..=chars_fit).rev().find(|&i| chars[i] == ' ');
    let (line1_end, remainder_start) = match last_space {
        Some(idx) if idx > 0 && idx > chars_fit * 4 / 5 => (idx, idx + 1),
        _ => (chars_fit, chars_fit),
    };
    let line1: String = chars[..line1_end].iter().collect();
    let remainder: String = chars[remainder_start..].iter().collect();
    if remainder.is_empty() {
        return vec![line1];
    }

    let rem_chars: Vec<char> = remainder.chars().collect();
    let chars_fit2 = break_text(&remainder, max_width);
    if chars_fit2 >= rem_chars.len() {
        return vec![line1, remainder];
    }

    let mut lo = 0usize;
    let mut hi = rem_chars.len();
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let candidate: String = rem_chars[..mid]
            .iter()
            .chain(std::iter::once(&'…'))
            .collect();
        if measure(&candidate) <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let line2 = if lo == 0 {
        "…".to_string()
    } else {
        let mut s: String = rem_chars[..lo].iter().collect();
        s.push('…');
        s
    };
    vec![line1, line2]
}
