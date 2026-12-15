//! shell-4 SEP XRW 剥离协议执行体契约 — 基线 SepXrwRequestInterceptor.kt
//! execute/serve/leaveHostRedirect/reasonPhrase 全链对位, 传输 trait 注入
//! (测试 fake, 生产 reqwest blocking + MirroredCookieJar)。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sleepy_app::jw_login::cookies::{CookieJar, SEP_CONNECT_TIMEOUT_MS, SEP_READ_TIMEOUT_MS};
use sleepy_app::jw_login::sep_protocol::{
    execute_sep, reason_phrase, SepProxyResponse, SepTransport, SepTransportRequest,
    SepTransportResponse,
};

#[derive(Default)]
struct FakeJar {
    cookies: Arc<Mutex<HashMap<String, String>>>,
    writes: Arc<Mutex<Vec<(String, String)>>>,
}

impl FakeJar {
    fn with(url: &str, value: &str) -> Self {
        let jar = Self::default();
        jar.cookies
            .lock()
            .unwrap()
            .insert(url.to_string(), value.to_string());
        jar
    }
}

impl CookieJar for FakeJar {
    fn cookie_header(&self, url: &str) -> Option<String> {
        self.cookies.lock().unwrap().get(url).cloned()
    }

    fn set_cookie(&mut self, url: &str, set_cookie_value: &str) {
        self.writes
            .lock()
            .unwrap()
            .push((url.to_string(), set_cookie_value.to_string()));
    }
}

struct FakeTransport {
    /// url → 按序弹出的响应。
    responses: Mutex<HashMap<String, Vec<SepTransportResponse>>>,
    requests: Arc<Mutex<Vec<SepTransportRequest>>>,
}

impl FakeTransport {
    fn new() -> Self {
        Self {
            responses: Mutex::default(),
            requests: Arc::default(),
        }
    }

    fn stub(&self, url: &str, status: u16, headers: &[(&str, &str)], body: &[u8]) {
        let resp = SepTransportResponse {
            status,
            headers: headers
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            body: body.to_vec(),
        };
        self.responses
            .lock()
            .unwrap()
            .entry(url.to_string())
            .or_default()
            .push(resp);
    }

    fn with_plan(self) -> Arc<Self> {
        Arc::new(self)
    }
}

impl SepTransport for FakeTransport {
    fn get(&self, request: SepTransportRequest) -> Result<SepTransportResponse, String> {
        self.requests.lock().unwrap().push(request.clone());
        let mut map = self.responses.lock().unwrap();
        let queue = map
            .get_mut(&request.url)
            .unwrap_or_else(|| panic!("未编排的 URL: {}", request.url));
        assert!(!queue.is_empty(), "URL 响应队列已空: {}", request.url);
        Ok(queue.remove(0))
    }
}

fn request(url: &str, headers: &[(&str, &str)]) -> SepTransportRequest {
    SepTransportRequest {
        url: url.to_string(),
        headers: headers
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        webview_user_agent: Some("TestUA/1.0".to_string()),
        connect_timeout: Duration::from_millis(SEP_CONNECT_TIMEOUT_MS),
        read_timeout: Duration::from_millis(SEP_READ_TIMEOUT_MS),
        follow_redirects: false,
    }
}

/// 落地 200: 透传 body、Content-Type 拆 mime/charset、reasonPhrase OK。
#[test]
fn serve_200_preserves_body_and_content_type() {
    let t = FakeTransport::new();
    t.stub(
        "https://sep.ucas.ac.cn/s/login",
        200,
        &[("Content-Type", "text/html; charset=UTF-8")],
        b"<html>ok</html>",
    );
    let t = t.with_plan();
    let mut jar = FakeJar::default();
    let out = execute_sep(
        &request("https://sep.ucas.ac.cn/s/login", &[]),
        &mut jar,
        &*t,
    )
    .unwrap();
    match out {
        SepProxyResponse::Serve {
            status,
            reason,
            mime,
            encoding,
            body,
        } => {
            assert_eq!(status, 200);
            assert_eq!(reason, "OK");
            assert_eq!(mime, "text/html");
            assert_eq!(encoding.as_deref(), Some("utf-8"));
            assert_eq!(body, b"<html>ok</html>");
        }
        other => panic!("应 Serve, got {other:?}"),
    }
}

/// XRW 头必须被剥 (SKIP 列表) + 原头无 UA 时补 webView UA + jar cookie 注入。
#[test]
fn request_strips_xrw_and_injects_ua_and_cookie() {
    let t = FakeTransport::new();
    t.stub("https://sep.ucas.ac.cn/a", 200, &[], b"x");
    let t = t.with_plan();
    let mut jar = FakeJar::with("https://sep.ucas.ac.cn/a", "sid=abc; token=1");
    let req = SepTransportRequest {
        url: "https://sep.ucas.ac.cn/a".to_string(),
        headers: vec![
            (
                "X-Requested-With".to_string(),
                "com.lingion.sleepy".to_string(),
            ),
            ("Accept".to_string(), "text/html".to_string()),
            ("Accept-Encoding".to_string(), "gzip".to_string()),
        ],
        webview_user_agent: Some("TestUA/1.0".to_string()),
        connect_timeout: Duration::from_millis(SEP_CONNECT_TIMEOUT_MS),
        read_timeout: Duration::from_millis(SEP_READ_TIMEOUT_MS),
        follow_redirects: false,
    };
    execute_sep(&req, &mut jar, &*t).unwrap();
    let sent = t.requests.lock().unwrap();
    let headers = &sent[0].headers;
    assert!(headers
        .iter()
        .all(|(k, _)| !k.eq_ignore_ascii_case("X-Requested-With")));
    assert!(headers
        .iter()
        .all(|(k, _)| !k.eq_ignore_ascii_case("Accept-Encoding")));
    assert!(headers
        .iter()
        .any(|(k, v)| k == "Accept" && v == "text/html"));
    assert!(headers
        .iter()
        .any(|(k, v)| k == "User-Agent" && v == "TestUA/1.0"));
    assert!(headers
        .iter()
        .any(|(k, v)| k == "Cookie" && v == "sid=abc; token=1"));
}

/// 原头自带 UA 时不再补 webView UA (基线 :73-75)。
#[test]
fn original_user_agent_wins_over_webview_ua() {
    let t = FakeTransport::new();
    t.stub("https://sep.ucas.ac.cn/a", 200, &[], b"");
    let t = t.with_plan();
    let mut jar = FakeJar::default();
    let req = SepTransportRequest {
        url: "https://sep.ucas.ac.cn/a".to_string(),
        headers: vec![("user-agent".to_string(), "Original/9".to_string())],
        webview_user_agent: Some("TestUA/1.0".to_string()),
        connect_timeout: Duration::from_millis(SEP_CONNECT_TIMEOUT_MS),
        read_timeout: Duration::from_millis(SEP_READ_TIMEOUT_MS),
        follow_redirects: false,
    };
    execute_sep(&req, &mut jar, &*t).unwrap();
    let sent = t.requests.lock().unwrap();
    let uas: Vec<_> = sent[0]
        .headers
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case("user-agent"))
        .collect();
    assert_eq!(uas.len(), 1);
    assert_eq!(uas[0].1, "Original/9");
}

/// 每跳 Set-Cookie 归属当前跳 URL, 下一跳 Cookie 用更新后的 jar。
#[test]
fn per_hop_set_cookie_synced_to_current_hop_url() {
    let t = FakeTransport::new();
    t.stub(
        "https://sep.ucas.ac.cn/hop1",
        302,
        &[
            ("Set-Cookie", "a=1; Path=/"),
            ("Set-Cookie", "b=2; Path=/"),
            ("Location", "/hop2"),
        ],
        b"",
    );
    t.stub("https://sep.ucas.ac.cn/hop2", 200, &[], b"done");
    let t = t.with_plan();
    let mut jar = FakeJar::default();
    let out = execute_sep(&request("https://sep.ucas.ac.cn/hop1", &[]), &mut jar, &*t).unwrap();
    assert!(matches!(out, SepProxyResponse::Serve { status: 200, .. }));
    let writes = jar.writes.lock().unwrap();
    assert_eq!(
        writes.as_slice(),
        &[
            (
                "https://sep.ucas.ac.cn/hop1".to_string(),
                "a=1; Path=/".to_string()
            ),
            (
                "https://sep.ucas.ac.cn/hop1".to_string(),
                "b=2; Path=/".to_string()
            ),
        ]
    );
}

/// 出域 302 → LeaveHostRedirect: 302/Found/text-plain/utf-8/Location/空 body。
#[test]
fn leave_host_redirect_shape_matches_baseline() {
    let t = FakeTransport::new();
    t.stub(
        "https://sep.ucas.ac.cn/s/login",
        302,
        &[("Location", "https://xkgo.ucas.ac.cn:3000/cas?ticket=ST-1")],
        b"",
    );
    let t = t.with_plan();
    let mut jar = FakeJar::default();
    let out = execute_sep(
        &request("https://sep.ucas.ac.cn/s/login", &[]),
        &mut jar,
        &*t,
    )
    .unwrap();
    match out {
        SepProxyResponse::LeaveHostRedirect {
            status,
            reason,
            location,
            mime,
            encoding,
            body,
        } => {
            assert_eq!(status, 302);
            assert_eq!(reason, "Found");
            assert_eq!(location, "https://xkgo.ucas.ac.cn:3000/cas?ticket=ST-1");
            assert_eq!(mime, "text/plain");
            assert_eq!(encoding.as_deref(), Some("utf-8"));
            assert!(body.is_empty());
        }
        other => panic!("应 LeaveHostRedirect, got {other:?}"),
    }
    // 出域后不再发第二跳。
    assert_eq!(t.requests.lock().unwrap().len(), 1);
}

/// 3xx 无 Location → 就地 serve (不 panic, 不再跳)。
#[test]
fn redirect_without_location_serves_in_place() {
    let t = FakeTransport::new();
    t.stub(
        "https://sep.ucas.ac.cn/x",
        302,
        &[("Content-Type", "text/plain")],
        b"gone",
    );
    let t = t.with_plan();
    let mut jar = FakeJar::default();
    let out = execute_sep(&request("https://sep.ucas.ac.cn/x", &[]), &mut jar, &*t).unwrap();
    match out {
        SepProxyResponse::Serve { status, body, .. } => {
            assert_eq!(status, 302);
            assert_eq!(body, b"gone");
        }
        other => panic!("应 Serve, got {other:?}"),
    }
}

/// 超过 MAX_HOPS 域内跳 → Err (基线 IOException "hops exceeded")。
#[test]
fn hops_exceeded_returns_err() {
    let t = FakeTransport::new();
    for i in 0..5 {
        t.stub(
            &format!("https://sep.ucas.ac.cn/h{i}"),
            302,
            &[("Location", &format!("/h{}", i + 1))],
            b"",
        );
    }
    let t = t.with_plan();
    let mut jar = FakeJar::default();
    let err = execute_sep(&request("https://sep.ucas.ac.cn/h0", &[]), &mut jar, &*t).unwrap_err();
    assert!(err.contains("hops exceeded"), "got {err}");
    assert_eq!(t.requests.lock().unwrap().len(), 5);
}

/// 传输异常 → Err (调用方 catch 归 null 放行原生)。
#[test]
fn transport_error_propagates() {
    struct Boom;
    impl SepTransport for Boom {
        fn get(&self, _: SepTransportRequest) -> Result<SepTransportResponse, String> {
            Err("connection refused".to_string())
        }
    }
    let mut jar = FakeJar::default();
    let err = execute_sep(&request("https://sep.ucas.ac.cn/a", &[]), &mut jar, &Boom).unwrap_err();
    assert!(err.contains("connection refused"));
}

/// 4xx 错误流 body 透传 + reasonPhrase 兜底 "Status"。
#[test]
fn error_status_body_passthrough_and_reason_fallback() {
    let t = FakeTransport::new();
    t.stub(
        "https://sep.ucas.ac.cn/a",
        404,
        &[("Content-Type", "text/html")],
        b"not found",
    );
    let t = t.with_plan();
    let mut jar = FakeJar::default();
    let out = execute_sep(&request("https://sep.ucas.ac.cn/a", &[]), &mut jar, &*t).unwrap();
    match out {
        SepProxyResponse::Serve {
            status,
            reason,
            body,
            ..
        } => {
            assert_eq!(status, 404);
            assert_eq!(reason, "Status");
            assert_eq!(body, b"not found");
        }
        other => panic!("应 Serve, got {other:?}"),
    }
}

/// reasonPhrase 全表对位基线 :137-145。
#[test]
fn reason_phrase_table() {
    assert_eq!(reason_phrase(200), "OK");
    assert_eq!(reason_phrase(301), "Moved Permanently");
    assert_eq!(reason_phrase(302), "Found");
    assert_eq!(reason_phrase(303), "See Other");
    assert_eq!(reason_phrase(307), "Temporary Redirect");
    assert_eq!(reason_phrase(308), "Permalink Redirect");
    assert_eq!(reason_phrase(404), "Status");
    assert_eq!(reason_phrase(500), "Status");
}

/// 传输请求参数面: 超时与 follow_redirects=false 必须携带 (基线 :64-66)。
#[test]
fn transport_request_carries_timeouts_and_no_redirect() {
    let t = FakeTransport::new();
    t.stub("https://sep.ucas.ac.cn/a", 200, &[], b"");
    let t = t.with_plan();
    let mut jar = FakeJar::default();
    execute_sep(&request("https://sep.ucas.ac.cn/a", &[]), &mut jar, &*t).unwrap();
    let sent = t.requests.lock().unwrap();
    assert_eq!(
        sent[0].connect_timeout,
        Duration::from_millis(SEP_CONNECT_TIMEOUT_MS)
    );
    assert_eq!(
        sent[0].read_timeout,
        Duration::from_millis(SEP_READ_TIMEOUT_MS)
    );
    assert!(!sent[0].follow_redirects);
}

// ---- wry 自定义协议接线面 (with_asynchronous_custom_protocol) ----

use sleepy_app::jw_login::sep_protocol::{
    handle_sep_request, sep_initial_url, sep_url_to_https, SEP_CUSTOM_SCHEME,
};

/// 自定义 scheme URL → 真实 https URL (host/path/query 原样保留)。
#[test]
fn custom_scheme_url_maps_to_https() {
    assert_eq!(
        sep_url_to_https("sleepy-sep://sep.ucas.ac.cn/s/login?from=app").as_deref(),
        Some("https://sep.ucas.ac.cn/s/login?from=app")
    );
    assert_eq!(SEP_CUSTOM_SCHEME, "sleepy-sep");
    assert!(sep_url_to_https("https://sep.ucas.ac.cn/x").is_none());
    assert!(sep_url_to_https("sleepy-sep://").is_none());
}

/// 初始 URL 装配: SEP 域 https → 自定义 scheme (走剥离处理器); 非 SEP 原样。
#[test]
fn initial_url_rewritten_only_for_sep_host() {
    assert_eq!(
        sep_initial_url("https://sep.ucas.ac.cn/appStore"),
        "sleepy-sep://sep.ucas.ac.cn/appStore"
    );
    assert_eq!(
        sep_initial_url("https://jw.hit.edu.cn/jwglxt/"),
        "https://jw.hit.edu.cn/jwglxt/"
    );
}

/// Serve → http::Response: status/content-type(mime+charset)/body 透传。
#[test]
fn handle_request_serve_builds_http_response() {
    let t = FakeTransport::new();
    t.stub(
        "https://sep.ucas.ac.cn/a",
        200,
        &[("Content-Type", "text/html; charset=GBK")],
        "<html>课</html>".as_bytes(),
    );
    let t = t.with_plan();
    let mut jar = FakeJar::default();
    let resp = handle_sep_request(
        "sleepy-sep://sep.ucas.ac.cn/a",
        &[],
        Some("TestUA/1.0"),
        "GET",
        &mut jar,
        &*t,
    );
    assert_eq!(resp.status(), 200);
    assert_eq!(
        resp.headers()
            .get("content-type")
            .unwrap()
            .to_str()
            .unwrap(),
        "text/html; charset=gbk"
    );
    assert_eq!(resp.body(), "<html>课</html>".as_bytes());
}

/// 非 SEP host / handles()==false → 302 回真实 https (对位安卓 null 放行原生:
/// 自定义 scheme 无法"放行", 302 交 WebView 原生加载同一 https URL)。
#[test]
fn gate_reject_falls_back_to_native_https_redirect() {
    let t = FakeTransport::new().with_plan();
    let mut jar = FakeJar::default();
    let resp = handle_sep_request(
        "sleepy-sep://other.example.com/x",
        &[],
        None,
        "GET",
        &mut jar,
        &*t,
    );
    assert_eq!(resp.status(), 302);
    assert_eq!(
        resp.headers().get("location").unwrap().to_str().unwrap(),
        "https://other.example.com/x"
    );
    assert!(t.requests.lock().unwrap().is_empty());
}

/// 传输异常 → 302 回真实 https (对位 handle() catch Exception → null 原生兜底)。
#[test]
fn transport_error_falls_back_to_native_https_redirect() {
    struct Boom;
    impl SepTransport for Boom {
        fn get(&self, _: SepTransportRequest) -> Result<SepTransportResponse, String> {
            Err("io".to_string())
        }
    }
    let mut jar = FakeJar::default();
    let resp = handle_sep_request(
        "sleepy-sep://sep.ucas.ac.cn/a",
        &[],
        None,
        "GET",
        &mut jar,
        &Boom,
    );
    assert_eq!(resp.status(), 302);
    assert_eq!(
        resp.headers().get("location").unwrap().to_str().unwrap(),
        "https://sep.ucas.ac.cn/a"
    );
}

/// 出域 → 302 Location=域外目标 + text/plain; charset=utf-8 + 空 body。
#[test]
fn leave_host_builds_302_http_response() {
    let t = FakeTransport::new();
    t.stub(
        "https://sep.ucas.ac.cn/s/login",
        302,
        &[("Location", "https://xkgo.ucas.ac.cn:3000/cas?ticket=ST-2")],
        b"",
    );
    let t = t.with_plan();
    let mut jar = FakeJar::default();
    let resp = handle_sep_request(
        "sleepy-sep://sep.ucas.ac.cn/s/login",
        &[],
        None,
        "GET",
        &mut jar,
        &*t,
    );
    assert_eq!(resp.status(), 302);
    assert_eq!(
        resp.headers().get("location").unwrap().to_str().unwrap(),
        "https://xkgo.ucas.ac.cn:3000/cas?ticket=ST-2"
    );
    assert_eq!(
        resp.headers()
            .get("content-type")
            .unwrap()
            .to_str()
            .unwrap(),
        "text/plain; charset=utf-8"
    );
    assert!(resp.body().is_empty());
}

// ---- 修复轮 I1: 方法门对位基线 :167-169 (仅拦 GET, POST 原生放行) ----

/// POST 表单提交 (/slogin): 基线 shouldProxy 双条件非 GET 放行原生。
/// 桌面自定义 scheme 下 POST 也落 handler → 必须 307 回投真实 https
/// (307 保方法保体, 302 会把 POST 转 GET 丢体), 且不经代理 transport。
#[test]
fn post_passthrough_uses_307_preserving_method_not_get_proxy() {
    let t = FakeTransport::new().with_plan();
    let mut jar = FakeJar::default();
    let resp = handle_sep_request(
        "sleepy-sep://sep.ucas.ac.cn/slogin",
        &[(
            "Content-Type".to_string(),
            "application/x-www-form-urlencoded".to_string(),
        )],
        None,
        "POST",
        &mut jar,
        &*t,
    );
    assert_eq!(
        resp.status(),
        307,
        "POST 必须 307 保方法回投, got {}",
        resp.status()
    );
    assert_eq!(
        resp.headers().get("location").unwrap().to_str().unwrap(),
        "https://sep.ucas.ac.cn/slogin"
    );
    assert!(
        t.requests.lock().unwrap().is_empty(),
        "POST 绝不进代理 transport (基线 :167-169 非 GET 放行)"
    );
}

/// 小写/混合 method 也按基线 eq_ignore_ascii_case 放行。
#[test]
fn lowercase_post_also_bypasses_proxy() {
    let t = FakeTransport::new().with_plan();
    let mut jar = FakeJar::default();
    let resp = handle_sep_request(
        "sleepy-sep://sep.ucas.ac.cn/slogin",
        &[],
        None,
        "post",
        &mut jar,
        &*t,
    );
    assert_eq!(resp.status(), 307);
    assert!(t.requests.lock().unwrap().is_empty());
}

/// 非 SEP host 的 GET 仍是 302 回真实 https (门不命中兜底语义不变)。
#[test]
fn non_sep_host_get_still_302() {
    let t = FakeTransport::new().with_plan();
    let mut jar = FakeJar::default();
    let resp = handle_sep_request(
        "sleepy-sep://other.example.com/x",
        &[],
        None,
        "GET",
        &mut jar,
        &*t,
    );
    assert_eq!(resp.status(), 302);
    assert_eq!(
        resp.headers().get("location").unwrap().to_str().unwrap(),
        "https://other.example.com/x"
    );
}

/// SEP host 的 GET 仍走代理 (门命中)。
#[test]
fn sep_host_get_still_proxied() {
    let t = FakeTransport::new();
    t.stub("https://sep.ucas.ac.cn/a", 200, &[], b"proxied");
    let t = t.with_plan();
    let mut jar = FakeJar::default();
    let resp = handle_sep_request(
        "sleepy-sep://sep.ucas.ac.cn/a",
        &[],
        None,
        "GET",
        &mut jar,
        &*t,
    );
    assert_eq!(resp.status(), 200);
    assert_eq!(resp.body(), b"proxied");
    assert_eq!(t.requests.lock().unwrap().len(), 1);
}

// ---- 装配面源码扫描锁 (基线 SepXrwStripInterceptorContractTest 同款形态:
// 网络执行体/窗口创建路径本机禁跑, 用源码不变量锁接线存在性与门次序) ----

/// open_login_webview 必须: ①assemble_sep_xrw 门 ②sep_initial_url 改写初始
/// URL ③attach_sep_protocol 挂处理器; rebuild 经同一创建点自动继承。
#[test]
fn shell_source_wires_sep_assembly_gate() {
    let src = include_str!("../src/jw_login/shell.rs");
    let open_start = src
        .find("pub fn open_login_webview")
        .expect("open_login_webview 存在");
    let open_body = &src[open_start..];
    let open_end = open_body
        .find("\npub fn rebuild_login_webview")
        .expect("rebuild 在 open 之后");
    let open_body = &open_body[..open_end];
    assert!(
        open_body.contains("assemble_sep_xrw(&config.url)"),
        "SEP 装配门必须用 config::assemble_sep_xrw(school.url)"
    );
    assert!(
        open_body.contains("sep_initial_url(&config.url)"),
        "SEP 初始 URL 必须经 sep_initial_url 改写为自定义 scheme"
    );
    assert!(
        open_body.contains("attach_sep_protocol("),
        "必须经 attach_sep_protocol 挂 with_asynchronous_custom_protocol"
    );
    // rebuild 走唯一窗口创建点 (不自行二次装配)。
    let rebuild_body = &src[open_start + open_end..];
    assert!(
        rebuild_body.contains("open_login_webview("),
        "rebuild 必须复用 open_login_webview 唯一创建点"
    );
}

/// attach_sep_protocol 实现必须真调 wry with_asynchronous_custom_protocol
/// (wry 0.58.2 lib.rs:1141), 且 scheme 常量唯一。
#[test]
fn sep_protocol_source_uses_wry_async_custom_protocol() {
    let src = include_str!("../src/jw_login/sep_protocol.rs");
    assert!(src.contains(".with_asynchronous_custom_protocol("));
    assert!(src.contains("SEP_CUSTOM_SCHEME.to_string()"));
    // 决策全部复用 jw-2 cookies.rs, 禁在本模块重写判定。
    assert!(src.contains("should_proxy("));
    assert!(src.contains("sync_set_cookies("));
    assert!(src.contains("hop_decision("));
    // I1: handler 必须读真实 method, 禁硬编码 GET 实参进门。
    assert!(
        src.contains("request.method()"),
        "attach_sep_protocol 必须读真实 request.method()"
    );
    assert!(
        src.contains("should_proxy(uri_host(&https_url).as_deref(), Some(method))"),
        "should_proxy 必须收真实 method 实参"
    );
}
