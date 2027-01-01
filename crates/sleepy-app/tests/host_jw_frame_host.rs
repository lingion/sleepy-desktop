//! host-runtime 义务 11 (jw-3 宿主帧遍历): 基线 JwWebViewLoginScreen.kt
//! captureOnce(:2946-2971) + captureWithRetry(:2974-2999) + 抓取回调
//! (:816-841) 的宿主侧编排。frames.rs 已锁纯决策层, 本模块补宿主状态机:
//! 请求抓取(reset retry) → 消费 FrameSnapshot 原文 → unwrap/select/retry
//! → RetryAfterMs(1500) 宿主定时器重发脚本 → Done 按基线路由
//! (THU/UCAS WRONG_PAGE hint 覆盖 :821-830; OK/EMPTY_SEMESTER →
//! deliverPageCapture 非 THU 直通 :246-248; 其余 → onCaptureError)。
//! THU 学期采集 producer(JwThuSemesterCapture) 归 jw 批 DECLARED_ONLY。
//! WebView 真注入/真回传归 CI 冒烟, 本测试全部纯 CPU 假时钟。

use std::cell::Cell;
use std::rc::Rc;

use sleepy_app::host::jw_frame_host::{route_capture_result, FrameHostOutcome, JwFrameHost};
use sleepy_app::jw_login::frames::{
    capture_script, FrameCaptureResult, FrameCaptureStatus, FrameParsers, CAPTURE_MAX_DEPTH,
};
use sleepy_app::render::strings::resolve_string_locale;

/// 可控计数解析器: 驱动 select_best_frame 的探针/声明分支到确定课程数。
struct FakeParsers {
    declared: usize,
    best: usize,
}

impl FrameParsers for FakeParsers {
    fn old_qz_super_has_courses(&self, _html: &str) -> bool {
        false
    }
    fn declared_course_count(&self, _ty: &str, _html: &str) -> usize {
        self.declared
    }
    fn best_course_count(&self, _html: &str) -> usize {
        self.best
    }
}

fn clock_host(locale: &str) -> (JwFrameHost<impl Fn() -> i64 + Clone>, Rc<Cell<i64>>) {
    let now = Rc::new(Cell::new(0i64));
    let tick = now.clone();
    (JwFrameHost::new(move || tick.get(), locale), now)
}

fn top_frame(html: &str) -> serde_json::Value {
    serde_json::json!({
        "name": "(top)", "src": "https://jw.example.edu/", "depth": 0,
        "path": [], "html": html, "blocked": ""
    })
}

fn frames_json(frames: Vec<serde_json::Value>) -> String {
    serde_json::json!({
        "ok": true, "url": "https://jw.example.edu/", "depth": CAPTURE_MAX_DEPTH,
        "frames": frames
    })
    .to_string()
}

/// 无锚点长页: WRONG_PAGE 且非空壳(含 div, check_html Ready)。
const PORTAL_HTML: &str =
    "<html><body><div>门户应用列表页, 没有任何课表容器锚点, 内容足够长不怕空壳判定</div></body></html>";
/// 含 Table1 锚点页: 未声明协议 → 锚点候选/探针 → OK。
const TABLE_HTML: &str =
    "<html><body><table id=\"Table1\"><tr><td>高等数学</td></tr></table></body></html>";
/// 空 iframe 壳: check_blank_shell true → DELAY 重试。
const BLANK_SHELL: &str = "<html><body></body></html>";

#[test]
fn no_response_retries_three_times_then_gives_up_iframe_nav_pending() {
    // 基线: 无响应结果 html="" → check_html DELAY(:790) → 1500ms 重试,
    // retry>=3 GIVE_UP → html 空 → IFRAME_NAV_PENDING + 重试文案(:2987-2993)。
    let (mut h, now) = clock_host("zh-CN");
    h.request_capture(None, "https://jw.example.edu/");
    let p = FakeParsers {
        declared: 0,
        best: 0,
    };
    for i in 0..3 {
        let out = h.on_frame_snapshot(None, &p);
        assert_eq!(
            out,
            FrameHostOutcome::RetryScheduled(1500),
            "第 {i} 轮应重试"
        );
        now.set(now.get() + 1500);
        assert!(h.tick().is_some(), "到期应重发抓取脚本");
    }
    let out = h.on_frame_snapshot(None, &p);
    match out {
        FrameHostOutcome::Error { result, hint } => {
            assert_eq!(result.status, FrameCaptureStatus::IframeNavPending);
            assert_eq!(result.retry_count, 3);
            // 基线 onCaptureError(:1259) 对 IFRAME_NAV_PENDING 用固定文案
            // jw_err_iframe_nav_pending, 不透传重试次数/原始 diagnosticHint
            // (那条带"(重试 N 次)"的文案只是 FrameCaptureResult 内部产物,
            // 从未在基线 UI 上出现过)。
            assert_eq!(
                hint,
                resolve_string_locale("jw_err_iframe_nav_pending", "zh-CN")
            );
        }
        other => panic!("重试耗尽应走 onCaptureError, 实际 {other:?}"),
    }
}

#[test]
fn raw_null_literal_is_also_no_response() {
    let (mut h, _now) = clock_host("zh-CN");
    h.request_capture(None, "https://jw.example.edu/");
    let p = FakeParsers {
        declared: 0,
        best: 0,
    };
    assert_eq!(
        h.on_frame_snapshot(Some("null"), &p),
        FrameHostOutcome::RetryScheduled(1500),
        "raw==\"null\" 与 None 同判无响应(:2952)"
    );
}

#[test]
fn tick_waits_full_interval_then_reemits_script_once() {
    let (mut h, now) = clock_host("zh-CN");
    let script = h.request_capture(None, "https://jw.example.edu/");
    let p = FakeParsers {
        declared: 0,
        best: 0,
    };
    let raw = frames_json(vec![top_frame(BLANK_SHELL)]);
    assert_eq!(
        h.on_frame_snapshot(Some(&raw), &p),
        FrameHostOutcome::RetryScheduled(1500)
    );
    now.set(1499);
    assert!(h.tick().is_none(), "未到期不重发");
    now.set(1500);
    assert_eq!(
        h.tick().as_deref(),
        Some(script.as_str()),
        "到期重发同一脚本"
    );
    assert!(h.tick().is_none(), "定时器一次性, 发后清除");
}

#[test]
fn request_capture_resets_retry_count() {
    let (mut h, now) = clock_host("zh-CN");
    let p = FakeParsers {
        declared: 0,
        best: 0,
    };
    let raw = frames_json(vec![top_frame(BLANK_SHELL)]);
    h.request_capture(None, "https://jw.example.edu/");
    for _ in 0..3 {
        assert_eq!(
            h.on_frame_snapshot(Some(&raw), &p),
            FrameHostOutcome::RetryScheduled(1500)
        );
        now.set(now.get() + 1500);
        h.tick();
    }
    assert_eq!(h.retry_count(), 3);
    // 用户再点导入 = captureWithRetry(wv, 0, ...) 从头计。
    h.request_capture(None, "https://jw.example.edu/");
    assert_eq!(h.retry_count(), 0);
    assert_eq!(
        h.on_frame_snapshot(Some(&raw), &p),
        FrameHostOutcome::RetryScheduled(1500),
        "重置后重新获得 3 次重试预算"
    );
}

#[test]
fn wrong_page_thu_hint_override_zh_and_en() {
    // 基线 :821-824: WRONG_PAGE && TYPE_THU → thuPageHintMsg。
    let raw = frames_json(vec![top_frame(PORTAL_HTML)]);
    let p = FakeParsers {
        declared: 0,
        best: 0,
    };
    let (mut h, _now) = clock_host("zh-CN");
    h.request_capture(Some("thu"), "https://zhjw.example.edu/");
    match h.on_frame_snapshot(Some(&raw), &p) {
        FrameHostOutcome::Error { result, hint } => {
            assert_eq!(result.status, FrameCaptureStatus::WrongPage);
            assert_eq!(
                hint,
                resolve_string_locale("jw_err_thu_course_page", "zh-CN")
            );
            assert!(hint.contains("整体课表"), "zh 文案应为基线原文而非裸键");
        }
        other => panic!("WRONG_PAGE 应走错误路由, 实际 {other:?}"),
    }
    let (mut h_en, _) = clock_host("en");
    h_en.request_capture(Some("thu"), "https://zhjw.example.edu/");
    match h_en.on_frame_snapshot(Some(&raw), &p) {
        FrameHostOutcome::Error { hint, .. } => {
            assert_eq!(hint, resolve_string_locale("jw_err_thu_course_page", "en"));
            assert!(
                hint.contains("Overall Timetable"),
                "en 文案应为基线英文原文"
            );
        }
        other => panic!("en 同判, 实际 {other:?}"),
    }
}

#[test]
fn wrong_page_ucas_hint_only_when_on_sep_portal_url() {
    // 基线 :825-830: WRONG_PAGE && TYPE_UCAS && wv.url 含 sep.ucas.ac.cn
    // → sepPortalHintMsg; 否则保留 result.diagnosticHint。
    let raw = frames_json(vec![top_frame(PORTAL_HTML)]);
    let p = FakeParsers {
        declared: 0,
        best: 0,
    };
    let (mut h, _) = clock_host("zh-CN");
    h.request_capture(Some("ucas"), "https://sep.ucas.ac.cn/appStore");
    match h.on_frame_snapshot(Some(&raw), &p) {
        FrameHostOutcome::Error { hint, .. } => {
            assert_eq!(
                hint,
                resolve_string_locale("jw_err_ucas_sep_portal", "zh-CN")
            );
            assert!(hint.contains("选课系统"));
        }
        other => panic!("应错误路由, 实际 {other:?}"),
    }
    let (mut h2, _) = clock_host("zh-CN");
    h2.request_capture(Some("ucas"), "https://xkgo.ucas.ac.cn/other");
    match h2.on_frame_snapshot(Some(&raw), &p) {
        FrameHostOutcome::Error { result, hint } => {
            assert_eq!(hint, result.diagnostic_hint, "非 SEP 门户保留原诊断文案");
            assert_eq!(hint, "当前页面未检测到课表容器");
        }
        other => panic!("应错误路由, 实际 {other:?}"),
    }
}

#[test]
fn ok_result_delivers_selected_frame_html() {
    // 基线 :832-833 OK → deliverPageCapture(r.html); 非 THU 直通
    // onHtmlCaptured(:246-248)。探针课程数>0 → OK 即刻 READY。
    let raw = frames_json(vec![top_frame(TABLE_HTML)]);
    let p = FakeParsers {
        declared: 0,
        best: 3,
    };
    let (mut h, _) = clock_host("zh-CN");
    h.request_capture(None, "https://jw.example.edu/");
    match h.on_frame_snapshot(Some(&raw), &p) {
        FrameHostOutcome::Deliver { html } => assert_eq!(html, TABLE_HTML),
        other => panic!("OK 应交付 html, 实际 {other:?}"),
    }
}

#[test]
fn quoted_json_literal_is_unwrapped_before_traversal() {
    // evaluateJavascript 回传带引号字符串字面量(:2959-2962), 宿主消费
    // 原文时必须先解一层, 否则 from_json 全空 → 误判无课。
    let inner = frames_json(vec![top_frame(TABLE_HTML)]);
    let quoted = serde_json::to_string(&inner).unwrap();
    let p = FakeParsers {
        declared: 0,
        best: 2,
    };
    let (mut h, _) = clock_host("zh-CN");
    h.request_capture(None, "https://jw.example.edu/");
    match h.on_frame_snapshot(Some(&quoted), &p) {
        FrameHostOutcome::Deliver { html } => assert_eq!(html, TABLE_HTML),
        other => panic!("引号字面量应解包后正常交付, 实际 {other:?}"),
    }
}

#[test]
fn empty_semester_routes_to_deliver_and_session_expired_to_error() {
    // 路由面 (:831-840): EMPTY_SEMESTER 与 OK 同交付; SESSION_EXPIRED
    // 走错误且保留原 hint(无 THU/UCAS 覆盖条件)。
    let mut r = FrameCaptureResult {
        selected_frame_path: None,
        html: TABLE_HTML.to_owned(),
        matched_anchors: vec!["Table1".to_owned()],
        course_count: 0,
        status: FrameCaptureStatus::EmptySemester,
        blocked_frames: Vec::new(),
        retry_count: 0,
        max_depth_reached: 0,
        skipped_frames: Vec::new(),
        diagnostic_hint: String::new(),
        all_frames: Vec::new(),
    };
    match route_capture_result(r.clone(), None, "https://jw.example.edu/", "zh-CN") {
        FrameHostOutcome::Deliver { html } => assert_eq!(html, TABLE_HTML),
        other => panic!("EMPTY_SEMESTER 应交付, 实际 {other:?}"),
    }
    r.status = FrameCaptureStatus::SessionExpired;
    r.diagnostic_hint = "检测到登录页/会话过期特征".to_owned();
    match route_capture_result(r, Some("thu"), "https://zhjw.example.edu/", "zh-CN") {
        FrameHostOutcome::Error { hint, .. } => {
            // 基线 onCaptureError(:1264) 对 SESSION_EXPIRED 恒用
            // jw_err_session_expired, 不透传原始 diagnosticHint, 也不受
            // THU/UCAS 覆盖影响(那两条覆盖只对 WRONG_PAGE 生效)。
            assert_eq!(
                hint,
                resolve_string_locale("jw_err_session_expired", "zh-CN"),
                "SESSION_EXPIRED 恒用固定文案, 非 WRONG_PAGE 也不做 THU 覆盖"
            );
        }
        other => panic!("SESSION_EXPIRED 应错误路由, 实际 {other:?}"),
    }
}

#[test]
fn request_capture_script_follows_declared_thu_template() {
    let (mut h, _) = clock_host("zh-CN");
    let thu = h.request_capture(Some("thu"), "https://zhjw.example.edu/");
    assert_eq!(thu, capture_script(Some("thu")));
    assert!(thu.contains("p_xnxq"), "THU 用学期快照 JS");
    assert!(thu.ends_with("(8);"), "深度实参 8");
    let plain = h.request_capture(None, "https://jw.example.edu/");
    assert!(!plain.contains("p_xnxq"), "非 THU 原模板");
    assert_eq!(plain, capture_script(None));
}

#[test]
fn hint_strings_match_baseline_zh_and_en_verbatim() {
    // values strings.xml:1220/686 + values-en strings.xml:1194/518 逐字。
    assert_eq!(
        resolve_string_locale("jw_err_thu_course_page", "zh-CN"),
        "尚未检测到清华大学「整体课表」的课程脚本。请登录选课系统、打开「整体课表」、选好学期后再点「导入此页」"
    );
    assert_eq!(
        resolve_string_locale("jw_err_ucas_sep_portal", "zh-CN"),
        "您还停在中国科学院大学 SEP 门户页。请登录后在应用列表里点「选课系统」，进入课表页后再点导入"
    );
    assert_eq!(
        resolve_string_locale("jw_err_thu_course_page", "en"),
        "No THU Overall Timetable course script was found. Sign in, open Overall Timetable, select the semester, then tap Import This Page."
    );
    assert_eq!(
        resolve_string_locale("jw_err_ucas_sep_portal", "en"),
        "You are still on the UCAS SEP portal page. After signing in, open Course Selection System from the app list, then import on the timetable page"
    );
}

#[test]
fn cross_domain_iframe_blocked_maps_to_err_template_with_hint_substitution() {
    // 基线 onCaptureError(:1258): CROSS_DOMAIN_IFRAME_BLOCKED →
    // jw_err_cross_domain_iframe(hint), %1$s 取原始 diagnosticHint。
    let r = FrameCaptureResult {
        selected_frame_path: None,
        html: String::new(),
        matched_anchors: Vec::new(),
        course_count: 0,
        status: FrameCaptureStatus::CrossDomainIframeBlocked,
        blocked_frames: vec!["(top)>0".to_owned()],
        retry_count: 0,
        max_depth_reached: 0,
        skipped_frames: Vec::new(),
        diagnostic_hint: "跨域帧: https://other.example.edu/".to_owned(),
        all_frames: Vec::new(),
    };
    match route_capture_result(r, None, "https://jw.example.edu/", "zh-CN") {
        FrameHostOutcome::Error { hint, .. } => {
            let expected = resolve_string_locale("jw_err_cross_domain_iframe", "zh-CN").replacen(
                "%1$s",
                "跨域帧: https://other.example.edu/",
                1,
            );
            assert_eq!(hint, expected);
            assert!(hint.contains("跨域帧: https://other.example.edu/"));
        }
        other => panic!("CROSS_DOMAIN_IFRAME_BLOCKED 应错误路由, 实际 {other:?}"),
    }
}

#[test]
fn container_empty_after_delay_uses_fixed_template_not_raw_hint() {
    // 基线 onCaptureError(:1259): CONTAINER_EMPTY_AFTER_DELAY → 固定
    // jw_err_container_empty_after_delay, 不透传重试次数文案。
    let r = FrameCaptureResult {
        selected_frame_path: Some(vec!["(top)".to_owned()]),
        html: "<html><body><div>容器壳</div></body></html>".to_owned(),
        matched_anchors: Vec::new(),
        course_count: 0,
        status: FrameCaptureStatus::ContainerEmptyAfterDelay,
        blocked_frames: Vec::new(),
        retry_count: 3,
        max_depth_reached: 0,
        skipped_frames: Vec::new(),
        diagnostic_hint: "课表容器存在但内容未填充(重试 3 次), 请等待页面完全加载后再点导入"
            .to_owned(),
        all_frames: Vec::new(),
    };
    match route_capture_result(r, None, "https://jw.example.edu/", "zh-CN") {
        FrameHostOutcome::Error { hint, .. } => {
            assert_eq!(
                hint,
                resolve_string_locale("jw_err_container_empty_after_delay", "zh-CN")
            );
        }
        other => panic!("CONTAINER_EMPTY_AFTER_DELAY 应错误路由, 实际 {other:?}"),
    }
}

#[test]
fn unknown_status_falls_back_to_jw_parse_empty() {
    // 基线 onCaptureError(:1265) else 分支 → jw_parse_empty(解析异常/
    // WebView 无响应等兜底状态, 对位 captureOnce 解析异常/无回调两条)。
    let r = FrameCaptureResult {
        selected_frame_path: None,
        html: String::new(),
        matched_anchors: Vec::new(),
        course_count: 0,
        status: FrameCaptureStatus::Unknown,
        blocked_frames: Vec::new(),
        retry_count: 0,
        max_depth_reached: 0,
        skipped_frames: Vec::new(),
        diagnostic_hint: "WebView 未返回响应".to_owned(),
        all_frames: Vec::new(),
    };
    match route_capture_result(r, None, "https://jw.example.edu/", "zh-CN") {
        FrameHostOutcome::Error { hint, .. } => {
            assert_eq!(hint, resolve_string_locale("jw_parse_empty", "zh-CN"));
        }
        other => panic!("Unknown 应错误路由, 实际 {other:?}"),
    }
}
