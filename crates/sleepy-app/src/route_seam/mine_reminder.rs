//! 提醒页读写设置、装载课表预览并处理页面动作。
use crate::{ShellApp, Subpage};
use sleepy_app::desktop::notify::{DesktopNotification, NotificationSink};
use sleepy_app::desktop::platform::notify::NotifyRustSink;
use sleepy_app::desktop::reminder::{ReminderGates, CHANNEL_BEFORE_CLASS};
use sleepy_app::render::settings::{show_reminder_page_with_table_card, BeforeClassState};
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::mine::model::MineRoute;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::mine::settings::reminder::{
    attention_visible, build_before_class_preview_text_locale, class_dnd_toggle,
    desktop_reliability_snapshot, find_next_class, ClassDndOutcome, DateRuleChoices,
    ReminderCourseInput, ReminderDayPreview, ReminderGatesSnapshot, ReminderSchedulePreview,
};
use sleepy_app::screens::mine::settings::reminder::{
    build_daily_preview_text_locale, DailyReminderChoices,
};
use sleepy_app::theme::palette::WakeUpColorScheme;

fn schedule_preview(app: &mut ShellApp) -> Option<ReminderSchedulePreview> {
    let now = app.data_now();
    let today = now.date();
    let tomorrow = today.succ_opt()?;
    let tables = app.repo.get_all_tables();
    let mut courses = app.repo.get_all_courses();
    let selected = sleepy_app::widgets::instance_data::select_current_table(
        &tables,
        &courses,
        app.repo.prefs().get_current_table_id(),
    )?;
    let period = selected
        .period_table_id
        .and_then(|id| app.repo.get_period(id));
    let table = selected.hydrated_with(period.as_ref(), today);
    courses.retain(|course| course.table_id == table.id);
    courses.sort_by_key(|course| (course.day, course.start_node, course.start_week));
    if courses.is_empty() {
        return None;
    }
    let transfers = app.repo.prefs_mut().get_holiday_transfers(table.id);
    let nodes = sleepy_core::time_table::parse_nodes(&table.time_json);
    let courses_on = |date| {
        sleepy_core::prefs::holiday::courses_for_date(
            date,
            &table.start_date,
            table.max_week,
            &courses,
            &transfers,
        )
        .into_iter()
        .map(|course| ReminderCourseInput {
            course_name: course.course_name,
            teacher: course.teacher,
            room: course.room,
            start_node: course.start_node,
            own_time: course.own_time,
            start_time: course.start_time,
        })
        .collect::<Vec<_>>()
    };
    Some(ReminderSchedulePreview {
        today: ReminderDayPreview::from_courses(today, courses_on(today), &nodes),
        tomorrow: ReminderDayPreview::from_courses(tomorrow, courses_on(tomorrow), &nodes),
        next_class: find_next_class(today, now.time(), table.max_week, courses_on, &nodes),
    })
}

fn test_notification() -> DesktopNotification {
    let body = resolve_string("reminder_fluid_test_room");
    DesktopNotification {
        agenda_date: None,
        id: 0,
        channel: CHANNEL_BEFORE_CLASS,
        title: resolve_string("reminder_fluid_test_course"),
        expanded: body.clone(),
        body,
        ongoing: false,
    }
}

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    paint_with_sink(app, ui, scheme, settings_style, &mut NotifyRustSink::new());
}

fn paint_with_sink(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    sink: &mut impl NotificationSink,
) {
    // 与页面的 remember 生命周期一致。离开页面再进入时重新读取课表和输入值。
    let language = app.repo.prefs().get_language();
    let id = ui.scope_id().with("before_class_state");
    let frame = ui.ctx().cumulative_frame_nr();
    let saved = ui
        .ctx()
        .data(|data| data.get_temp::<(u64, String, BeforeClassState)>(id));
    let mut before = match saved {
        Some((last, lang, mut state)) if frame.saturating_sub(last) <= 1 => {
            if lang != language {
                // 语言变了: 只重新生成预览文字, 不丢弃倒计时/下拉菜单会话等
                // 用户正在编辑的其他状态。
                let preview = schedule_preview(app)
                    .as_ref()
                    .map(|p| build_before_class_preview_text_locale(p, &language))
                    .unwrap_or_else(|| "reminder_before_class_preview".into());
                state.set_preview(preview);
            }
            state
        }
        _ => {
            let preview = schedule_preview(app)
                .as_ref()
                .map(|p| build_before_class_preview_text_locale(p, &language))
                .unwrap_or_else(|| "reminder_before_class_preview".into());
            BeforeClassState::new(
                app.repo.prefs().get_before_class_minutes(),
                app.repo.prefs().get_before_class_fluid_primary(),
                preview,
            )
        }
    };
    let daily_id = ui.scope_id().with("daily_preview_state");
    let daily_saved = ui
        .ctx()
        .data(|data| data.get_temp::<(u64, String, String, String)>(daily_id));
    let (today_preview, tomorrow_preview) = match daily_saved {
        Some((last, lang, today, tomorrow))
            if frame.saturating_sub(last) <= 1 && lang == language =>
        {
            (today, tomorrow)
        }
        _ => {
            let preview = schedule_preview(app);
            let today = preview
                .as_ref()
                .map(|p| {
                    build_daily_preview_text_locale(
                        &p.today,
                        "reminder_preview_today_date",
                        &language,
                    )
                })
                .unwrap_or_else(|| "reminder_daily_today_preview".into());
            let tomorrow = preview
                .as_ref()
                .map(|p| {
                    build_daily_preview_text_locale(
                        &p.tomorrow,
                        "reminder_preview_tomorrow_date",
                        &language,
                    )
                })
                .unwrap_or_else(|| "reminder_tomorrow_preview".into());
            (today, tomorrow)
        }
    };
    ui.ctx().data_mut(|data| {
        data.insert_temp(
            daily_id,
            (
                frame,
                language.clone(),
                today_preview.clone(),
                tomorrow_preview.clone(),
            ),
        )
    });
    let prefs = app.repo.prefs();
    let enabled = prefs.is_holiday_reminder_rules_enabled();
    let date_defaults = DateRuleChoices {
        public_holiday: prefs.is_holiday_reminder_public_holiday_enabled(),
        transfer_holiday: prefs.is_holiday_reminder_transfer_holiday_enabled(),
        makeup_workday: prefs.is_holiday_reminder_makeup_workday_enabled(),
        ordinary_weekend: prefs.is_holiday_reminder_ordinary_weekend_enabled(),
    };
    let mut choices = date_defaults;
    let daily_defaults = DailyReminderChoices {
        today_enabled: prefs.is_today_reminder_enabled(),
        tomorrow_enabled: prefs.is_tomorrow_reminder_enabled(),
        today_time: prefs.get_daily_reminder_time(),
        tomorrow_time: prefs.get_tomorrow_reminder_time(),
    };
    let mut daily_choices = daily_defaults.clone();
    let original = ReminderGates::read(prefs);
    let primary = prefs.get_before_class_fluid_primary();
    before.primary.clone_from(&primary);
    let fluid = prefs.is_before_class_fluid_enabled();
    let mut gates = ReminderGatesSnapshot {
        master_enabled: original.master_enabled,
        before_class_enabled: original.before_class_enabled,
        fluid_enabled: fluid,
        daily_enabled: original.daily_group_enabled,
        date_rules_enabled: enabled,
        class_dnd_enabled: prefs.is_class_dnd_enabled(),
    };
    let class_dnd_before = gates.class_dnd_enabled;
    let reliability = desktop_reliability_snapshot();
    // :620 attention = snapshot 存在且(!notif || !exactAlarm); 桌面没有真实探测
    // 出的 (bool, bool) 快照(reliability 两项分别是 Unknown/NotApplicable, 不是
    // 已知的真或假), 按 :620 语义等价于安卓"探测未完成"传 None, 而不是写死 false。
    let attention = attention_visible(None);
    let clicked = sleepy_app::render::settings::with_settings_page_insets(
        ui,
        sleepy_app::render::settings::REMINDER_PAGE_MARGIN,
        |ui| {
            show_reminder_page_with_table_card(
                ui,
                scheme,
                settings_style,
                &mut gates,
                attention,
                &mut choices,
                &mut before,
                &mut daily_choices,
                &today_preview,
                &tomorrow_preview,
                &reliability,
                |ui, master| {
                    super::table_reminder::paint_card(app, ui, scheme, settings_style, master)
                },
            )
        },
    );
    let prefs = app.repo.prefs_mut();
    if gates.master_enabled != original.master_enabled {
        prefs.set_reminder_enabled(gates.master_enabled);
    }
    if gates.before_class_enabled != original.before_class_enabled {
        prefs.set_before_class_enabled(gates.before_class_enabled);
    }
    if gates.daily_enabled != original.daily_group_enabled {
        prefs.set_daily_reminder_enabled(gates.daily_enabled);
    }
    if gates.class_dnd_enabled != class_dnd_before {
        // 桌面没有系统勿扰授权页(:1199-1215 对位), 恒以 granted=true 调用,
        // 开关直接写真实设置, 只影响本应用通知静音。
        if let ClassDndOutcome::Persist(on) = class_dnd_toggle(gates.class_dnd_enabled, true) {
            prefs.set_class_dnd_enabled(on);
        }
    }
    if daily_choices.today_enabled != daily_defaults.today_enabled {
        prefs.set_today_reminder_enabled(daily_choices.today_enabled);
    }
    if daily_choices.tomorrow_enabled != daily_defaults.tomorrow_enabled {
        prefs.set_tomorrow_reminder_enabled(daily_choices.tomorrow_enabled);
    }
    if daily_choices.today_time != daily_defaults.today_time {
        prefs.set_daily_reminder_time(&daily_choices.today_time);
    }
    if daily_choices.tomorrow_time != daily_defaults.tomorrow_time {
        prefs.set_tomorrow_reminder_time(&daily_choices.tomorrow_time);
    }
    if let Some(mode) = before.mode_change.take() {
        prefs.set_before_class_mode(mode);
    }
    if before.primary != primary {
        prefs.set_before_class_fluid_primary(&before.primary);
    }
    if let Some(minutes) = before.take_due_minutes(ui.ctx()) {
        prefs.set_before_class_minutes(minutes);
    }
    if clicked == Some("reminder_fluid_test_button") {
        before.test_failed = sink.show(&test_notification()).is_err();
        ui.ctx().request_repaint();
    }
    ui.ctx()
        .data_mut(|data| data.insert_temp(id, (frame, language.clone(), before)));
    if gates.date_rules_enabled != enabled {
        prefs.set_holiday_reminder_rules_enabled(gates.date_rules_enabled);
    }
    if choices.public_holiday != date_defaults.public_holiday {
        prefs.set_holiday_reminder_public_holiday_enabled(choices.public_holiday);
    }
    if choices.transfer_holiday != date_defaults.transfer_holiday {
        prefs.set_holiday_reminder_transfer_holiday_enabled(choices.transfer_holiday);
    }
    if choices.makeup_workday != date_defaults.makeup_workday {
        prefs.set_holiday_reminder_makeup_workday_enabled(choices.makeup_workday);
    }
    if choices.ordinary_weekend != date_defaults.ordinary_weekend {
        prefs.set_holiday_reminder_ordinary_weekend_enabled(choices.ordinary_weekend);
    }
    if clicked == Some("reminder_date_rules_advanced_button") {
        app.push_subpage(Subpage::Mine(MineRoute::Holiday));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{install_fonts, AppPrefs, JsonFilePrefs, UiStyle};
    use sleepy_app::render::settings::{SWITCH_TRACK_H_DP, SWITCH_TRACK_W_DP};

    const PANE_W: f32 = 412.0;

    fn reminder_app() -> ShellApp {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        )
    }

    fn base_input() -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1280.0, 1400.0),
            )),
            ..Default::default()
        }
    }

    fn new_ctx() -> egui::Context {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        // 关掉淡入动画: Modal 首帧(弹窗刚打开那一帧)否则还处于淡入过程,
        // 颜色带透明度, 后续用该帧输出做断言/取色会不稳。
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        ctx
    }

    #[derive(Default)]
    struct TestSink(Vec<DesktopNotification>);

    impl NotificationSink for TestSink {
        fn show(&mut self, notification: &DesktopNotification) -> Result<(), String> {
            self.0.push(notification.clone());
            Ok(())
        }
    }

    fn paint_reminder_page(
        app: &mut ShellApp,
        ctx: &egui::Context,
        scheme: &sleepy_app::theme::palette::WakeUpColorScheme,
        style: sleepy_app::screens::mine::settings::layout::SettingsStyle,
        input: egui::RawInput,
    ) -> egui::FullOutput {
        paint_with_notifications(app, ctx, scheme, style, input, &mut TestSink::default())
    }

    fn paint_with_notifications(
        app: &mut ShellApp,
        ctx: &egui::Context,
        scheme: &WakeUpColorScheme,
        style: SettingsStyle,
        input: egui::RawInput,
        sink: &mut TestSink,
    ) -> egui::FullOutput {
        let pane = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(PANE_W, 1200.0));
        let mut out = ctx.run_ui(input, |ui| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
                ui.set_clip_rect(pane);
                paint_with_sink(app, ui, scheme, style, sink);
            });
        });
        out.textures_delta.clear();
        out
    }

    fn text_pos(shapes: &[egui::epaint::ClippedShape], text: &str) -> egui::Pos2 {
        shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.job.text == text => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("文案 {text:?} 未上屏"))
    }

    fn switches(shapes: &[egui::epaint::ClippedShape]) -> Vec<egui::Pos2> {
        shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(r)
                    if (r.rect.width() - SWITCH_TRACK_W_DP).abs() < 0.6
                        && (r.rect.height() - SWITCH_TRACK_H_DP).abs() < 0.6 =>
                {
                    Some(r.rect.center())
                }
                _ => None,
            })
            .collect()
    }

    fn click_at(pos: egui::Pos2) -> egui::RawInput {
        egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base_input()
        }
    }

    fn has_text(frame: &egui::FullOutput, expected: &str) -> bool {
        frame.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == expected))
    }

    #[test]
    fn master_and_before_class_switches_persist_and_gate_content() {
        let mut app = reminder_app();
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let off = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());
        assert!(!has_text(&off, "每节课前提醒"));
        paint_reminder_page(
            &mut app,
            &ctx,
            &scheme,
            style,
            click_at(switches(&off.shapes)[0]),
        );
        let collapsed = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());
        assert!(has_text(&collapsed, "每节课前提醒"));
        assert!(!has_text(&collapsed, "提前"));
        assert!(app.repo.prefs().is_reminder_enabled());
        let toggle = switches(&collapsed.shapes)[1];
        paint_reminder_page(&mut app, &ctx, &scheme, style, click_at(toggle));
        assert!(app.repo.prefs().is_before_class_enabled());
        let expanded = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());
        assert!(has_text(&expanded, "提前"));
        assert!(has_text(
            &expanded,
            &resolve_string("reminder_before_class_preview")
        ));
        assert!(!has_text(&expanded, "胶囊主显示内容"));
        paint_reminder_page(&mut app, &ctx, &scheme, style, click_at(toggle));
        assert!(!app.repo.prefs().is_before_class_enabled());
        paint_reminder_page(
            &mut app,
            &ctx,
            &scheme,
            style,
            click_at(switches(&off.shapes)[0]),
        );
        assert!(!app.repo.prefs().is_reminder_enabled());
    }

    fn replace_minutes(time: f64, text: &str) -> egui::RawInput {
        let mut input = base_input();
        input.time = Some(time);
        for pressed in [true, false] {
            input.events.push(egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            });
        }
        input.events.push(egui::Event::Paste(text.to_owned()));
        input
    }

    #[test]
    fn minutes_filter_and_debounce_write_only_the_latest_valid_edit() {
        let mut app = reminder_app();
        app.repo.prefs_mut().set_reminder_enabled(true);
        app.repo.prefs_mut().set_before_class_enabled(true);
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let draw =
            |app: &mut ShellApp, input| paint_reminder_page(app, &ctx, &scheme, style, input);
        let frame = draw(&mut app, base_input());
        draw(&mut app, click_at(text_pos(&frame.shapes, "10")));
        draw(&mut app, replace_minutes(1.0, "35"));
        draw(&mut app, replace_minutes(1.3, "4x2"));
        let at = |time| egui::RawInput {
            time: Some(time),
            ..base_input()
        };
        let pending = draw(&mut app, at(1.79));
        assert!(has_text(&pending, "42"));
        assert_eq!(app.repo.prefs().get_before_class_minutes(), 10);
        draw(&mut app, at(1.81));
        assert_eq!(app.repo.prefs().get_before_class_minutes(), 42);
        draw(&mut app, replace_minutes(2.0, "1000"));
        let rejected = draw(&mut app, at(2.6));
        assert!(has_text(&rejected, "42"));
        assert_eq!(app.repo.prefs().get_before_class_minutes(), 42);
        draw(&mut app, replace_minutes(3.0, "0"));
        draw(&mut app, at(3.51));
        assert_eq!(app.repo.prefs().get_before_class_minutes(), 1);
        draw(&mut app, replace_minutes(4.0, "25"));
        draw(&mut app, replace_minutes(4.2, "abc"));
        draw(&mut app, at(4.8));
        assert_eq!(app.repo.prefs().get_before_class_minutes(), 1);
    }

    // ReminderScreen.kt:679-713 分钟标签与输入框共用行中线, 标签不应偏上。
    #[test]
    fn before_class_minutes_label_centers_with_edit_box() {
        let mut app = reminder_app();
        app.repo.prefs_mut().set_reminder_enabled(true);
        app.repo.prefs_mut().set_before_class_enabled(true);
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let frame = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());
        let label = text_pos(
            &frame.shapes,
            &resolve_string("reminder_before_minutes_label"),
        );
        let value = text_pos(&frame.shapes, "10");
        assert!(
            (label.y - value.y).abs() <= 1.0,
            "分钟标签中心与输入框中心相差应不超过1: 标签 {}, 输入框 {}",
            label.y,
            value.y
        );
    }

    #[test]
    fn mode_and_each_primary_choice_persist_and_test_posts_one_ordinary_notification() {
        let mut app = reminder_app();
        app.repo.prefs_mut().set_reminder_enabled(true);
        app.repo.prefs_mut().set_before_class_enabled(true);
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let draw =
            |app: &mut ShellApp, input| paint_reminder_page(app, &ctx, &scheme, style, input);
        let frame = draw(&mut app, base_input());
        // 分段选择器按字绘制标签。
        draw(&mut app, click_at(text_pos(&frame.shapes, "流")));
        assert_eq!(app.repo.prefs().get_before_class_mode(), "fluid");
        assert!(!app.repo.prefs().is_before_class_banner_enabled());
        let mut current = "上课地点";
        for (id, label) in [
            ("name", "课程名称"),
            ("time", "上课时间"),
            ("room", "上课地点"),
            ("countdown", "倒计时"),
        ] {
            let frame = draw(&mut app, base_input());
            assert!(has_text(&frame, "实验"));
            draw(&mut app, click_at(text_pos(&frame.shapes, current)));
            draw(&mut app, base_input());
            let menu = draw(&mut app, base_input());
            draw(&mut app, click_at(text_pos(&menu.shapes, label)));
            assert_eq!(app.repo.prefs().get_before_class_fluid_primary(), id);
            assert!(app.repo.prefs().is_before_class_fluid_enabled());
            current = label;
        }
        let frame = draw(&mut app, base_input());
        let mut sink = TestSink::default();
        paint_with_notifications(
            &mut app,
            &ctx,
            &scheme,
            style,
            click_at(text_pos(&frame.shapes, "流体云测试")),
            &mut sink,
        );
        assert_eq!(sink.0.len(), 1);
        assert_eq!(sink.0[0].title, "测试课程");
        assert_eq!(sink.0[0].body, "测试地点");
        assert!(!sink.0[0].ongoing);
        draw(&mut app, click_at(text_pos(&frame.shapes, "横")));
        assert!(app.repo.prefs().is_before_class_banner_enabled());
        assert!(!app.repo.prefs().is_before_class_fluid_enabled());
        assert_eq!(
            app.repo.prefs().get_before_class_fluid_primary(),
            "countdown"
        );
        let banner = draw(&mut app, base_input());
        assert!(!has_text(&banner, "流体云测试"));
        assert!(!has_text(&banner, "胶囊主显示内容"));
    }

    #[test]
    fn preview_reads_the_next_course_from_the_selected_table() {
        use sleepy_core::migration::database::{CourseDao, SqliteDaos};
        use sleepy_core::model::{Course, TimeTable};
        let mut app = reminder_app();
        let monday = chrono::NaiveDate::from_ymd_opt(2026, 9, 7).unwrap();
        app.test_now = monday.and_hms_opt(9, 0, 0);
        let table_id = app
            .repo
            .insert_table(TimeTable {
                name: "测试课表".into(),
                start_date: monday.to_string(),
                max_week: 16,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                ..TimeTable::default()
            })
            .unwrap();
        app.repo.prefs_mut().set_current_table_id(table_id);
        for (name, time) in [("已开始", "08:00"), ("数据结构", "10:15")] {
            CourseDao::insert(
                &mut SqliteDaos::new(app.repo.connection()),
                Course {
                    table_id,
                    course_name: name.into(),
                    room: "A202".into(),
                    day: 1,
                    start_node: 1,
                    step: 1,
                    start_week: 1,
                    end_week: 16,
                    own_time: true,
                    start_time: time.into(),
                    end_time: "11:00".into(),
                    ..Course::default()
                },
            );
        }
        app.repo.prefs_mut().set_reminder_enabled(true);
        app.repo.prefs_mut().set_before_class_enabled(true);
        let language = app.repo.prefs().get_language();
        let preview =
            build_before_class_preview_text_locale(&schedule_preview(&mut app).unwrap(), &language);
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let frame = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());
        assert!(has_text(&frame, &preview));
        assert!(
            preview.contains("数据结构") && preview.contains("10:15") && preview.contains("A202")
        );
        assert!(!preview.contains("已开始"));
    }

    #[test]
    fn daily_preview_text_follows_language_setting() {
        use sleepy_core::migration::database::{CourseDao, SqliteDaos};
        use sleepy_core::model::{Course, TimeTable};
        let mut app = reminder_app();
        let monday = chrono::NaiveDate::from_ymd_opt(2026, 9, 7).unwrap();
        app.test_now = monday.and_hms_opt(9, 0, 0);
        let table_id = app
            .repo
            .insert_table(TimeTable {
                name: "测试课表".into(),
                start_date: monday.to_string(),
                max_week: 16,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                ..TimeTable::default()
            })
            .unwrap();
        app.repo.prefs_mut().set_current_table_id(table_id);
        CourseDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            Course {
                table_id,
                course_name: "数据结构".into(),
                room: "A202".into(),
                day: 1,
                start_node: 1,
                step: 1,
                start_week: 1,
                end_week: 16,
                own_time: true,
                start_time: "10:15".into(),
                end_time: "11:00".into(),
                ..Course::default()
            },
        );
        app.repo.prefs_mut().set_reminder_enabled(true);
        app.repo.prefs_mut().set_daily_reminder_enabled(true);
        app.repo.prefs_mut().set_language("en");

        let schedule = schedule_preview(&mut app).unwrap();
        let expected_en =
            build_daily_preview_text_locale(&schedule.today, "reminder_preview_today_date", "en");
        let expected_zh = build_daily_preview_text_locale(
            &schedule.today,
            "reminder_preview_today_date",
            "zh-CN",
        );
        assert_ne!(
            expected_en, expected_zh,
            "中英文预览文字应不同, 否则测试没有区分力"
        );

        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let frame = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());
        assert!(
            has_text(&frame, &expected_en),
            "语言设为 en 时, 每日预览文字应等于 build_daily_preview_text_locale(..., \"en\") 的结果"
        );
        assert!(!has_text(&frame, &expected_zh), "不应还显示中文预览文字");
    }

    // 关: 只有标题/副标题/inactive 文案, 四子开关与 advanced 按钮都不上屏。
    #[test]
    fn date_rules_off_hides_sub_toggles_and_advanced_button() {
        let mut app = reminder_app();
        assert!(!app.repo.prefs().is_holiday_reminder_rules_enabled());
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let out = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());

        let tracks = switches(&out.shapes);
        assert_eq!(tracks.len(), 2, "关闭时只画提醒总开关和日期规则总开关");
        let texts: Vec<String> = out
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            texts.contains(&"当前未生效。关闭时所有日期照常提醒，子选项会保留。".to_owned()),
            "关闭时应显示 inactive 文案"
        );
        for sub in [
            "法定节假日提醒",
            "调休放假日提醒",
            "补班日提醒",
            "普通周末提醒",
            "打开节假日调休设置",
        ] {
            assert!(!texts.contains(&sub.to_owned()), "关闭时不应上屏 {sub}");
        }
        let tonal = out
            .shapes
            .iter()
            .filter(|c| matches!(&c.shape, egui::Shape::Rect(r) if r.fill == scheme.secondary_container))
            .count();
        assert_eq!(tonal, 0, "关闭时不应有 advanced 按钮底色");

        app.repo
            .prefs_mut()
            .set_holiday_reminder_transfer_holiday_enabled(false);
        for enabled in [true, false, true] {
            paint_reminder_page(&mut app, &ctx, &scheme, style, click_at(tracks[1]));
            assert_eq!(
                app.repo.prefs().is_holiday_reminder_rules_enabled(),
                enabled
            );
            assert!(!app
                .repo
                .prefs()
                .is_holiday_reminder_transfer_holiday_enabled());
            let frame = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());
            assert_eq!(switches(&frame.shapes).len(), if enabled { 6 } else { 2 });
        }
    }

    // 开: 四子开关各自独立写穿, 点击一个不影响其余三个。
    #[test]
    fn date_rules_on_each_sub_toggle_writes_only_itself() {
        let mut app = reminder_app();
        app.repo
            .prefs_mut()
            .set_holiday_reminder_rules_enabled(true);
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);

        let read = |app: &ShellApp| {
            let prefs = app.repo.prefs();
            [
                prefs.is_holiday_reminder_public_holiday_enabled(),
                prefs.is_holiday_reminder_transfer_holiday_enabled(),
                prefs.is_holiday_reminder_makeup_workday_enabled(),
                prefs.is_holiday_reminder_ordinary_weekend_enabled(),
            ]
        };
        let mut expected = read(&app);
        for (index, label) in [
            "法定节假日提醒",
            "调休放假日提醒",
            "补班日提醒",
            "普通周末提醒",
        ]
        .into_iter()
        .enumerate()
        {
            let frame = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());
            let tracks = switches(&frame.shapes);
            assert_eq!(tracks.len(), 6);
            let pos = tracks[index + 2];
            assert!(
                (pos.y - text_pos(&frame.shapes, label).y).abs() < 2.0,
                "开关应与 {label} 同行"
            );
            paint_reminder_page(&mut app, &ctx, &scheme, style, click_at(pos));
            expected[index] = !expected[index];
            assert_eq!(read(&app), expected, "点击 {label} 只能翻转对应设置");
            assert!(app.repo.prefs().is_holiday_reminder_rules_enabled());
        }
    }

    // 点击 advanced 按钮应导航到既有节假日页, 且只有总开关开时按钮才可点。
    #[test]
    fn advanced_button_click_navigates_to_holiday_page() {
        let mut app = reminder_app();
        app.repo
            .prefs_mut()
            .set_holiday_reminder_rules_enabled(true);
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);

        let first = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());
        let button_rect = first
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Rect(r) if r.fill == scheme.secondary_container => Some(r.rect),
                _ => None,
            })
            .expect("advanced 按钮底色");
        assert!(app.subpages.is_empty(), "点击前未导航");
        let _ = paint_reminder_page(
            &mut app,
            &ctx,
            &scheme,
            style,
            click_at(button_rect.center()),
        );
        assert_eq!(
            vec![Subpage::Mine(MineRoute::Holiday)],
            app.subpages,
            "advanced 按钮应导航到节假日页"
        );
    }

    // 每日提醒: 总开关开时今日/明日子开关各自独立写穿, 不互相影响。
    #[test]
    fn daily_sub_toggles_write_only_themselves() {
        let mut app = reminder_app();
        app.repo.prefs_mut().set_reminder_enabled(true);
        app.repo.prefs_mut().set_daily_reminder_enabled(true);
        assert!(app.repo.prefs().is_today_reminder_enabled());
        assert!(!app.repo.prefs().is_tomorrow_reminder_enabled());
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let draw =
            |app: &mut ShellApp, input| paint_reminder_page(app, &ctx, &scheme, style, input);

        let frame = draw(&mut app, base_input());
        let tracks = switches(&frame.shapes);
        assert_eq!(
            tracks.len(),
            7,
            "master + 课前头 + 每日头 + 今日 + 明日 + 上课免打扰 + 日期规则头"
        );
        let today_label = text_pos(
            &frame.shapes,
            &resolve_string("reminder_daily_today_toggle_title"),
        );
        let tomorrow_label = text_pos(
            &frame.shapes,
            &resolve_string("reminder_tomorrow_toggle_title"),
        );
        // 两行都带说明文字, 行内垂直居中后开关不再与标题同行(差 < 2), 而是落在标题中心与
        // 说明文字中心之间(同 class_dnd_toggle_persists_real_setting 的定位写法)。
        let today_sub = text_pos(
            &frame.shapes,
            &resolve_string("reminder_daily_today_toggle_sub"),
        );
        let tomorrow_sub = text_pos(
            &frame.shapes,
            &resolve_string("reminder_tomorrow_toggle_sub"),
        );
        let today_toggle = *tracks
            .iter()
            .find(|pos| pos.y >= today_label.y - 2.0 && pos.y <= today_sub.y + 2.0)
            .expect("今日摘要开关应落在标题与说明文字之间");
        let tomorrow_toggle = *tracks
            .iter()
            .find(|pos| pos.y >= tomorrow_label.y - 2.0 && pos.y <= tomorrow_sub.y + 2.0)
            .expect("明日预告开关应落在标题与说明文字之间");
        draw(&mut app, click_at(today_toggle));
        assert!(!app.repo.prefs().is_today_reminder_enabled());
        assert!(!app.repo.prefs().is_tomorrow_reminder_enabled());
        draw(&mut app, click_at(tomorrow_toggle));
        assert!(!app.repo.prefs().is_today_reminder_enabled());
        assert!(app.repo.prefs().is_tomorrow_reminder_enabled());
        draw(&mut app, click_at(today_toggle));
        assert!(app.repo.prefs().is_today_reminder_enabled());
        assert!(app.repo.prefs().is_tomorrow_reminder_enabled());
    }

    // 每日提醒: 文字块(标题顶到说明底)的中心应与开关中心对齐, 对齐安卓
    // ReminderToggleRow verticalAlignment = CenterVertically(文字列与开关共用一条中线)。
    #[test]
    fn daily_sub_toggle_switch_centers_on_text_block() {
        fn text_rect(shapes: &[egui::epaint::ClippedShape], text: &str) -> egui::Rect {
            shapes
                .iter()
                .find_map(|c| match &c.shape {
                    egui::Shape::Text(t) if t.galley.job.text == text => {
                        Some(egui::Rect::from_min_size(t.pos, t.galley.size()))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("文案 {text:?} 未上屏"))
        }
        let mut app = reminder_app();
        app.repo.prefs_mut().set_reminder_enabled(true);
        app.repo.prefs_mut().set_daily_reminder_enabled(true);
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let frame = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());
        let tracks = switches(&frame.shapes);
        let title_top = text_rect(
            &frame.shapes,
            &resolve_string("reminder_daily_today_toggle_title"),
        )
        .top();
        let sub_bottom = text_rect(
            &frame.shapes,
            &resolve_string("reminder_daily_today_toggle_sub"),
        )
        .bottom();
        let text_block_center_y = (title_top + sub_bottom) / 2.0;
        let switch = *tracks
            .iter()
            .min_by(|a, b| {
                (a.y - text_block_center_y)
                    .abs()
                    .partial_cmp(&(b.y - text_block_center_y).abs())
                    .unwrap()
            })
            .expect("提醒页应至少画出一个开关");
        assert!(
            (switch.y - text_block_center_y).abs() <= 1.0,
            "开关中心与文字块(标题顶到说明底)中心相差应不超过 1: 开关 {}, 文字块中心 {}",
            switch.y,
            text_block_center_y
        );
    }

    // 每节课前提醒卡片头: 文字块(标题顶到说明底)中心应与开关中心对齐, 同
    // daily_sub_toggle_switch_centers_on_text_block。
    #[test]
    fn before_class_header_switch_centers_on_text_block() {
        fn text_rect(shapes: &[egui::epaint::ClippedShape], text: &str) -> egui::Rect {
            shapes
                .iter()
                .find_map(|c| match &c.shape {
                    egui::Shape::Text(t) if t.galley.job.text == text => {
                        Some(egui::Rect::from_min_size(t.pos, t.galley.size()))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("文案 {text:?} 未上屏"))
        }
        let mut app = reminder_app();
        app.repo.prefs_mut().set_reminder_enabled(true);
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let frame = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());
        let tracks = switches(&frame.shapes);
        let title_top = text_rect(
            &frame.shapes,
            &resolve_string("reminder_before_class_title"),
        )
        .top();
        let sub_bottom =
            text_rect(&frame.shapes, &resolve_string("reminder_before_class_sub")).bottom();
        let text_block_center_y = (title_top + sub_bottom) / 2.0;
        let switch = *tracks
            .iter()
            .min_by(|a, b| {
                (a.y - text_block_center_y)
                    .abs()
                    .partial_cmp(&(b.y - text_block_center_y).abs())
                    .unwrap()
            })
            .expect("提醒页应至少画出一个开关");
        assert!(
            (switch.y - text_block_center_y).abs() <= 1.0,
            "每节课前提醒开关中心与文字块(标题顶到说明底)中心相差应不超过 1: 开关 {}, 文字块中心 {}",
            switch.y,
            text_block_center_y
        );
    }

    // settings_toggle_row 通用开关行: 开关右缘应与行右缘(每日提醒卡分隔线右端)对齐,
    // 不应因 item_spacing 默认值与文字宽扣除值(CONTROL_GAP_DP)不一致而偏左。
    #[test]
    fn settings_toggle_row_switch_right_edge_aligns_with_row() {
        let mut app = reminder_app();
        app.repo.prefs_mut().set_reminder_enabled(true);
        app.repo.prefs_mut().set_daily_reminder_enabled(true);
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let frame = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());
        let row_right = frame
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Rect(r) if (r.rect.height() - 1.0).abs() < 0.3 => Some(r.rect.right()),
                _ => None,
            })
            .expect("每日提醒卡的今日/明日子开关之间应有分隔线");
        let today_label = text_pos(
            &frame.shapes,
            &resolve_string("reminder_daily_today_toggle_title"),
        );
        let today_sub = text_pos(
            &frame.shapes,
            &resolve_string("reminder_daily_today_toggle_sub"),
        );
        let today_toggle = *switches(&frame.shapes)
            .iter()
            .find(|pos| pos.y >= today_label.y - 2.0 && pos.y <= today_sub.y + 2.0)
            .expect("今日摘要开关应落在标题与说明文字之间");
        let switch_right = today_toggle.x + SWITCH_TRACK_W_DP / 2.0;
        assert!(
            (switch_right - row_right).abs() <= 0.5,
            "开关右缘应与行右缘对齐: 开关右缘 {}, 行右缘 {}",
            switch_right,
            row_right
        );
    }

    // 每日提醒: 时间选择器点开, 表盘选时, 确认后新时间落入对应偏好。
    #[test]
    fn daily_time_picker_confirm_writes_selected_time() {
        use sleepy_app::render::time_picker::{handle_pos, TimePickerState, DIAL_DIAMETER_DP};
        let mut app = reminder_app();
        app.repo.prefs_mut().set_reminder_enabled(true);
        app.repo.prefs_mut().set_daily_reminder_enabled(true);
        assert_eq!(app.repo.prefs().get_daily_reminder_time(), "07:00");
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let draw =
            |app: &mut ShellApp, input| paint_reminder_page(app, &ctx, &scheme, style, input);

        let frame = draw(&mut app, base_input());
        // 点时间行(reminder_time_row 整行可点, 不再是填充输入框)。
        let time_row_label = text_pos(&frame.shapes, &resolve_string("reminder_daily_time_label"));
        let _ = draw(&mut app, click_at(time_row_label));
        // egui 的 Modal 第一帧只量尺寸、本身不可见, 且弹窗刚打开还带淡入
        // 动画(颜色带透明度); new_ctx() 已把 animation_time 钉成 0, 这里再
        // 多跑一帧(维持当前输入不动)取其输出作为 opened, 拿到的才是稳定、
        // 不透明、尺寸已定的那一帧。
        let opened = draw(&mut app, base_input());
        assert!(has_text(&opened, &resolve_string("select_time")));

        let dial_center = opened
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Circle(circle)
                    if (circle.radius - DIAL_DIAMETER_DP / 2.0).abs() < 0.6
                        && circle.fill == scheme.surface_container_highest =>
                {
                    Some(circle.center)
                }
                _ => None,
            })
            .expect("表盘圆底色");
        let tap = handle_pos(dial_center, &TimePickerState::new(10, 0));
        let ticked = draw(&mut app, click_at(tap));
        let ok_pos = text_pos(&ticked.shapes, &resolve_string("ok"));
        draw(&mut app, click_at(ok_pos));
        assert_eq!(app.repo.prefs().get_daily_reminder_time(), "10:00");
        assert_eq!(app.repo.prefs().get_tomorrow_reminder_time(), "22:00");
    }

    // 每日提醒: 时间行右侧的时间文字是 primary 色, 且卡片里不再有
    // surface_container_highest 底色的填充输入框矩形(旧 paint_time_field 画法)。
    #[test]
    fn daily_time_row_paints_primary_time_with_no_filled_field() {
        let mut app = reminder_app();
        app.repo.prefs_mut().set_reminder_enabled(true);
        app.repo.prefs_mut().set_daily_reminder_enabled(true);
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let frame = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());

        let today_time = app.repo.prefs().get_daily_reminder_time();
        let today_time_color = frame
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.job.text == today_time => {
                    t.galley.job.sections.first().map(|s| s.format.color)
                }
                _ => None,
            })
            .expect("今日时间文字应上屏");
        assert_eq!(today_time_color, scheme.primary, "时间文字应为 primary 色");

        assert!(
            !frame.shapes.iter().any(|shape| matches!(
                &shape.shape,
                egui::Shape::Rect(r) if r.fill == scheme.surface_container_highest
            )),
            "每日提醒卡不应再有填充输入框矩形"
        );
    }

    // 上课免打扰: 总开关开时出现, 点击直接写真实设置(桌面无系统勿扰授权页,
    // 不经过弹窗中转)。
    #[test]
    fn class_dnd_toggle_persists_real_setting() {
        let mut app = reminder_app();
        app.repo.prefs_mut().set_reminder_enabled(true);
        assert!(!app.repo.prefs().is_class_dnd_enabled());
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let frame = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());
        let label = text_pos(&frame.shapes, &resolve_string("reminder_class_dnd_title"));
        let tracks = switches(&frame.shapes);
        // 说明文字在整行垂直居中的开关的标题下方, 开关落在标题中心与说明文字
        // 中心之间(含两端各 2 的余量)。说明文字可能换行或被截断导致按整串
        // 文案 (text_pos 用的精确匹配) 找不到, 这里用 find_map 而非 text_pos,
        // 找不到时不 panic, 走下面退化成按纵坐标最近邻的分支。
        let sub_expected = resolve_string("reminder_class_dnd_sub");
        let sub = frame.shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.job.text == sub_expected => {
                Some(t.pos + t.galley.size() / 2.0)
            }
            _ => None,
        });
        let track = match sub {
            Some(sub) => {
                let (lo, hi) = if label.y <= sub.y {
                    (label.y - 2.0, sub.y + 2.0)
                } else {
                    (sub.y - 2.0, label.y + 2.0)
                };
                *tracks
                    .iter()
                    .find(|pos| pos.y >= lo && pos.y <= hi)
                    .expect("上课免打扰开关应落在标题与说明文字之间")
            }
            None => {
                // 说明文字找不到(换行/截断): 退而求其次, 取与标题纵坐标差
                // 绝对值最小的那个, 仍要求差值在合理范围内。
                let nearest = *tracks
                    .iter()
                    .min_by(|a, b| {
                        (a.y - label.y)
                            .abs()
                            .partial_cmp(&(b.y - label.y).abs())
                            .unwrap()
                    })
                    .expect("上课免打扰开关应与标题同行");
                assert!(
                    (nearest.y - label.y).abs() < 30.0,
                    "上课免打扰开关应与标题同行"
                );
                nearest
            }
        };

        paint_reminder_page(&mut app, &ctx, &scheme, style, click_at(track));
        assert!(app.repo.prefs().is_class_dnd_enabled());
        paint_reminder_page(&mut app, &ctx, &scheme, style, click_at(track));
        assert!(!app.repo.prefs().is_class_dnd_enabled());
    }

    // 权限与后台运行卡: 通知权限未接探测代码标"未知", exact alarm/电池优化/小组件
    // 是安卓专有概念标"系统不适用"; 两者都不是"已满足", 不允许编造已验证的结论。
    #[test]
    fn permissions_card_reports_honest_reliability_status_only() {
        let mut app = reminder_app();
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let frame = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());

        let unknown = resolve_string("reminder_reliability_unknown");
        let not_applicable = resolve_string("reminder_reliability_not_applicable");
        let ready = resolve_string("reminder_reliability_ready");
        assert!(has_text(
            &frame,
            &resolve_string("reminder_reliability_notification").replacen("%1$s", &unknown, 1)
        ));
        for key in [
            "reminder_reliability_exact_alarm",
            "reminder_reliability_battery",
            "reminder_reliability_widget",
        ] {
            assert!(
                has_text(
                    &frame,
                    &resolve_string(key).replacen("%1$s", &not_applicable, 1)
                ),
                "{key} 应标记系统不适用"
            );
        }
        for key in [
            "reminder_reliability_notification",
            "reminder_reliability_exact_alarm",
            "reminder_reliability_battery",
            "reminder_reliability_widget",
        ] {
            assert!(
                !has_text(&frame, &resolve_string(key).replacen("%1$s", &ready, 1)),
                "{key} 不应编造已满足"
            );
        }
    }

    // SettingsCards.kt:1527-1553: 行高至少44的说明行, 文字从行顶8处起排, 不随行高居中。
    // item_spacing.y=0, 行间无额外间距, 上一行文字底即为本行行顶。
    #[test]
    fn reliability_min_height_row_text_sits_at_row_top_plus_8() {
        fn text_rect(shapes: &[egui::epaint::ClippedShape], text: &str) -> egui::Rect {
            shapes
                .iter()
                .find_map(|c| match &c.shape {
                    egui::Shape::Text(t) if t.galley.job.text == text => {
                        Some(egui::Rect::from_min_size(t.pos, t.galley.size()))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("文案 {text:?} 未上屏"))
        }
        let mut app = reminder_app();
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let frame = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());
        let unknown = resolve_string("reminder_reliability_unknown");
        let not_applicable = resolve_string("reminder_reliability_not_applicable");
        let notification_bottom = text_rect(
            &frame.shapes,
            &resolve_string("reminder_reliability_notification").replacen("%1$s", &unknown, 1),
        )
        .bottom();
        let exact_alarm_top = text_rect(
            &frame.shapes,
            &resolve_string("reminder_reliability_exact_alarm").replacen(
                "%1$s",
                &not_applicable,
                1,
            ),
        )
        .top();
        assert!(
            (exact_alarm_top - (notification_bottom + 8.0)).abs() <= 0.5,
            "行高至少44的说明文字应从行顶8处起排: 行顶(上一行文字底) {}, 文字顶 {}",
            notification_bottom,
            exact_alarm_top
        );
    }
}
