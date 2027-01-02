//! WeekGridWideRenderer.layout/textLine + WeekGridWideSettingsStore +
//! WidgetBoundaryScheduler + WidgetUpdater.nextMidnightDelayMillis(b356e2349)契约。
//! 基线 WeekGridWideRenderTest 纯几何用例(布局/日期序/分数行/单课多卡)逐值折算;
//! WeekGridWideSettingsTest 3 用例(Robolectric 折算 raw map);
//! WidgetBoundarySchedulerTest 纯函数用例; TodayDataLifecycleContractTest 午夜 2 用例。
//! 文字测量与字体度量以闭包注入, 位图绘制归 widgets-2。

use chrono::{Datelike, NaiveDate, NaiveDateTime};
use sleepy_app::widgets::geometry::{
    wide_periods, WeekGridWideLabelSide, WeekGridWideMode, WeekGridWideSettings,
};
use sleepy_app::widgets::models::{DayData, WeekData};
use sleepy_app::widgets::wide_layout::{
    layout, layout_text, mode_for_receiver_name, next_boundary_min, next_midnight_delay_millis,
    next_wide_period_boundary, row_end_mins, text_line, wide_settings_read, wide_settings_remove,
    wide_settings_write, FontMetrics, WideLayoutSettings,
};
use sleepy_core::model::Course;
use sleepy_core::time_table::DEFAULT_TIME_JSON;

fn monday() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 9, 28).unwrap()
}

fn at(h: u32, m: u32) -> NaiveDateTime {
    monday().and_hms_opt(h, m, 0).unwrap()
}

fn course(id: i64, name: &str, node: i32, step: i32, room: &str) -> Course {
    Course {
        id,
        group_id: format!("g{id}"),
        table_id: 1,
        course_name: name.into(),
        day: 1,
        start_node: node,
        step,
        start_week: 1,
        end_week: 16,
        room: room.into(),
        color: "#FF6750A4".into(),
        ..Default::default()
    }
}

fn fixture(name: &str, room: &str) -> WeekData {
    let days = (0..7)
        .map(|i| {
            let courses = if i == 0 {
                vec![course(1, name, 1, 4, room)]
            } else {
                vec![]
            };
            DayData::new(
                monday() + chrono::Duration::days(i),
                i as i32 + 1,
                courses,
                DEFAULT_TIME_JSON.into(),
            )
        })
        .collect();
    WeekData::new(days, true)
}

fn settings(mode: WeekGridWideMode) -> WideLayoutSettings {
    WideLayoutSettings {
        density: 1.0,
        font_scale: 1.0,
        settings: WeekGridWideSettings {
            mode,
            label_side: WeekGridWideLabelSide::Left,
        },
        use_alias: false,
    }
}

// 简化测量: 单位字号每字 0.6; ascent=-size*0.8 descent=size*0.2 → 行高=size。
fn measure_at(text: &str, size: f32) -> f32 {
    size * 0.6 * text.chars().count() as f32
}
fn metrics_of(size: f32) -> FontMetrics {
    FontMetrics {
        ascent: -0.8 * size,
        descent: 0.2 * size,
    }
}

// ---- 基线 WeekGridWideRenderTest 纯几何用例 ----

#[test]
fn wide_vertical_has_seven_columns_four_full_rows_and_no_weekday_header() {
    let geo = layout(
        &fixture("高等数学", "A201"),
        &settings(WeekGridWideMode::Vertical),
        at(7, 0),
        300,
        160,
    );
    assert_eq!(geo.dates.len(), 7);
    assert_eq!(geo.window.count, 4);
    assert_eq!(geo.window.start_index, 0);
    assert!((geo.body.top - 6.0).abs() < 0.01);
    assert!(geo
        .cards
        .iter()
        .all(|c| c.bounds.top >= geo.body.top && c.bounds.bottom <= geo.body.bottom));
}

#[test]
fn wide_four_period_course_has_text_in_last_single_row() {
    // 10:45 第 3 节刚结束 → 窗 startIndex=3; 卡只剩最后一节行高, 但标题/教室非空。
    let geo = layout(
        &fixture("高等数学", "A201"),
        &settings(WeekGridWideMode::Vertical),
        at(10, 45),
        300,
        160,
    );
    assert_eq!(geo.window.start_index, 3);
    let card = geo.cards.iter().find(|c| c.course.id == 1).unwrap();
    assert!(card.bounds.height() < 40.0);
    assert!(!card.title.text.is_empty());
    assert!(!card.room.text.is_empty());
    assert!(card.title.baseline > card.bounds.top);
    assert!(card.room.baseline > card.title.baseline);
    assert!(card.room.baseline <= card.bounds.bottom);
}

#[test]
fn wide_four_single_courses_are_four_cards_not_one_long_course() {
    let mut data = fixture("高等数学", "A201");
    data.days[0].courses = (1..=4i64)
        .map(|i| course(i, &format!("Course {i}"), i as i32, 1, &format!("A{i}")))
        .collect();
    let geo = layout(
        &data,
        &settings(WeekGridWideMode::Vertical),
        at(7, 0),
        300,
        160,
    );
    assert_eq!(geo.cards.len(), 4);
    let mut ids: Vec<i64> = geo.cards.iter().map(|c| c.course.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 4);
}

#[test]
fn wide_horizontal_sides_preserve_date_order_and_transpose_time_axis() {
    let dates: Vec<NaiveDate> = (0..3)
        .map(|i| monday() + chrono::Duration::days(6 + i))
        .collect();
    let mut data = WeekData::new(vec![], true);
    data.days = dates
        .iter()
        .map(|date| {
            let dow = date.weekday().number_from_monday() as i32;
            let id = (*date - monday()).num_days() + 100;
            DayData::new(
                *date,
                dow,
                vec![course(id, "横向课", 1, 4, "A201")],
                DEFAULT_TIME_JSON.into(),
            )
        })
        .collect();
    for side in [WeekGridWideLabelSide::Left, WeekGridWideLabelSide::Right] {
        let mut s = settings(WeekGridWideMode::Horizontal);
        s.settings.label_side = side;
        let geo = layout(&data, &s, dates[0].and_hms_opt(9, 0, 0).unwrap(), 300, 160);
        assert_eq!(geo.dates, dates);
        assert_eq!(geo.cards.len(), 3);
        assert!(geo.body.top > 6.0);
        let first = &geo.cards[0];
        assert!(first.bounds.width() > first.bounds.height());
        match side {
            WeekGridWideLabelSide::Left => assert!(geo.body.left > 6.0),
            WeekGridWideLabelSide::Right => assert!(geo.body.right < 294.0),
        }
    }
}

#[test]
fn wide_larger_height_adds_only_complete_rows() {
    let geo = layout(
        &fixture("高等数学", "A201"),
        &settings(WeekGridWideMode::Vertical),
        at(7, 0),
        300,
        240,
    );
    assert!(geo.window.count > 4);
}

#[test]
fn wide_custom_time_uses_fractional_physical_row_geometry_in_both_modes() {
    let mut custom = course(1, "Custom", 1, 1, "A201");
    custom.own_time = true;
    custom.start_time = "08:20".into();
    custom.end_time = "08:30".into();
    let mut data = fixture("高等数学", "A201");
    for day in data.days.iter_mut() {
        day.courses = if day.date == monday() {
            vec![custom.clone()]
        } else {
            vec![]
        };
    }
    for mode in [WeekGridWideMode::Vertical, WeekGridWideMode::Horizontal] {
        let geo = layout(&data, &settings(mode), at(7, 0), 300, 160);
        let card = &geo.cards[0];
        let (start, size) = match mode {
            WeekGridWideMode::Vertical => (card.bounds.top - geo.body.top, card.bounds.height()),
            WeekGridWideMode::Horizontal => (card.bounds.left - geo.body.left, card.bounds.width()),
        };
        assert!((start - (geo.period_extent * 20.0 / 45.0 + 1.0)).abs() < 0.1);
        assert!((size - (geo.period_extent * 10.0 / 45.0 - 2.0)).abs() < 0.1);
    }
}

#[test]
fn wide_partial_invalid_times_keep_physical_rows() {
    let json = r#"[{"node":1,"start":"08:00","end":"08:45"},{"node":3,"start":"bad","end":"09:40"},{"node":5,"start":"10:00","end":""},{"node":7,"start":"11:00","end":"11:45"},{"node":9,"start":"12:00","end":"12:45"},{"node":11,"start":"13:00","end":"13:45"}]"#;
    let periods = wide_periods(json);
    assert_eq!(
        periods.iter().map(|p| p.node).collect::<Vec<_>>(),
        vec![1, 3, 5, 7, 9, 11]
    );
    assert_eq!(periods[1].start_minute, None);
    assert_eq!(periods[1].end_minute, Some(580));
    assert_eq!(periods[2].start_minute, Some(600));
    assert_eq!(periods[2].end_minute, None);
    assert_eq!(
        next_wide_period_boundary(&periods, at(8, 0), 4),
        Some(at(8, 45))
    );
    assert_eq!(next_wide_period_boundary(&periods, at(9, 40), 4), None);
}

// ---- textLine/layoutText 自建契约锁(测量注入) ----

#[test]
fn text_line_trim_start_follows_kotlin_char_whitespace_not_rust() {
    // W3: 首字形测量取 trimStart 后首字(影响缩字); 绘制正文只做换行归一,
    // 前导控制符保留在行内(Kotlin 口径)。U+001C 属 Kotlin 空白, NEL U+0085 不是。
    let rect = sleepy_app::widgets::wide_layout::RectF {
        left: 0.0,
        top: 0.0,
        right: 100.0,
        bottom: 30.0,
    };
    let out = text_line("\u{1C}AB", rect, 22.0, measure_at, metrics_of);
    assert_eq!(
        out.text, "\u{1C}AB",
        "1C 在 Kotlin trimStart 剥去后首字 A; 正文原样"
    );
    // 缩字分支: bounds 宽 5, 首字 A 宽 13.2 > 5 → size *= 5/13.2。
    let narrow = sleepy_app::widgets::wide_layout::RectF {
        left: 0.0,
        top: 0.0,
        right: 5.0,
        bottom: 30.0,
    };
    let out = text_line("\u{1C}AB", narrow, 22.0, measure_at, metrics_of);
    assert!(
        (out.size - 22.0 * (5.0 / 13.2)).abs() < 1e-4,
        "1C 剥去后首字 A 触发缩字"
    );
    // NEL 非 Kotlin 空白 → trimStart 保留; 用 NEL 极窄度量把缩字分支与 A 区分:
    // 两个 NEL 都保留时首字宽 0.22 不缩; Rust trimStart 剥到 A 则宽 13.2 必缩。
    let narrow_nel = |text: &str, size: f32| {
        if text == "\u{85}" {
            size * 0.01
        } else {
            measure_at(text, size)
        }
    };
    let out = text_line("\u{85}\u{85}AB", narrow, 22.0, narrow_nel, metrics_of);
    assert!(
        (out.size - 22.0).abs() < 1e-5,
        "NEL 非 Kotlin 空白, 首字仍为 NEL 不得缩字"
    );
    let out = text_line("\u{85}AB", rect, 22.0, measure_at, metrics_of);
    assert_eq!(out.text, "\u{85}AB", "NEL 非 Kotlin 空白必须保留");
}

#[test]
fn wide_period_minute_trim_follows_kotlin_char_whitespace_not_rust() {
    // W3: wide_periods 分钟钟面 trim 为 Kotlin 口径。
    // 1C/1F 用 JSON \u 转义写入(裸控制符是非法 JSON)。
    let json = "[{\"node\":1,\"start\":\"\\u001C08:00\\u001F\",\"end\":\"\u{85}08:45\u{85}\"}]";
    let periods = wide_periods(json);
    assert_eq!(periods[0].start_minute, Some(480), "1C/1F 剥去后可解析");
    assert_eq!(periods[0].end_minute, None, "NEL 保留则钟面不可解析");
}

#[test]
fn text_line_prefers_preferred_size_capped_by_height() {
    let rect = sleepy_app::widgets::wide_layout::RectF {
        left: 0.0,
        top: 0.0,
        right: 100.0,
        bottom: 30.0,
    };
    // preferred=22, h*0.8=24 → 22; "ABCDEF" 宽 79.2 <= 100 → 单行原文。
    let out = text_line("ABCDEF", rect, 22.0, measure_at, metrics_of);
    assert!((out.size - 22.0).abs() < 1e-5);
    assert_eq!(out.text, "ABCDEF");
    // preferred=30 被 h*0.8=24 压顶。
    let out = text_line("AB", rect, 30.0, measure_at, metrics_of);
    assert!((out.size - 24.0).abs() < 1e-5);
}

#[test]
fn text_line_shrinks_when_first_glyph_wider_than_bounds() {
    let rect = sleepy_app::widgets::wide_layout::RectF {
        left: 0.0,
        top: 0.0,
        right: 5.0,
        bottom: 30.0,
    };
    // preferred=22 → min(22,24)=22; 首字 "A" 宽 13.2 > 5 → size *= 5/13.2。
    let out = text_line("AB", rect, 22.0, measure_at, metrics_of);
    assert!((out.size - 22.0 * (5.0 / 13.2)).abs() < 1e-4);
}

#[test]
fn text_line_multiline_breaks_and_ellipsizes_last_line() {
    let rect = sleepy_app::widgets::wide_layout::RectF {
        left: 0.0,
        top: 0.0,
        right: 24.0,
        bottom: 60.0,
    };
    // preferred=12 → min(12,48)=12; 每字 7.2 → 3 字/行; 行高 12 → maxLines=5。
    // 长文本 20 字 → 4 整行(ABC/DEF/GHI/JKL, 12 字) + 末行对余下 MNOPQRST
    // ellipsize: "MN…" = 21.6 <= 24, "MNO…" = 28.8 > 24 → "MN…"。
    let value = "ABCDEFGHIJKLMNOPQRST";
    let out = text_line(value, rect, 12.0, measure_at, metrics_of);
    assert_eq!(out.text, "ABC\nDEF\nGHI\nJKL\nMN…");
    assert_eq!(out.text.split('\n').count(), 5);
    // baseline = centerY - lines*lineHeight/2 - ascent = 30 - 30 + 9.6。
    assert!((out.baseline - 9.6).abs() < 1e-4);
}

#[test]
fn text_line_normalizes_newline_to_space_and_breaks_greedily() {
    let rect = sleepy_app::widgets::wide_layout::RectF {
        left: 0.0,
        top: 0.0,
        right: 24.0,
        bottom: 60.0,
    };
    // "AB CD" 5 符宽 36 > 24 → 断 3 符 "AB " + "CD"。
    let out = text_line("AB\nCD", rect, 12.0, measure_at, metrics_of);
    assert_eq!(out.text, "AB \nCD");
}

#[test]
fn layout_text_reserves_36_percent_for_room() {
    let rect = sleepy_app::widgets::wide_layout::RectF {
        left: 0.0,
        top: 0.0,
        right: 100.0,
        bottom: 100.0,
    };
    // inset=min(3, 8, 8)=3 → inner 94x94; roomHeight=94*0.36=33.84。
    let (title, room) = layout_text(rect, "高等数学", "A201", 1.0, 1.0, measure_at, metrics_of);
    assert!((room.bounds.height() - 94.0 * 0.36).abs() < 0.01);
    assert!((title.bounds.height() - (94.0 - 94.0 * 0.36)).abs() < 0.01);
    // 无教室 → roomHeight=0, 标题占满。
    let (title, _) = layout_text(rect, "高等数学", "  ", 1.0, 1.0, measure_at, metrics_of);
    assert!((title.bounds.height() - 94.0).abs() < 0.01);
}

// ---- WeekGridWideSettingsStore(raw map 折算 Robolectric) ----

#[test]
fn wide_settings_receiver_fixes_layout_and_legacy_mode_cannot_override() {
    let mut raw = std::collections::HashMap::new();
    raw.insert("mode_21".to_string(), "HORIZONTAL".to_string());
    raw.insert("mode_22".to_string(), "ORIGINAL".to_string());
    let v = wide_settings_read(
        &raw,
        21,
        Some("com.lingion.sleepy.widget.WeekGridVerticalWidgetProvider"),
    );
    assert_eq!(v.mode, WeekGridWideMode::Vertical);
    let h = wide_settings_read(&raw, 22, Some("WeekGridHorizontalWidgetProvider"));
    assert_eq!(h.mode, WeekGridWideMode::Horizontal);
    assert_eq!(
        mode_for_receiver_name(Some("WeekGridVerticalWidgetProvider")),
        Some(WeekGridWideMode::Vertical)
    );
    assert_eq!(
        mode_for_receiver_name(Some("com.x.WeekGridHorizontalWidgetProvider")),
        Some(WeekGridWideMode::Horizontal)
    );
    assert_eq!(mode_for_receiver_name(Some("WeekGridWidgetProvider")), None);
    assert_eq!(mode_for_receiver_name(None), None);
}

#[test]
fn wide_settings_only_label_side_persists_and_delete_clears() {
    let mut raw = std::collections::HashMap::new();
    raw.insert("mode_21".to_string(), "HORIZONTAL".to_string());
    wide_settings_write(
        &mut raw,
        21,
        WeekGridWideSettings {
            mode: WeekGridWideMode::Vertical,
            label_side: WeekGridWideLabelSide::Right,
        },
    );
    let read = wide_settings_read(&raw, 21, Some("WeekGridHorizontalWidgetProvider"));
    assert_eq!(
        read,
        WeekGridWideSettings {
            mode: WeekGridWideMode::Horizontal,
            label_side: WeekGridWideLabelSide::Right
        }
    );
    assert!(!raw.contains_key("mode_21"), "写入清除 legacy mode 键");
    wide_settings_remove(&mut raw, 21);
    // 删除只清 side; 布局仍由 receiver 固定为 Horizontal。
    assert_eq!(
        wide_settings_read(&raw, 21, Some("WeekGridHorizontalWidgetProvider")),
        WeekGridWideSettings {
            mode: WeekGridWideMode::Horizontal,
            label_side: WeekGridWideLabelSide::Left
        }
    );
}

#[test]
fn wide_settings_invalid_side_falls_back_without_changing_fixed_layout() {
    let mut raw = std::collections::HashMap::new();
    raw.insert("side_23".to_string(), "future_side".to_string());
    let read = wide_settings_read(&raw, 23, Some("WeekGridHorizontalWidgetProvider"));
    assert_eq!(
        read,
        WeekGridWideSettings {
            mode: WeekGridWideMode::Horizontal,
            label_side: WeekGridWideLabelSide::Left
        }
    );
}

// ---- WidgetBoundaryScheduler 纯函数 ----

#[test]
fn boundary_no_future_yields_none() {
    assert_eq!(next_boundary_min(&[], 540), None);
    assert_eq!(next_boundary_min(&[480, 600], 1300), None);
}

#[test]
fn boundary_picks_earliest_future_with_one_minute_offset() {
    assert_eq!(next_boundary_min(&[700, 600], 550), Some(601));
    assert_eq!(
        next_boundary_min(&[599, 700], 600),
        Some(701),
        "now 即边界 = 已 stale, 严格未来"
    );
}

#[test]
fn wide_boundary_tracks_individual_period_ends_without_legacy_offset() {
    let periods: Vec<_> = (1..=12)
        .map(|i| sleepy_app::widgets::geometry::WidePeriod {
            node: i,
            start_minute: Some(480 + (i - 1) * 60),
            end_minute: Some(525 + (i - 1) * 60),
        })
        .collect();
    assert_eq!(
        next_wide_period_boundary(&periods, at(8, 0), 4),
        Some(at(8, 45))
    );
    assert_eq!(
        next_wide_period_boundary(&periods, at(8, 45), 4),
        Some(at(9, 45))
    );
    assert_eq!(
        next_wide_period_boundary(&periods, at(9, 45), 4),
        Some(at(10, 45))
    );
    assert_eq!(next_wide_period_boundary(&periods, at(23, 0), 4), None);
}

#[test]
fn wide_boundary_skips_after_final_window_and_unresolved_timings() {
    let full: Vec<_> = (1..=4)
        .map(|i| sleepy_app::widgets::geometry::WidePeriod {
            node: i,
            start_minute: Some(0),
            end_minute: Some(525),
        })
        .collect();
    assert_eq!(
        next_wide_period_boundary(&full, at(8, 0), 4),
        None,
        "窗恒 [0,4) 不变 → 无边界"
    );
    let unresolved: Vec<_> = (1..=12)
        .map(|i| sleepy_app::widgets::geometry::WidePeriod {
            node: i,
            start_minute: None,
            end_minute: None,
        })
        .collect();
    assert_eq!(next_wide_period_boundary(&unresolved, at(8, 0), 4), None);
}

#[test]
fn row_end_mins_takes_conflict_max_and_drops_unparseable() {
    let mut c1 = course(1, "课1", 1, 2, "");
    c1.own_time = true;
    c1.start_time = "08:00".into();
    c1.end_time = "09:40".into();
    let mut c2 = course(2, "课2", 3, 2, "");
    c2.own_time = true;
    c2.start_time = "10:00".into();
    c2.end_time = "11:40".into();
    let mins = row_end_mins(&[c1.clone(), c2.clone()], None);
    assert_eq!(mins, vec![580, 700]);
    // 冲突行: node1 step2 + node2 step2 → end 取 max 10:25=625。
    let mut c3 = course(3, "课3", 2, 2, "");
    c3.own_time = true;
    c3.start_time = "08:45".into();
    c3.end_time = "10:25".into();
    assert_eq!(row_end_mins(&[c1, c3], None), vec![625]);
    // 不可解析剔除。
    let mut bad = course(4, "课4", 1, 1, "");
    bad.own_time = true;
    bad.start_time = "".into();
    bad.end_time = "".into();
    assert_eq!(row_end_mins(&[bad, c2], None), vec![700]);
}

// ---- nextMidnightDelayMillis ----

#[test]
fn midnight_delay_matches_wall_clock_distance() {
    let t = |s: &str| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").unwrap();
    assert_eq!(next_midnight_delay_millis(t("2026-09-10T23:59:30")), 30_000);
    assert_eq!(
        next_midnight_delay_millis(t("2026-09-10T00:00:00")),
        86_400_000,
        "午夜整点 = 整 24h"
    );
    assert_eq!(
        next_midnight_delay_millis(t("2026-03-08T13:45:00")),
        36_900_000
    );
    for hour in 0..24 {
        let now = monday().and_hms_opt(hour, 0, 0).unwrap();
        let delay = next_midnight_delay_millis(now);
        assert!(delay > 0 && delay <= 86_400_000);
    }
}
