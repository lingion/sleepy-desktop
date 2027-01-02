//! render-1 义务8: 主屏绘制面纯文案函数契约测试。
//! 锁的对象 = strings.xml zh 逐字文案与 table_info 三槽替换,
//! 断言与实现共用常量但独立验证分支分流与格式替换顺序。
//! TDD 记档: pages.rs 绘制面先行落地(本批节奏), 本测试为
//! 纯函数补锁, 无先红证据, 偏差如实写入 task-render-1-report.md。

use sleepy_app::render::pages::{
    manage_table_summary, today_empty_message, MANAGE_NO_TABLE, MANAGE_NO_TABLE_HINT,
};
use sleepy_app::render::strings::set_ui_locale;
use sleepy_app::screens::today::model::EmptyState;
use sleepy_core::model::TimeTable;

fn table() -> TimeTable {
    TimeTable {
        id: 7,
        name: "大三上".to_owned(),
        start_date: "2026-09-07".to_owned(),
        max_week: 20,
        ..TimeTable::default()
    }
}

#[test]
fn manage_summary_with_table_fills_three_slots_in_order() {
    let (title, detail) = manage_table_summary(Some(&table()), 5, 42);
    assert_eq!(title, "大三上");
    // table_info 逐字: 开始日期: X  |  第N周  |  M个上课安排 (双空格竖线)。
    assert_eq!(detail, "开始日期: 2026-09-07  |  第5周  |  42个上课安排");
}

#[test]
fn manage_summary_without_table_shows_empty_hint() {
    let (title, detail) = manage_table_summary(None, 5, 42);
    assert_eq!(title, MANAGE_NO_TABLE);
    assert_eq!(detail, MANAGE_NO_TABLE_HINT);
    assert_eq!(title, "暂无课表");
    assert_eq!(detail, "点击下方“添加课表”导入或创建课表");
}

#[test]
fn today_empty_message_no_course_has_title_and_hint() {
    let (title, hint) = today_empty_message(EmptyState::NoCourseToday);
    assert_eq!(title, "今天没有课哦");
    assert_eq!(hint, "今日无课程");
}

#[test]
fn today_empty_message_semester_out_carries_reference_hint() {
    let (before, before_hint) = today_empty_message(EmptyState::SemesterNotStarted);
    assert_eq!(before, "学期未开始");
    assert_eq!(before_hint, "学期范围外，课程仅供参考");
    let (after, after_hint) = today_empty_message(EmptyState::SemesterEnded);
    assert_eq!(after, "学期已结束");
    assert_eq!(after_hint, "学期范围外，课程仅供参考");
}

#[test]
fn today_empty_message_follows_ui_language() {
    set_ui_locale("en");
    let (title, _) = today_empty_message(EmptyState::NoCourseToday);
    set_ui_locale("zh-CN");
    assert_eq!(title, "No classes today");
}

// ==================== 修复轮 P2-3: 今日页字阶/透明度/前景色 ====================

mod today_page_fix {
    use chrono::NaiveDate;
    use egui::{Context, RawInput, Shape};
    use sleepy_app::render::pages::show_today_page;
    use sleepy_app::screens::today::model::{build_today_view_model, TodayInput};
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;
    use sleepy_core::model::{Course, TimeTable};

    const DARK_ARGB: u32 = 0xFF303F9F;

    fn model() -> sleepy_app::screens::today::model::TodayViewModel {
        model_with_courses(true)
    }

    fn model_with_courses(with_courses: bool) -> sleepy_app::screens::today::model::TodayViewModel {
        let course = Course {
            id: 1,
            day: 1,
            start_node: 1,
            step: 2,
            start_week: 1,
            end_week: 20,
            course_name: "高等数学".to_owned(),
            teacher: "张三".to_owned(),
            room: "A101".to_owned(),
            ..Course::default()
        };
        let input = TodayInput {
            today: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            current_table: Some(TimeTable {
                id: 1,
                name: "大三上".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                ..TimeTable::default()
            }),
            current_week: 14,
            courses: if with_courses {
                vec![course]
            } else {
                Vec::new()
            },
            time_json: Some(sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned()),
            ..TodayInput::default()
        };
        build_today_view_model(&input)
    }

    struct Rec {
        texts: Vec<(String, egui::Color32, f32, egui::FontFamily)>,
        rects: Vec<(egui::Color32, u8)>,
    }

    fn record(argb: u32) -> Rec {
        record_with(argb, true)
    }

    fn record_with(argb: u32, with_courses: bool) -> Rec {
        let ctx = Context::default();
        install_fonts(&ctx);
        let scheme = light_scheme();
        let m = model_with_courses(with_courses);
        let now = NaiveDate::from_ymd_opt(2026, 12, 7)
            .unwrap()
            .and_hms_opt(7, 0, 0)
            .unwrap();
        let input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 1200.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            show_today_page(
                ui,
                &scheme,
                &m,
                now,
                false,
                sleepy_app::render::pages::TodayContainer::Compact,
                |_| argb,
            );
        });
        output.textures_delta.clear();
        let mut rec = Rec {
            texts: Vec::new(),
            rects: Vec::new(),
        };
        for clipped in &output.shapes {
            match &clipped.shape {
                Shape::Text(t) => {
                    let f = &t.galley.job.sections[0].format;
                    rec.texts.push((
                        t.galley.job.text.clone(),
                        f.color,
                        f.font_id.size,
                        f.font_id.family.clone(),
                    ));
                }
                Shape::Rect(r) => rec.rects.push((r.fill, r.corner_radius.nw)),
                _ => {}
            }
        }
        rec
    }

    #[test]
    fn today_header_date_headline_28_day_title_16_topline_label_12() {
        let scheme = light_scheme();
        let rec = record(0xFFFFF8EB);
        let date = rec
            .texts
            .iter()
            .find(|(t, ..)| t == "12月7日")
            .expect("date_long_format 日期");
        assert!(
            (date.2 - 28.0).abs() < 0.01,
            "日期 headlineMedium 28, 实际 {}",
            date.2
        );
        assert_eq!(date.1, scheme.on_surface, "日期色 onSurface");
        let day = rec.texts.iter().find(|(t, ..)| t == "周一").expect("星期");
        assert!(
            (day.2 - 16.0).abs() < 0.01,
            "星期 titleMedium 16, 实际 {}",
            day.2
        );
        assert_eq!(day.1, scheme.on_surface_variant, "星期色 onSurfaceVariant");
        let top = rec
            .texts
            .iter()
            .find(|(t, ..)| t == "今天")
            .expect("顶行今天");
        assert!(
            (top.2 - 12.0).abs() < 0.01,
            "顶行 labelMedium 12, 实际 {}",
            top.2
        );
    }

    #[test]
    fn today_card_bg_full_opacity_no_widget_alpha() {
        let rec = record(DARK_ARGB);
        let dark_rgb = egui::Color32::from_rgb(0x30, 0x3F, 0x9F);
        let card = rec.rects.iter().find(|(f, _)| *f == dark_rgb);
        assert!(
            card.is_some(),
            "卡底应为全不透明课色 background(bg), 不带小组件 alpha"
        );
    }

    #[test]
    fn today_card_texts_use_text_color_on_and_token_sizes() {
        let rec = record(DARK_ARGB);
        let white = egui::Color32::WHITE;
        let name = rec
            .texts
            .iter()
            .find(|(t, ..)| t == "高等数学")
            .expect("课名");
        assert_eq!(name.1, white, "深课色 fg 切白");
        assert!((name.2 - 16.0).abs() < 0.01, "课名 titleMedium 16");
        let node = rec.texts.iter().find(|(t, ..)| t == "1-2节").expect("节次");
        assert_eq!(node.1, white, "节次 fg");
        assert!((node.2 - 16.0).abs() < 0.01, "节次 titleMedium 16 Bold");
        assert_eq!(
            node.3,
            egui::FontFamily::Name("NotoSansSC-Bold".into()),
            "节次 Bold 字族"
        );
        let meta = rec
            .texts
            .iter()
            .find(|(t, ..)| t == "张三 · A101")
            .expect("meta");
        assert!((meta.2 - 12.0).abs() < 0.01, "meta bodySmall 12");
        assert_eq!(
            meta.1.a(),
            (255.0f32 * 0.8).round() as u8,
            "meta fg@highContent"
        );
        let time = rec
            .texts
            .iter()
            .find(|(t, ..)| t.contains(':') && t.contains('-'))
            .expect("时间");
        assert!((time.2 - 11.0).abs() < 0.01, "时间 labelSmall 11");
        assert_eq!(
            time.1.a(),
            (255.0f32 * 0.8).round() as u8,
            "时间 fg@highContent"
        );
    }

    #[test]
    fn today_card_dark_theme_light_custom_color_fg_black() {
        // N1(基线 TodayScreen.kt:576 textColorOn(bg, isPaletteDark(palette), onSurface)):
        // palette 随主题; 暗色主题 isPaletteDark=true, 浅自定义课色
        // (pick CUSTOM 分支直返用户色, 不受 dark HSL 约束)上 fg 切 BLACK。
        // 与同批 paint_course_card 的 dark 分支同构, 今日页禁恒 light 探针。
        use egui::{Context, RawInput, Shape};
        use sleepy_app::theme::palette::dark_scheme;
        let ctx = Context::default();
        install_fonts(&ctx);
        let scheme = dark_scheme();
        let m = model();
        let now = NaiveDate::from_ymd_opt(2026, 12, 7)
            .unwrap()
            .and_hms_opt(7, 0, 0)
            .unwrap();
        let input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 1200.0),
            )),
            ..Default::default()
        };
        const LIGHT_CUSTOM: u32 = 0xFFFFF8EB; // 浅自定义课色, luminance > 0.5
        let mut output = ctx.run_ui(input, |ui| {
            show_today_page(
                ui,
                &scheme,
                &m,
                now,
                true,
                sleepy_app::render::pages::TodayContainer::Compact,
                |_| LIGHT_CUSTOM,
            );
        });
        output.textures_delta.clear();
        let mut name_color = None;
        for clipped in &output.shapes {
            if let Shape::Text(t) = &clipped.shape {
                if t.galley.job.text == "高等数学" {
                    name_color = Some(t.galley.job.sections[0].format.color);
                }
            }
        }
        let fg = name_color.expect("课名应被绘制");
        assert_eq!(
            fg,
            egui::Color32::BLACK,
            "暗色主题+浅课色 fg 应切 BLACK(基线 isPaletteDark 随主题), 实际 {fg:?}"
        );
        assert_ne!(
            fg, scheme.on_surface,
            "暗色 onSurface 为浅字, 浅底浅字不可读"
        );
    }

    #[test]
    fn today_empty_state_draws_card_with_title_and_hint() {
        let scheme = light_scheme();
        let rec = record_with(0xFFFFF8EB, false);
        let title = rec
            .texts
            .iter()
            .find(|(t, ..)| t == "今天没有课哦")
            .expect("空态标题");
        assert_eq!(title.1, scheme.on_surface, "空态标题色 onSurface");
        let hint = rec
            .texts
            .iter()
            .find(|(t, ..)| t == "今日无课程")
            .expect("空态副文");
        assert_eq!(
            hint.1, scheme.on_surface_variant,
            "空态副文色 onSurfaceVariant"
        );
        let cards = rec
            .rects
            .iter()
            .filter(|(fill, corner)| *fill == scheme.surface_container && *corner != 0)
            .count();
        assert!(
            cards >= 2,
            "头卡与空态卡应各为圆角 surfaceContainer 矩形, 实际 {cards}"
        );
    }
}

// ==================== D7(修复批 B2 单元 11): 今日容器两布局边距契约 ====================

mod today_container_fix {
    use chrono::NaiveDate;
    use egui::{Context, RawInput, Shape};
    use sleepy_app::render::pages::{show_today_page, TodayContainer};
    use sleepy_app::screens::today::model::{build_today_view_model, TodayInput};
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;
    use sleepy_core::model::{Course, TimeTable};

    fn model() -> sleepy_app::screens::today::model::TodayViewModel {
        let course = Course {
            id: 1,
            day: 1,
            start_node: 1,
            step: 2,
            start_week: 1,
            end_week: 20,
            course_name: "高等数学".to_owned(),
            ..Course::default()
        };
        let input = TodayInput {
            today: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            current_table: Some(TimeTable {
                id: 1,
                name: "表".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                ..TimeTable::default()
            }),
            current_week: 14,
            courses: vec![course],
            time_json: Some(sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned()),
            ..TodayInput::default()
        };
        build_today_view_model(&input)
    }

    /// 首条文本(标题"今天")的左上位置 = 容器边距真值。
    fn first_text_pos(container: TodayContainer) -> egui::Pos2 {
        let ctx = Context::default();
        install_fonts(&ctx);
        let scheme = light_scheme();
        let m = model();
        let now = NaiveDate::from_ymd_opt(2026, 12, 7)
            .unwrap()
            .and_hms_opt(7, 0, 0)
            .unwrap();
        let input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 1200.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            show_today_page(ui, &scheme, &m, now, false, container, |_| 0xFF303F9F);
        });
        output.textures_delta.clear();
        output
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if !t.galley.job.text.is_empty() => Some(t.pos),
                _ => None,
            })
            .expect("今日页首条文本")
    }

    #[test]
    fn today_container_metrics_match_baseline_two_layouts() {
        // TodayScreen.kt:115-122: 四边 16 + 间距 16 + 底部导航余量;
        // CompactTodayPane :271-276: 水平 16 垂直 12 + 间距 12。
        assert_eq!(
            TodayContainer::FullPage { nav_extra: 76.0 }.layout_metrics(),
            (16.0, 16.0, 76.0, 16.0)
        );
        assert_eq!(
            TodayContainer::Compact.layout_metrics(),
            (16.0, 12.0, 0.0, 12.0)
        );
    }

    #[test]
    fn full_page_paint_uses_16_insets_and_compact_keeps_12() {
        let full = first_text_pos(TodayContainer::FullPage { nav_extra: 0.0 });
        let compact = first_text_pos(TodayContainer::Compact);
        // 头卡圆角容器补齐后(基线 TodayScreen.kt:378-386 TodayHeader 两处调用点
        // :125、:278 共用, 不随容器变体变化), 首条文本左上位置 = 页面外边距 +
        // 头卡自身 16dp padding; 两布局左边距同为 16+16=32,
        // 顶边距 32(FullPage 16+16) vs 28(Compact 12+16) 仍差 4dp(D7 缺陷值,
        // 容器外边距本身的差未变, 本轮只补头卡, 不改容器外边距契约)。
        assert!((full.x - 32.0).abs() < 0.5, "整页左边距 16+16: {}", full.x);
        assert!(
            (compact.x - 32.0).abs() < 0.5,
            "紧凑左边距 16+16: {}",
            compact.x
        );
        assert!((full.y - 32.0).abs() < 0.5, "整页顶边距 16+16: {}", full.y);
        assert!(
            (compact.y - 28.0).abs() < 0.5,
            "紧凑顶边距 12+16: {}",
            compact.y
        );
    }
}

// ==================== D4: 周视图渲染入口与切换栏 ====================

mod week_view_page_fix {
    use chrono::NaiveDate;
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
    use sleepy_app::render::pages::{
        show_view_switcher, show_week_page, WeekPageAction, WeekPageContext,
    };
    use sleepy_app::screens::schedule::topbar::ViewMode;
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;
    use sleepy_app::theme::type_scale::{font_size, line_height, TypeToken};
    use sleepy_core::model::Course;

    const TJ: &str = sleepy_core::time_table::DEFAULT_TIME_JSON;

    fn course(id: i64, day: i32) -> Course {
        Course {
            id,
            day,
            start_node: 1,
            step: 1,
            start_week: 1,
            end_week: 20,
            course_name: format!("课{id}"),
            ..Course::default()
        }
    }

    fn ctx() -> Context {
        let c = Context::default();
        install_fonts(&c);
        c
    }

    fn base_input() -> RawInput {
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 1200.0),
            )),
            ..Default::default()
        }
    }

    #[test]
    fn week_page_renders_day_headers_and_course_names() {
        let c = ctx();
        let scheme = light_scheme();
        let courses = [course(1, 1), course(2, 3)];
        let mut output = c.run_ui(base_input(), |ui| {
            show_week_page(
                ui,
                &scheme,
                &courses,
                &[1, 2, 3],
                Some(TJ),
                &[],
                1.0,
                1.0,
                false,
                "days",
                false,
                false,
                &WeekPageContext::default(),
                |_| 0xFFE57373,
            );
        });
        output.textures_delta.clear();
        let texts: Vec<String> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(texts.iter().any(|t| t == "周一"), "日头周一: {texts:?}");
        assert!(texts.iter().any(|t| t == "周三"), "日头周三");
        assert!(texts.iter().any(|t| t == "课1"), "LessonRow 课名独立文本");
        // node 模式侧栏 = shortNodeString "1-1节"(基线 :2517), 不是 "课名 · 时间" 拼串。
        assert!(
            texts.iter().any(|t| t == "1-1节"),
            "node 侧栏节次串: {texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t.contains(" · 08:00")),
            "禁旧拼串文案"
        );
        // WeekStrip 胶囊课数 chip(:2100 course_count_format)。
        assert!(
            texts.iter().any(|t| t == "1 门"),
            "WeekStrip 课数 chip: {texts:?}"
        );
    }

    #[test]
    fn week_page_time_mode_side_label_folds_after_hyphen() {
        // displayMode=="time" 且作息非空白 → "08:00-\n08:45"(:2497-2513)。
        let c = ctx();
        let scheme = light_scheme();
        let courses = [course(1, 1)];
        let wctx = WeekPageContext {
            display_mode: "time".into(),
            ..Default::default()
        };
        let mut output = c.run_ui(base_input(), |ui| {
            show_week_page(
                ui,
                &scheme,
                &courses,
                &[1],
                Some(TJ),
                &[],
                1.0,
                1.0,
                false,
                "days",
                false,
                false,
                &wctx,
                |_| 0xFFE57373,
            );
        });
        output.textures_delta.clear();
        let texts: Vec<String> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            texts.iter().any(|t| t.starts_with("08:00-\n")),
            "time 侧栏折行: {texts:?}"
        );
    }

    #[test]
    fn week_page_click_emits_course_id() {
        let c = ctx();
        let scheme = light_scheme();
        let courses = [course(7, 1)];
        let mut warm = c.run_ui(base_input(), |ui| {
            show_week_page(
                ui,
                &scheme,
                &courses,
                &[1],
                Some(TJ),
                &[],
                1.0,
                1.0,
                false,
                "days",
                false,
                false,
                &WeekPageContext::default(),
                |_| 0xFFE57373,
            );
        });
        warm.textures_delta.clear();
        let mut first = c.run_ui(base_input(), |ui| {
            show_week_page(
                ui,
                &scheme,
                &courses,
                &[1],
                Some(TJ),
                &[],
                1.0,
                1.0,
                false,
                "days",
                false,
                false,
                &WeekPageContext::default(),
                |_| 0xFFE57373,
            );
        });
        first.textures_delta.clear();
        let pos = first
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.job.text.contains("课7") => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .expect("课程文本");
        let press = RawInput {
            events: vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::default(),
                },
            ],
            ..base_input()
        };
        let mut mid = c.run_ui(press, |ui| {
            show_week_page(
                ui,
                &scheme,
                &courses,
                &[1],
                Some(TJ),
                &[],
                1.0,
                1.0,
                false,
                "days",
                false,
                false,
                &WeekPageContext::default(),
                |_| 0xFFE57373,
            );
        });
        mid.textures_delta.clear();
        let release = RawInput {
            events: vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::default(),
            }],
            ..base_input()
        };
        let mut clicked = None;
        let mut out = c.run_ui(release, |ui| {
            clicked = show_week_page(
                ui,
                &scheme,
                &courses,
                &[1],
                Some(TJ),
                &[],
                1.0,
                1.0,
                false,
                "days",
                false,
                false,
                &WeekPageContext::default(),
                |_| 0xFFE57373,
            );
        });
        out.textures_delta.clear();
        assert_eq!(
            clicked,
            Some(WeekPageAction::OpenDetail(7)),
            "轻点发射详情出口"
        );
    }

    #[test]
    fn week_strip_today_cell_uses_primary_container() {
        // DaySummaryCell(:2071): 今日 primaryContainer 底, 其余 surfaceContainer。
        let c = ctx();
        let scheme = light_scheme();
        let courses = [course(1, 1)];
        // startDate 2026-12-14(周一) + week 1 + day 1 = 2026-12-14 = today。
        let wctx = WeekPageContext {
            start_date: "2026-12-14".into(),
            current_week: 1,
            today: NaiveDate::from_ymd_opt(2026, 12, 14).unwrap(),
            ..Default::default()
        };
        let mut out = c.run_ui(base_input(), |ui| {
            show_week_page(
                ui,
                &scheme,
                &courses,
                &[1, 2],
                Some(TJ),
                &[],
                1.0,
                1.0,
                false,
                "days",
                false,
                false,
                &wctx,
                |_| 0xFFE57373,
            );
        });
        out.textures_delta.clear();
        assert!(
            out.shapes.iter().any(|s| match &s.shape {
                Shape::Rect(r) => r.fill == scheme.primary_container,
                _ => false,
            }),
            "今日胶囊 primaryContainer"
        );
        // 日卡头部带今天后缀(:2331); 后缀按 aapt2 处理后取值, 无前导空格。
        assert!(
            out.shapes.iter().any(|s| match &s.shape {
                Shape::Text(t) => t.galley.job.text == "周一· 今天",
                _ => false,
            }),
            "日头今天后缀"
        );
    }

    #[test]
    fn week_strip_day_label_uses_day_label_token() {
        // DaySummaryCell(:2080): style = SleepyTextStyle.dayLabel(),
        // size 13sp/line 18sp(fontWeight SemiBold)。桌面经 type_scale::TypeToken::DayLabel
        // 接线, 断言渲染出的日期文字字号/行高与该档一致, 而非散落字面量。
        let c = ctx();
        let scheme = light_scheme();
        let courses = [course(1, 2)];
        let wctx = WeekPageContext {
            start_date: "2026-12-14".into(),
            current_week: 1,
            today: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
            ..Default::default()
        };
        let mut out = c.run_ui(base_input(), |ui| {
            show_week_page(
                ui,
                &scheme,
                &courses,
                &[1, 2],
                Some(TJ),
                &[],
                1.0,
                1.0,
                false,
                "days",
                false,
                false,
                &wctx,
                |_| 0xFFE57373,
            );
        });
        out.textures_delta.clear();
        let day_label = out.shapes.iter().find_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.job.text == "周二" => Some(t.galley.clone()),
            _ => None,
        });
        let galley = day_label.expect("未找到周二日期标签文字");
        let section = &galley.job.sections[0];
        assert_eq!(
            section.format.font_id.size,
            font_size(TypeToken::DayLabel),
            "字号须取 DayLabel 档"
        );
        assert_eq!(
            section.format.line_height,
            Some(line_height(TypeToken::DayLabel)),
            "行高须取 DayLabel 档"
        );
    }

    #[test]
    fn week_day_card_empty_day_shows_trimmed_no_class_text() {
        // DetailDayCard(:2337-2342): 空日文案 = no_course_today.trimStart(' ','·','・') = "无课程";
        // 空日卡底 surfaceContainerLow(:2320)。
        let c = ctx();
        let scheme = light_scheme();
        let mut out = c.run_ui(base_input(), |ui| {
            show_week_page(
                ui,
                &scheme,
                &[],
                &[1],
                Some(TJ),
                &[],
                1.0,
                1.0,
                false,
                "days",
                false,
                false,
                &WeekPageContext::default(),
                |_| 0xFFE57373,
            );
        });
        out.textures_delta.clear();
        let texts: Vec<String> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            texts.iter().any(|t| t == "无课程"),
            "空日文案已 trimStart: {texts:?}"
        );
        assert!(
            out.shapes.iter().any(|s| match &s.shape {
                Shape::Rect(r) => r.fill == scheme.surface_container_low,
                _ => false,
            }),
            "空日卡 surfaceContainerLow"
        );
    }

    #[test]
    fn week_day_card_conflict_row_splits_lanes_with_hairline() {
        // DetailDayCard(:2348-2410): laneCount>1 并排 + 0.5dp 竖分隔线(onSurface×hairline)。
        let c = ctx();
        let scheme = light_scheme();
        let mut a = course(1, 1);
        a.group_id = "ga".into();
        let mut b = course(2, 1);
        b.group_id = "gb".into();
        let courses = [a, b]; // 同 day 同 startNode/step → 冲突两栏
        let mut out = c.run_ui(base_input(), |ui| {
            show_week_page(
                ui,
                &scheme,
                &courses,
                &[1],
                Some(TJ),
                &[],
                1.0,
                1.0,
                false,
                "days",
                false,
                false,
                &WeekPageContext::default(),
                |_| 0xFFE57373,
            );
        });
        out.textures_delta.clear();
        let hairline = sleepy_app::theme::mode::alpha::HAIRLINE;
        let expect = egui::Color32::from_rgba_unmultiplied(
            scheme.on_surface.r(),
            scheme.on_surface.g(),
            scheme.on_surface.b(),
            (hairline * 255.0).round() as u8,
        );
        assert!(
            out.shapes.iter().any(|s| match &s.shape {
                Shape::LineSegment { stroke, .. } => {
                    (stroke.width - 0.5).abs() < 0.01 && stroke.color == expect
                }
                _ => false,
            }),
            "冲突栏 0.5dp 发丝竖线"
        );
        // 两门课名都上屏(不丢课)。
        let texts: Vec<String> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            texts.iter().any(|t| t == "课1") && texts.iter().any(|t| t == "课2"),
            "两栏课名均在: {texts:?}"
        );
    }

    #[test]
    fn view_switcher_classic_has_track_and_thumb_structure() {
        // 基线 SegmentedSwitcher.kt:217-220/:262/:370-383: 经典轨 surfaceContainer
        // 圆角 14, 内缩 horizontal 4 / vertical 4, 高 44; thumb = secondaryContainer
        // 圆角 12, 宽 = (轨内宽/count), 落选中段; 未选字 onSurfaceVariant,
        // 选中字 onSecondaryContainer。桌面旧实现是裸 selectable_label, 结构缺。
        let c = ctx();
        let scheme = light_scheme();
        let mut out = c.run_ui(base_input(), |ui| {
            show_view_switcher(ui, &scheme, ViewMode::Cards, false);
        });
        out.textures_delta.clear();
        let rects: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Rect(r) => Some(r),
                _ => None,
            })
            .collect();
        let track = rects
            .iter()
            .find(|r| r.fill == scheme.surface_container && r.corner_radius.nw == 14)
            .unwrap_or_else(|| {
                panic!(
                    "经典轨 surfaceContainer r14: {:?}",
                    rects
                        .iter()
                        .map(|r| (r.fill, r.corner_radius.nw, r.rect))
                        .collect::<Vec<_>>()
                )
            });
        assert!(
            (track.rect.height() - 44.0).abs() < 0.5,
            "经典槽高 44: {}",
            track.rect.height()
        );
        assert!(
            (track.rect.min.x - 16.0).abs() < 0.5,
            "外层水平 16: {}",
            track.rect.min.x
        );
        let thumb = rects
            .iter()
            .find(|r| r.fill == scheme.secondary_container && r.corner_radius.nw == 12)
            .expect("thumb secondaryContainer r12");
        let inner_w = track.rect.width() - 8.0; // horizontalInset 4×2
        assert!(
            (thumb.rect.width() - inner_w / 2.0).abs() < 0.5,
            "thumb 宽 = 内宽/2"
        );
        // Cards 选中 = 第二段。
        let seg2_center = track.rect.min.x + 4.0 + inner_w * 0.75;
        assert!(
            (thumb.rect.center().x - seg2_center).abs() < 0.5,
            "thumb 落第二段: thumb {} vs {}",
            thumb.rect.center().x,
            seg2_center
        );
        assert!(
            (thumb.rect.height() - (44.0 - 8.0)).abs() < 0.5,
            "thumb 高 = 44-2×4"
        );
        // 字色: 选中(网格) onSecondaryContainer, 未选(周视图) onSurfaceVariant。
        let texts: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some(t),
                _ => None,
            })
            .collect();
        let full = texts
            .iter()
            .find(|t| t.galley.job.text == "周视图")
            .expect("Full 标签");
        let cards = texts
            .iter()
            .find(|t| t.galley.job.text == "网格")
            .expect("Cards 标签");
        assert_eq!(
            full.galley.job.sections[0].format.color,
            scheme.on_surface_variant
        );
        assert_eq!(
            cards.galley.job.sections[0].format.color,
            scheme.on_secondary_container
        );
    }

    #[test]
    fn view_switcher_glass_uses_pill_track_and_32_optical_seat() {
        // 基线玻璃轨: RoundedCornerShape(50) 胶囊, surfaceContainerHigh,
        // horizontalInset 0 / verticalInset 2, visualHeight>=32, 光学档
        // occupiedHeight=32(ScheduleScreen.kt:344); thumb 胶囊 secondaryContainer。
        let c = ctx();
        let scheme = light_scheme();
        let mut out = c.run_ui(base_input(), |ui| {
            show_view_switcher(ui, &scheme, ViewMode::Full, true);
        });
        out.textures_delta.clear();
        let rects: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Rect(r) => Some(r),
                _ => None,
            })
            .collect();
        let track = rects
            .iter()
            .find(|r| r.fill == scheme.surface_container_high)
            .unwrap_or_else(|| {
                panic!(
                    "玻璃轨 surfaceContainerHigh: {:?}",
                    rects.iter().map(|r| r.fill).collect::<Vec<_>>()
                )
            });
        assert!(
            track.rect.height() >= 31.5 && track.rect.height() <= 32.5,
            "光学档 32: {}",
            track.rect.height()
        );
        assert!(
            track.corner_radius.nw >= (track.rect.height() / 2.0) as u8,
            "胶囊圆角 50%"
        );
        let thumb = rects
            .iter()
            .find(|r| r.fill == scheme.secondary_container)
            .expect("玻璃 thumb secondaryContainer");
        // horizontalInset 0 → thumb 宽 = 轨宽/2, lensInset 2 → 宽再收 4。
        assert!((thumb.rect.width() - (track.rect.width() / 2.0 - 4.0)).abs() < 0.5);
        assert!(
            (thumb.rect.height() - (track.rect.height() - 4.0)).abs() < 0.5,
            "verticalInset 2×2"
        );
        let seg1_center = track.rect.min.x + track.rect.width() * 0.25;
        assert!(
            (thumb.rect.center().x - seg1_center).abs() < 0.5,
            "Full 选中第一段"
        );
    }

    #[test]
    fn two_column_panels_use_outer_12_and_column_10_padding() {
        // 基线 CourseTableView.kt: 两栏外层 Row .padding(sd(12f))(:2193) +
        // DayColumn .padding(sd(10f))(:2276); 单栏面板 .padding(sd(12f))(:2225)。
        // 旧消费线把单栏 12 喂给两栏栏内, 且缺外层 12 边距。
        let c = ctx();
        let scheme = light_scheme();
        let courses = [course(1, 1)];
        let mut two = c.run_ui(base_input(), |ui| {
            show_week_page(
                ui,
                &scheme,
                &courses,
                &[1, 2],
                Some(TJ),
                &[],
                1.0,
                1.0,
                true,
                "days",
                false,
                false,
                &WeekPageContext::default(),
                |_| 0xFFE57373,
            );
        });
        two.textures_delta.clear();
        // 日头有多处(WeekStrip 居中 + 日卡左对齐); 日卡日头 x = 外层12+栏内10+卡内10。
        let xs_two: Vec<f32> = two
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.job.text == "周一" => Some(t.pos.x),
                _ => None,
            })
            .collect();
        assert!(
            xs_two.iter().any(|x| (x - 32.0).abs() < 0.5),
            "两栏日卡日头 x=12+10+10: {xs_two:?}"
        );

        let mut one = c.run_ui(base_input(), |ui| {
            show_week_page(
                ui,
                &scheme,
                &courses,
                &[1],
                Some(TJ),
                &[],
                1.0,
                1.0,
                false,
                "days",
                false,
                false,
                &WeekPageContext::default(),
                |_| 0xFFE57373,
            );
        });
        one.textures_delta.clear();
        let xs_one: Vec<f32> = one
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.job.text == "周一" => Some(t.pos.x),
                _ => None,
            })
            .collect();
        assert!(
            xs_one.iter().any(|x| (x - 22.0).abs() < 0.5),
            "单栏日卡日头 x=12+10: {xs_one:?}"
        );
    }

    #[test]
    fn view_switcher_paints_two_labels_and_emits_switch() {
        let c = ctx();
        let mut first = c.run_ui(base_input(), |ui| {
            show_view_switcher(ui, &light_scheme(), ViewMode::Cards, false);
        });
        first.textures_delta.clear();
        let texts: Vec<String> = first
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(texts.iter().any(|t| t == "周视图"), "Full 标签: {texts:?}");
        assert!(texts.iter().any(|t| t == "网格"), "Cards 标签");
        // 点 Full → 返回 Full(会话态切换, 宿主不写 prefs)。
        let pos = first
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.job.text == "周视图" => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .unwrap();
        let press = RawInput {
            events: vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::default(),
                },
            ],
            ..base_input()
        };
        let mut mid = c.run_ui(press, |ui| {
            show_view_switcher(ui, &light_scheme(), ViewMode::Cards, false);
        });
        mid.textures_delta.clear();
        let release = RawInput {
            events: vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::default(),
            }],
            ..base_input()
        };
        let mut picked = None;
        let mut out = c.run_ui(release, |ui| {
            picked = show_view_switcher(ui, &light_scheme(), ViewMode::Cards, false);
        });
        out.textures_delta.clear();
        assert_eq!(picked, Some(ViewMode::Full));
    }
}
