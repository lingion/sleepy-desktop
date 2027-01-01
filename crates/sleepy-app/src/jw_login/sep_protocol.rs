//! shell-4 SEP XRW 剥离 — wry with_asynchronous_custom_protocol 执行体。
//!
//! 基线 b356e2349 SepXrwRequestInterceptor.kt (execute :55-105, serve :119-127,
//! leaveHostRedirect :130-135, reasonPhrase :137-145)。决策函数全部复用
//! jw-2 已锁 cookies.rs (should_proxy / proxy_request_headers / hop_decision /
//! sync_set_cookies / content_type_parts), 本文件只加执行序与响应形态。
//!
//! wry 能力缺口 (报告声明): wry 0.58.2 无 shouldInterceptRequest 逐请求拦截,
//! 自定义协议只拦自定义 scheme (macOS WKWebView 禁注册内建 https handler;
//! Windows 由 wry 映射到 https://{scheme}.localhost)。对位形态 = SEP 域导航
//! URL 改写成 sleepy-sep://, 处理器代理逐跳后出域/落地都回真实内容;
//! 页内 JS 发起的真实 https SEP 子请求不经本处理器 → CI 观察项。
//!
//! 安卓 null 兜底 (handle() catch Exception → null = WebView 原生加载) 的
//! 桌面对位: 自定义 scheme 无法"放行", GET 门不命中/异常 → 302 Location=
//! 真实 https URL, WebView 原生跟随 (语义等价: 同一 URL 走原生网络栈)。
//!
//! 方法门裁决 (修复轮 I1, 基线 :167-169 只拦 GET, POST /slogin 放行原生):
//! handler 读真实 request.method() 传入 should_proxy; 非 GET 一律 307
//! Temporary Redirect 回投真实 https (RFC 9110 §15.4.8 保方法保体, 302 对
//! POST 会转 GET 丢体)。wry Request<Vec<u8>> 的 body 可达但代理只拦 GET
//! (无体), POST body 由 WebView 按 307 原生重放 — 跨 scheme 307 重放是否
//! 携带 body 属平台行为, 归 CI 活体观察 (报告显式声明, 非静默丢体)。
//!
//! 本机 GUI 禁跑: 执行体全部纯内存可测 (SepTransport trait 注入);
//! 生产传输 = reqwest blocking + cookie_bridge::MirroredCookieJar。

use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::jw_login::config::uri_host;
use crate::jw_login::cookies::{
    hop_decision, should_proxy, sync_set_cookies, CookieJar, HopDecision, SEP_CONNECT_TIMEOUT_MS,
    SEP_HOST, SEP_READ_TIMEOUT_MS,
};

/// 自定义 scheme (wry 注册名)。SEP 域初始/域内导航 URL 前缀替换用。
pub const SEP_CUSTOM_SCHEME: &str = "sleepy-sep";
/// 自定义协议需要把正文交给 wry；超过此界限拒绝，避免无界缓冲。
pub const SEP_BODY_CAP_BYTES: usize = 8 * 1024 * 1024;

/// 传输层接缝: 一次禁用自动重定向的 GET (HttpURLConnection 对位)。
/// 测试 fake; 生产 reqwest blocking client (connect/read 超时, redirect none)。
pub trait SepTransport {
    fn get(&self, request: SepTransportRequest) -> Result<SepTransportResponse, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SepTransportRequest {
    pub url: String,
    /// 已过 proxy_request_headers 过滤 + UA/Cookie 注入的最终请求头。
    pub headers: Vec<(String, String)>,
    pub webview_user_agent: Option<String>,
    pub connect_timeout: Duration,
    pub read_timeout: Duration,
    /// 基线 instanceFollowRedirects = false (:66): 逐跳由本执行体自管。
    pub follow_redirects: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SepTransportResponse {
    pub status: u16,
    /// 全量响应头 (Set-Cookie 可多条; Location 单条)。
    pub headers: Vec<(String, String)>,
    /// 4xx 时为 errorStream 字节 (安卓 :121-125; reqwest 对 4xx 同样给 body)。
    pub body: Vec<u8>,
}

impl SepTransportResponse {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// 执行体出口 (WebResourceResponse 对位; http 响应构建在 handle_sep_request)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SepProxyResponse {
    /// 落地/3xx 无 Location: 流回 (serve :119-127)。
    Serve {
        status: u16,
        reason: &'static str,
        mime: String,
        encoding: Option<String>,
        body: Vec<u8>,
    },
    /// 出域: 302 交原生跟随 (leaveHostRedirect :130-135)。
    LeaveHostRedirect {
        status: u16,
        reason: &'static str,
        location: String,
        mime: String,
        encoding: Option<String>,
        body: Vec<u8>,
    },
}

/// reasonPhrase 表 (基线 :137-145 逐项)。
pub fn reason_phrase(code: u16) -> &'static str {
    match code {
        200 => "OK",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        307 => "Temporary Redirect",
        308 => "Permalink Redirect",
        _ => "Status",
    }
}

/// 逐跳执行体 (基线 execute :55-105)。Err = 基线 IOException/异常
/// (调用方兜底: 安卓 null 放行, 桌面 302 回真实 https)。
pub fn execute_sep<J: CookieJar + ?Sized>(
    request: &SepTransportRequest,
    jar: &mut J,
    transport: &dyn SepTransport,
) -> Result<SepProxyResponse, String> {
    let mut url = request.url.clone();
    for _ in 0..crate::jw_login::cookies::MAX_HOPS {
        // 每跳请求头重算: SKIP 过滤 + UA 补齐 + Cookie 按当前跳 URL 从 jar 重取
        // (基线 :68-78 每跳重新 getCookie, 上一跳 Set-Cookie 立即可见)。
        let headers = crate::jw_login::cookies::proxy_request_headers(
            &request.headers,
            request.webview_user_agent.as_deref(),
            jar.cookie_header(&url).as_deref(),
        );
        let hop = SepTransportRequest {
            url: url.clone(),
            headers,
            webview_user_agent: request.webview_user_agent.clone(),
            connect_timeout: request.connect_timeout,
            read_timeout: request.read_timeout,
            follow_redirects: false,
        };
        let resp = transport.get(hop)?;
        // 每跳 Set-Cookie 先于跳转决策同步 (基线 :86 在 code 分支前)。
        sync_set_cookies(jar, &url, &resp.headers);
        match hop_decision(resp.status, &url, resp.header("Location")) {
            HopDecision::FollowInHost(target) => {
                url = target;
            }
            HopDecision::LeaveHostRedirect(target) => {
                return Ok(SepProxyResponse::LeaveHostRedirect {
                    status: 302,
                    reason: "Found",
                    location: target,
                    mime: "text/plain".to_string(),
                    encoding: Some("utf-8".to_string()),
                    body: Vec::new(),
                });
            }
            HopDecision::Serve | HopDecision::ServeWithoutLocation => {
                let ct = resp.header("Content-Type");
                let (mime, encoding) = crate::jw_login::cookies::content_type_parts(ct);
                return Ok(SepProxyResponse::Serve {
                    status: resp.status,
                    reason: reason_phrase(resp.status),
                    mime,
                    encoding,
                    body: resp.body,
                });
            }
        }
    }
    Err(format!(
        "SEP redirect hops exceeded {}",
        crate::jw_login::cookies::MAX_HOPS
    ))
}

/// 自定义 scheme URL → 真实 https URL; 非本 scheme 或无 host → None。
pub fn sep_url_to_https(url: &str) -> Option<String> {
    let rest = url.strip_prefix(&format!("{SEP_CUSTOM_SCHEME}://"))?;
    if rest.is_empty() {
        return None;
    }
    // uri_host 只认 http/https scheme (jw-2 已锁), 先换 scheme 再校验 host。
    let https = format!("https://{rest}");
    uri_host(&https)?;
    Some(https)
}

/// SEP 域初始导航 URL 装配: https://sep.ucas.ac.cn/... → sleepy-sep://...
/// (走本处理器); 其余 URL 原样 (非 SEP 不拦)。
pub fn sep_initial_url(url: &str) -> String {
    if let Some(rest) = url.strip_prefix("https://") {
        if uri_host(url)
            .map(|h| h.eq_ignore_ascii_case(SEP_HOST))
            .unwrap_or(false)
        {
            return format!("{SEP_CUSTOM_SCHEME}://{rest}");
        }
    }
    url.to_string()
}

fn content_type_header(mime: &str, encoding: Option<&str>) -> String {
    match encoding {
        Some(enc) => format!("{mime}; charset={enc}"),
        None => mime.to_string(),
    }
}

fn native_fallback(https_url: &str) -> wry::http::Response<Vec<u8>> {
    // 安卓 null 兜底对位 (GET 通路): 302 回真实 https, WebView 原生加载。
    wry::http::Response::builder()
        .status(302)
        .header("Location", https_url)
        .header("Content-Type", "text/plain; charset=utf-8")
        .body(Vec::new())
        .expect("固定合法响应头")
}

/// 非 GET 原生放行对位 (基线 shouldProxy :167-169 只拦 GET, POST /slogin
/// 放行原生, 请求体与 method 完整保留): 自定义 scheme 无法"放行", 用 307
/// Temporary Redirect 回投真实 https — RFC 9110 §15.4.8 307 保方法保体,
/// WebView 原生以原 method + 原 body 重放到 https URL (302 在主流内核对
/// POST 会转 GET 丢体, 故非 GET 一律 307)。
/// 残余缺口 (报告声明): 跨 scheme 307 重放的实际行为 (WKWebView/WebView2/
/// WebKitGTK 是否携带自定义 scheme 请求的 body 重放到 https) 归 CI 活体观察。
fn native_fallback_preserving_method(https_url: &str) -> wry::http::Response<Vec<u8>> {
    wry::http::Response::builder()
        .status(307)
        .header("Location", https_url)
        .header("Content-Type", "text/plain; charset=utf-8")
        .body(Vec::new())
        .expect("固定合法响应头")
}

/// 自定义协议请求处理 (with_asynchronous_custom_protocol handler 的同步核)。
/// 门: sep_url_to_https 可映射 + should_proxy(host, 真实 method)。
/// 非 GET (POST/PUT/...) → 307 回真实 https 保方法保体 (不进代理);
/// GET 门不命中/异常 → 302 回真实 https (原生兜底)。
pub fn handle_sep_request<J: CookieJar + ?Sized>(
    custom_url: &str,
    original_headers: &[(String, String)],
    webview_user_agent: Option<&str>,
    method: &str,
    jar: &mut J,
    transport: &dyn SepTransport,
) -> wry::http::Response<Vec<u8>> {
    let Some(https_url) = sep_url_to_https(custom_url) else {
        // 不可映射的 URL 无法回投 https; 保方法语义仍用 307 (Location 原样,
        // WebView 对未知 scheme 的 307 会失败呈现 — 与基线 null 后原生加载
        // 未知 scheme 同样失败, 行为等价)。
        return native_fallback_preserving_method(custom_url);
    };
    if !method.eq_ignore_ascii_case("GET") {
        // 基线 :167-169: 非 GET 一律原生放行, POST /slogin 实测与 XRW 无关。
        return native_fallback_preserving_method(&https_url);
    }
    if !should_proxy(uri_host(&https_url).as_deref(), Some(method)) {
        return native_fallback(&https_url);
    }
    let request = SepTransportRequest {
        url: https_url.clone(),
        headers: original_headers.to_vec(),
        webview_user_agent: webview_user_agent.map(str::to_string),
        connect_timeout: Duration::from_millis(SEP_CONNECT_TIMEOUT_MS),
        read_timeout: Duration::from_millis(SEP_READ_TIMEOUT_MS),
        follow_redirects: false,
    };
    match execute_sep(&request, jar, transport) {
        Ok(SepProxyResponse::Serve {
            status,
            mime,
            encoding,
            body,
            ..
        }) => wry::http::Response::builder()
            .status(status)
            .header(
                "Content-Type",
                content_type_header(&mime, encoding.as_deref()),
            )
            .body(body)
            .unwrap_or_else(|_| native_fallback(&https_url)),
        Ok(SepProxyResponse::LeaveHostRedirect {
            location,
            mime,
            encoding,
            body,
            ..
        }) => wry::http::Response::builder()
            .status(302)
            .header("Location", location)
            .header(
                "Content-Type",
                content_type_header(&mime, encoding.as_deref()),
            )
            .body(body)
            .unwrap_or_else(|_| native_fallback(&https_url)),
        Err(_) => native_fallback(&https_url),
    }
}

/// 生产传输: reqwest blocking (redirect none, connect/read 10s)。
/// 无 cookie_store — Cookie 头由 execute_sep 经注入 jar 自管 (基线同构:
/// HttpURLConnection 也不自带 cookie 管理, CookieManager 显式注入)。
pub struct ReqwestSepTransport {
    client: reqwest::blocking::Client,
}

impl ReqwestSepTransport {
    pub fn new() -> Result<Self, String> {
        Self::with_timeouts(
            Duration::from_millis(SEP_CONNECT_TIMEOUT_MS),
            Duration::from_millis(SEP_READ_TIMEOUT_MS),
        )
    }

    fn with_timeouts(connect: Duration, read: Duration) -> Result<Self, String> {
        let client = reqwest::blocking::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(connect)
            // blocking Client 的 timeout 存在响应上，每次 Read 都重新计时。
            // 不在 Request 上设总期限，也不调用一次性收集正文的 bytes()。
            .timeout(read)
            .build()
            .map_err(|_| "SEP transport initialization failed".to_string())?;
        Ok(Self { client })
    }
}

impl SepTransport for ReqwestSepTransport {
    fn get(&self, request: SepTransportRequest) -> Result<SepTransportResponse, String> {
        let mut req = self.client.get(&request.url);
        for (k, v) in &request.headers {
            req = req.header(k.as_str(), v.as_str());
        }
        let resp = req.send().map_err(|_| "SEP request failed".to_string())?;
        let status = resp.status().as_u16();
        let headers: Vec<(String, String)> = resp
            .headers()
            .iter()
            .filter_map(|(k, v)| {
                v.to_str()
                    .ok()
                    .map(|v| (k.as_str().to_string(), v.to_string()))
            })
            .collect();
        let body = read_capped(resp, SEP_BODY_CAP_BYTES, true)?;
        Ok(SepTransportResponse {
            status,
            headers,
            body,
        })
    }
}

/// Read 的空闲预算由底层响应维护。下载达到上限即停，SEP 超限则拒绝截断页。
pub(crate) fn read_capped(
    reader: impl Read,
    cap: usize,
    reject_overflow: bool,
) -> Result<Vec<u8>, String> {
    let limit = (cap as u64).saturating_add(u64::from(reject_overflow));
    let mut body = Vec::new();
    reader
        .take(limit)
        .read_to_end(&mut body)
        .map_err(|_| "Response body read failed".to_string())?;
    if reject_overflow && body.len() > cap {
        return Err("Response body exceeds memory limit".to_string());
    }
    Ok(body)
}

#[cfg(test)]
mod read_budget_tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;

    fn request(url: String) -> SepTransportRequest {
        SepTransportRequest {
            url,
            headers: Vec::new(),
            webview_user_agent: None,
            connect_timeout: Duration::from_secs(1),
            read_timeout: Duration::from_millis(300),
            follow_redirects: false,
        }
    }

    fn fragmented_server(gap: Duration) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let worker = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut request = [0; 4096];
            assert!(stream.read(&mut request).unwrap() > 0);
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\na")
                .unwrap();
            for byte in b"bcd" {
                std::thread::sleep(gap);
                if stream.write_all(&[*byte]).is_err() {
                    return;
                }
            }
        });
        (url, worker)
    }

    #[test]
    fn sep_continuous_chunks_can_outlive_one_read_budget() {
        let transport =
            ReqwestSepTransport::with_timeouts(Duration::from_secs(1), Duration::from_millis(300))
                .unwrap();
        let (url, worker) = fragmented_server(Duration::from_millis(150));
        let response = transport.get(request(url)).unwrap();
        worker.join().unwrap();
        assert_eq!(response.body, b"abcd");
    }

    #[test]
    fn sep_idle_gap_exhausts_read_budget() {
        let transport =
            ReqwestSepTransport::with_timeouts(Duration::from_secs(1), Duration::from_millis(100))
                .unwrap();
        let (url, worker) = fragmented_server(Duration::from_millis(300));
        assert!(transport.get(request(url)).is_err());
        worker.join().unwrap();
    }

    #[test]
    fn sep_body_limit_accepts_boundary_and_rejects_overflow() {
        assert_eq!(read_capped(&b"abcd"[..], 4, true).unwrap(), b"abcd");
        assert!(read_capped(&b"abcde"[..], 4, true).is_err());
    }
}

/// wry 装配辅助: SEP 门命中时给 WebViewBuilder 挂异步自定义协议。
/// handler 在 wry 工作线程执行 (Send+Sync), jar 加锁串行化逐跳回写;
/// Set-Cookie 双路镜像由传入的 MirroredCookieJar 保证 (WebView 侧经宿主通道)。
///
/// 功能错误#4: Linux WebKitGTK 后端的自定义协议是注册在 `WebContext`
/// 上的, 不是注册在某一个 `WebView` 上——同一个 `context` 第二次调用
/// `with_asynchronous_custom_protocol(SEP_CUSTOM_SCHEME, ...)` 会返回
/// `DuplicateCustomProtocol`(wry 0.58.2 webkitgtk/web_context.rs:130-134、
/// lib.rs:1152-1157)。调用方(`open_login_webview`)因此只能在"这个
/// context 还没注册过"时调用本函数一次, 此后每次重建(切换标识、UA
/// 切换)都复用已经注册好的处理器, 不再重新调用——处理器于是不能再把
/// `webview_user_agent` 当成注册时就固定下来的值, 要从 `current_
/// identifier` 这个共享单元格里现读, 调用方每次重建(不论要不要重新
/// 注册)都把它更新成当前 UA, 处理器才能跟上后续的标识变化。
pub fn attach_sep_protocol(
    builder: wry::WebViewBuilder<'_>,
    jar: Arc<Mutex<dyn CookieJar + Send>>,
    transport: Arc<dyn SepTransport + Send + Sync>,
    current_identifier: Arc<Mutex<Option<String>>>,
) -> wry::WebViewBuilder<'_> {
    builder.with_asynchronous_custom_protocol(
        SEP_CUSTOM_SCHEME.to_string(),
        move |_id, request, responder| {
            let url = request.uri().to_string();
            // 修复轮 I1: 读真实 method (wry Request<Vec<u8>> 携带 method/body;
            // body 仅在非 GET 放行通路经 307 由 WebView 原生重放, 代理只拦
            // GET 无体, 故不读 body — 禁静默丢体的裁决见模块头与报告)。
            let method = request.method().as_str().to_string();
            let headers: Vec<(String, String)> = request
                .headers()
                .iter()
                .filter_map(|(k, v)| {
                    v.to_str()
                        .ok()
                        .map(|v| (k.as_str().to_string(), v.to_string()))
                })
                .collect();
            // 功能错误#4: 从共享单元格现读当前标识, 不吃注册时捕获的
            // 固定值——UA 会随 `toggle_desktop_ua` 变化, 这里必须跟得上
            // 最新值。Linux 上协议处理器随 `WebContext` 存续、可能跨越
            // 好几次重建都不重新注册, 更需要这个共享单元格; Windows 上
            // 虽然每次重建都重新注册(处理器闭包本身就是新的, 天然能
            // 捕获当时的 UA), 但统一经共享单元格现读, 不必按平台分叉
            // 两套闭包写法。
            let webview_user_agent = current_identifier
                .lock()
                .ok()
                .and_then(|guard| guard.clone());
            let response = match jar.lock() {
                Ok(mut jar) => handle_sep_request(
                    &url,
                    &headers,
                    webview_user_agent.as_deref(),
                    &method,
                    &mut *jar,
                    &*transport,
                ),
                Err(_) => native_fallback(sep_url_to_https(&url).as_deref().unwrap_or(&url)),
            };
            responder.respond(response);
        },
    )
}
