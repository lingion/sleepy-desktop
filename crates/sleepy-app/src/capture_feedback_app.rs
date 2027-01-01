//! 抓取反馈的界面状态接缝。较长协调逻辑独立于 main.rs 的占用区域。

use crate::ShellApp;
use sleepy_app::host::jw_wisedu::WiseduCapture;
use sleepy_app::jw_login::capture_bridge::ParsedCapture;
use sleepy_app::jw_login::capture_feedback::{parse_capture, preview_attempts};
use sleepy_app::jw_login::frames::{FrameCaptureResult, FrameCaptureStatus};
use sleepy_app::jw_login::host_wiring::LoginHostResult;
use sleepy_app::screens::import::diag_dump::DiagnosticSnapshot;

impl ShellApp {
    /// 日期确认前先保留帧元数据，绑定后的课程数/状态再更新同一份记录。
    pub(super) fn take_login_capture_record(&mut self) -> Option<FrameCaptureResult> {
        let host = self.jw_login_host.as_mut()?;
        let needs_date = matches!(host.result(), LoginHostResult::NeedsStartDate { .. });
        let record = host.take_capture_record();
        if needs_date {
            self.retain_login_capture_record(record);
            None
        } else {
            record
        }
    }

    /// 在 begin_import_session 清空旧状态之后写入，供现有确认页顶部警告条消费。
    pub(super) fn note_jw_login_parse_feedback(&mut self, parsed: &ParsedCapture) {
        self.import_from_jw_activity |= self.import_target_table_id == 0;
        self.note_parse_attempts(Some(&parsed.protocol_type), preview_attempts(parsed));
    }

    /// 对位安卓 :1133-1134/:1166-1171；原文只存内存，主动导出时才落盘。
    pub(super) fn retain_login_capture_record(&mut self, record: Option<FrameCaptureResult>) {
        let Some(record) = record else {
            return;
        };
        let snapshot = matches!(
            record.status,
            FrameCaptureStatus::Ok | FrameCaptureStatus::EmptySemester
        )
        .then(|| DiagnosticSnapshot::from_result(record.clone()));
        self.note_capture_result(record, snapshot);
    }

    /// 用户确认日期和已有课表日期绑定均从原抓取重新走同一份反馈。
    pub(super) fn consume_bound_capture_feedback(
        &mut self,
        raw: &WiseduCapture,
        bound: &str,
        current_url: &str,
    ) {
        let mut delivery = parse_capture(
            raw,
            Some(bound),
            current_url,
            &self.repo.prefs().get_language(),
        );
        if let (Some(original), Some(updated)) = (
            self.last_capture_result
                .as_ref()
                .filter(|record| record.html == raw.data),
            delivery.record.as_mut(),
        ) {
            let (count, status) = (updated.course_count, updated.status);
            *updated = original.clone();
            updated.course_count = count;
            updated.status = status;
        }
        match delivery.result {
            LoginHostResult::Parsed(parsed) => self.ingest_jw_login_parsed(*parsed),
            LoginHostResult::ParseError(error) => self.fail_shsmu_capture_bind(error),
            other => {
                // 日期框确认前已取走登录壳，空课时回选校页展示相同的本地化提示。
                self.return_to_school_select();
                self.jw_login_open_error =
                    sleepy_app::jw_login::outcome::retryable_error_message(&other);
            }
        }
        // 成功导入会重建会话，故快照必须在 ingest 后恢复。
        self.retain_login_capture_record(delivery.record);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
    use sleepy_jw::catalog::School;

    fn app(locale: &str) -> ShellApp {
        let conn = sleepy_core::db::open_memory().unwrap();
        let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        prefs.set_language(locale);
        ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, (|| 1_700_000_000_000) as fn() -> i64),
            None,
        )
    }

    fn capture(ty: &str, source: &str) -> WiseduCapture {
        WiseduCapture {
            school: School {
                name: "测试大学".to_string(),
                ty: Some(ty.to_string()),
                ..School::default()
            },
            data: source.to_string(),
            start_date: String::new(),
            periods: Vec::new(),
            snackbars: Vec::new(),
        }
    }

    #[test]
    fn new_jw_import_keeps_nonblocking_warning_through_session_rebuild() {
        // Android JwImportActivity.kt:877-883：确认字段上方显示警告，
        // :1187 只阻断空课；values-en/strings.xml:1195 给出文字期望。
        let sample = include_str!(
            "../../../tests/fixtures/android/jw_fixtures/thu/zhkbcx-courses.sample.html"
        );
        let extra = r#"strHTML = "<a class='blue_red_none' href='/x?p_id=12345678'><b><font color='blue'>实验课</font></b></a><font color='blue'>北大</font>";
getElementById('a2_3').innerHTML += strHTML;
"#;
        let html = sample.replace(
            "Event.observe(window",
            &format!("{extra}Event.observe(window"),
        );
        let raw = capture("thu", &html);
        let delivery = parse_capture(&raw, None, "", "en");
        let LoginHostResult::Parsed(parsed) = delivery.result else {
            panic!("有受支持课程时必须继续");
        };
        let mut app = app("en");
        assert!(
            !app.import_from_jw_activity,
            "覆盖普通教务登录新建表的初始状态"
        );
        app.ingest_jw_login_parsed(*parsed);
        app.retain_login_capture_record(delivery.record);
        assert!(app.import_from_jw_activity);
        assert!(app.jw_login_open_error.is_none());
        assert_eq!(app.import_parsed.as_ref().unwrap().courses.len(), 5);
        let attempts = app
            .import_parse_attempts
            .iter()
            .map(|(ty, output)| (ty.as_str(), output.clone()))
            .collect::<Vec<_>>();
        assert_eq!(sleepy_app::screens::import::thu_warning::thu_parser_warning(
            app.import_effective_type.as_deref(), &attempts, "en").as_deref(),
            Some("1 THU course entries were skipped because details were incomplete or the weeks or times are unsupported. Check the official timetable and add them manually."));
        assert_eq!(
            app.last_diagnostic_snapshot.as_ref().unwrap().result.html,
            html
        );
        assert!(
            app.repo.get_all_tables().is_empty(),
            "警告不阻断确认，也不提前写库"
        );

        let preview = app.import_preview.clone().expect("课程必须进入确认页");
        let ctx = egui::Context::default();
        sleepy_app::theme::fonts::install_fonts(&ctx);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1000.0, 1600.0),
            )),
            ..Default::default()
        };
        let mut warm = ctx.run_ui(input(), |ui| {
            app.paint_new_table_confirm(ui, &scheme, &preview)
        });
        warm.textures_delta.clear();
        let mut output = ctx.run_ui(input(), |ui| {
            app.paint_new_table_confirm(ui, &scheme, &preview)
        });
        output.textures_delta.clear();
        let expected = "1 THU course entries were skipped because details were incomplete or the weeks or times are unsupported. Check the official timetable and add them manually.";
        let label = sleepy_app::render::strings::resolve_string("import_week_start");
        let mut banner_y = None;
        let mut date_y = None;
        for shape in &output.shapes {
            if let egui::Shape::Text(text) = &shape.shape {
                if text.galley.job.text == expected {
                    assert_eq!(
                        text.galley.job.sections[0].format.color,
                        scheme.on_error_container
                    );
                    banner_y = Some(text.pos.y);
                }
                if text.galley.job.text == label {
                    date_y = Some(text.pos.y);
                }
            }
        }
        assert!(banner_y.expect("确认页必须画出跳过警告") < date_y.expect("日期字段必须可见"));
    }

    #[test]
    fn date_reparse_shows_raw_page_diagnostic_and_retains_empty_snapshot() {
        // Android :1140-1158 绑定日期，:1175 用原 html 分类；
        // :1166-1171 同时更新 lastCaptureResult 和快照里的结果。
        let source = r#"{"sleepyShsmuCapture":true,"rangeStart":"2026-10-12","rangeEnd":"2026-10-18","list":[],"notice":"请输入账号 private-account"}"#;
        for basis in [
            sleepy_jw::calendar::shsmu::Basis::UserConfirmed,
            sleepy_jw::calendar::shsmu::Basis::ExistingTable,
        ] {
            let mut app = app("en");
            app.bind_shsmu_capture_and_continue(
                capture("shsmu", source),
                String::new(),
                "2026-10-12".to_string(),
                basis,
            );
            assert_eq!(app.jw_login_open_error.as_deref(), Some(
                "测试大学 session expired or is not logged in. Log in again, stay on the personal schedule page, then fetch"));
            let result = app.last_capture_result.as_ref().unwrap();
            assert_eq!(result.status, FrameCaptureStatus::EmptySemester);
            assert_eq!(result.html, source);
            assert!(!result.html.contains("semesterStartDate"));
            assert_eq!(
                &app.last_diagnostic_snapshot.as_ref().unwrap().result,
                result
            );
            assert!(app.repo.get_all_tables().is_empty());
        }
    }

    #[test]
    fn date_reparse_keeps_bound_course_origin_and_original_export_source() {
        let source = r#"{"sleepyShsmuCapture":true,"rangeStart":"2026-10-12","rangeEnd":"2026-10-18","list":[{"Curriculum":"解剖学","Start":"2026-10-13T08:00:00","End":"2026-10-13T09:30:00","Teacher":"张老师","ClassroomAcademy":"实验室"}]}"#;
        let mut app = app("en");
        app.bind_shsmu_capture_and_continue(
            capture("shsmu", source),
            String::new(),
            "2026-10-12".to_string(),
            sleepy_jw::calendar::shsmu::Basis::UserConfirmed,
        );
        assert!(app.jw_login_open_error.is_none());
        assert_eq!(app.import_parsed.as_ref().unwrap().courses.len(), 1);
        assert_eq!(
            app.jw_dated_rebase_state.as_ref().unwrap().origin,
            "2026-10-12"
        );
        assert_eq!(app.last_capture_result.as_ref().unwrap().html, source);
        assert_eq!(
            app.last_diagnostic_snapshot
                .as_ref()
                .unwrap()
                .result
                .course_count,
            1
        );
    }
}
