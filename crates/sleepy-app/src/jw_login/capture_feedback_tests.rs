//! 宿主回归，不创建 WebView，也不请求真实学校。
//! 期望来自固定 Android b356e2349 JwImportActivity.kt:1161-1187/1256-1267，
//! JwWebViewLoginScreen.kt:308-314/2973-2999 及对应中英文资源。

use super::*;
use crate::jw_login::capture_feedback::preview_attempts;
use crate::jw_login::frames::FrameCaptureStatus;
use crate::jw_login::sep_protocol::{SepTransport, SepTransportRequest, SepTransportResponse};
use std::cell::Cell;
use std::rc::Rc;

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
    // Android JwParseDiagnostics.kt:125-141 将页面正文的“暂无课表”判为空学期，
    // JwImportActivity.kt:1181-1182/1628 使用诊断文案，不走空白输入的后备。
    let empty = include_str!(
        "../../../../tests/fixtures/android/jw_fixtures/cf-chengfang/empty_timetable.html"
    );
    for frame in [false, true] {
        for (locale, cases) in [
            ("zh-CN", [("thu", UNSUPPORTED, THU_ZH),
                ("thu", login, "测试大学 的会话已过期或未登录,请重新登录后停留到个人课表页再抓取"),
                ("cf", empty, "测试大学 页面声明本学期暂无课程,请确认所选学期")]),
            ("en", [("thu", UNSUPPORTED, THU_EN),
                ("thu", login, "测试大学 session expired or is not logged in. Log in again, stay on the personal schedule page, then fetch"),
                ("cf", empty, "测试大学 reports no courses this semester. Check the selected semester")]),
        ] {
            for (ty, html, expected) in cases {
                let context = format!("frame={frame}, locale={locale}, protocol={ty}, expected={expected}");
                let mut host = LoginHost::new_without_window(school(ty), (|| 0) as fn() -> i64);
                host.locale = locale.to_string();
                deliver(&mut host, html, frame);
                assert_eq!(host.result(), &LoginHostResult::FetchError(expected.to_string()), "{context}");
                assert_eq!(host.take_retryable_error().as_deref(), Some(expected), "{context}");
                assert_eq!(host.result(), &LoginHostResult::Pending, "{context}");
                assert!(!host.is_capturing(), "{context}");
                let record = host.take_capture_record().unwrap_or_else(|| panic!("空课必须可主动导出原文: {context}"));
                assert_eq!(record.status, FrameCaptureStatus::EmptySemester, "{context}");
                assert_eq!(record.course_count, 0, "{context}");
                assert_eq!(record.html, html, "{context}");
                assert!(host.take_capture_record().is_none(), "{context}");
                assert!(!expected.contains("private-account"), "{context}");
            }
        }
    }
}

#[test]
fn frame_and_script_empty_courses_reach_all_seven_localized_diagnostics() {
    // Android JwParseDiagnostics:83-237、DiagMapper:1623-1678。
    // private-* 只在内存测试输入里；最终错误只含固定资源和安全指纹。
    let cases = [
        (
            "thu",
            "<body>请输入账号<input value='private-account'></body>",
            "jw_diag_session_expired",
            "",
        ),
        (
            "thu",
            "<body>private-page</body>",
            "jw_diag_no_container",
            "",
        ),
        (
            "thu",
            "<table id='kbtable'><tr><td>private-page</td></tr></table>",
            "jw_diag_header_no_node",
            "",
        ),
        (
            "thu",
            "<table id='kbtable'><tr><td>第1节<img alt='private-page'></td></tr></table>",
            "jw_diag_image_cells",
            "",
        ),
        (
            "thu",
            "<body>本学期暂无课程 private-page</body>",
            "jw_diag_empty_semester",
            "",
        ),
        ("cf", r#"{"kbList":[]}"#, "jw_diag_wrong_protocol", ""),
        ("thu", r#"{"kbList":[]}"#, "jw_diag_unknown_empty", "kbList"),
    ];
    for frame in [false, true] {
        for locale in ["zh-CN", "en"] {
            for (ty, html, key, features) in cases {
                let mut host = LoginHost::new_without_window(school(ty), (|| 0) as fn() -> i64);
                host.locale = locale.to_string();
                let mut expected = resolve_string_locale(key, locale)
                    .replacen("%1$s", "测试大学", 1)
                    .replacen("%2$s", features, 1);
                if !features.is_empty() {
                    expected.push_str(&format!("（{features}）"));
                }
                deliver(&mut host, html, frame);
                assert_eq!(
                    host.take_retryable_error(),
                    Some(expected.clone()),
                    "frame={frame}, locale={locale}, category={key}"
                );
                assert!(!expected.contains("private-"));
                assert_eq!(host.result(), &LoginHostResult::Pending);
                assert!(!host.is_capturing());
            }
        }
    }
}

#[test]
fn empty_course_failures_append_campus_hint_before_qz_hint() {
    let campus_hosts = [
        "jwgl.lyu.edu.cn",
        "jwxt.lyu.edu.cn",
        "jwxt.neu.edu.cn",
        "newxk.urp.seu.edu.cn",
        "xsjw2018.jw.scut.edu.cn",
        "jxglstu.hfut.edu.cn",
        "zdbk.zju.edu.cn",
        "jw.ustc.edu.cn",
        "jwms.bit.edu.cn",
        "jxzxehallapp.bit.edu.cn",
        "csujwc.its.csu.edu.cn",
        "jwxt.whut.edu.cn",
        "jwxt.scnu.edu.cn",
        "hdjw.hnu.edu.cn",
        "jw.ruc.edu.cn",
        "jw.dhu.edu.cn",
        "jw.ahu.edu.cn",
        "jwxt.cumtb.edu.cn",
        "jwxt.ybu.edu.cn",
        "jwgl.shzu.edu.cn",
        "eams.uestc.edu.cn",
        "eams.sufe.edu.cn",
        "jwglnew.hunnu.edu.cn",
        "aao-eas.nuaa.edu.cn",
        "jwgl.gzhmu.edu.cn",
        "scu.edu.cn",
    ];
    let html = "<table id='kbtable'><tr><td>第1节</td></tr></table>";
    for frame in [false, true] {
        for locale in ["zh-CN", "en"] {
            let campus = resolve_string_locale("jw_diag_campus_vpn_hint", locale);
            let qz = resolve_string_locale("jw_diag_qz_vpn_hint", locale);
            for host_name in campus_hosts.into_iter().chain(["example.edu.cn"]) {
                let mut config = school("qz");
                config.url = format!("https://{host_name}/");
                let mut host = LoginHost::new_without_window(config, (|| 0) as fn() -> i64);
                host.locale = locale.to_string();
                deliver(&mut host, html, frame);
                let message = host.take_retryable_error().unwrap();
                if host_name == "example.edu.cn" {
                    assert!(message.ends_with(&format!("\n\n{qz}")));
                    assert!(!message.contains(&campus));
                } else {
                    assert!(
                        message.ends_with(&format!("\n\n{campus}")),
                        "{host_name}: {message}"
                    );
                    assert!(!message.contains(&qz));
                }
            }
        }
    }
}

#[test]
fn script_unknown_failures_use_parse_empty_instead_of_private_bridge_hint() {
    for locale in ["zh-CN", "en"] {
        for raw in [
            r#"{"ok":false,"captureId":"unknown","err":"private-account private-cookie private-body"}"#,
            r#"{"ok":true,"captureId":"unknown","data":""}"#,
            "invalid-json",
        ] {
            let mut host = LoginHost::new_without_window(school("thu"), || 0);
            host.locale = locale.to_string();
            host.session
                .runtime_mut()
                .evaluate_fetch_with_timeout("js", 5000, "unknown", false);
            host.push_event_for_test(LoginShellEvent::WiseduResult(raw.to_string()));
            host.pump();
            assert_eq!(
                host.take_retryable_error(),
                Some(resolve_string_locale("jw_parse_empty", locale))
            );
            assert_eq!(host.result(), &LoginHostResult::Pending);
        }
    }
}

#[test]
fn native_window_absence_is_localized_and_never_starts_a_capture() {
    for ty in ["neu", "thu", "sg_asset"] {
        for locale in ["zh-CN", "en"] {
            let selected = school(ty);
            let config = super::super::open_request::login_shell_config_for(&selected);
            let mut host = LoginHost::new_without_window(selected, || 0);
            // 保留 open 的配置，模拟真实窗口已失效；不创建原生窗口。
            host.config = Some(config);
            assert!(!host.should_announce_fetching());
            host.request_capture("not-ready", locale).unwrap();
            assert!(!host.is_capturing());
            assert_eq!(
                host.take_notice(),
                Some(resolve_string_locale("jw_webview_not_ready", locale))
            );
            assert_eq!(
                host.take_retryable_error(),
                Some(resolve_string_locale("jw_parse_empty", locale))
            );
            assert!(host.take_notice().is_none());
            assert!(host.take_capture_record().is_none());
        }
    }
}

#[test]
fn script_period_warning_reaches_notice_outlet_before_result_is_consumed() {
    use crate::render::strings::{current_ui_locale, set_ui_locale};
    let original_locale = current_ui_locale();
    for (ty, key, data) in [
        (
            "cqu",
            "jw_fetch_no_courses",
            include_str!("../../../../tests/fixtures/android/my_table_cqu.json"),
        ),
        ("yethan", "jw_fetch_fallback_periods", "{}"),
    ] {
        for locale in ["zh-CN", "en"] {
            set_ui_locale(locale);
            let mut host = LoginHost::new_without_window(school(ty), || 0);
            host.request_capture("period-warning", locale).unwrap();
            let envelope = serde_json::json!({
                "ok":true, "captureId":"period-warning", "data":data, "periods":[],
            });
            host.push_event_for_test(LoginShellEvent::WiseduResult(envelope.to_string()));
            host.pump();
            assert_eq!(host.take_notice(), Some(resolve_string_locale(key, locale)));
            assert!(host.take_notice().is_none());
            assert!(!matches!(host.result(), LoginHostResult::Pending));
        }
    }
    set_ui_locale(&original_locale);
}

#[test]
fn capture_notices_preserve_order_even_when_course_parsing_fails() {
    let mut host = LoginHost::new_without_window(school("thu"), || 0);
    let mut raw = capture("thu", "<body>本学期暂无课程</body>");
    raw.snackbars = vec!["first notice".into(), "second notice".into()];
    host.finalize_capture(raw, String::new());
    assert!(matches!(host.result(), LoginHostResult::FetchError(_)));
    assert_eq!(host.take_notice().as_deref(), Some("first notice"));
    assert_eq!(host.take_notice().as_deref(), Some("second notice"));
    assert!(host.take_notice().is_none());
}

#[test]
fn script_blank_response_is_retryable_before_capture_parsing() {
    use crate::render::strings::{current_ui_locale, set_ui_locale};

    // Android JwWebViewLoginScreen.kt:308-314：空白 data 上报 UNKNOWN/
    // jw_fetch_failed_no_response，不调用 onHtmlCaptured。Activity:1267
    // 最终统一映射到 jw_parse_empty，桥内部 hint 不应直接显示。
    let original_locale = current_ui_locale();
    for (locale, expected) in [
        ("zh-CN", "解析结果为空，请确认已到达「个人课表」页（而非首页/登录页）"),
        (
            "en",
            "Parse result is empty. Please make sure you are on the My Schedule page (not home/login page)",
        ),
    ] {
        set_ui_locale(locale); // 线程局部，与现有语言测试一致，不影响并行测试。
        for html in ["", " \t\r\n"] {
            let context = format!("frame=false, locale={locale}, html={html:?}");
            let mut host = LoginHost::new_without_window(school("thu"), (|| 0) as fn() -> i64);
            host.locale = locale.to_string();
            deliver(&mut host, html, false);
            assert_eq!(
                host.result(),
                &LoginHostResult::FetchError(expected.to_string()),
                "{context}"
            );
            assert_eq!(
                host.take_retryable_error().as_deref(),
                Some(expected),
                "{context}"
            );
            assert_eq!(host.result(), &LoginHostResult::Pending, "{context}");
            assert!(!host.is_capturing(), "{context}");
            assert!(host.take_capture_record().is_none(), "{context}");
        }
    }
    set_ui_locale(&original_locale);
}

#[test]
fn frame_blank_response_retries_then_reports_pending_navigation() {
    use crate::jw_login::frames::CAPTURE_RETRY_INTERVAL_MS;

    // Android JwWebViewLoginScreen.kt:2952-2956/2975-2995：空帧先重试，
    // 耗尽后 IFRAME_NAV_PENDING；Activity:1261 使用固定界面文案。
    for (locale, expected) in [
        ("zh-CN", "课表框架尚未开始加载，请等待页面完整显示课表后再点「导入此页」"),
        ("en", "The timetable frame has not started loading. Wait until the timetable is fully displayed, then tap Import this page again"),
    ] {
        let blank_snapshot = serde_json::json!({
            "ok": true, "url": "https://example.edu.cn/", "depth": 8,
            "frames": [{
                "name": "(top)", "src": "https://example.edu.cn/",
                "depth": 0, "path": [], "html": "", "blocked": "",
            }],
        }).to_string();
        for raw in [String::new(), "null".to_string(), blank_snapshot] {
            let context = format!("frame=true, locale={locale}, raw={raw:?}");
            let now = Rc::new(Cell::new(0_i64));
            let clock = { let now = now.clone(); move || now.get() };
            let mut host = LoginHost::new_without_window(school("thu"), clock);
            host.locale = locale.to_string();
            let generation = host.begin_frame_capture_for_test(Some("thu"), "https://example.edu.cn/");
            for retry in 0..3 {
                host.push_event_for_test(LoginShellEvent::FrameSnapshot(raw.clone(), generation));
                host.pump();
                assert_eq!(host.result(), &LoginHostResult::Pending, "{context}, retry={retry}");
                assert!(host.is_capturing(), "{context}, retry={retry}");
                now.set(now.get() + CAPTURE_RETRY_INTERVAL_MS as i64);
                host.pump();
            }
            host.push_event_for_test(LoginShellEvent::FrameSnapshot(raw, generation));
            host.pump();
            assert_eq!(host.result(), &LoginHostResult::FetchError(expected.to_string()), "{context}");
            assert_eq!(host.take_retryable_error().as_deref(), Some(expected), "{context}");
            assert_eq!(host.result(), &LoginHostResult::Pending, "{context}");
            assert!(!host.is_capturing(), "{context}");
            let record = host.take_capture_record().unwrap_or_else(|| panic!("{context}"));
            assert_eq!(record.status, FrameCaptureStatus::IframeNavPending, "{context}");
            assert_eq!(record.retry_count, 3, "{context}");
            assert_eq!(record.course_count, 0, "{context}");
            assert_eq!(record.html, "", "{context}");
            assert!(host.take_capture_record().is_none(), "{context}");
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
