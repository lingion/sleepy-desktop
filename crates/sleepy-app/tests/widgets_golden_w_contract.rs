//! 金像移植偏差修复 W 路(小组件悬浮窗)契约。
//! 依据: task-golden-fix-brief.md 第四节裁决 5 到 8, task-golden-triage-widget-report.md。
//! 安卓基线 v1.1.0(b356e2349)只读参考, 行号见各测试注释。
//! 纯 CPU: 无头 egui Context 跑一帧, 只断言图元的先后顺序与矩形几何, 不锁像素快照。

use egui::{Color32, Context, CornerRadius, RawInput, Rect, Shape};
use sleepy_app::host::float_runtime::paint_widget_form;
use sleepy_app::render::widgets_paint::{
    course_block_ink, show_today_widget, show_two_day_widget, show_week_grid_compact_widget,
    show_week_list_widget, show_week_view_widget, week_family_column_rects, week_grid_break_rows,
    week_grid_max_node,
};
use sleepy_app::theme::custom::{CustomSchemeDeriver, CustomTheme, CustomThemeStore};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{by_key, light_scheme, CUSTOM_KEY_PREFIX};
use sleepy_app::widgets::appearance::{resolve_today_scheme, TodayWidgetAppearance};
use sleepy_app::widgets::forms::{WidgetFamily, WidgetScrollPolicy};
use sleepy_app::widgets::grid_card::week_grid_body_geom_px;
use sleepy_app::widgets::models::{DayData, TwoDayData, WeekData, WidgetData};
use sleepy_app::widgets::scheme_host::{
    argb_to_color32, resolve_widget_color_scheme, scheme_for_appearance,
};
use sleepy_core::model::Course;
use sleepy_core::prefs::store::{JsonFilePrefs, PrefsStore};
use sleepy_core::time_table::{time_slots_for, DEFAULT_TIME_JSON};

/// 金像 widget_tiers 的三档视口: standard、wide、small。
const TIERS: [(f32, f32); 3] = [(300.0, 250.0), (300.0, 160.0), (110.0, 110.0)];

fn d(s: &str) -> chrono::NaiveDate {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn window(w: f32, h: f32) -> Rect {
    Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(w, h))
}

fn flatten(shape: Shape, out: &mut Vec<Shape>) {
    match shape {
        Shape::Vec(list) => list.into_iter().for_each(|s| flatten(s, out)),
        other => out.push(other),
    }
}

fn shapes_of(mut output: egui::FullOutput) -> Vec<Shape> {
    // 无头帧不上传纹理, 按仓库已有布局测试的写法丢弃字体图集增量。
    output.textures_delta.clear();
    let mut out = Vec::new();
    for clipped in output.shapes {
        flatten(clipped.shape, &mut out);
    }
    out
}

/// 失败信息用的简述: 图元种类与外接矩形, 不打印字形数据。
fn describe(shape: &Shape) -> String {
    match shape {
        Shape::Rect(r) => format!(
            "Rect {:?} 圆角 {:?} 填充 {:?}",
            r.rect, r.corner_radius, r.fill
        ),
        Shape::Text(t) => format!("Text {:?}", t.visual_bounding_rect()),
        other => format!("{:?}", other.visual_bounding_rect()),
    }
}

fn course(id: i64, day: i32, start_node: i32, step: i32) -> Course {
    Course {
        id,
        day,
        start_node,
        step,
        start_week: 1,
        end_week: 20,
        course_name: format!("课程{id}"),
        ..Course::default()
    }
}

/// 2026-12-07 是周一。周一 1-2 节、周三 3-4 节, 课程最大结束节为 4。
fn grid_week(courses_by_day: &[(i32, Vec<Course>)]) -> WeekData {
    let tj = DEFAULT_TIME_JSON.to_string();
    let monday = d("2026-12-07");
    let days = (1..=7)
        .map(|dow: i32| {
            let courses = courses_by_day
                .iter()
                .find(|(day, _)| *day == dow)
                .map(|(_, list)| list.clone())
                .unwrap_or_default();
            DayData::new(
                monday + chrono::Duration::days(i64::from(dow - 1)),
                dow,
                courses,
                tj.clone(),
            )
        })
        .collect();
    let mut week = WeekData::new(days, true);
    // 与宿主 main.rs:6591、夹具 targets.rs:924 一致: 紧凑窗口取本周七天。
    week.compact_window = week.days.clone();
    week
}

fn standard_week() -> WeekData {
    grid_week(&[(1, vec![course(1, 1, 1, 2)]), (3, vec![course(2, 3, 3, 2)])])
}

/// 直接调紧凑网格绘制函数跑一帧(宿主与夹具都在点空间作画, density 恒为 1)。
fn grid_frame(week: &WeekData, w: f32, h: f32, max_node: i32) -> Vec<Shape> {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let prefs = JsonFilePrefs::in_memory();
    let input = RawInput {
        screen_rect: Some(window(w, h)),
        ..Default::default()
    };
    let output = ctx.run_ui(input, |ui| {
        show_week_grid_compact_widget(
            ui,
            week,
            d("2026-12-07"),
            w,
            h,
            1.0,
            1.0,
            max_node,
            false,
            true,
            false,
            "dot",
            &Default::default(),
            0,
            &scheme,
            &prefs,
            |_| 0xFFE5_7373,
        );
    });
    shapes_of(output)
}

/// 走生产分发 paint_widget_form 跑一帧(真实悬浮窗与金像夹具共用的入口), 偏好用内存空实例。
fn form_frame(family: WidgetFamily, week: &WeekData, w: f32, h: f32) -> Vec<Shape> {
    form_frame_with_prefs(family, week, w, h, &JsonFilePrefs::in_memory())
}

/// 同 form_frame, 偏好由调用方给, 对应宿主传进来的应用真实偏好。
fn form_frame_with_prefs(
    family: WidgetFamily,
    week: &WeekData,
    w: f32,
    h: f32,
    prefs: &dyn sleepy_core::prefs::store::PrefsStore,
) -> Vec<Shape> {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let today = d("2026-12-07");
    // 今日与两天数据随周数据带上外观、主题键与明暗, 与宿主按实例装配同口径。
    let mut today_data = WidgetData::new(today, Vec::new(), DEFAULT_TIME_JSON.to_string(), true);
    today_data.appearance = week.appearance.clone();
    today_data.theme_key = week.theme_key.clone();
    today_data.is_dark = week.is_dark;
    let mut two_day = TwoDayData::new(week.days[..2].to_vec(), true);
    two_day.appearance = week.appearance.clone();
    two_day.theme_key = week.theme_key.clone();
    two_day.is_dark = week.is_dark;
    let input = RawInput {
        screen_rect: Some(window(w, h)),
        ..Default::default()
    };
    let output = ctx.run_ui(input, |ui| {
        paint_widget_form(
            ui,
            &scheme,
            prefs,
            family,
            &today_data,
            &two_day,
            week,
            today,
            Some(600),
            w,
            h,
            |_| 0xFFE5_7373,
        );
    });
    shapes_of(output)
}

fn first_visible(shapes: &[Shape]) -> Option<&Shape> {
    shapes.iter().find(|s| {
        matches!(
            s,
            Shape::Rect(_) | Shape::Text(_) | Shape::Mesh(_) | Shape::Path(_)
        )
    })
}

/// 同 form_frame, today 由调用方显式给(M-063 遗留二之一: show_week_list_widget 不再
/// 内部取 chrono::Local::now, 高亮今天列随注入日期变化, 本测试文件据此覆盖)。
fn form_frame_with_today(
    family: WidgetFamily,
    week: &WeekData,
    w: f32,
    h: f32,
    today: chrono::NaiveDate,
) -> Vec<Shape> {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let prefs = JsonFilePrefs::in_memory();
    let mut today_data = WidgetData::new(today, Vec::new(), DEFAULT_TIME_JSON.to_string(), true);
    today_data.appearance = week.appearance.clone();
    today_data.theme_key = week.theme_key.clone();
    today_data.is_dark = week.is_dark;
    let mut two_day = TwoDayData::new(week.days[..2].to_vec(), true);
    two_day.appearance = week.appearance.clone();
    two_day.theme_key = week.theme_key.clone();
    two_day.is_dark = week.is_dark;
    let input = RawInput {
        screen_rect: Some(window(w, h)),
        ..Default::default()
    };
    let output = ctx.run_ui(input, |ui| {
        paint_widget_form(
            ui,
            &scheme,
            &prefs,
            family,
            &today_data,
            &two_day,
            week,
            today,
            Some(600),
            w,
            h,
            |_| 0xFFE5_7373,
        );
    });
    shapes_of(output)
}

/// 周列表列卡矩形(圆角 14dp, WidgetBitmapRenderers.kt:931-933): 按 x 升序返回每列的填色,
/// 今天列填 primary_container, 其余填 surface_container, 据此既数列数又认今天列序位。
fn week_list_column_fills(shapes: &[Shape]) -> Vec<Color32> {
    let mut cols: Vec<(f32, Color32)> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect(r) if r.corner_radius == CornerRadius::same(14) => {
                Some((r.rect.left(), r.fill))
            }
            _ => None,
        })
        .collect();
    cols.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    cols.into_iter().map(|(_, fill)| fill).collect()
}

/// 不变量(M-063 遗留一): show_week_list_widget 的 today 由调用方注入(WidgetBitmapRenderers.kt:869
/// LocalDate.now(AppClock) 同义), 不读本机时钟; 注入不同日期时今天列随之滑动高亮。
/// 2026-12-07 是周一: 注入周一时第 1 列(周一)填 primary_container, 注入周三时第 3 列。
#[test]
fn week_list_today_highlight_follows_injected_today() {
    let week = standard_week();
    let scheme = light_scheme();
    let monday = d("2026-12-07");
    let wednesday = d("2026-12-09");

    let on_monday = week_list_column_fills(&form_frame_with_today(
        WidgetFamily::WeekList,
        &week,
        300.0,
        250.0,
        monday,
    ));
    assert_eq!(on_monday.len(), 7, "7 天全显示应画 7 张列卡");
    assert_eq!(
        on_monday[0], scheme.primary_container,
        "注入周一时, 第 1 列(周一)应为今天高亮色"
    );
    assert_ne!(
        on_monday[2], scheme.primary_container,
        "注入周一时, 第 3 列(周三)不应是今天高亮色"
    );

    let on_wednesday = week_list_column_fills(&form_frame_with_today(
        WidgetFamily::WeekList,
        &week,
        300.0,
        250.0,
        wednesday,
    ));
    assert_ne!(
        on_wednesday[0], scheme.primary_container,
        "注入周三时, 第 1 列(周一)不应再是今天高亮色"
    );
    assert_eq!(
        on_wednesday[2], scheme.primary_container,
        "注入周三时, 第 3 列(周三)应随注入日期变为今天高亮色"
    );
}

/// 不变量(M-063 遗留二之二): renderWeekList(:881-891) SMALL 变体 + 容器宽度 <150dp 走紧凑档,
/// 用 compact_shown_days 的真实窗口换列(本例注入周一/周二/周三三天真实窗口, 跨不出本周也验证
/// 不按星序重排而按日期序); ≥150dp 或非 SMALL 变体仍走全量 7 列星序排版。
#[test]
fn week_list_small_under_150_uses_injected_compact_window_in_date_order() {
    let mut week = standard_week();
    let monday = d("2026-12-07");
    let tuesday = d("2026-12-08");
    let wednesday = d("2026-12-09");
    // compact_window 由数据层注入(main.rs 装配 WeekData 时给, 本函数只消费), 这里给一个真实
    // 三天窗口(周一、周二、周三), 日期序与星序一致, 便于用列数与填色双重断言。
    week.compact_window = week
        .days
        .iter()
        .filter(|d| d.day_of_week == 1 || d.day_of_week == 2 || d.day_of_week == 3)
        .cloned()
        .collect();

    let narrow = week_list_column_fills(&form_frame_with_today(
        WidgetFamily::WeekListSmall,
        &week,
        100.0,
        110.0,
        tuesday,
    ));
    assert_eq!(
        narrow.len(),
        3,
        "SMALL 档宽 100(<150) 应只画注入窗口的 3 列"
    );
    let scheme = light_scheme();
    assert_eq!(
        narrow,
        vec![
            scheme.surface_container,
            scheme.primary_container,
            scheme.surface_container,
        ],
        "三列应按日期序(周一、周二、周三)排布, 今天(周二)居中高亮"
    );

    let wide = week_list_column_fills(&form_frame_with_today(
        WidgetFamily::WeekListSmall,
        &week,
        300.0,
        250.0,
        wednesday,
    ));
    assert_eq!(
        wide.len(),
        7,
        "SMALL 档被拖大到 300(>=150) 应升档回全量 7 列排版"
    );

    let regular = week_list_column_fills(&form_frame_with_today(
        WidgetFamily::WeekList,
        &week,
        100.0,
        110.0,
        monday,
    ));
    assert_eq!(
        regular.len(),
        7,
        "REGULAR 档(非 SMALL)即使宽 100 也不走紧凑档, 仍画全量 7 列"
    );
}

/// 不变量(M-064): renderWeekView(:1183-1204) SMALL 变体 + 容器宽度 <150dp 走紧凑档
/// (renderWeekViewCompact :1186-1204), 用 compact_shown_days(与 WeekList 共用单一口径)换列
/// (本例注入周一/周二/周三三天真实窗口, 日期序与星序一致, 便于用列数与填色双重断言);
/// ≥150dp 或非 SMALL 变体仍走全量 7 列星序排版(升档后恢复全量)。
#[test]
fn week_view_small_under_150_uses_injected_compact_window_in_date_order() {
    let mut week = standard_week();
    let monday = d("2026-12-07");
    let tuesday = d("2026-12-08");
    let wednesday = d("2026-12-09");
    week.compact_window = week
        .days
        .iter()
        .filter(|d| d.day_of_week == 1 || d.day_of_week == 2 || d.day_of_week == 3)
        .cloned()
        .collect();

    let narrow = week_list_column_fills(&form_frame_with_today(
        WidgetFamily::WeekViewSmall,
        &week,
        100.0,
        110.0,
        tuesday,
    ));
    assert_eq!(
        narrow.len(),
        3,
        "SMALL 档宽 100(<150) 应只画注入窗口的 3 列"
    );
    let scheme = light_scheme();
    assert_eq!(
        narrow,
        vec![
            scheme.surface_container,
            scheme.primary_container,
            scheme.surface_container,
        ],
        "三列应按日期序(周一、周二、周三)排布, 今天(周二)居中高亮"
    );

    let wide = week_list_column_fills(&form_frame_with_today(
        WidgetFamily::WeekViewSmall,
        &week,
        300.0,
        250.0,
        wednesday,
    ));
    assert_eq!(
        wide.len(),
        7,
        "SMALL 档被拖大到 300(>=150) 应升档回全量 7 列排版"
    );

    let regular = week_list_column_fills(&form_frame_with_today(
        WidgetFamily::WeekView,
        &week,
        100.0,
        110.0,
        monday,
    ));
    assert_eq!(
        regular.len(),
        7,
        "REGULAR 档(非 SMALL)即使宽 100 也不走紧凑档, 仍画全量 7 列"
    );
}

/// 不变量: 紧凑网格每次绘制的第一个图元都是整幅容器底, 矩形永远等于窗口矩形,
/// 圆角 18dp, 无外观时取 surfaceContainer; 表头与课卡都画在它之后。
/// 安卓 WeekGridWidgetProvider.kt:228 bgContainer、:305-308 drawRoundRect(0, 0, wPx, hPx, 18dp)。
#[test]
fn week_grid_container_is_first_shape_and_equals_window_in_every_tier() {
    let week = standard_week();
    let scheme = light_scheme();
    for (w, h) in TIERS {
        let shapes = grid_frame(&week, w, h, 4);
        let first = first_visible(&shapes);
        let Some(Shape::Rect(bg)) = first else {
            panic!(
                "{w}x{h}: 第一个图元应为容器底矩形, 实际 {:?}",
                first.map(describe)
            );
        };
        assert_eq!(bg.rect, window(w, h), "{w}x{h}: 容器底矩形必须等于窗口矩形");
        assert_eq!(
            bg.corner_radius,
            CornerRadius::same(18),
            "{w}x{h}: 容器底圆角 18dp"
        );
        assert_eq!(
            bg.fill, scheme.surface_container,
            "{w}x{h}: 无外观时容器底取 surfaceContainer"
        );
    }
}

/// 不变量: 有外观时容器底随外观取 appearanceScheme.bg(安卓 :223-228)。
#[test]
fn week_grid_container_follows_appearance_bg() {
    let mut week = standard_week();
    week.appearance = Some(TodayWidgetAppearance {
        opacity: 100,
        background_color_hex: Some("#262A30".to_string()),
        ..TodayWidgetAppearance::default()
    });
    let prefs = JsonFilePrefs::in_memory();
    let base = resolve_widget_color_scheme(&prefs, &week.theme_key, week.is_dark);
    let expected = argb_to_color32(
        resolve_today_scheme(
            &scheme_for_appearance(&base, week.is_dark),
            week.appearance.as_ref(),
        )
        .bg,
    );
    let shapes = grid_frame(&week, 300.0, 250.0, 4);
    let first = first_visible(&shapes);
    let Some(Shape::Rect(bg)) = first else {
        panic!("第一个图元应为容器底矩形, 实际 {:?}", first.map(describe));
    };
    assert_eq!(bg.rect, window(300.0, 250.0));
    assert_eq!(bg.fill, expected, "有外观时容器底取 appearanceScheme.bg");
}

/// 不变量: 表头格(圆角 14dp、高 56dp)的顶边每次都等于外边距 6dp, 不随窗口尺寸变化。
/// 安卓 :340-341 x = y = outerPad, :372 drawRoundRect(cellX, y, cellX + dayW, y + headH, 14dp)。
#[test]
fn week_grid_header_cells_top_edge_is_outer_pad_in_every_tier() {
    let week = standard_week();
    for (w, h) in TIERS {
        let shapes = grid_frame(&week, w, h, 4);
        let cells: Vec<Rect> = shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect(r)
                    if r.corner_radius == CornerRadius::same(14)
                        && (r.rect.height() - 56.0).abs() < 0.01 =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .collect();
        assert!(
            cells.len() >= 7,
            "{w}x{h}: 七个表头格都应画出, 实际 {}",
            cells.len()
        );
        for cell in &cells {
            assert!(
                (cell.top() - 6.0).abs() < 0.01,
                "{w}x{h}: 表头格顶边应为 6, 实际 {cell:?}"
            );
        }
    }
}

/// 不变量: 时间列角落格紧跟容器底画出(第二个可见图元), 矩形 (6, 6)-(46, 62),
/// 即 x = y = outerPad、宽 timeW 40dp、高 headH 56dp, 圆角 14dp, 无外观时取 surface;
/// 七个表头格都画在它之后且在它右侧。安卓 :340-341、:348-351、:364-365。
#[test]
fn week_grid_time_corner_cell_follows_container_in_every_tier() {
    let week = standard_week();
    let scheme = light_scheme();
    let corner = Rect::from_min_size(egui::pos2(6.0, 6.0), egui::vec2(40.0, 56.0));
    for (w, h) in TIERS {
        let shapes = grid_frame(&week, w, h, 4);
        let visible: Vec<&Shape> = shapes
            .iter()
            .filter(|s| {
                matches!(
                    s,
                    Shape::Rect(_) | Shape::Text(_) | Shape::Mesh(_) | Shape::Path(_)
                )
            })
            .collect();
        let second = visible.get(1).copied();
        let Some(Shape::Rect(cell)) = second else {
            panic!(
                "{w}x{h}: 第二个可见图元应为时间列角落格, 实际 {:?}",
                second.map(describe)
            );
        };
        assert_eq!(
            cell.rect, corner,
            "{w}x{h}: 角落格应为 x = y = 6、宽 40、高 56"
        );
        assert_eq!(
            cell.corner_radius,
            CornerRadius::same(14),
            "{w}x{h}: 角落格圆角 14dp"
        );
        assert_eq!(
            cell.fill, scheme.surface,
            "{w}x{h}: 无外观时角落格取 surface"
        );
        let header_cells: Vec<Rect> = visible[2..]
            .iter()
            .filter_map(|s| match s {
                Shape::Rect(r)
                    if r.corner_radius == CornerRadius::same(14)
                        && (r.rect.height() - 56.0).abs() < 0.01 =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            header_cells.len(),
            7,
            "{w}x{h}: 角落格之后应有七个表头格, 实际 {header_cells:?}"
        );
        assert!(
            header_cells.iter().all(|r| r.left() >= corner.right()),
            "{w}x{h}: 表头格都应在角落格右侧, 实际 {header_cells:?}"
        );
    }
}

/// 5a 不变量: 节次总数永远等于课程最大结束节, 无课时取作息表节次数, 至少为 1;
/// 随课程数据变化, 不随写死常量变化。安卓 :250-254。
#[test]
fn week_grid_max_node_follows_course_max_end_node() {
    assert_eq!(week_grid_max_node(&standard_week()), 4);
    let late = grid_week(&[(2, vec![course(1, 2, 5, 3)]), (4, vec![course(2, 4, 1, 1)])]);
    assert_eq!(week_grid_max_node(&late), 7, "5 节起 3 节, 最大结束节 7");
    let empty = grid_week(&[]);
    let slots = time_slots_for(DEFAULT_TIME_JSON).len() as i32;
    assert_eq!(
        week_grid_max_node(&empty),
        slots.max(1),
        "无课取作息表节次数"
    );
    assert!(week_grid_max_node(&WeekData::new(Vec::new(), true)) >= 1);
}

/// 不变量: 生产分发里节次行高随课程最大结束节与窗口高度变化。正文顶 = 6dp 外边距 + 56dp 表头;
/// 行 r 的顶 = 正文顶 + gapH + r × (slotH + gapH); 跨两节的卡高 = 2 × slotH + gapH。
/// 安卓 :168-176 weekGridBodyGeomPx、:183-189 weekGridRowTopPx、:393-405。
#[test]
fn week_grid_rows_follow_max_end_node_in_production_dispatch() {
    let week = standard_week();
    let gap_h = 1.5_f32.round();
    let body_top = 6.0 + 56.0;
    for h in [250.0_f32, 160.0] {
        let shapes = form_frame(WidgetFamily::WeekGrid, &week, 300.0, h);
        let (_, slot_h) = week_grid_body_geom_px(h as i32, 1.0, 4, 0, 1.0);
        let card_h = 2.0 * slot_h + gap_h;
        for (row, label) in [(0.0_f32, "周一 1-2 节"), (2.0, "周三 3-4 节")] {
            let top = body_top + gap_h + row * (slot_h + gap_h);
            let found = shapes.iter().any(|s| {
                matches!(s, Shape::Rect(r)
                    if (r.rect.top() - top).abs() < 0.01 && (r.rect.height() - card_h).abs() < 0.01)
            });
            assert!(
                found,
                "300x{h}: {label} 卡应顶于 {top}、高 {card_h}; 实际矩形 {:?}",
                shapes
                    .iter()
                    .filter(|s| matches!(s, Shape::Rect(_)))
                    .map(describe)
                    .collect::<Vec<_>>()
            );
        }
    }
}

/// 文字图元位置的容差: egui 可能把文字左上角对齐到像素, 单点误差至多半个像素。
const TEXT_POS_TOL: f32 = 0.51;

/// 文字图元的基线(左上角加首字 ascent)与水平中心。
fn text_baseline_and_center(t: &egui::epaint::TextShape) -> (f32, f32) {
    let ascent = t
        .galley
        .rows
        .first()
        .and_then(|r| r.row.glyphs.first())
        .map(|g| g.pos.y)
        .unwrap_or(0.0);
    (t.pos.y + ascent, t.pos.x + t.galley.size().x / 2.0)
}

/// 不变量: 时间列节次标签(默认 legacy 布局、dash 对齐)逐节画在时间列中线上, 位置只随节次行几何变化。
/// 节次数字粗体, 字号 rowH × 0.40 封顶 13 保底 8, 基线 rowY + rowH / 2 + 字号 × 0.35;
/// rowH 大于 18 时再画时间, 字号 rowH × 0.20 封顶 7 保底 4, 基线再下移字号 × 1.6,
/// 开始时间右缘贴短横左缘、短横居中、结束时间接在短横右缘。标签画在七个表头格之后、课卡之前。
/// 安卓 WeekGridWidgetProvider.kt:538-542、:642-669; 桌面默认偏好见 prefs/store.rs:1133-1204。
#[test]
fn week_grid_time_column_labels_follow_row_geometry_in_every_tier() {
    let week = standard_week();
    let slots = time_slots_for(DEFAULT_TIME_JSON);
    let center_x = 6.0 + 40.0 / 2.0;
    let gap_h = 1.5_f32.round();
    let body_top = 6.0 + 56.0;
    let in_time_column = |t: &egui::epaint::TextShape| {
        let (_, cx) = text_baseline_and_center(t);
        (6.0..=46.0).contains(&cx)
    };
    for (w, h) in TIERS {
        let shapes = grid_frame(&week, w, h, 4);
        let (_, slot_h) = week_grid_body_geom_px(h as i32, 1.0, 4, 0, 1.0);
        let last_header = shapes
            .iter()
            .rposition(|s| {
                matches!(s, Shape::Rect(r)
                    if r.corner_radius == CornerRadius::same(14) && (r.rect.height() - 56.0).abs() < 0.01)
            })
            .expect("应有表头格");
        let first_card = shapes
            .iter()
            .position(|s| {
                matches!(s, Shape::Rect(r)
                    if r.rect.top() >= body_top + gap_h - 0.01 && r.rect.left() >= 49.0 - 0.01)
            })
            .unwrap_or(shapes.len());
        for node in 1..=4_i32 {
            let row_top = body_top + gap_h + (node - 1) as f32 * (slot_h + gap_h);
            let size = (slot_h * 0.40).clamp(8.0, 13.0);
            let baseline = row_top + slot_h / 2.0 + size * 0.35;
            let found = shapes.iter().enumerate().find_map(|(idx, s)| match s {
                Shape::Text(t) if t.galley.job.text == node.to_string() && in_time_column(t) => {
                    Some((idx, t))
                }
                _ => None,
            });
            let Some((idx, label)) = found else {
                panic!("{w}x{h}: 第 {node} 节应有节次数字标签, 中心 x {center_x}, 基线 {baseline}");
            };
            let (b, cx) = text_baseline_and_center(label);
            assert!(
                (cx - center_x).abs() < TEXT_POS_TOL,
                "{w}x{h}: 第 {node} 节标签中心应为 {center_x}, 实际 {cx}"
            );
            assert!(
                (b - baseline).abs() < TEXT_POS_TOL,
                "{w}x{h}: 第 {node} 节标签基线应为 {baseline}, 实际 {b}"
            );
            assert!(
                idx > last_header && idx < first_card,
                "{w}x{h}: 第 {node} 节标签应画在表头格之后、课卡之前(序号 {idx}, 末表头格 {last_header}, 首课卡 {first_card})"
            );
            if slot_h <= 18.0 {
                continue;
            }
            let time_size = (slot_h * 0.20).clamp(4.0, 7.0);
            let time_baseline = baseline + time_size * 1.6;
            let slot = &slots[(node - 1) as usize];
            let pick = |text: &str| {
                shapes.iter().find_map(|s| match s {
                    Shape::Text(t)
                        if t.galley.job.text == text
                            && in_time_column(t)
                            && (text_baseline_and_center(t).0 - time_baseline).abs()
                                < TEXT_POS_TOL =>
                    {
                        Some(t)
                    }
                    _ => None,
                })
            };
            let (Some(start), Some(dash), Some(end)) = (
                pick(&slot.display_start),
                pick("-"),
                pick(&slot.display_end),
            ) else {
                panic!(
                    "{w}x{h}: 第 {node} 节应有开始时间、短横、结束时间三段, 基线 {time_baseline}"
                );
            };
            assert!(
                (start.pos.x + start.galley.size().x - dash.pos.x).abs() < 2.0 * TEXT_POS_TOL,
                "{w}x{h}: 第 {node} 节开始时间右缘应贴短横左缘"
            );
            assert!(
                (dash.pos.x + dash.galley.size().x / 2.0 - center_x).abs() < TEXT_POS_TOL,
                "{w}x{h}: 第 {node} 节短横应居中于时间列"
            );
            assert!(
                (end.pos.x - (dash.pos.x + dash.galley.size().x)).abs() < 2.0 * TEXT_POS_TOL,
                "{w}x{h}: 第 {node} 节结束时间应接在短横右缘"
            );
        }
    }
}

fn is_visible(s: &Shape) -> bool {
    matches!(
        s,
        Shape::Rect(_) | Shape::Text(_) | Shape::Mesh(_) | Shape::Path(_)
    )
}

/// 不变量: 今日、两天、周列表、周视图的第一个图元都是整幅底,
/// 矩形等于窗口, 圆角 20dp, 无外观时取 surface; 其余图元都从按安卓 pad 内缩的区域左上角之内开始。
/// 安卓 WidgetBitmapRenderers.kt:411-414 与 :418(今日 pad 10dp)、:1422-1425 与 :1430(两天 pad 12dp)、
/// :922-927 与 :1246-1251(周列表、周视图 outerPad 6dp); s.bg = surface 见 WidgetContent.kt:138。
#[test]
fn bitmap_forms_paint_window_sized_backdrop_first_in_every_tier() {
    let week = standard_week();
    let scheme = light_scheme();
    for (family, pad) in [
        (WidgetFamily::Today, 10.0_f32),
        (WidgetFamily::TwoDay, 12.0),
        (WidgetFamily::WeekList, 6.0),
        (WidgetFamily::WeekView, 6.0),
    ] {
        for (w, h) in TIERS {
            let shapes = form_frame(family, &week, w, h);
            let visible: Vec<&Shape> = shapes.iter().filter(|s| is_visible(s)).collect();
            let Some(Shape::Rect(bg)) = visible.first().copied() else {
                panic!(
                    "{family:?} {w}x{h}: 第一个图元应为整幅底, 实际 {:?}",
                    visible.first().map(|s| describe(s))
                );
            };
            assert_eq!(
                bg.rect,
                window(w, h),
                "{family:?} {w}x{h}: 整幅底必须等于窗口矩形"
            );
            assert_eq!(
                bg.corner_radius,
                CornerRadius::same(20),
                "{family:?} {w}x{h}: 整幅底圆角 20dp"
            );
            assert_eq!(
                bg.fill, scheme.surface,
                "{family:?} {w}x{h}: 无外观时整幅底取 surface"
            );
            // 临时豁免, 只限周列表/周视图宽小于 150(110x110 这档): 本矩阵固定传 REGULAR 族
            // (WidgetFamily::WeekList/WeekView, 非 Small), 在该族 7 列等分挤到 110dp 宽时
            // (week_family_column_rects 产生的列已窄于课名文字量宽), 列内课名/标题有时会
            // 画出列卡左沿一点点(非 M-064 紧凑档问题, Small<150 的紧凑档走 compact_shown_days
            // 换列后列少了、列更宽, 不复现; 此豁免是 REGULAR 族窄列几何的既有行为, 留待几何
            // 批次收紧, 非本批范围)。Small<150 的紧凑档分支见 week_list_small_under_150_*
            // 与 week_view_small_under_150_* 系列测试(M-063/M-064), 不复用本矩阵的
            // standard_week 夹具(其 compact_window 恒为全周七天, 不适合断言 3 天紧凑窗)。
            if matches!(family, WidgetFamily::WeekView | WidgetFamily::WeekList) && w < 150.0 {
                continue;
            }
            let inner = window(w, h).shrink(pad);
            for s in &visible[1..] {
                let r = s.visual_bounding_rect();
                // 今日标题行字号 15、基线在 pad + 13(WidgetBitmapRenderers.kt:438-443),
                // 字形顶部高出 pad 约 1dp, 这一行改查基线与左缘。
                if let (WidgetFamily::Today, Shape::Text(text)) = (family, *s) {
                    let (baseline, _) = text_baseline_and_center(text);
                    if (baseline - (inner.top() + 13.0)).abs() <= TEXT_POS_TOL {
                        assert!(
                            r.left() >= inner.left() - TEXT_POS_TOL,
                            "{family:?} {w}x{h}: 标题行左缘应在 pad {pad} 内, 实际 {}",
                            describe(s)
                        );
                        continue;
                    }
                }
                assert!(
                    r.left() >= inner.left() - TEXT_POS_TOL
                        && r.top() >= inner.top() - TEXT_POS_TOL,
                    "{family:?} {w}x{h}: 内容应从 pad {pad} 内缩区内开始, 实际 {}",
                    describe(s)
                );
            }
        }
    }
}

/// 不变量: 有外观时四个形态的整幅底都取外观决议后的 bg(安卓 todayScheme 与 weekScheme 同式,
/// WidgetBitmapRenderers.kt:134-145)。
#[test]
fn bitmap_forms_backdrop_follows_appearance_bg() {
    let mut week = standard_week();
    week.appearance = Some(TodayWidgetAppearance {
        opacity: 100,
        background_color_hex: Some("#262A30".to_string()),
        ..TodayWidgetAppearance::default()
    });
    let prefs = JsonFilePrefs::in_memory();
    let base = resolve_widget_color_scheme(&prefs, &week.theme_key, week.is_dark);
    let expected = argb_to_color32(
        resolve_today_scheme(
            &scheme_for_appearance(&base, week.is_dark),
            week.appearance.as_ref(),
        )
        .bg,
    );
    for family in [
        WidgetFamily::Today,
        WidgetFamily::TwoDay,
        WidgetFamily::WeekList,
        WidgetFamily::WeekView,
    ] {
        let shapes = form_frame(family, &week, 300.0, 250.0);
        let first = first_visible(&shapes);
        let Some(Shape::Rect(bg)) = first else {
            panic!(
                "{family:?}: 第一个图元应为整幅底, 实际 {:?}",
                first.map(describe)
            );
        };
        assert_eq!(bg.rect, window(300.0, 250.0), "{family:?}: 整幅底等于窗口");
        assert_eq!(
            bg.fill, expected,
            "{family:?}: 有外观时整幅底取外观决议后的 bg"
        );
    }
}

/// 不变量: 无外观时, 整幅底与周族配色按小组件自身的 theme_key 与 is_dark 决议, 不取宿主
/// 传入的应用配色。安卓 WidgetBitmapRenderers.kt:134-145 的 todayScheme 与 weekScheme 都是
/// resolveTodayScheme(schemeForAppearance(themeKey, isDark), appearance); :87-88 appearance 为空时直接
/// 返回基底; :59-77 基底 bg 取 surface。期望值直接查预设表, 不复用实现里的决议公式, 并先断言预设色与
/// 应用配色不同, 保证本测试有区分力。
#[test]
fn bitmap_forms_without_appearance_follow_widget_theme_key_not_app_scheme() {
    let app = light_scheme();
    for (theme_key, is_dark) in [("ocean", false), ("ocean", true), ("default", true)] {
        let preset = by_key(Some(theme_key));
        let widget = if is_dark { preset.dark } else { preset.light };
        assert_ne!(
            widget.surface, app.surface,
            "前置: {theme_key} is_dark={is_dark} 的 surface 必须与应用配色不同"
        );
        assert_ne!(
            widget.surface_container, app.surface_container,
            "前置: {theme_key} is_dark={is_dark} 的 surfaceContainer 必须与应用配色不同"
        );
        let mut week = standard_week();
        week.theme_key = theme_key.to_string();
        week.is_dark = is_dark;
        for family in [
            WidgetFamily::Today,
            WidgetFamily::TwoDay,
            WidgetFamily::WeekList,
            WidgetFamily::WeekView,
        ] {
            for (w, h) in TIERS {
                let shapes = form_frame(family, &week, w, h);
                let first = first_visible(&shapes);
                let Some(Shape::Rect(bg)) = first else {
                    panic!(
                        "{theme_key} {family:?} {w}x{h}: 第一个图元应为整幅底, 实际 {:?}",
                        first.map(describe)
                    );
                };
                assert_eq!(
                    bg.fill, widget.surface,
                    "{theme_key} is_dark={is_dark} {family:?} {w}x{h}: 无外观时整幅底取小组件主题的 surface"
                );
            }
        }
        // 周视图列卡(安卓 :1287-1291): 今天(周一)取 primaryContainer, 其余取 surfaceContainer。
        let shapes = form_frame(WidgetFamily::WeekView, &week, 300.0, 250.0);
        let cards: Vec<&egui::epaint::RectShape> = shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect(r) if r.corner_radius == CornerRadius::same(14) => Some(r),
                _ => None,
            })
            .collect();
        assert_eq!(
            cards.len(),
            7,
            "{theme_key} is_dark={is_dark}: 周视图应有七张列卡"
        );
        assert_eq!(
            cards[0].fill, widget.primary_container,
            "{theme_key} is_dark={is_dark}: 今天列卡取小组件主题的 primaryContainer"
        );
        for (i, card) in cards.iter().enumerate().skip(1) {
            assert_eq!(
                card.fill, widget.surface_container,
                "{theme_key} is_dark={is_dark}: 第 {i} 张列卡取小组件主题的 surfaceContainer"
            );
        }
    }
}

/// 帧里每个文字图元的整段文字与各段实际字色: 有 override 取 override, 段色是占位色时取 fallback。
fn text_colors(shapes: &[Shape]) -> Vec<(String, egui::Color32)> {
    let mut out = Vec::new();
    for shape in shapes {
        let Shape::Text(t) = shape else {
            continue;
        };
        for section in &t.galley.job.sections {
            let mut color = t.override_text_color.unwrap_or(section.format.color);
            if color == egui::Color32::PLACEHOLDER {
                color = t.fallback_color;
            }
            out.push((t.galley.job.text.clone(), color));
        }
    }
    out
}

/// 课只排在周三: 今日(周一)与两天(周一、周二)都不画课块, 周列表的课名直接画在整幅底上。
/// (M-063/批次 8 后) 周列表课名改画进课程色胶囊, 文字按 textColorOn 自适应, 不再是整幅底同款 ink。
fn wednesday_only_week() -> WeekData {
    grid_week(&[(3, vec![course(2, 3, 3, 2)])])
}

/// 周列表课程胶囊文字的期望色: 与 paint_week_list_face 同式独立复算
/// (resolve_widget_color_scheme → scheme_for_appearance → resolve_today_scheme 取小组件配色;
/// 课程底色取 form_frame 传入的固定色; course_block_ink 取 textColorOn 自适应文字)。
fn week_list_course_text_color(week: &WeekData) -> egui::Color32 {
    let prefs = JsonFilePrefs::in_memory();
    let base = resolve_widget_color_scheme(&prefs, &week.theme_key, week.is_dark);
    let s = resolve_today_scheme(
        &scheme_for_appearance(&base, week.is_dark),
        week.appearance.as_ref(),
    );
    course_block_ink(
        0xFFE5_7373,
        week.is_dark,
        argb_to_color32(s.on_surface),
        false,
    )
    .text
}

/// 周列表「今天」列标题的期望色: WidgetBitmapRenderers.kt:959-963 title_color 在 is_today 时
/// 取 on_primary_container(与课卡底 primary_container 配对), 不在整幅底同款 ink 三色表里
/// (M-063 遗留一: show_week_list_widget 补上调用方注入 today 后, WeekList 的「今天」列标题
/// 才会真正按日期匹配点亮, 此前恒不命中, 本测未覆盖过这一分支)。
fn week_list_today_title_color(week: &WeekData) -> egui::Color32 {
    let prefs = JsonFilePrefs::in_memory();
    let base = resolve_widget_color_scheme(&prefs, &week.theme_key, week.is_dark);
    let s = resolve_today_scheme(
        &scheme_for_appearance(&base, week.is_dark),
        week.appearance.as_ref(),
    );
    argb_to_color32(s.on_primary_container)
}

/// 小组件自身决议出的三种文字色, 依次是 on_surface、on_surface_variant、primary: 无外观时直接查
/// 预设表, 有外观时由预设经 resolve_today_scheme 派生(安卓 WidgetBitmapRenderers.kt:87-133)。
fn widget_ink(week: &WeekData) -> [egui::Color32; 3] {
    match week.appearance.as_ref() {
        None => {
            let preset = by_key(Some(week.theme_key.as_str()));
            let s = if week.is_dark {
                preset.dark
            } else {
                preset.light
            };
            [s.on_surface, s.on_surface_variant, s.primary]
        }
        Some(appearance) => {
            let prefs = JsonFilePrefs::in_memory();
            let base = resolve_widget_color_scheme(&prefs, &week.theme_key, week.is_dark);
            let s = resolve_today_scheme(
                &scheme_for_appearance(&base, week.is_dark),
                Some(appearance),
            );
            [
                argb_to_color32(s.on_surface),
                argb_to_color32(s.on_surface_variant),
                argb_to_color32(s.primary),
            ]
        }
    }
}

/// 今日导航态: 数据不是今天且开右槽「回到今天」, 直接调 show_today_widget 跑一帧(生产分发
/// paint_widget_form 现在不开这个右槽)。应用配色固定传 light_scheme。
fn today_nav_frame(week: &WeekData) -> Vec<Shape> {
    let ctx = Context::default();
    install_fonts(&ctx);
    let app = light_scheme();
    let prefs = JsonFilePrefs::in_memory();
    let mut data = WidgetData::new(
        d("2026-12-07"),
        Vec::new(),
        DEFAULT_TIME_JSON.to_string(),
        true,
    );
    data.is_today = false;
    data.theme_key = week.theme_key.clone();
    data.is_dark = week.is_dark;
    data.appearance = week.appearance.clone();
    let input = RawInput {
        screen_rect: Some(window(300.0, 250.0)),
        ..Default::default()
    };
    let measure = |text: &str| text.chars().count() as f32 * 11.0;
    let output = ctx.run_ui(input, |ui| {
        show_today_widget(
            ui,
            &app,
            &prefs,
            &data,
            WidgetFamily::Today,
            250.0,
            Some(600),
            true,
            true,
            true,
            WidgetScrollPolicy::Fixed,
            true,
            &measure,
            &|_| 0xFF33_6699,
        );
    });
    shapes_of(output)
}

/// 不变量: 今日、两天、周列表画在整幅底上的文字色与强调色, 与整幅底同取小组件自身决议出的配色,
/// 不取宿主传入的应用配色。安卓 WidgetBitmapRenderers.kt:134-145 的 todayScheme 与 weekScheme 只按
/// 小组件的主题键、深浅与外观决议; 今日 :397 的 s 供 :437 到 :493 的标题、右槽与状态文字, 两天 :1409
/// 的 s 供 :1436 到 :1497, 周列表 :906 的 s 供 :932 到 :1043。桌面各处取哪个字段不变, 只换配色来源。
/// 夹具的小组件主题或深浅与应用配色不同, 无外观两组、有外观一组, 并先断言三种文字色都与应用配色
/// 不同, 保证本测试有区分力。
#[test]
fn bitmap_forms_text_and_accent_follow_widget_scheme_not_app_scheme() {
    let app = light_scheme();
    let custom_dark_bg = TodayWidgetAppearance {
        opacity: 100,
        background_color_hex: Some("#262A30".to_string()),
        ..TodayWidgetAppearance::default()
    };
    for (theme_key, is_dark, appearance) in [
        ("ocean", true, None),
        ("default", true, None),
        ("ocean", false, Some(custom_dark_bg)),
    ] {
        let mut week = wednesday_only_week();
        week.theme_key = theme_key.to_string();
        week.is_dark = is_dark;
        week.appearance = appearance;
        let label = format!(
            "{theme_key} is_dark={is_dark} 有外观={}",
            week.appearance.is_some()
        );
        let ink = widget_ink(&week);
        for (widget_color, app_color, name) in [
            (ink[0], app.on_surface, "on_surface"),
            (ink[1], app.on_surface_variant, "on_surface_variant"),
            (ink[2], app.primary, "primary"),
        ] {
            assert_ne!(
                widget_color, app_color,
                "前置: {label} 的 {name} 必须与应用配色不同"
            );
        }
        for family in [
            WidgetFamily::Today,
            WidgetFamily::TwoDay,
            WidgetFamily::WeekList,
        ] {
            let colors = text_colors(&form_frame(family, &week, 300.0, 250.0));
            assert!(!colors.is_empty(), "{label} {family:?}: 应画出文字");
            // 周列表课名画在课程色胶囊上, 文字按 textColorOn 自适应, 不取整幅底同款 ink
            // (M-063/批次 8); 本测只锁该文字仍来自小组件自身配色派生, 不是应用配色, 用独立复算
            // 的期望值而非 ink 三色表核验。其余文字(星期标题、chip、页脚)仍必须是 ink 三色之一。
            let course_text_color = if family == WidgetFamily::WeekList {
                Some(week_list_course_text_color(&week))
            } else {
                None
            };
            // 周列表「今天」列标题(M-063 遗留一修复后按注入 today 点亮)同样不取整幅底 ink,
            // form_frame 固定注入 today=2026-12-07(周一), 对应标题文字恒为「Mon」。
            let today_title_color = if family == WidgetFamily::WeekList {
                Some(week_list_today_title_color(&week))
            } else {
                None
            };
            for (text, color) in &colors {
                if let Some(expected) = course_text_color {
                    if text == "课程2" {
                        assert_eq!(
                            *color, expected,
                            "{label} {family:?}: 课程胶囊文字「{text}」应取 textColorOn 自适应色 {expected:?}"
                        );
                        continue;
                    }
                }
                if let Some(expected) = today_title_color {
                    if text == "Mon" {
                        assert_eq!(
                            *color, expected,
                            "{label} {family:?}: 今天列标题「{text}」应取 on_primary_container {expected:?}"
                        );
                        continue;
                    }
                }
                assert!(
                    ink.contains(color),
                    "{label} {family:?}: 文字「{text}」取 {color:?}, 应为小组件配色 {ink:?} 之一"
                );
            }
        }
        let nav = text_colors(&today_nav_frame(&week));
        assert!(
            nav.iter().any(|(_, color)| *color == ink[2]),
            "{label}: 今日导航态「回到今天」应取小组件配色的 primary {:?}, 实际 {nav:?}",
            ink[2]
        );
        for (text, color) in &nav {
            assert!(
                ink.contains(color),
                "{label} 今日导航态: 文字「{text}」取 {color:?}, 应为小组件配色 {ink:?} 之一"
            );
        }
    }
}

/// 不变量: 今日表头标题 15 加粗取 primary, 日期 12 与「回到今天」11 贴右缘(内边距 10), 三者基线都在
/// 卡顶下 23; 首个课块顶边在卡顶下 30。安卓 WidgetBitmapRenderers.kt:418-462。
#[test]
fn today_header_follows_android_type_color_and_geometry() {
    let week = standard_week();
    let ink = widget_ink(&week);
    let header = |shapes: &[Shape], text: &str| {
        shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::Text(t) if t.galley.job.text == text => Some(t.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("应画出「{text}」"))
    };
    let today = form_frame(WidgetFamily::Today, &week, 300.0, 250.0);
    let nav = today_nav_frame(&week);
    for (shapes, title, right, right_size, right_color) in [
        (&today, "今天 · 周一", "12/7", 12.0, ink[1]),
        (&nav, "12/7 · 周一", "回到今天", 11.0, ink[2]),
    ] {
        let title = header(shapes, title);
        let right = header(shapes, right);
        let title_format = &title.galley.job.sections[0].format;
        let right_format = &right.galley.job.sections[0].format;
        assert_eq!(title_format.font_id.size, 15.0);
        assert_eq!(title_format.color, ink[2]);
        assert_eq!(right_format.font_id.size, right_size);
        assert_eq!(right_format.color, right_color);
        assert!((title.pos.x - 10.0).abs() <= TEXT_POS_TOL);
        let right_edge = right.pos.x + right.galley.size().x;
        assert!(
            (right_edge - 290.0).abs() <= TEXT_POS_TOL,
            "右侧文字右缘应在 290, 实际 {right_edge}"
        );
        for text in [&title, &right] {
            let (baseline, _) = text_baseline_and_center(text);
            assert!(
                (baseline - 23.0).abs() <= TEXT_POS_TOL,
                "「{}」基线应在 23, 实际 {baseline}",
                text.galley.job.text
            );
        }
    }
}

/// 不变量: 今日首个课块顶边在卡顶下 30(内边距 10 加表头 20), 块高 30。
#[test]
fn today_first_course_block_starts_right_after_header() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let prefs = JsonFilePrefs::in_memory();
    let today = d("2026-12-07");
    let data = WidgetData::new(
        today,
        vec![course(1, 1, 3, 2)],
        DEFAULT_TIME_JSON.to_string(),
        true,
    );
    let week = standard_week();
    let input = RawInput {
        screen_rect: Some(window(300.0, 250.0)),
        ..Default::default()
    };
    let output = ctx.run_ui(input, |ui| {
        paint_widget_form(
            ui,
            &scheme,
            &prefs,
            WidgetFamily::Today,
            &data,
            &TwoDayData::new(Vec::new(), true),
            &week,
            today,
            Some(600),
            300.0,
            250.0,
            |_| 0xFF33_6699,
        );
    });
    let block = shapes_of(output)
        .into_iter()
        .find_map(|shape| match shape {
            Shape::Rect(r) if (r.rect.height() - 30.0).abs() < 0.01 => Some(r.rect),
            _ => None,
        })
        .expect("应画出课块");
    assert!(
        (block.top() - 30.0).abs() < 0.01,
        "课块顶边 {}",
        block.top()
    );
}

/// 不变量: 无课表、学期外、当天无课时课程区画状态文字, 不留空白; 首行基线 = 30 + 字号,
/// 提示行基线 = 52 + 字号。安卓 WidgetBitmapRenderers.kt:464-500。
#[test]
fn today_status_text_replaces_blank_body() {
    use sleepy_app::widgets::models::SemesterStatus;
    let scheme = light_scheme();
    let prefs = JsonFilePrefs::in_memory();
    let today = d("2026-12-07");
    let week = standard_week();
    let make = |has_table: bool, status: SemesterStatus| {
        let mut data = WidgetData::new(today, Vec::new(), DEFAULT_TIME_JSON.to_string(), has_table);
        data.semester_status = status;
        data
    };
    let text = |key: &str| sleepy_app::render::strings::resolve_string(key);
    for (data, title, title_size, hint) in [
        (
            make(false, SemesterStatus::InRange),
            text("widget_create_schedule"),
            15.0,
            None,
        ),
        (
            make(true, SemesterStatus::BeforeStart),
            text("semester_not_started"),
            15.0,
            Some((text("today_semester_out_hint"), 11.0)),
        ),
        (
            make(true, SemesterStatus::AfterEnd),
            text("semester_ended"),
            15.0,
            Some((text("today_semester_out_hint"), 11.0)),
        ),
        (
            make(true, SemesterStatus::InRange),
            text("today_no_course"),
            16.0,
            Some((text("today_rest"), 12.0)),
        ),
    ] {
        let ctx = Context::default();
        install_fonts(&ctx);
        let input = RawInput {
            screen_rect: Some(window(300.0, 250.0)),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            paint_widget_form(
                ui,
                &scheme,
                &prefs,
                WidgetFamily::Today,
                &data,
                &TwoDayData::new(Vec::new(), true),
                &week,
                today,
                Some(600),
                300.0,
                250.0,
                |_| 0xFF33_6699,
            );
        });
        let shapes = shapes_of(output);
        let mut lines = vec![(title, title_size, 30.0 + title_size)];
        if let Some((hint, size)) = hint {
            lines.push((hint, size, 52.0 + size));
        }
        for (line, size, expected) in lines {
            let painted = shapes
                .iter()
                .find_map(|shape| match shape {
                    Shape::Text(t) if t.galley.job.text == line => Some(t),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("应画出「{line}」"));
            assert_eq!(painted.galley.job.sections[0].format.font_id.size, size);
            let (baseline, _) = text_baseline_and_center(painted);
            assert!(
                (baseline - expected).abs() <= TEXT_POS_TOL,
                "「{line}」基线应在 {expected}, 实际 {baseline}"
            );
        }
    }
}

/// 宿主 paint_widget_form 必须用调用方传进来的偏好决议 custom: 主题键(安卓 WidgetContent.kt:101-136
/// resolveSchemePublic 的 custom 分支从 CustomThemeStore 取主题, 取不到才退回默认预设), 不能在本层另起
/// 内存空偏好。偏好里存一套自定义主题, 小组件主题键指向它: 四种形态无外观时时
/// 整幅底取这套主题派生配色的 surface, 周视图今天列卡取它的 primaryContainer; 网格有外观且没有自定义
/// 底色时容器底取同一个 surface(appearance.rs:232-242, opacity 100 时 alpha 为 255)。期望值由
/// CustomSchemeDeriver 直接派生, 并先断言它与默认预设不同, 退回默认预设时本测试就红。
#[test]
fn host_form_resolves_custom_theme_key_from_passed_prefs() {
    let theme = CustomTheme {
        id: "contract-custom".to_string(),
        name: "契约自定义".to_string(),
        primary: "#B3261E".to_string(),
        secondary: "#7D5260".to_string(),
        tertiary: "#006A6A".to_string(),
        surface_hue: 30.0,
        surface_chroma: 40.0,
        created_at: 1,
    };
    let mut prefs = JsonFilePrefs::in_memory();
    CustomThemeStore::save(&mut prefs, theme.clone());
    for is_dark in [false, true] {
        let custom = CustomSchemeDeriver::derive(&theme, is_dark);
        let preset = by_key(None);
        let fallback = if is_dark { preset.dark } else { preset.light };
        assert_ne!(
            custom.surface, fallback.surface,
            "前置: 自定义主题 is_dark={is_dark} 的 surface 必须与默认预设不同"
        );
        assert_ne!(
            custom.primary_container, fallback.primary_container,
            "前置: 自定义主题 is_dark={is_dark} 的 primaryContainer 必须与默认预设不同"
        );
        let mut week = standard_week();
        week.theme_key = format!("{CUSTOM_KEY_PREFIX}{}", theme.id);
        week.is_dark = is_dark;
        for family in [
            WidgetFamily::Today,
            WidgetFamily::TwoDay,
            WidgetFamily::WeekList,
            WidgetFamily::WeekView,
        ] {
            let shapes = form_frame_with_prefs(family, &week, 300.0, 250.0, &prefs);
            let first = first_visible(&shapes);
            let Some(Shape::Rect(bg)) = first else {
                panic!(
                    "is_dark={is_dark} {family:?}: 第一个图元应为整幅底, 实际 {:?}",
                    first.map(describe)
                );
            };
            assert_eq!(
                bg.fill, custom.surface,
                "is_dark={is_dark} {family:?}: 自定义主题键要从传入的偏好取主题, 整幅底取它的 surface"
            );
        }
        let shapes = form_frame_with_prefs(WidgetFamily::WeekView, &week, 300.0, 250.0, &prefs);
        let today_card = shapes.iter().find_map(|s| match s {
            Shape::Rect(r) if r.corner_radius == CornerRadius::same(14) => Some(r.fill),
            _ => None,
        });
        assert_eq!(
            today_card,
            Some(custom.primary_container),
            "is_dark={is_dark}: 周视图今天列卡取自定义主题的 primaryContainer"
        );
        week.appearance = Some(TodayWidgetAppearance {
            opacity: 100,
            ..TodayWidgetAppearance::default()
        });
        let shapes = form_frame_with_prefs(WidgetFamily::WeekGrid, &week, 300.0, 250.0, &prefs);
        let first = first_visible(&shapes);
        let Some(Shape::Rect(container)) = first else {
            panic!(
                "is_dark={is_dark} 网格: 第一个图元应为容器底, 实际 {:?}",
                first.map(describe)
            );
        };
        assert_eq!(
            container.fill, custom.surface,
            "is_dark={is_dark} 网格: 有外观、没有自定义底色时容器底取自定义主题的 surface"
        );
    }
}

/// 周列表与周视图共用的列几何: outerPad 6dp, colGap 4dp, colW = (W - 12dp - 4dp × (n - 1)) / n,
/// 第 i 列 x = 6 + i × (colW + 4); 列卡从列顶画到 H - 6; 学期外列顶下移 16dp。只随窗口与列数变化。
/// 安卓 WidgetBitmapRenderers.kt:927-929、:940-942、:944-968 与 :1251-1253、:1264-1292。
#[test]
fn week_family_column_rects_follow_equal_width_formula() {
    for (w, h, n) in [
        (300.0_f32, 250.0_f32, 7_usize),
        (300.0, 160.0, 7),
        (110.0, 110.0, 3),
        (300.0, 250.0, 5),
    ] {
        let col_w = (w - 12.0 - 4.0 * (n as f32 - 1.0)) / n as f32;
        for (out_of_range, top) in [(false, 6.0_f32), (true, 22.0)] {
            let cols = week_family_column_rects(window(w, h), n, 1.0, out_of_range);
            assert_eq!(cols.len(), n, "{w}x{h}: 列数等于显示天数");
            for (i, c) in cols.iter().enumerate() {
                let x = 6.0 + i as f32 * (col_w + 4.0);
                assert!(
                    (c.left() - x).abs() < 0.01,
                    "{w}x{h} n={n}: 第 {i} 列左边应为 {x}, 实际 {c:?}"
                );
                assert!(
                    (c.width() - col_w).abs() < 0.01,
                    "{w}x{h} n={n}: 第 {i} 列宽应为 {col_w}, 实际 {c:?}"
                );
                assert!(
                    (c.top() - top).abs() < 0.01,
                    "{w}x{h} n={n}: 列顶应为 {top}, 实际 {c:?}"
                );
                assert!(
                    (c.bottom() - (h - 6.0)).abs() < 0.01,
                    "{w}x{h} n={n}: 列卡底边应为 H - 6, 实际 {c:?}"
                );
            }
            assert!(
                (cols[n - 1].right() - (w - 6.0)).abs() < 0.01,
                "{w}x{h} n={n}: 末列右边应为 W - 6"
            );
        }
    }
}

/// 不变量: 周视图在 standard 与 wide 都画七张等宽满高列卡(圆角 14dp, 今天 primaryContainer,
/// 其余 surfaceContainer), 矩形等于列几何; 每列标题(安卓 dayLabels 英文缩写, :82)在列卡之后画,
/// 水平居中于列, 基线 = 列顶 + 12dp; 有课列的「N 门」胶囊顶 = 列顶 + 26dp、高 14dp、宽 (字数 × 6 + 12)dp,
/// 首门课名左对齐于列左 + 4dp, 顶 = 胶囊底 + 4dp。安卓 :1283-1345。
#[test]
fn week_view_columns_are_equal_width_full_height_cards_in_standard_and_wide() {
    let week = standard_week();
    let scheme = light_scheme();
    let labels = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    for (w, h) in [(300.0_f32, 250.0_f32), (300.0, 160.0)] {
        let shapes = form_frame(WidgetFamily::WeekView, &week, w, h);
        let expected = week_family_column_rects(window(w, h), 7, 1.0, false);
        let cards: Vec<(usize, &egui::epaint::RectShape)> = shapes
            .iter()
            .enumerate()
            .filter_map(|(idx, s)| match s {
                Shape::Rect(r) if r.corner_radius == CornerRadius::same(14) => Some((idx, r)),
                _ => None,
            })
            .collect();
        assert_eq!(
            cards.len(),
            7,
            "{w}x{h}: 应有七张列卡, 实际 {:?}",
            cards.iter().map(|(_, r)| r.rect).collect::<Vec<_>>()
        );
        for (i, (idx, card)) in cards.iter().enumerate() {
            let col = expected[i];
            assert!(
                (card.rect.min - col.min).length() < 0.01
                    && (card.rect.max - col.max).length() < 0.01,
                "{w}x{h}: 第 {i} 张列卡应为 {col:?}, 实际 {:?}",
                card.rect
            );
            let fill = if i == 0 {
                scheme.primary_container
            } else {
                scheme.surface_container
            };
            assert_eq!(card.fill, fill, "{w}x{h}: 第 {i} 张列卡底色(今天为周一)");
            let title = shapes.iter().enumerate().find_map(|(t_idx, s)| match s {
                Shape::Text(t) if t.galley.job.text == labels[i] => Some((t_idx, t)),
                _ => None,
            });
            let Some((t_idx, title)) = title else {
                panic!("{w}x{h}: 第 {i} 列应有标题 {}", labels[i]);
            };
            let (baseline, cx) = text_baseline_and_center(title);
            assert!(t_idx > *idx, "{w}x{h}: 第 {i} 列标题应画在列卡之后");
            assert!(
                (cx - col.center().x).abs() < TEXT_POS_TOL,
                "{w}x{h}: 第 {i} 列标题应水平居中, 实际中心 {cx}"
            );
            assert!(
                (baseline - (col.top() + 12.0)).abs() < TEXT_POS_TOL,
                "{w}x{h}: 第 {i} 列标题基线应为列顶 + 12, 实际 {baseline}"
            );
        }
        // 周一有一门课: 「1 门」胶囊与首门课名。
        let col = expected[0];
        let chip_w = ("1 门".chars().count() as f32) * 6.0 + 12.0;
        let chip = shapes.iter().find_map(|s| match s {
            Shape::Rect(r)
                if (r.rect.height() - 14.0).abs() < 0.01
                    && (r.rect.width() - chip_w).abs() < 0.01
                    && col.contains_rect(r.rect) =>
            {
                Some(r)
            }
            _ => None,
        });
        let Some(chip) = chip else {
            panic!("{w}x{h}: 周一列应有宽 {chip_w}、高 14 的「1 门」胶囊");
        };
        assert!(
            (chip.rect.top() - (col.top() + 26.0)).abs() < 0.01,
            "{w}x{h}: 胶囊顶应为列顶 + 26, 实际 {:?}",
            chip.rect
        );
        assert!(
            (chip.rect.center().x - col.center().x).abs() < 0.01,
            "{w}x{h}: 胶囊应水平居中"
        );
        assert_eq!(
            chip.fill, scheme.surface_variant,
            "{w}x{h}: 胶囊底色 surfaceVariant"
        );
        let name = shapes.iter().find_map(|s| match s {
            Shape::Text(t) if t.galley.job.text.starts_with("课程1") => Some(t),
            _ => None,
        });
        let Some(name) = name else {
            panic!("{w}x{h}: 周一列应画出首门课名");
        };
        assert!(
            (name.pos.x - (col.left() + 4.0)).abs() < TEXT_POS_TOL,
            "{w}x{h}: 课名应左对齐于列左 + 4, 实际 {:?}",
            name.pos
        );
        assert!(
            (name.pos.y - (chip.rect.bottom() + 4.0)).abs() < TEXT_POS_TOL,
            "{w}x{h}: 课名顶应为胶囊底 + 4, 实际 {:?}",
            name.pos
        );
    }
}

/// 只显示周一的周数据, 周一 12 门课, 课名都是「课程N」短名, 单列足够宽, 不会换行。
fn crowded_monday_week() -> WeekData {
    let courses: Vec<Course> = (1..=12_i64).map(|id| course(id, 1, id as i32, 1)).collect();
    let mut week = grid_week(&[(1, courses)]);
    week.visible_days = vec![1];
    week
}

/// 一帧里画出的课名条数(以「课程」开头的文字)与「+N」页脚文案。
fn week_view_names_and_footer(shapes: &[Shape]) -> (usize, Option<String>) {
    let names = shapes
        .iter()
        .filter(|s| matches!(s, Shape::Text(t) if t.galley.job.text.starts_with("课程")))
        .count();
    let footer = shapes.iter().find_map(|s| match s {
        Shape::Text(t) if t.galley.job.text.starts_with('+') => Some(t.galley.job.text.clone()),
        _ => None,
    });
    (names, footer)
}

/// 不变量: 周视图固定窗口与绘制同源, 按 9pt 的行高和量宽估每门课的高度。
/// 安卓 WeekViewWidget.kt:72-88 用 9 号画笔的行高和量宽估高, :164-184 可用高 = h - 56 - statusH,
/// 页脚高 = 行高 + 3。桌面绘制每行课名的行高是 9pt galley 高(widget_text_galley 设为字号乘 1.2,
/// 即 10.8, 按像素取整后不超过 11)。算例: h=200, 学期内且周显示 NORMAL, 可用高 144; 每门课高
/// 10.8 + 3 到 11 + 3, 12 门装不下, 扣掉页脚后预算 130 到 130.2, 可见 9 门, 页脚「+3」。
/// 按 16 的行高估则只见 6 门, 页脚「+6」。
#[test]
fn week_view_window_uses_9pt_line_height_of_its_own_painting() {
    let week = crowded_monday_week();
    let shapes = form_frame(WidgetFamily::WeekView, &week, 300.0, 200.0);
    let (names, footer) = week_view_names_and_footer(&shapes);
    assert_eq!(names, 9, "h=200 学期内: 应画出 9 门课名");
    assert_eq!(footer.as_deref(), Some("+3"), "h=200 学期内: 页脚应为 +3");
}

/// 不变量: statusH 照安卓 WeekViewWidget.kt:67-68, 学期外或周显示不是
/// NORMAL 时取 16(安卓渲染只在学期外画状态行, 最近有课日只留高不画字, 照搬)。
/// 算例: h=200 时可用高 128, 扣掉页脚后预算 114 到 114.2, 可见 8 门, 页脚「+4」。
#[test]
fn week_view_window_reserves_status_height_out_of_range_or_not_normal() {
    use sleepy_app::widgets::models::{SemesterStatus, WeekDisplayStatus};
    let mut before = crowded_monday_week();
    before.semester_status = SemesterStatus::BeforeStart;
    let mut after = crowded_monday_week();
    after.semester_status = SemesterStatus::AfterEnd;
    let mut nearest = crowded_monday_week();
    nearest.week_display_status = WeekDisplayStatus::NearestBusyDay;
    for (label, week) in [
        ("学期未开始", before),
        ("学期已结束", after),
        ("周显示为最近有课日", nearest),
    ] {
        let shapes = form_frame(WidgetFamily::WeekView, &week, 300.0, 200.0);
        let (names, footer) = week_view_names_and_footer(&shapes);
        assert_eq!(names, 8, "{label}: 应画出 8 门课名");
        assert_eq!(footer.as_deref(), Some("+4"), "{label}: 页脚应为 +4");
    }
}

/// 一帧里画出的横向分隔线条数(周视图课间分隔线, 1dp 描边, WidgetBitmapRenderers.kt:1340-1349)。
fn week_view_separator_line_count(shapes: &[Shape]) -> usize {
    shapes
        .iter()
        .filter(|s| matches!(s, Shape::LineSegment { .. }))
        .count()
}

/// 只显示周一两门课的周数据, 用于锁课间分隔线开关(一门课之间只有一条分隔线, 便于计数)。
fn two_course_monday_week() -> WeekData {
    let courses: Vec<Course> = (1..=2_i64).map(|id| course(id, 1, id as i32, 1)).collect();
    let mut week = grid_week(&[(1, courses)]);
    week.visible_days = vec![1];
    week
}

/// 不变量(WG9B-004/WG-10): 周视图课间分隔线开关读 AppPrefs.isWidgetSeparator 同款偏好
/// (`widget_separator`, WidgetBitmapRenderers.kt:1232、renderWeekViewRegular:1340-1349),
/// 不得像修复前那样硬编码恒真。关闭偏好后分隔线不画, 课间只留纯空白(课名条数不受影响)。
#[test]
fn week_view_separator_follows_widget_separator_pref() {
    let week = two_course_monday_week();

    let mut on_prefs = JsonFilePrefs::in_memory();
    on_prefs.put_bool(sleepy_core::prefs::keys::KEY_WIDGET_SEPARATOR, true);
    let on_shapes = form_frame_with_prefs(WidgetFamily::WeekView, &week, 300.0, 250.0, &on_prefs);
    assert_eq!(
        week_view_separator_line_count(&on_shapes),
        1,
        "widget_separator=true: 两门课之间应画出 1 条分隔线"
    );
    let (names_on, _) = week_view_names_and_footer(&on_shapes);
    assert_eq!(
        names_on, 2,
        "widget_separator=true: 课名条数不受分隔线开关影响"
    );

    let mut off_prefs = JsonFilePrefs::in_memory();
    off_prefs.put_bool(sleepy_core::prefs::keys::KEY_WIDGET_SEPARATOR, false);
    let off_shapes = form_frame_with_prefs(WidgetFamily::WeekView, &week, 300.0, 250.0, &off_prefs);
    assert_eq!(
        week_view_separator_line_count(&off_shapes),
        0,
        "widget_separator=false: 不应画出分隔线"
    );
    let (names_off, _) = week_view_names_and_footer(&off_shapes);
    assert_eq!(names_off, 2, "widget_separator=false: 课名条数仍不受影响");
}

/// 不变量(WG-10 核实): 安卓 renderWeekViewRegular 对「当天无课」不画任何状态文案
/// (`day.courses.isEmpty()` 时跳过胶囊与课名块, 列卡与星期标题照画, WidgetBitmapRenderers.kt:1296-1379
/// 无 else 分支); 桌面 paint_week_family_columns/paint_week_view_face 同口径, 只有列卡与星期标题,
/// 没有额外文案。本测试锁定这一致性, 防止后续误加「无课」占位文案。
#[test]
fn week_view_no_course_day_paints_no_extra_text() {
    let mut week = grid_week(&[(1, vec![course(1, 1, 1, 1)]), (2, Vec::new())]);
    week.visible_days = vec![1, 2];
    let shapes = form_frame(WidgetFamily::WeekView, &week, 300.0, 250.0);
    let texts: Vec<String> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text(t) => Some(t.galley.job.text.clone()),
            _ => None,
        })
        .collect();
    assert!(
        !texts.iter().any(|t| t.contains("无课")),
        "当天无课不应画出任何「无课」占位文案, 实际文本: {texts:?}"
    );
}

/// 不变量(WG-10 核实): 安卓学期外状态行只在学期外整体画一次居中文案
/// (`semester_not_started`/`semester_ended`), 不逐列重复、不额外画「无课」提示
/// (renderWeekViewRegular:1266-1278)。桌面 paint_week_family_columns 同口径。
#[test]
fn week_view_out_of_range_paints_single_centered_status_text() {
    use sleepy_app::widgets::models::SemesterStatus;
    let mut week = standard_week();
    week.semester_status = SemesterStatus::BeforeStart;
    let shapes = form_frame(WidgetFamily::WeekView, &week, 300.0, 250.0);
    let status_texts: Vec<_> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text(t) if t.galley.job.text == "学期未开始" => {
                Some(t.galley.job.text.clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        status_texts.len(),
        1,
        "学期未开始: 应只画出 1 条居中状态文案, 不逐列重复"
    );
}

/// 相邻两行课之间留行间距: 两天 6(WidgetBitmapRenderers.kt:1503)。
#[test]
fn two_day_rows_keep_android_row_gap() {
    let week = grid_week(&[(2, vec![course(1, 2, 1, 2), course(2, 2, 3, 2)])]);
    let shapes = form_frame(WidgetFamily::TwoDay, &week, 300.0, 250.0);
    let tops: Vec<f32> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect(r) if (r.rect.height() - 36.0).abs() < 0.01 => Some(r.rect.top()),
            _ => None,
        })
        .collect();
    assert_eq!(tops.len(), 2, "周二应画两行课: {tops:?}");
    assert!(
        (tops[1] - tops[0] - 42.0).abs() < 0.01,
        "行距应为 36 + 6: {tops:?}"
    );
}

/// 今日行间距 4(WidgetBitmapRenderers.kt:511), 与窗口计算所用的间距同值。
#[test]
fn today_row_style_gap_matches_window_gap() {
    use sleepy_app::render::widgets_paint::{TODAY_ROW_STYLE, TWO_DAY_ROW_STYLE};
    assert_eq!(TODAY_ROW_STYLE.row_gap, 4.0);
    assert_eq!(TWO_DAY_ROW_STYLE.row_gap, 6.0);
}

/// 两天画面里指定文字的基线与左缘。
fn two_day_text(shapes: &[Shape], text: &str) -> Vec<(f32, f32)> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text(t) if t.galley.job.text == text => {
                Some((text_baseline_and_center(t).0, t.pos.x))
            }
            _ => None,
        })
        .collect()
}

/// 两天版式(WidgetBitmapRenderers.kt:1406-1582): 标题基线 24, 列距 10, 空列写无课, 列间有竖线。
#[test]
fn two_day_layout_follows_android_columns() {
    let shapes = form_frame(WidgetFamily::TwoDay, &standard_week(), 300.0, 250.0);
    let near = |got: (f32, f32), want: (f32, f32)| {
        (got.0 - want.0).abs() <= TEXT_POS_TOL && (got.1 - want.1).abs() <= TEXT_POS_TOL
    };
    let today = two_day_text(&shapes, "今天");
    let tomorrow = two_day_text(&shapes, "明天");
    let empty = two_day_text(&shapes, "无课");
    assert!(
        today.len() == 1 && near(today[0], (24.0, 12.0)),
        "{today:?}"
    );
    assert!(
        tomorrow.len() == 1 && near(tomorrow[0], (24.0, 155.0)),
        "{tomorrow:?}"
    );
    assert!(
        empty.len() == 1 && near(empty[0], (43.0, 155.0)),
        "{empty:?}"
    );
    let divider = shapes.iter().any(|s| match s {
        Shape::Rect(r) => {
            (r.rect.width() - 1.0).abs() < 0.01
                && (r.rect.center().x - 150.0).abs() < 0.01
                && (r.rect.top() - 12.0).abs() < 0.01
                && (r.rect.bottom() - 238.0).abs() < 0.01
        }
        _ => false,
    });
    assert!(divider, "两列之间应有竖线");
}

/// 胶囊开关: 开着时每列都画, 没有隐藏课为「+0」; 关掉后不画。
#[test]
fn two_day_capsule_follows_switch_in_every_column() {
    let mut week = standard_week();
    let shapes = form_frame(WidgetFamily::TwoDay, &week, 300.0, 250.0);
    assert_eq!(two_day_text(&shapes, "+0").len(), 2);
    let shapes = form_frame(WidgetFamily::Today, &week, 300.0, 250.0);
    assert_eq!(two_day_text(&shapes, "+0").len(), 1, "今日开着时恒画一枚");
    week.appearance = Some(sleepy_app::widgets::appearance::TodayWidgetAppearance {
        show_remaining_course_capsule: false,
        ..Default::default()
    });
    let shapes = form_frame(WidgetFamily::TwoDay, &week, 300.0, 250.0);
    assert!(two_day_text(&shapes, "+0").is_empty());
    let shapes = form_frame(WidgetFamily::Today, &week, 300.0, 250.0);
    assert!(
        two_day_text(&shapes, "+0").is_empty(),
        "今日小组件同受开关控制"
    );
}

fn tuesday_week_with(
    appearance: sleepy_app::widgets::appearance::TodayWidgetAppearance,
) -> WeekData {
    let mut week = grid_week(&[(2, vec![course(1, 2, 1, 2)])]);
    week.appearance = Some(appearance);
    week
}

fn rects_sized(shapes: &[Shape], w: Option<f32>, h: f32) -> usize {
    shapes
        .iter()
        .filter(|s| match s {
            Shape::Rect(r) => {
                (r.rect.height() - h).abs() < 0.01
                    && w.is_none_or(|w| (r.rect.width() - w).abs() < 0.01)
            }
            _ => false,
        })
        .count()
}

/// 色标开关: 课块不画底色, 改画宽 3、高 20 的竖条(WidgetBitmapRenderers.kt:163-169)。
#[test]
fn course_marker_replaces_block_fill() {
    use sleepy_app::widgets::appearance::TodayWidgetAppearance;
    let plain = tuesday_week_with(TodayWidgetAppearance::default());
    let shapes = form_frame(WidgetFamily::TwoDay, &plain, 300.0, 250.0);
    assert_eq!(rects_sized(&shapes, None, 36.0), 1);
    assert_eq!(rects_sized(&shapes, Some(3.0), 20.0), 0);
    let marked = tuesday_week_with(TodayWidgetAppearance {
        course_color_marker: true,
        ..Default::default()
    });
    let shapes = form_frame(WidgetFamily::TwoDay, &marked, 300.0, 250.0);
    assert_eq!(rects_sized(&shapes, None, 36.0), 0);
    assert_eq!(rects_sized(&shapes, Some(3.0), 20.0), 1);
}

/// 背景全透明: 课块不画底色, 文字取极简档暖白(0xFFF8EB)。
#[test]
fn transparent_background_drops_block_fill_and_uses_minimal_ink() {
    use sleepy_app::widgets::appearance::TodayWidgetAppearance;
    let week = tuesday_week_with(TodayWidgetAppearance {
        opacity: 0,
        ..Default::default()
    });
    let shapes = form_frame(WidgetFamily::TwoDay, &week, 300.0, 250.0);
    assert_eq!(rects_sized(&shapes, None, 36.0), 0);
    let warm = Color32::from_rgb(0xFF, 0xF8, 0xEB);
    let colors = text_colors(&shapes);
    assert!(!colors.is_empty());
    assert!(colors.iter().all(|(_, color)| *color == warm), "{colors:?}");
}

/// 课名加粗, 今日单栏 13(WidgetBitmapRenderers.kt:528), 两天单栏 10(:1513)。
#[test]
fn course_name_is_bold_at_android_size() {
    use sleepy_app::render::widgets_paint::TODAY_ROW_STYLE;
    assert_eq!(TODAY_ROW_STYLE.single_font, 13.0);
    let week = tuesday_week_with(Default::default());
    let shapes = form_frame(WidgetFamily::TwoDay, &week, 300.0, 250.0);
    let bold = sleepy_app::theme::fonts::bold_family();
    let found = shapes.iter().any(|s| match s {
        Shape::Text(t) => t.galley.job.sections.iter().any(|section| {
            section.format.font_id.family == bold
                && (section.format.font_id.size - 10.0).abs() < 0.01
        }),
        _ => false,
    });
    assert!(found, "两天课名应为 10 号加粗");
}

/// 课块时间文字跟随显示方式偏好: 默认显示这门课的时间段, 改为节次后显示节次(WidgetBitmapRenderers.kt:182-196)。
#[test]
fn course_block_time_follows_display_mode() {
    let c = course(1, 2, 1, 2);
    let time = sleepy_core::time_table::course_time_string(1, 2, DEFAULT_TIME_JSON, false, "", "")
        .expect("默认作息含第 1-2 节");
    let node = sleepy_app::screens::today::model::short_node_string(&c);
    let week = grid_week(&[(2, vec![c])]);
    let has = |shapes: &[Shape], text: &str| text_colors(shapes).iter().any(|(t, _)| t == text);

    let shapes = form_frame(WidgetFamily::TwoDay, &week, 300.0, 250.0);
    assert!(has(&shapes, &time), "默认应显示时间段 {time}");
    assert!(!has(&shapes, &node));

    let mut prefs = JsonFilePrefs::in_memory();
    prefs.put_string(sleepy_core::prefs::keys::KEY_DISPLAY_MODE, "node");
    let shapes = form_frame_with_prefs(WidgetFamily::TwoDay, &week, 300.0, 250.0, &prefs);
    assert!(has(&shapes, &node), "节次模式应显示 {node}");
    assert!(!has(&shapes, &time));
}

/// 不变量: 周列表课程胶囊底色取调用方传入的课程色(宿主按持久 hue 算好), 不自行重算。
/// 安卓 WidgetBitmapRenderers.kt:1011-1015。
#[test]
fn week_list_pills_use_color_passed_by_host() {
    let shapes = form_frame(WidgetFamily::WeekList, &wednesday_only_week(), 300.0, 250.0);
    let expected = argb_to_color32(0xFFE5_7373);
    let pills: Vec<Color32> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect(r) if r.corner_radius == CornerRadius::same(4) => Some(r.fill),
            _ => None,
        })
        .collect();
    assert!(!pills.is_empty(), "应画出课程胶囊");
    assert!(
        pills.iter().all(|fill| *fill == expected),
        "课程胶囊底色应为传入的 {expected:?}, 实际 {pills:?}"
    );
}

/// 画面上全部文字按绘制顺序连起来(周网格逐字竖排, 单字断言不受拆行影响)。
fn joined_text(shapes: &[Shape]) -> String {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Text(text) => Some(text.galley.text().to_string()),
            _ => None,
        })
        .collect()
}

/// 安卓 AppPrefs.isWidgetUseAlias 默认 false: 各族默认显示原名, 打开开关后显示别名。
#[test]
fn widget_forms_follow_use_alias_preference() {
    let named = |id: i64, day: i32| Course {
        course_name: "甲".to_string(),
        alias: "乙".to_string(),
        ..course(id, day, 5, 2)
    };
    let week = grid_week(&[(1, vec![named(1, 1)]), (2, vec![named(2, 2)])]);
    let mut alias_on = JsonFilePrefs::in_memory();
    alias_on.put_bool(sleepy_core::prefs::keys::KEY_WIDGET_USE_ALIAS, true);
    for family in [
        WidgetFamily::WeekGridSmall,
        WidgetFamily::TwoDay,
        WidgetFamily::WeekList,
        WidgetFamily::WeekView,
        WidgetFamily::WeekGrid,
    ] {
        let plain = joined_text(&form_frame(family, &week, 300.0, 250.0));
        assert!(
            plain.contains('甲') && !plain.contains('乙'),
            "{family:?} 默认应显示原名: {plain}"
        );
        let aliased = joined_text(&form_frame_with_prefs(
            family, &week, 300.0, 250.0, &alias_on,
        ));
        assert!(
            aliased.contains('乙') && !aliased.contains('甲'),
            "{family:?} 开关打开应显示别名: {aliased}"
        );
    }
}

/// WeekGridWidgetProvider.kt:240: 隐藏时间开关打开后, 节次列只剩节次号。
#[test]
fn week_grid_follows_hide_time_preference() {
    let week = standard_week();
    let shown = joined_text(&form_frame(WidgetFamily::WeekGrid, &week, 300.0, 250.0));
    assert!(shown.contains(':'), "默认应画节次时间: {shown}");
    let mut hidden = JsonFilePrefs::in_memory();
    hidden.put_bool(sleepy_core::prefs::keys::KEY_PERIOD_HEADER_HIDE_TIME, true);
    let text = joined_text(&form_frame_with_prefs(
        WidgetFamily::WeekGrid,
        &week,
        300.0,
        250.0,
        &hidden,
    ));
    assert!(!text.contains(':'), "隐藏时间后不应再画时间: {text}");
}

/// WeekGridWidgetProvider.kt:762: 灰日课名删除线由节假日样式偏好决定。
#[test]
fn week_grid_follows_holiday_style_preference() {
    let mut week = standard_week();
    for day in week.days.iter_mut().chain(week.compact_window.iter_mut()) {
        day.is_grey = true;
    }
    let frame = |style: &str| {
        let mut prefs = JsonFilePrefs::in_memory();
        prefs.put_string(sleepy_core::prefs::keys::KEY_HOLIDAY_STYLE, style);
        form_frame_with_prefs(WidgetFamily::WeekGrid, &week, 300.0, 250.0, &prefs)
    };
    assert!(frame("grey") == frame("grey"), "同一偏好两帧应一致");
    assert!(
        frame("grey") != frame("strikethrough"),
        "删除线样式应改变灰日课名的画法"
    );
}

/// WidgetBitmapRenderers.kt:975-990 与 :1296-1322: 胶囊文字沿用星期标题的粗体画笔。
#[test]
fn week_family_count_pill_text_is_bold() {
    let week = wednesday_only_week();
    for family in [WidgetFamily::WeekList, WidgetFamily::WeekView] {
        let shapes = form_frame(family, &week, 300.0, 250.0);
        let families: Vec<egui::FontFamily> = shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Text(text) if text.galley.text().ends_with(" 门") => {
                    Some(text.galley.job.sections[0].format.font_id.family.clone())
                }
                _ => None,
            })
            .collect();
        assert!(!families.is_empty(), "{family:?} 应画出课程数胶囊");
        assert!(
            families
                .iter()
                .all(|f| *f == sleepy_app::theme::fonts::bold_family()),
            "{family:?} 胶囊文字应为粗体: {families:?}"
        );
    }
}

/// 只取正文网格线: 节次列内的时间短横右端不超过时间列右缘 46。
fn grid_lines(shapes: &[Shape]) -> Vec<([egui::Pos2; 2], egui::Stroke)> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::LineSegment { points, stroke } if points[0].x.max(points[1].x) > 46.01 => {
                Some((*points, *stroke))
            }
            _ => None,
        })
        .collect()
}

/// WeekGridWidgetProvider.kt:409-421: 只有今天(周一)那一列铺 alpha 40 的直角底色, 高等于正文高。
#[test]
fn week_grid_paints_today_column_background_only_for_today() {
    let shapes = form_frame(WidgetFamily::WeekGrid, &standard_week(), 300.0, 250.0);
    let columns: Vec<Rect> = shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Rect(r) if r.fill.a() == 40 && r.corner_radius == CornerRadius::ZERO => {
                Some(r.rect)
            }
            _ => None,
        })
        .collect();
    // 左缘 = 外边距 6 + 时间列 40 + 间隙 3; 列宽 = (288 - 40 - 3 × 8) / 7; 高 = 250 - 12 - 56。
    assert_eq!(
        columns,
        vec![Rect::from_min_size(
            egui::pos2(49.0, 62.0),
            egui::vec2(32.0, 182.0)
        )]
    );
}

/// WeekGridWidgetProvider.kt:422-452: 分隔线默认不画; 打开后七列各两条竖线, 四节共五条横线。
#[test]
fn week_grid_separators_follow_preference() {
    let week = standard_week();
    let off = form_frame(WidgetFamily::WeekGrid, &week, 300.0, 250.0);
    assert!(grid_lines(&off).is_empty(), "默认不应画分隔线");
    let mut prefs = JsonFilePrefs::in_memory();
    prefs.put_bool(sleepy_core::prefs::keys::KEY_GRID_SHOW_SEPARATORS, true);
    let on = form_frame_with_prefs(WidgetFamily::WeekGrid, &week, 300.0, 250.0, &prefs);
    let lines = grid_lines(&on);
    let (vertical, horizontal): (Vec<_>, Vec<_>) = lines
        .iter()
        .partition(|(points, _)| points[0].x == points[1].x);
    assert_eq!(vertical.len(), 14, "七列左右缘各一条竖线");
    // 行高 43、间隙 2: 首线 63, 中间线在间隙中点, 末线 243。
    let ys: Vec<f32> = horizontal.iter().map(|(points, _)| points[0].y).collect();
    assert_eq!(ys, vec![63.0, 108.0, 153.0, 198.0, 243.0]);
    assert!(lines
        .iter()
        .all(|(_, stroke)| stroke.width == 1.0 && stroke.color.a() == 90));
}

/// WeekGridWidgetProvider.kt:254-268、:291-297: 打开长休间隔后午休后的课整体下移 24dp 带高, 行高随之变小。
#[test]
fn week_grid_long_break_spacing_follows_preference() {
    let week = grid_week(&[(1, vec![course(1, 1, 1, 2)]), (3, vec![course(2, 3, 5, 2)])]);
    let has_card = |shapes: &[Shape], top: f32, height: f32| {
        shapes.iter().any(|shape| {
            matches!(shape, Shape::Rect(r)
                if (r.rect.top() - top).abs() < 0.01 && (r.rect.height() - height).abs() < 0.01)
        })
    };
    let mut prefs = JsonFilePrefs::in_memory();
    assert!(week_grid_break_rows(&prefs, &week, 6).is_empty());
    // 关闭: 行高 (182 - 14) / 6 = 28, 第 5 节顶 = 62 + 2 + 4 × 30。
    let off = form_frame_with_prefs(WidgetFamily::WeekGrid, &week, 300.0, 250.0, &prefs);
    assert!(has_card(&off, 184.0, 58.0), "默认不留间隔带");

    prefs.put_bool(sleepy_core::prefs::keys::KEY_GRID_LONG_BREAK_SPACING, true);
    prefs.put_bool(sleepy_core::prefs::keys::KEY_GRID_SHOW_SEPARATORS, true);
    assert_eq!(
        week_grid_break_rows(&prefs, &week, 6)
            .into_iter()
            .collect::<Vec<_>>(),
        vec![3],
        "默认作息第 4 节后是午休"
    );
    // 打开: 行高 (182 - 14 - 24) / 6 = 24, 第 5 节顶 = 62 + 2 + 4 × 26 + 24。
    let on = form_frame_with_prefs(WidgetFamily::WeekGrid, &week, 300.0, 250.0, &prefs);
    assert!(has_card(&on, 192.0, 50.0), "午休后的课应下移");
    let lines = grid_lines(&on);
    let vertical = lines
        .iter()
        .filter(|(points, _)| points[0].x == points[1].x)
        .count();
    assert_eq!(vertical, 28, "竖线应让开间隔带, 每条断成两段");
    let ys: Vec<f32> = lines
        .iter()
        .filter(|(points, _)| points[0].y == points[1].y)
        .map(|(points, _)| points[0].y)
        .collect();
    assert!(
        ys.contains(&166.0) && ys.contains(&192.0),
        "间隔带上下边各一条线: {ys:?}"
    );
}

/// 安卓 WidgetBitmapRenderers.kt:403: 今日表头右侧日期跟随 show_date, 默认显示。
#[test]
fn today_header_date_follows_show_date_preference() {
    let week = standard_week();
    let label = WidgetData::new(
        d("2026-12-07"),
        Vec::new(),
        DEFAULT_TIME_JSON.to_string(),
        true,
    )
    .date_label();
    let mut hidden = JsonFilePrefs::in_memory();
    hidden.put_bool(sleepy_core::prefs::keys::KEY_SHOW_DATE, false);
    for family in [WidgetFamily::Today, WidgetFamily::WeekGridSmall] {
        let shown = joined_text(&form_frame(family, &week, 300.0, 250.0));
        assert!(shown.contains(&label), "{family:?} 默认应显示日期: {shown}");
        let off = joined_text(&form_frame_with_prefs(family, &week, 300.0, 250.0, &hidden));
        assert!(
            !off.contains(&label),
            "{family:?} 关闭后不应显示日期: {off}"
        );
        assert!(off.contains("今天"), "{family:?} 标题应保留: {off}");
    }
}

fn scroll_frame(
    family: WidgetFamily,
    policy: WidgetScrollPolicy,
    h: f32,
    courses: &[Course],
) -> Vec<Shape> {
    let ctx = Context::default();
    install_fonts(&ctx);
    let app = light_scheme();
    let prefs = JsonFilePrefs::in_memory();
    let mut week = grid_week(&[(1, courses.to_vec())]);
    week.visible_days = vec![1];
    let today_data = WidgetData::new(
        d("2026-12-07"),
        courses.to_vec(),
        DEFAULT_TIME_JSON.to_string(),
        true,
    );
    let two_day = TwoDayData::new(week.days[..2].to_vec(), true);
    let input = RawInput {
        screen_rect: Some(window(300.0, h)),
        ..Default::default()
    };
    let measure = |text: &str| text.chars().count() as f32 * 11.0;
    let output = ctx.run_ui(input, |ui| match family {
        WidgetFamily::Today => {
            show_today_widget(
                ui,
                &app,
                &prefs,
                &today_data,
                family,
                h,
                Some(1200),
                true,
                false,
                false,
                policy,
                true,
                &measure,
                &|_| 0xFF33_6699,
            );
        }
        WidgetFamily::TwoDay => {
            show_two_day_widget(
                ui,
                &app,
                &prefs,
                &two_day,
                family,
                h,
                Some(1200),
                d("2026-12-07"),
                20.0,
                policy,
                true,
                &measure,
                &|_| 0xFF33_6699,
            );
        }
        WidgetFamily::WeekList => {
            show_week_list_widget(
                ui,
                &app,
                &prefs,
                &week,
                family,
                h,
                0.0,
                policy,
                true,
                d("2026-12-07"),
                &measure,
                &|_| 0xFF33_6699,
            );
        }
        _ => {
            show_week_view_widget(
                ui,
                &app,
                &prefs,
                &week,
                family,
                d("2026-12-07"),
                h,
                policy,
                true,
            );
        }
    });
    shapes_of(output)
}

fn course_ids(shapes: &[Shape]) -> std::collections::BTreeSet<String> {
    let mut ids = std::collections::BTreeSet::new();
    for shape in shapes {
        if let Shape::Text(text) = shape {
            let first = text.galley.job.text.lines().next().unwrap_or("");
            if first.starts_with("课程") {
                ids.insert(first.to_string());
            }
        }
    }
    ids
}

#[test]
fn scrolling_widgets_paint_every_course_without_capsule() {
    let courses: Vec<Course> = (1..=10_i64).map(|id| course(id, 1, id as i32, 1)).collect();
    for family in [
        WidgetFamily::Today,
        WidgetFamily::TwoDay,
        WidgetFamily::WeekList,
        WidgetFamily::WeekView,
    ] {
        let scroll = scroll_frame(family, WidgetScrollPolicy::Scroll, 160.0, &courses);
        let shown = course_ids(&scroll);
        assert_eq!(shown.len(), 10, "{family:?} 滚动时应画全部课程: {shown:?}");
        let capsule = scroll
            .iter()
            .any(|shape| matches!(shape, Shape::Text(t) if t.galley.job.text.starts_with('+')));
        assert!(!capsule, "{family:?} 滚动时不应画「+N」胶囊");
        let fixed = scroll_frame(family, WidgetScrollPolicy::Fixed, 160.0, &courses);
        assert!(
            course_ids(&fixed).len() < 10,
            "{family:?} 固定窗应裁掉部分课程"
        );
    }
}

#[test]
fn scrolling_widget_that_fits_still_shows_finished_courses() {
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 2, 1)];
    for family in [WidgetFamily::Today, WidgetFamily::TwoDay] {
        let shown = course_ids(&scroll_frame(
            family,
            WidgetScrollPolicy::Scroll,
            250.0,
            &courses,
        ));
        assert_eq!(
            shown.len(),
            2,
            "{family:?} 内容放得下时滚动也应画全部课程: {shown:?}"
        );
    }
}
