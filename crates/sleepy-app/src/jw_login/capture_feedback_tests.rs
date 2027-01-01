//! 宿主回归，不创建 WebView，也不请求真实学校。
//! 期望来自固定 Android b356e2349 JwImportActivity.kt:1161-1187，
//! values-zh-rCN/strings.xml:633/1065/1149，values-en:521/1111/1195。

use super::*;
use crate::jw_login::capture_feedback::preview_attempts;
use crate::jw_login::frames::FrameCaptureStatus;
use crate::jw_login::sep_protocol::{SepTransport, SepTransportRequest, SepTransportResponse};

const UNSUPPORTED: &str = r#"<html><script>function setInitValue() {
strHTML = "<a class='blue_red_none' href='/x?p_id=12345678'><b><font color='blue'>实验课</font></b></a><font color='blue'>北大</font>";
getElementById('a2_3').innerHTML += strHTML;
} Event.observe(window, 'load', setInitValue);</script></html>"#;
const THU_ZH: &str =
    "有 1 条清华课程安排因信息不完整或周次、时段格式不受支持而跳过。请核对教务课表并手动补录。";
const THU_EN: &str = "1 THU course entries were skipped because details were incomplete or the weeks or times are unsupported. Check the official timetable and add them manually.";

fn school(ty: &str) -> School {
    School {
        name: "测试大学".to_string(),
        ty: Some(ty.to_string()),
        url: "https://example.edu.cn/".to_string(),
        ..School::default()
    }
}

fn capture(ty: &str, html: &str) -> WiseduCapture {
    WiseduCapture {
        school: school(ty),
        data: html.to_string(),
        periods: Vec::new(),
        start_date: String::new(),
        snackbars: Vec::new(),
    }
}

fn deliver(host: &mut LoginHost<fn() -> i64>, html: &str, frame: bool) {
    if frame {
        host.finalize_frame_delivery(html.to_string());
    } else {
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-feedback", false);
        let envelope = serde_json::json!({
            "ok": true, "captureId": "cap-feedback", "data": html, "periods": [],
        });
        host.push_event_for_test(LoginShellEvent::WiseduResult(envelope.to_string()));
        host.pump();
    }
}

#[test]
fn both_host_paths_show_all_three_empty_results_in_the_current_language() {
    let login =
        "<html><body>请输入账号<input name='studentId' value='private-account'></body></html>";
    for frame in [false, true] {
        for (locale, cases) in [
            ("zh-CN", [(UNSUPPORTED, THU_ZH),
                (login, "测试大学 的会话已过期或未登录,请重新登录后停留到个人课表页再抓取"),
                ("", "本学期暂无课程，请确认已选择正确学期；若课表为图片形式将无法导入")]),
            ("en", [(UNSUPPORTED, THU_EN),
                (login, "测试大学 session expired or is not logged in. Log in again, stay on the personal schedule page, then fetch"),
                ("", "No courses this semester. Please confirm the correct semester is selected; image-based timetables cannot be imported")]),
        ] {
            for (html, expected) in cases {
                let mut host = LoginHost::new_without_window(school("thu"), (|| 0) as fn() -> i64);
                host.locale = locale.to_string();
                deliver(&mut host, html, frame);
                assert_eq!(host.result(), &LoginHostResult::FetchError(expected.to_string()));
                assert_eq!(host.take_retryable_error().as_deref(), Some(expected));
                assert_eq!(host.result(), &LoginHostResult::Pending);
                assert!(!host.is_capturing());
                let record = host.take_capture_record().expect("空课必须可主动导出原文");
                assert_eq!(record.status, FrameCaptureStatus::EmptySemester);
                assert_eq!(record.course_count, 0);
                assert_eq!(record.html, html);
                assert!(host.take_capture_record().is_none());
                assert!(!expected.contains("private-account"));
            }
        }
    }
}

#[test]
fn nonempty_thu_import_continues_with_the_existing_preview_warning() {
    let sample = include_str!(
        "../../../../tests/fixtures/android/jw_fixtures/thu/zhkbcx-courses.sample.html"
    );
    // Android THU parser 的 C2 无时间安排计数一条，不创建占位课程。
    let extra = UNSUPPORTED
        .split_once("function setInitValue() {")
        .unwrap()
        .1
        .split_once("} Event.observe")
        .unwrap()
        .0;
    let html = sample.replace(
        "Event.observe(window",
        &format!("{extra}Event.observe(window"),
    );
    for frame in [false, true] {
        for (locale, expected) in [("zh-CN", THU_ZH), ("en", THU_EN)] {
            let mut host = LoginHost::new_without_window(school("thu"), (|| 0) as fn() -> i64);
            host.locale = locale.to_string();
            deliver(&mut host, &html, frame);
            assert_eq!(
                host.take_retryable_error(),
                None,
                "有课程不能被跳过警告阻断"
            );
            let LoginHostResult::Parsed(parsed) = host.result() else {
                panic!("非空课程应继续确认流程");
            };
            assert_eq!(parsed.courses.len(), 5);
            let attempts = preview_attempts(parsed);
            let borrowed = attempts
                .iter()
                .map(|(ty, out)| (ty.as_str(), out.clone()))
                .collect::<Vec<_>>();
            assert_eq!(
                crate::screens::import::thu_warning::thu_parser_warning(
                    Some(&parsed.protocol_type),
                    &borrowed,
                    locale
                )
                .as_deref(),
                Some(expected)
            );
            let record = host.take_capture_record().unwrap();
            assert_eq!(record.status, FrameCaptureStatus::Ok);
            assert_eq!(record.course_count, 5);
        }
    }
}

#[test]
fn transformed_parse_input_never_replaces_raw_diagnostic_input() {
    let raw = capture(
        "thu",
        "<html><body>请输入密码 private-account</body></html>",
    );
    let mut host = LoginHost::new_without_window(school("thu"), || 0);
    host.apply_capture_delivery(parse_capture(&raw, Some(""), "", "en"));
    assert_eq!(host.take_retryable_error().as_deref(), Some(
        "测试大学 session expired or is not logged in. Log in again, stay on the personal schedule page, then fetch"));
    assert_eq!(host.take_capture_record().unwrap().html, raw.data);
}

struct FakeDetails {
    requests: Arc<Mutex<Vec<SepTransportRequest>>>,
    response: Result<SepTransportResponse, String>,
}

impl SepTransport for FakeDetails {
    fn get(&self, request: SepTransportRequest) -> Result<SepTransportResponse, String> {
        self.requests.lock().unwrap().push(request);
        self.response.clone()
    }
}

fn finish_background(host: &mut LoginHost<fn() -> i64>) {
    let receiver = host.capture_parse_rx.take().expect("UCAS 详情应在后台请求");
    let delivery = receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap_or_else(|_| panic!("假网络详情未交付"));
    // 把已到达的消息交回正式 pump，覆盖生产接收和应用结果路径。
    let (tx, rx) = channel();
    assert!(tx.send(delivery).is_ok());
    host.capture_parse_rx = Some(rx);
    host.pump();
}

#[test]
fn ucas_host_requests_details_and_merges_them_before_parsing() {
    // Android UcasDetailFetch.kt:35-50、JwUcasParser 详情优先：详情中的离散周
    // 与教室覆盖网格，网格仍约束星期和节次。网络只返回下面的固定正文。
    let url = "https://xkcts.ucas.ac.cn:8443/course/coursetime/101";
    let grid = format!(
        r#"<table><thead><tr><th>节次/星期</th><th>星期一</th></tr></thead><tbody>
<tr><th>1</th><td><a href="{url}">课程甲</a></td></tr>
<tr><th>2</th><td><a href="{url}">课程甲</a></td></tr></tbody></table>"#
    );
    let detail = r#"<div class="mc-body"><p>课程名称：课程甲</p><table>
<tr><th>上课时间</th><td>星期一： 第1、2、3节。</td></tr>
<tr><th>上课地点</th><td>详情教室</td></tr>
<tr><th>上课周次</th><td>1、3、6</td></tr></table></div>"#;
    for frame in [false, true] {
        let requests = Arc::new(Mutex::new(Vec::new()));
        let mut host = LoginHost::new_without_window(school("ucas"), (|| 0) as fn() -> i64);
        host.ucas_transport = Arc::new(FakeDetails {
            requests: requests.clone(),
            response: Ok(SepTransportResponse {
                status: 200,
                headers: Vec::new(),
                body: detail.as_bytes().to_vec(),
            }),
        });
        deliver(&mut host, &grid, frame);
        assert_eq!(host.result(), &LoginHostResult::Pending);
        assert!(host.is_capturing());
        finish_background(&mut host);
        let LoginHostResult::Parsed(parsed) = host.result() else {
            panic!("UCAS 应完成合并和解析");
        };
        assert_eq!(parsed.courses.len(), 2);
        assert!(parsed.raw_source.contains("详情教室"));
        assert_eq!(
            parsed
                .courses
                .iter()
                .map(|course| (
                    course.room.as_str(),
                    course.day,
                    course.start_node,
                    course.end_node,
                    course.start_week,
                    course.end_week,
                    course.course_type
                ))
                .collect::<Vec<_>>(),
            vec![
                ("详情教室", 1, 1, 2, 1, 3, 1),
                ("详情教室", 1, 1, 2, 6, 6, 0)
            ]
        );
        assert_eq!(host.take_capture_record().unwrap().html, grid);
        let requests = requests.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].url, url);
        assert!(requests[0]
            .headers
            .iter()
            .all(|(name, _)| !name.eq_ignore_ascii_case("Cookie")
                && !name.eq_ignore_ascii_case("Referer")));
    }
}

#[test]
fn ucas_network_failure_remains_retryable_and_cannot_look_like_empty_success() {
    let mut host = LoginHost::new_without_window(school("ucas"), (|| 0) as fn() -> i64);
    host.ucas_transport = Arc::new(FakeDetails {
        requests: Arc::new(Mutex::new(Vec::new())),
        response: Err("mock timeout".to_string()),
    });
    deliver(
        &mut host,
        r#"<a href="/course/coursetime/101">课程</a>"#,
        false,
    );
    finish_background(&mut host);
    assert!(matches!(host.result(), LoginHostResult::ParseError(_)));
    assert!(host
        .take_retryable_error()
        .unwrap()
        .contains("mock timeout"));
    assert_eq!(host.result(), &LoginHostResult::Pending);
    assert_eq!(
        host.take_capture_record().unwrap().html,
        r#"<a href="/course/coursetime/101">课程</a>"#
    );
}

#[test]
fn cancel_drops_pending_detail_delivery() {
    let mut host = LoginHost::new_without_window(school("ucas"), || 0);
    let (tx, rx) = channel();
    host.capture_parse_rx = Some(rx);
    host.cancel_capture();
    assert!(tx
        .send(CaptureDelivery::parse_error("stale".to_string()))
        .is_err());
    host.pump();
    assert_eq!(host.result(), &LoginHostResult::Pending);
    assert!(!host.is_capturing());
}

#[test]
fn frame_delivery_keeps_paths_and_all_frames_when_empty_status_is_updated() {
    let mut host = LoginHost::new_without_window(school("thu"), || 0);
    host.capture_record = Some(FrameCaptureResult {
        selected_frame_path: Some(vec!["top".to_string(), "timetable".to_string()]),
        html: UNSUPPORTED.to_string(),
        matched_anchors: vec!["thu".to_string()],
        course_count: 7,
        status: FrameCaptureStatus::Ok,
        blocked_frames: vec!["https://blocked.example/".to_string()],
        retry_count: 2,
        max_depth_reached: 3,
        skipped_frames: vec!["sidebar".to_string()],
        diagnostic_hint: String::new(),
        all_frames: vec![("top".to_string(), UNSUPPORTED.to_string())],
    });
    host.finalize_frame_delivery(UNSUPPORTED.to_string());
    assert_eq!(host.take_retryable_error().as_deref(), Some(THU_ZH));
    let record = host.take_capture_record().unwrap();
    assert_eq!(record.status, FrameCaptureStatus::EmptySemester);
    assert_eq!(record.course_count, 0);
    assert_eq!(
        record.selected_frame_path,
        Some(vec!["top".to_string(), "timetable".to_string()])
    );
    assert_eq!(record.matched_anchors, vec!["thu"]);
    assert_eq!(record.retry_count, 2);
    assert_eq!(record.max_depth_reached, 3);
    assert_eq!(
        record.all_frames,
        vec![("top".to_string(), UNSUPPORTED.to_string())]
    );
}
