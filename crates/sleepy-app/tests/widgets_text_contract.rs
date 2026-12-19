//! 文本纯函数契约(b356e2349): CourseDisplayUtil.displayName +
//! WidgetBitmapRenderers.todayCompactTexts/twoDayCompactTexts/todayHeaderParts/
//! courseMetaLines/ellipsizeBy/wrapMax2Lines + isTodayStatusContent。
//! 基线测试 WidgetAliasRenderTextTest 全 5 例 + WidgetVariantRenderTest 文本用例 +
//! TodayDateNavWiringTest 标题分支 3 例 + WeekDisplayWidgetContractTest 最近有课日标题。
//! resolver 注入: 测试断言资源名字面量, 证明分支选中哪个资源而非具体文案。
//! wrapMax2Lines 基线无专属单测, 本批自建契约锁(度量/断行注入), 逐分支覆盖。

use chrono::NaiveDate;
use sleepy_app::widgets::models::{
    DayData, SemesterStatus, TwoDayData, WeekDisplayStatus, WidgetData,
};
use sleepy_app::widgets::text::{
    course_meta_lines, display_name, ellipsize_by, is_today_status_content, today_compact_texts,
    today_header_parts, two_day_compact_texts, wrap_max_2_lines,
};
use sleepy_core::model::Course;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn course(name: &str, alias: &str, start_node: i32) -> Course {
    Course {
        course_name: name.into(),
        alias: alias.into(),
        day: 2,
        start_node,
        step: 2,
        start_week: 1,
        end_week: 16,
        color: "#FF6750A4".into(),
        ..Default::default()
    }
}

/// resId → 资源名字面量(基线测试同款 resolver 语义)。
fn resolve(name: &str) -> String {
    name.to_string()
}

fn today_data() -> WidgetData {
    WidgetData::new(
        d(2026, 9, 1),
        vec![course("高等数学", "高数", 1), course("大学英语", "", 3)],
        String::new(),
        true,
    )
}

fn two_day_data() -> TwoDayData {
    TwoDayData::new(
        vec![
            DayData::new(
                d(2026, 9, 1),
                2,
                vec![course("高等数学", "高数", 1)],
                String::new(),
            ),
            DayData::new(
                d(2026, 9, 2),
                3,
                vec![course("数据结构", "DS", 5)],
                String::new(),
            ),
        ],
        true,
    )
}

// ---- displayName(issue 26 别名语义) ----

#[test]
fn display_name_alias_off_keeps_original_even_when_alias_set() {
    let c = course("高等数学", "高数", 1);
    assert_eq!(display_name(&c, false), "高等数学");
}

#[test]
fn display_name_alias_on_uses_trimmed_alias() {
    let c = course("高等数学", "  高数  ", 1);
    assert_eq!(display_name(&c, true), "高数");
}

#[test]
fn display_name_alias_on_blank_alias_falls_back_to_original() {
    assert_eq!(display_name(&course("大学英语", "", 3), true), "大学英语");
    assert_eq!(
        display_name(&course("大学英语", "   ", 3), true),
        "大学英语"
    );
}

#[test]
fn display_name_alias_trim_follows_kotlin_char_whitespace_not_rust() {
    // W3: Kotlin Char.isWhitespace 含 U+001C..U+001F(Rust trim 不剥),
    // 不含 NEL U+0085(Rust trim 剥)。别名 trim 必须走 Kotlin 口径。
    let c = course("高等数学", "\u{1C}高数\u{1F}", 1);
    assert_eq!(
        display_name(&c, true),
        "高数",
        "1C/1F 控制符属 Kotlin 空白必须剥"
    );
    let c = course("高等数学", "\u{85}高数\u{85}", 1);
    assert_eq!(
        display_name(&c, true),
        "\u{85}高数\u{85}",
        "NEL 非 Kotlin 空白必须保留"
    );
}

#[test]
fn course_meta_lines_trim_follows_kotlin_char_whitespace() {
    // W3: time/room 各自 trim 为 Kotlin 口径; 单空时另一项原样(trim 后)。
    let lines = course_meta_lines(|_| 10.0, 100.0, "\u{1C}3-4节\u{1F}", "");
    assert_eq!(lines, vec!["3-4节"], "1C/1F 必须剥");
    let lines = course_meta_lines(|_| 10.0, 100.0, " ", "\u{85}教3\u{85}");
    assert_eq!(lines, vec!["\u{85}教3\u{85}"], "NEL 必须保留");
}

// ---- today 紧凑档(WidgetVariantRenderTest + WidgetAliasRenderTextTest) ----

#[test]
fn today_compact_texts_keep_all_courses() {
    let mut data = today_data();
    data.courses.push(course("数据结构", "", 5));
    let texts = today_compact_texts(resolve, false, &data);
    assert_eq!(texts, vec!["高等数学", "大学英语", "数据结构"]);
}

#[test]
fn today_compact_texts_cover_no_table_out_of_semester_and_empty_states() {
    let mut no_table = today_data();
    no_table.has_table = false;
    assert_eq!(
        today_compact_texts(resolve, false, &no_table),
        vec!["widget_create_schedule"]
    );

    let mut before = today_data();
    before.semester_status = SemesterStatus::BeforeStart;
    assert_eq!(
        today_compact_texts(resolve, false, &before),
        vec!["semester_not_started"]
    );

    let mut after = today_data();
    after.semester_status = SemesterStatus::AfterEnd;
    assert_eq!(
        today_compact_texts(resolve, false, &after),
        vec!["semester_ended"]
    );

    let mut empty = today_data();
    empty.courses.clear();
    assert_eq!(
        today_compact_texts(resolve, false, &empty),
        vec!["today_no_course"]
    );
}

#[test]
fn today_compact_alias_off_keeps_original_names() {
    assert_eq!(
        today_compact_texts(resolve, false, &today_data()),
        vec!["高等数学", "大学英语"]
    );
}

#[test]
fn today_compact_alias_on_shows_alias_blank_falls_back() {
    assert_eq!(
        today_compact_texts(resolve, true, &today_data()),
        vec!["高数", "大学英语"]
    );
}

#[test]
fn today_compact_status_lines_untouched_by_alias() {
    let mut no_table = today_data();
    no_table.has_table = false;
    assert_eq!(
        today_compact_texts(resolve, true, &no_table),
        vec!["widget_create_schedule"]
    );
    let mut empty = today_data();
    empty.courses.clear();
    assert_eq!(
        today_compact_texts(resolve, true, &empty),
        vec!["today_no_course"]
    );
}

// ---- twoDay 紧凑档 ----

#[test]
fn two_day_compact_texts_keep_all_courses_across_both_days() {
    let mut data = two_day_data();
    data.days[0].courses.push(course("大学英语", "", 3));
    let texts = two_day_compact_texts(resolve, false, &data);
    assert_eq!(texts, vec!["高等数学", "大学英语", "数据结构"]);
}

#[test]
fn two_day_compact_texts_cover_no_table_out_of_semester_and_empty_states() {
    let mut no_table = two_day_data();
    no_table.has_table = false;
    assert_eq!(
        two_day_compact_texts(resolve, false, &no_table),
        vec!["widget_create_schedule"]
    );

    let no_days = TwoDayData::new(vec![], true);
    assert_eq!(
        two_day_compact_texts(resolve, false, &no_days),
        vec!["widget_create_schedule"]
    );

    let mut before = two_day_data();
    before.semester_status = SemesterStatus::BeforeStart;
    assert_eq!(
        two_day_compact_texts(resolve, false, &before),
        vec!["semester_not_started"]
    );

    let mut after = two_day_data();
    after.semester_status = SemesterStatus::AfterEnd;
    assert_eq!(
        two_day_compact_texts(resolve, false, &after),
        vec!["semester_ended"]
    );

    let mut empty = two_day_data();
    for day in &mut empty.days {
        day.courses.clear();
    }
    assert_eq!(
        two_day_compact_texts(resolve, false, &empty),
        vec!["no_course"]
    );
}

#[test]
fn two_day_compact_first_day_empty_uses_no_course_even_if_second_has_courses() {
    let mut data = two_day_data();
    data.days[0].courses.clear();
    assert_eq!(
        two_day_compact_texts(resolve, false, &data),
        vec!["no_course"]
    );
}

#[test]
fn two_day_compact_alias_on_renames_across_days() {
    assert_eq!(
        two_day_compact_texts(resolve, true, &two_day_data()),
        vec!["高数", "DS"]
    );
}

#[test]
fn two_day_compact_alias_off_keeps_original() {
    assert_eq!(
        two_day_compact_texts(resolve, false, &two_day_data()),
        vec!["高等数学", "数据结构"]
    );
}

// ---- isTodayStatusContent(状态行判定, 滚动归属前置) ----

#[test]
fn is_today_status_content_three_states() {
    let mut data = today_data();
    assert!(!is_today_status_content(&data));
    data.has_table = false;
    assert!(is_today_status_content(&data));
    let mut out = today_data();
    out.semester_status = SemesterStatus::AfterEnd;
    assert!(is_today_status_content(&out));
    let mut empty = today_data();
    empty.courses.clear();
    assert!(is_today_status_content(&empty));
}

// ---- todayHeaderParts(TodayDateNavWiringTest 标题 3 例 + 最近有课日) ----

fn header_data(date: NaiveDate, is_today: bool) -> WidgetData {
    let mut data = WidgetData::new(date, vec![], String::new(), false);
    data.is_today = is_today;
    data
}

#[test]
fn header_today_state_shows_literal_title_plus_optional_right_date() {
    let data = header_data(d(2026, 9, 9), true);
    let with_date =
        today_header_parts(&data, "周三", true, resolve, true, data.week_display_status);
    assert_eq!(with_date.title, "today_today · 周三");
    assert_eq!(with_date.right_text.as_deref(), Some("9/9"));
    assert!(!with_date.right_is_action);

    let without_date = today_header_parts(
        &data,
        "周三",
        false,
        resolve,
        true,
        data.week_display_status,
    );
    assert_eq!(without_date.title, "today_today · 周三");
    assert_eq!(without_date.right_text, None);
}

#[test]
fn header_navigated_state_shows_date_plus_dow_and_back_to_today_affordance() {
    let data = header_data(d(2026, 9, 10), false);
    let header = today_header_parts(&data, "周四", true, resolve, true, data.week_display_status);
    assert_eq!(header.title, "9/10 · 周四");
    assert_eq!(
        header.right_text.as_deref(),
        Some("today_nav_back_to_today")
    );
    assert!(header.right_is_action);

    // showDate 关不掉导航态右侧(可发现性)。
    let no_date = today_header_parts(
        &data,
        "周四",
        false,
        resolve,
        true,
        data.week_display_status,
    );
    assert_eq!(
        no_date.right_text.as_deref(),
        Some("today_nav_back_to_today")
    );
}

#[test]
fn header_navigated_state_never_renders_date_twice_when_back_affordance_hidden() {
    let data = header_data(d(2026, 9, 14), false);
    let header = today_header_parts(
        &data,
        "周一",
        true,
        resolve,
        false,
        data.week_display_status,
    );
    assert_eq!(header.title, "9/14 · 周一");
    assert_eq!(header.right_text, None);
}

#[test]
fn header_nearest_busy_day_status_overrides_title() {
    let mut data = header_data(d(2026, 9, 16), true);
    data.week_display_status = WeekDisplayStatus::NearestBusyDay;
    let header = today_header_parts(&data, "周三", true, resolve, true, data.week_display_status);
    assert_eq!(header.title, "schedule_nearest_busy_day · 周三");
    assert_eq!(header.right_text.as_deref(), Some("9/16"));
    assert!(!header.right_is_action);
}

#[test]
fn header_nearest_busy_day_navigated_keeps_back_to_today_action() {
    let mut data = header_data(d(2026, 9, 16), false);
    data.week_display_status = WeekDisplayStatus::NearestBusyDay;
    let header = today_header_parts(
        &data,
        "周三",
        false,
        resolve,
        true,
        data.week_display_status,
    );
    assert_eq!(header.title, "schedule_nearest_busy_day · 周三");
    assert_eq!(
        header.right_text.as_deref(),
        Some("today_nav_back_to_today")
    );
    assert!(header.right_is_action);
}

// ---- courseMetaLines(WidgetVariantRenderTest 6 例逐值) ----

#[test]
fn meta_lines_single_line_fits_time_and_location() {
    let lines = course_meta_lines(|_| 10.0, 100.0, "3-4节", "教3-101");
    assert_eq!(lines, vec!["3-4节 · 教3-101"]);
}

#[test]
fn meta_lines_overflow_keeps_single_line_with_both_halves_ellipsized() {
    // measure=字符数×10, " · "=30; combined 13 字=130 > 100 →
    // 半宽 (100-30)/2=35 → "3-…" 与 "教3…" 各截各的, 恒一行。
    let lines = course_meta_lines(
        |t| t.chars().count() as f32 * 10.0,
        100.0,
        "3-4节",
        "教3-101",
    );
    assert_eq!(lines, vec!["3-… · 教3…"]);
}

#[test]
fn meta_lines_extreme_overflow_still_returns_exactly_one_line() {
    let lines = course_meta_lines(
        |t| t.chars().count() as f32 * 10.0,
        10.0,
        "3-4节",
        "教3-101",
    );
    assert_eq!(lines.len(), 1);
}

#[test]
fn meta_lines_no_room_returns_time_only() {
    let lines = course_meta_lines(|_| 10.0, 100.0, "3-4节", "");
    assert_eq!(lines, vec!["3-4节"]);
}

#[test]
fn meta_lines_no_time_returns_room_only_without_leading_separator() {
    let lines = course_meta_lines(|_| 10.0, 100.0, "", "教3-101");
    assert_eq!(lines, vec!["教3-101"]);
}

#[test]
fn meta_lines_both_blank_returns_empty() {
    let lines = course_meta_lines(|_| 10.0, 100.0, "", "  ");
    assert!(lines.is_empty());
}

#[test]
fn meta_lines_trims_inputs_before_joining() {
    let lines = course_meta_lines(|_| 10.0, 100.0, " 3-4节 ", " 教3-101 ");
    assert_eq!(lines, vec!["3-4节 · 教3-101"]);
}

// ---- ellipsizeBy(贪心逐字截断) ----

fn len10(t: &str) -> f32 {
    t.chars().count() as f32 * 10.0
}

#[test]
fn ellipsize_by_returns_text_verbatim_when_it_fits() {
    assert_eq!(ellipsize_by(len10, "abc", 30.0), "abc");
}

#[test]
fn ellipsize_by_drops_last_chars_until_ellipsis_fits() {
    // "abcde"=50 > 40; "abcd…"=50 > 40 → "abc…"=40 <= 40。
    assert_eq!(ellipsize_by(len10, "abcde", 40.0), "abc…");
}

#[test]
fn ellipsize_by_returns_bare_ellipsis_when_nothing_fits() {
    // 全删光仍返回 "…"(基线行为: 不检查裸省略号是否放得下, 照搬)。
    assert_eq!(ellipsize_by(len10, "abc", 5.0), "…");
}

// ---- wrapMax2Lines(基线无专属单测, 自建契约锁; breakText/measure 注入) ----

/// Paint.breakText 的等宽替身: 每字符 10 单位, 放得下的字符数。
fn break10(text: &str, max_width: f32) -> usize {
    let fit = (max_width / 10.0).floor().max(0.0) as usize;
    fit.min(text.chars().count())
}

#[test]
fn wrap_extremely_narrow_column_returns_bare_ellipsis() {
    assert_eq!(wrap_max_2_lines("高数", break10, len10, 5.0), vec!["…"]);
}

#[test]
fn wrap_fitting_text_returns_single_line_verbatim() {
    assert_eq!(
        wrap_max_2_lines("高数", break10, len10, 100.0),
        vec!["高数"]
    );
}

#[test]
fn wrap_cjk_breaks_at_char_boundary_when_no_space() {
    // 5 字, 宽 30 → 行1 前 3 字, 行2 余 2 字放得下。
    assert_eq!(
        wrap_max_2_lines("高等数学A", break10, len10, 30.0),
        vec!["高等数", "学A"]
    );
}

#[test]
fn wrap_latin_breaks_at_space_when_space_near_line_end() {
    // "abcde fghij": charsFit=6, lastSpace=5 > 6*4/5=4(整除) → 空格断行。
    assert_eq!(
        wrap_max_2_lines("abcde fghij", break10, len10, 60.0),
        vec!["abcde", "fghij"]
    );
}

#[test]
fn wrap_space_exactly_at_four_fifths_threshold_does_not_trigger_space_break() {
    // "abcd ef": charsFit=5, lastSpace=4, 阈值 5*4/5=4, 4>4 假 → 字符边界。
    assert_eq!(
        wrap_max_2_lines("abcd ef", break10, len10, 50.0),
        vec!["abcd ", "ef"]
    );
}

#[test]
fn wrap_space_at_index_zero_is_not_a_break_candidate() {
    // lastSpace=0 不满足 >0 → 字符边界。
    assert_eq!(
        wrap_max_2_lines(" abc", break10, len10, 20.0),
        vec![" a", "bc"]
    );
}

#[test]
fn wrap_trailing_space_break_yields_single_line_when_remainder_empty() {
    // "abcde " len6, charsFit=5, lastSpace=5 > 4 → line1="abcde", remainder="" → 单行。
    assert_eq!(
        wrap_max_2_lines("abcde ", break10, len10, 50.0),
        vec!["abcde"]
    );
}

#[test]
fn wrap_second_line_overflow_ellipsizes_via_binary_search() {
    // 11 字宽 50 → 行1 5 字; remainder 6 字放不下 → 前缀 4 字 + "…" 恰 50。
    assert_eq!(
        wrap_max_2_lines("abcdefghijk", break10, len10, 50.0),
        vec!["abcde", "fghi…"]
    );
}

#[test]
fn wrap_second_line_with_no_room_for_any_char_returns_bare_ellipsis() {
    // 宽 15: charsFit=1 → 行1 "a"; remainder "bcd", measure("b…")=20>15 → lo=0 → "…"。
    assert_eq!(
        wrap_max_2_lines("abcd", break10, len10, 15.0),
        vec!["a", "…"]
    );
}

#[test]
fn wrap_newlines_are_not_special_cased_in_two_line_wrap() {
    // 基线 wrapMax2Lines 不替换换行(那是 textLine 的行为), 换行按普通字符计。
    // "ab\ncd" 宽 30 → 行1 含换行共 3 字符, 行2 "cd"。
    assert_eq!(
        wrap_max_2_lines("ab\ncd", break10, len10, 30.0),
        vec!["ab\n", "cd"]
    );
}
