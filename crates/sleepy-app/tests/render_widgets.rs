//! render-1 义务5: widgets 五形态绘制接线纯逻辑锁。
//! 真源: widgets/forms.rs scroll_decision(滚动归属不变量本身) +
//! widgets/geometry.rs 四族 FIXED 窗口 + widgets/models.rs 渲染数据。
//! 只锁绘制层对滚动闸的消费: 网格族恒静止, 其余族仅显式开滚动且
//! 内容超出窗高且 FIXED 窗排不下才滚。

use sleepy_app::render::widgets_paint::{
    block_text_tops, layout_row_blocks, BLOCK_PAD_DP, BLOCK_RADIUS_DP, TODAY_ROW_STYLE,
    TWO_DAY_ROW_STYLE,
};
use sleepy_app::render::widgets_paint::{
    course_block_ink, course_block_strikes, footer_label, form_body_mode, form_scrolls,
    today_capsule_label, today_capsule_rect, two_day_column_date, two_day_column_title,
    two_day_pill_rect, BodyMode,
};
use sleepy_app::render::widgets_paint::{
    week_family_column_rects, week_list_course_tops, week_list_pill_max_text_w, week_list_pill_rect,
};
use sleepy_app::widgets::fixed_window::{Status, WindowResult};
use sleepy_app::widgets::forms::{WidgetFamily, WidgetScrollPolicy};

#[test]
fn footer_label_is_overflow_count_only_and_all_done_draws_no_text() {
    // 安卓不画长状态行: ALL_DONE 不产生任何页脚文案;
    // 溢出页脚 = strings.xml widget_footer_more_short(+%d)。
    let all_done = WindowResult {
        visible: Vec::new(),
        footer: false,
        hidden_ahead_courses: 0,
        status: Status::AllDone,
    };
    assert_eq!(footer_label(&all_done), None);
    let more = WindowResult {
        visible: Vec::new(),
        footer: true,
        hidden_ahead_courses: 3,
        status: Status::None,
    };
    assert_eq!(footer_label(&more).as_deref(), Some("+3"));
    let plain = WindowResult {
        visible: Vec::new(),
        footer: false,
        hidden_ahead_courses: 0,
        status: Status::None,
    };
    assert_eq!(footer_label(&plain), None);
}

#[test]
fn today_capsule_label_is_hidden_count_or_plus_zero() {
    // 安卓 TodayWidget.configureTodayBar: 有隐藏课取「+N」, 否则「+0」;
    // ALL_DONE 的唯一结束标记就是「+0」胶囊。
    let all_done = WindowResult {
        visible: Vec::new(),
        footer: false,
        hidden_ahead_courses: 0,
        status: Status::AllDone,
    };
    assert_eq!(today_capsule_label(&all_done), "+0");
    let more = WindowResult {
        visible: Vec::new(),
        footer: true,
        hidden_ahead_courses: 3,
        status: Status::None,
    };
    assert_eq!(today_capsule_label(&more), "+3");
}

#[test]
fn today_capsule_sits_in_bottom_bar_left_at_sixteen_dp() {
    // 底部条 28dp 贴卡底, 左内边距 10dp, 胶囊视图高 16dp 垂直居中;
    // 位图宽 = max(30, 文本宽 + 16) dp, 高 20dp, 按 16/20 缩到视图高。
    let card = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(300.0, 150.0));
    let r = today_capsule_rect(card, 50.0);
    assert_eq!(r.left(), 10.0);
    assert_eq!(r.top(), 128.0);
    assert_eq!(r.height(), 16.0);
    assert!((r.width() - 52.8).abs() < 1e-3, "width {}", r.width());
    // 文本很窄时宽度取下限 30dp 再缩放。
    let narrow = today_capsule_rect(card, 10.0);
    assert!(
        (narrow.width() - 24.0).abs() < 1e-3,
        "width {}",
        narrow.width()
    );
}

#[test]
fn two_day_pill_is_centered_in_column_and_clamped_to_card_pad() {
    // 宽 = min(文本宽 + 16, 列宽), 高 18, 贴 h - pad - 18; 左缘夹在 [pad, w - pad - 宽]。
    let card = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(300.0, 150.0));
    let r = two_day_pill_rect(card, 12.0, 75.0, 130.0, 20.0);
    assert_eq!(r.height(), 18.0);
    assert_eq!(r.top(), 150.0 - 12.0 - 18.0);
    assert_eq!(r.width(), 36.0);
    assert_eq!(r.center().x, 75.0);
    // 列中心太靠左时被夹回左内边距。
    let left = two_day_pill_rect(card, 12.0, 14.0, 130.0, 20.0);
    assert_eq!(left.left(), 12.0);
    // 文本比列宽还宽时宽度取列宽。
    let wide = two_day_pill_rect(card, 12.0, 75.0, 30.0, 80.0);
    assert_eq!(wide.width(), 30.0);
}

#[test]
fn grid_families_never_scroll_even_with_overflow() {
    for family in [
        WidgetFamily::WeekGrid,
        WidgetFamily::WeekGridSmall,
        WidgetFamily::WeekGridVertical,
        WidgetFamily::WeekGridHorizontal,
    ] {
        assert!(
            !form_scrolls(family, WidgetScrollPolicy::Scroll, 400.0, 200.0, false),
            "grid family {family:?} must stay static"
        );
        assert_eq!(
            form_body_mode(family, WidgetScrollPolicy::Scroll, 400.0, 200.0, false),
            BodyMode::Clipped
        );
    }
}

#[test]
fn non_grid_families_scroll_only_when_all_three_gates_open() {
    // 显式滚动 + 内容超出窗高 + FIXED 窗排不下。
    assert!(form_scrolls(
        WidgetFamily::Today,
        WidgetScrollPolicy::Scroll,
        400.0,
        200.0,
        false
    ));
    // 策略关: 不滚。
    assert!(!form_scrolls(
        WidgetFamily::Today,
        WidgetScrollPolicy::Fixed,
        400.0,
        200.0,
        false
    ));
    // 内容未超出窗高: 不滚。
    assert!(!form_scrolls(
        WidgetFamily::Today,
        WidgetScrollPolicy::Scroll,
        200.0,
        200.0,
        false
    ));
    // FIXED 窗排得下: 不滚。
    assert!(!form_scrolls(
        WidgetFamily::Today,
        WidgetScrollPolicy::Scroll,
        400.0,
        200.0,
        true
    ));
    // 小档同族同样允许滚动。
    assert!(form_scrolls(
        WidgetFamily::WeekViewSmall,
        WidgetScrollPolicy::Scroll,
        400.0,
        200.0,
        false
    ));
    assert_eq!(
        form_body_mode(
            WidgetFamily::Today,
            WidgetScrollPolicy::Scroll,
            400.0,
            200.0,
            false
        ),
        BodyMode::Scrolled
    );
}
// ==================== 修复轮 P2-1: 紧凑表头基线重写 ====================

mod compact_header_fix {
    use chrono::NaiveDate;
    use egui::{Context, RawInput, Shape};
    use sleepy_app::render::widgets_paint::show_week_grid_compact_widget;
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;
    use sleepy_app::widgets::models::{DayData, WeekData};
    use sleepy_core::model::Course;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn course(id: i64) -> Course {
        Course {
            id,
            day: 1,
            start_node: 1,
            step: 2,
            start_week: 1,
            end_week: 20,
            course_name: format!("课程{id}"),
            ..Course::default()
        }
    }

    struct Recorded {
        rects: Vec<(egui::Rect, egui::Color32, u8)>,
        texts: Vec<(String, egui::Color32, f32, egui::FontFamily)>,
    }

    /// 无头录制紧凑档一帧: rect=(矩形,fill,角半径), text=(文本,色,基线y,字族)。
    fn record(data: &WeekData) -> Recorded {
        let ctx = Context::default();
        install_fonts(&ctx);
        let input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(800.0, 1000.0),
            )),
            ..Default::default()
        };
        let data = data.clone();
        let scheme = light_scheme();
        let prefs = sleepy_core::prefs::store::JsonFilePrefs::in_memory();
        let mut output = ctx.run_ui(input, |ui| {
            show_week_grid_compact_widget(
                ui,
                &data,
                d("2026-12-07"),
                700.0,
                900.0,
                2.0,
                1.0,
                12,
                false,
                false,
                false,
                "dot",
                &Default::default(),
                0,
                &scheme,
                &prefs,
                |_| 0xFFE57373,
            );
        });
        output.textures_delta.clear();
        let mut rec = Recorded {
            rects: Vec::new(),
            texts: Vec::new(),
        };
        for clipped in &output.shapes {
            match &clipped.shape {
                Shape::Rect(r) => rec.rects.push((r.rect, r.fill, r.corner_radius.nw)),
                Shape::Text(t) => {
                    let format = &t.galley.job.sections[0].format;
                    let baseline = t.pos.y
                        + t.galley
                            .rows
                            .first()
                            .and_then(|r| r.row.glyphs.first())
                            .map(|g| g.pos.y)
                            .unwrap_or(0.0);
                    rec.texts.push((
                        t.galley.job.text.clone(),
                        format.color,
                        baseline,
                        format.font_id.family.clone(),
                    ));
                }
                _ => {}
            }
        }
        rec
    }

    fn sample() -> WeekData {
        let tj = sleepy_core::time_table::DEFAULT_TIME_JSON.to_string();
        let mut mon = DayData::new(d("2026-12-07"), 1, vec![course(1)], tj.clone());
        mon.is_grey = false;
        let tue = DayData::new(d("2026-12-08"), 2, vec![course(2), course(3)], tj);
        let mut data = WeekData::new(vec![mon, tue], true);
        data.visible_days = vec![1, 2];
        // 固定紧凑窗含两天(空日也保留列, 与 compactWindowDates 固定三天语义一致)。
        data.compact_window = data.days.clone();
        data
    }

    #[test]
    fn compact_header_cells_fill_today_primary_container_else_surface_dp14() {
        let scheme = light_scheme();
        let rec = record(&sample());
        let today_fill = scheme.primary_container;
        let surface_fill = scheme.surface;
        // 表头格只取时间列右侧: 安卓 WeekGridWidgetProvider.kt:348-351 在时间列上方另画
        // 角落格, 同为 bgSurface、圆角 14dp、高 headH, 不是表头格。时间列右缘 =
        // outerPad 6dp + timeW 40dp(:340-341、:348-351); 实现的 dp() 是 rounded_dp, 只按
        // density 对齐像素格, 坐标单位仍是 dp, 录制窗口原点在 (0, 0), 所以是 46。
        let time_col_right = 6.0 + 40.0;
        let today_cells: Vec<_> = rec
            .rects
            .iter()
            .filter(|(r, f, _)| *f == today_fill && r.left() >= time_col_right)
            .collect();
        let surface_cells: Vec<_> = rec
            .rects
            .iter()
            .filter(|(r, f, _)| *f == surface_fill && r.left() >= time_col_right)
            .collect();
        assert_eq!(
            1,
            today_cells.len(),
            "今日(周一)表头格应填 primaryContainer"
        );
        assert_eq!(1, surface_cells.len(), "非今日(周二)表头格应填 surface");
        for (rect, _, corner) in today_cells.iter().chain(surface_cells.iter()) {
            assert_eq!(14, *corner, "表头格圆角 dp14(rounded_dp 逻辑口径)");
            assert!(
                (rect.height() - 56.0).abs() < 1.0,
                "表头格高 = headH dp56 逻辑口径"
            );
        }
        assert!(
            today_cells[0].0.left() < surface_cells[0].0.left(),
            "周一格在周二格左侧"
        );
    }

    #[test]
    fn compact_header_day_name_bold_today_primary_else_on_surface_baseline_04() {
        let scheme = light_scheme();
        let rec = record(&sample());
        let mon = rec
            .texts
            .iter()
            .find(|(t, ..)| t == "周一")
            .expect("周一天名");
        let tue = rec
            .texts
            .iter()
            .find(|(t, ..)| t == "周二")
            .expect("周二天名");
        assert_eq!(mon.1, scheme.primary, "今日天名色 fgPrimary");
        assert_eq!(tue.1, scheme.on_surface, "非今日天名色 fgOnSurface");
        assert_eq!(
            mon.3,
            egui::FontFamily::Name("NotoSansSC-Bold".into()),
            "天名 BOLD"
        );
        assert_eq!(
            tue.3,
            egui::FontFamily::Name("NotoSansSC-Bold".into()),
            "天名 BOLD"
        );
        // 基线位 = 表头格 top + headH*0.4(相对格自身, 不依赖面板边距)。
        let mon_cell = rec
            .rects
            .iter()
            .find(|(_, f, _)| *f == scheme.primary_container)
            .unwrap()
            .0;
        let tue_cell = rec
            .rects
            .iter()
            .find(|(_, f, _)| *f == scheme.surface)
            .unwrap()
            .0;
        let mon_expected = mon_cell.top() + mon_cell.height() * 0.4;
        let tue_expected = tue_cell.top() + tue_cell.height() * 0.4;
        assert!(
            (mon.2 - mon_expected).abs() < 1.0,
            "周一天名基线 {} 应为 {mon_expected}",
            mon.2
        );
        assert!(
            (tue.2 - tue_expected).abs() < 1.0,
            "周二天名基线 {} 应为 {tue_expected}",
            tue.2
        );
    }

    #[test]
    fn compact_header_second_row_count_or_dash_baseline_072_variant_color() {
        let scheme = light_scheme();
        let rec = record(&sample());
        // 无 showDate: 周一 1 门 → "1", 周二 2 门 → "2"; 空日 → "—"。
        let one = rec
            .texts
            .iter()
            .find(|(t, ..)| t == "1")
            .expect("周一计数行");
        let two = rec
            .texts
            .iter()
            .find(|(t, ..)| t == "2")
            .expect("周二计数行");
        assert_eq!(one.1, scheme.on_surface_variant, "第二行色 fgOnSurfaceVar");
        assert_eq!(two.1, scheme.on_surface_variant);
        assert_eq!(one.3, egui::FontFamily::Proportional, "第二行 NORMAL 字族");
        let mon_cell = rec
            .rects
            .iter()
            .find(|(_, f, _)| *f == scheme.primary_container)
            .unwrap()
            .0;
        let expected = mon_cell.top() + mon_cell.height() * 0.72;
        assert!(
            (one.2 - expected).abs() < 1.0,
            "第二行基线 {} 应为 {expected}",
            one.2
        );
        assert!((two.2 - expected).abs() < 1.0);
        // 空日画 "—"。
        let mut data = sample();
        data.days[1].courses.clear();
        let rec2 = record(&data);
        assert!(
            rec2.texts.iter().any(|(t, ..)| t == "—"),
            "空日第二行应为破折号"
        );
    }

    #[test]
    fn compact_header_show_date_replaces_count_with_mm_dd() {
        let mut data = sample();
        data.show_date = true;
        let rec = record(&data);
        assert!(
            rec.texts.iter().any(|(t, ..)| t == "12-07"),
            "showDate 第二行应为 MM-dd"
        );
        assert!(rec.texts.iter().any(|(t, ..)| t == "12-08"));
    }
}

#[test]
fn course_block_ink_follows_course_color_with_adaptive_text_and_grey_alpha() {
    // 安卓 drawCourse: 底 = 课程色; 字色 = textColorOn(底, isDark, onSurface);
    // 灰日底与字统一 alpha 0x99。
    let on_surface = egui::Color32::from_rgb(0x1D, 0x1B, 0x20);
    let dark_bg = course_block_ink(0xFF20_3040, false, on_surface, false);
    assert_eq!(dark_bg.fill, egui::Color32::from_rgb(0x20, 0x30, 0x40));
    assert_eq!(dark_bg.text, egui::Color32::WHITE);
    let light_bg = course_block_ink(0xFFE0_E8F0, false, on_surface, false);
    assert_eq!(light_bg.fill, egui::Color32::from_rgb(0xE0, 0xE8, 0xF0));
    assert_eq!(light_bg.text, on_surface);
    let light_bg_dark_theme = course_block_ink(0xFFE0_E8F0, true, on_surface, false);
    assert_eq!(light_bg_dark_theme.text, egui::Color32::BLACK);
    let grey = course_block_ink(0xFF20_3040, false, on_surface, true);
    assert_eq!(grey.fill.a(), 0x99);
    assert_eq!(grey.text.a(), 0x99);
    assert_eq!(
        grey.fill,
        egui::Color32::from_rgba_unmultiplied(0x20, 0x30, 0x40, 0x99)
    );
}

#[test]
fn course_block_strikes_only_for_grey_day_with_strikethrough_style() {
    assert!(course_block_strikes(true, "strikethrough"));
    assert!(!course_block_strikes(true, "dim"));
    assert!(!course_block_strikes(false, "strikethrough"));
}

#[test]
fn two_day_column_title_is_today_tomorrow_or_weekday_and_date_follows_show_date() {
    let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 18).unwrap();
    let tomorrow = chrono::NaiveDate::from_ymd_opt(2026, 12, 19).unwrap();
    let later = chrono::NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
    assert_eq!(two_day_column_title(today, 5, today), "今天");
    assert_eq!(two_day_column_title(tomorrow, 6, today), "明天");
    assert_eq!(two_day_column_title(later, 1, today), "周一");
    // 安卓 dayLabel = MM-dd(带前导零), showDate=false 时不画。
    assert_eq!(
        two_day_column_date(tomorrow, true).as_deref(),
        Some("12-19")
    );
    assert_eq!(two_day_column_date(tomorrow, false), None);
}

fn row_course(id: i64) -> sleepy_core::model::Course {
    sleepy_core::model::Course {
        id,
        day: 1,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 20,
        course_name: format!("课程{id}"),
        ..sleepy_core::model::Course::default()
    }
}

fn lane_row(ids: &[(i64, i32)], lane_count: i32) -> sleepy_app::widgets::lanes::WeekLaneRow {
    sleepy_app::widgets::lanes::WeekLaneRow {
        courses: ids.iter().map(|(id, _)| row_course(*id)).collect(),
        lane_of: ids.iter().copied().collect(),
        lane_count,
    }
}

#[test]
fn today_single_lane_row_stacks_fixed_height_blocks_with_stack_gap() {
    let row = lane_row(&[(1, 0), (2, 0)], 1);
    let layout = layout_row_blocks(&row, 300.0, TODAY_ROW_STYLE);
    assert_eq!(layout.blocks.len(), 2);
    assert_eq!(layout.height, 63.0);
    assert_eq!(
        layout.blocks[0].rect,
        egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(300.0, 30.0))
    );
    assert_eq!(
        layout.blocks[1].rect,
        egui::Rect::from_min_size(egui::pos2(0.0, 33.0), egui::vec2(300.0, 30.0))
    );
    assert_eq!(layout.blocks[0].font, 13.0);
    assert!(layout.separators.is_empty());
}

#[test]
fn two_day_single_lane_row_draws_only_first_course_at_thirty_six() {
    let row = lane_row(&[(1, 0), (2, 0)], 1);
    let layout = layout_row_blocks(&row, 120.0, TWO_DAY_ROW_STYLE);
    assert_eq!(layout.blocks.len(), 1);
    assert_eq!(layout.height, 36.0);
    assert_eq!(layout.blocks[0].rect.height(), 36.0);
    assert_eq!(layout.blocks[0].font, 10.0);
}

#[test]
fn conflict_row_splits_lanes_with_five_dp_gap_separator_and_smaller_font() {
    let row = lane_row(&[(1, 0), (2, 1), (3, 1)], 2);
    let today = layout_row_blocks(&row, 305.0, TODAY_ROW_STYLE);
    assert_eq!(today.blocks.len(), 3);
    assert_eq!(today.height, 63.0);
    let lane_w = 150.0;
    assert_eq!(today.blocks[0].rect.min.x, 0.0);
    assert_eq!(today.blocks[0].rect.width(), lane_w);
    assert_eq!(today.blocks[1].rect.min.x, 155.0);
    assert_eq!(today.blocks[2].rect.min.y, 33.0);
    assert_eq!(today.blocks[1].font, 10.0);
    assert_eq!(today.separators.len(), 1);
    assert_eq!(today.separators[0].center().x, 152.5);
    assert_eq!(today.separators[0].width(), 1.0);
    assert_eq!(today.separators[0].height(), 63.0);
    let two_day = layout_row_blocks(&row, 305.0, TWO_DAY_ROW_STYLE);
    assert_eq!(two_day.height, 36.0 * 2.0 + 3.0);
    assert_eq!(two_day.blocks[1].font, 9.0);
}

#[test]
fn course_block_text_is_vertically_centered_with_two_dp_line_gap() {
    // drawCourse: totalH = nameH + (meta ? 2dp + 元信息块 : 0), blockTop = y + (h - totalH) / 2。
    assert_eq!(BLOCK_PAD_DP, 3.0);
    assert_eq!(BLOCK_RADIUS_DP, 8.0);
    let (name_top, meta_tops) = block_text_tops(30.0, 13.0, 11.0, 0);
    assert_eq!(name_top, 8.5);
    assert!(meta_tops.is_empty());
    let (name_top, meta_tops) = block_text_tops(30.0, 13.0, 11.0, 1);
    assert_eq!(name_top, 2.0);
    assert_eq!(meta_tops, vec![17.0]);
    let (name_top, meta_tops) = block_text_tops(30.0, 13.0, 11.0, 2);
    assert_eq!(name_top, -4.5);
    assert_eq!(meta_tops, vec![10.5, 23.5]);
}

#[test]
fn week_list_course_tops_step_by_row_h_plus_gap() {
    // renderWeekListRegular: cy += courseRowH + courseGap(WidgetBitmapRenderers.kt:1038),
    // M-063/批次 8: WeekList 列内课程胶囊纵向步进, 起点取列内 cy0。
    let tops = week_list_course_tops(10.0, 3, 16.0, 3.0);
    assert_eq!(tops, vec![10.0, 29.0, 48.0]);
    assert!(week_list_course_tops(10.0, 0, 16.0, 3.0).is_empty());
}

#[test]
fn week_list_pill_rect_insets_column_by_pad_and_spans_row_h() {
    // WidgetBitmapRenderers.kt:1013-1015: 胶囊横向收 coursePad(3dp), 纵向 [cy, cy+rowH)。
    let col = egui::Rect::from_min_max(egui::pos2(100.0, 0.0), egui::pos2(160.0, 90.0));
    let pill = week_list_pill_rect(col, 20.0, 3.0, 16.0);
    assert_eq!(pill.left(), 103.0);
    assert_eq!(pill.right(), 157.0);
    assert_eq!(pill.top(), 20.0);
    assert_eq!(pill.bottom(), 36.0);
}

#[test]
fn week_list_pill_max_text_w_subtracts_pad_twice_and_inset_floors_at_one() {
    // WidgetBitmapRenderers.kt:1029: maxTextWidth = colW - coursePad*2 - 4dp;
    // 列极窄时量宽地板为 1(不产生负宽)。
    assert_eq!(week_list_pill_max_text_w(60.0, 3.0, 4.0), 50.0);
    assert_eq!(week_list_pill_max_text_w(1.0, 3.0, 4.0), 1.0);
}

#[test]
fn week_list_columns_share_week_family_layout_with_week_view() {
    // M-063(批次 8): WeekList 改用 paint_week_family_columns, 与 WeekView 同款 7 列卡几何
    // (outerPad 6dp、colGap 4dp、列顶按学期外状态行让 16dp), 本测只锁列框几何本身不变。
    let rect = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(300.0, 160.0));
    let cols = week_family_column_rects(rect, 7, 1.0, false);
    assert_eq!(cols.len(), 7);
    assert_eq!(cols[0].left(), 6.0);
    assert_eq!(cols[0].top(), 6.0);
    let out_of_range_cols = week_family_column_rects(rect, 7, 1.0, true);
    assert_eq!(out_of_range_cols[0].top(), 22.0);
}
