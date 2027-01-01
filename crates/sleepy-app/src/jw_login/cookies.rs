//! cookie 提取 / 逐跳 Set-Cookie 回写决策 (纯函数, 注入 cookie jar trait)。
//! 基线 b356e2349:
//! - JwWebViewLoginScreen.kt:553,971-972 — CookieManager 全局共享, UA 切换销毁
//!   重建 WebView 登录态不丢。桌面 wry 对位: 同一 WebContext (数据目录) 重建。
//! - SepXrwRequestInterceptor.kt:62-116 — SEP 域逐跳 GET, 每跳 Set-Cookie 同步回
//!   CookieManager (intercepted 响应 WebView 不自理), 出域回 302 交原生跟随。
//! - JwWebViewLoginScreen.kt:1014-1048 — 下载实体 GET 带 CookieManager.getCookie
//!   (downloadUrl) 与下载 UA。
//! - JwImportActivity.kt:513-521 — 诊断包 cookie 全量值 getCookie(webView.url),
//!   空串归 None。
//!   真实 jar (wry WebView::cookies_for_url / reqwest cookie_store) 接线归
//!   shell-3 平台批; 本文件决策逻辑全部本批可测。

use crate::jw_login::config::uri_host;

/// SEP SSO host (SepXrwRequestInterceptor.kt:149) — 仅此域 filter 按 XRW 分流。
pub const SEP_HOST: &str = "sep.ucas.ac.cn";
/// 重定向逐跳上限 (SepXrwRequestInterceptor.kt:152): appStore→login 实测两跳 + 裕量。
pub const MAX_HOPS: usize = 5;
/// 代理连接/读超时 (SepXrwRequestInterceptor.kt:154-155)。
pub const SEP_CONNECT_TIMEOUT_MS: u64 = 10_000;
pub const SEP_READ_TIMEOUT_MS: u64 = 10_000;

/// 请求头里跳过的键 (SepXrwRequestInterceptor.kt:158-165, 忽略大小写):
/// 根因头、会禁用透明 gzip 的头、由代理自管的头。
pub const SKIP_REQUEST_HEADERS: [&str; 6] = [
    "x-requested-with",
    "accept-encoding",
    "cookie",
    "host",
    "content-length",
    "connection",
];

/// 拦截门 (SepXrwRequestInterceptor.kt:168-169): 仅 sep.ucas.ac.cn 的 GET,
/// host 与 method 都忽略大小写; null 不放行。POST /slogin 实测与 XRW 无关。
pub fn should_proxy(host: Option<&str>, method: Option<&str>) -> bool {
    host.map(|h| h.eq_ignore_ascii_case(SEP_HOST))
        .unwrap_or(false)
        && method
            .map(|m| m.eq_ignore_ascii_case("GET"))
            .unwrap_or(false)
}

/// Content-Type → (mimeType, encoding) (SepXrwRequestInterceptor.kt:175-182)。
/// null/空白回 text/html; charset 提取剥引号、trim、小写; 无 charset → None。
pub fn content_type_parts(ct: Option<&str>) -> (String, Option<String>) {
    let Some(ct) = ct else {
        return ("text/html".to_string(), None);
    };
    if ct.trim().is_empty() {
        return ("text/html".to_string(), None);
    }
    let mime_raw = ct.split(';').next().unwrap_or("").trim();
    let mime = if mime_raw.is_empty() {
        "text/html"
    } else {
        mime_raw
    };
    // substringAfter(';',"") → substringAfter("charset=","") → substringBefore(';')
    let after_semi = ct.split_once(';').map(|(_, rest)| rest).unwrap_or("");
    let charset = after_semi
        .split_once("charset=")
        .map(|(_, rest)| rest)
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .trim_matches('"')
        .trim();
    let encoding = if charset.is_empty() {
        None
    } else {
        Some(charset.to_lowercase())
    };
    (mime.to_string(), encoding)
}

/// Location 解析 (SepXrwRequestInterceptor.kt:188-196): trim 后空 → 当前 URL;
/// 绝对 URL / 协议相对 //host / 绝对路径 / 相对路径按 java.net.URL(URL(base), loc)
/// 语义解析 (RFC 3986 remove_dot_segments), 解析失败回当前 URL。
pub fn resolve_redirect(current_url: &str, location: &str) -> String {
    let loc = location.trim();
    if loc.is_empty() {
        return current_url.to_string();
    }
    join_url(current_url, loc).unwrap_or_else(|| current_url.to_string())
}

/// 逐跳跟随决策 (SepXrwRequestInterceptor.kt:87-104): 3xx + Location 时,
/// 目标 host == sep.ucas.ac.cn(忽略大小写) → 域内继续下一跳; 出域 → 回 302
/// 交 WebView 原生跟随 (xkgo 不查 XRW)。无 Location / 非 3xx → 落地流回。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HopDecision {
    /// 域内下一跳的绝对 URL。
    FollowInHost(String),
    /// 出域: 回 302, Location=目标 (leaveHostRedirect, :130-135)。
    LeaveHostRedirect(String),
    /// 落地响应直接流回 (serve, :119-127)。
    Serve,
    /// 3xx 无 Location: disconnect 后 serve(conn, code) (:99-100)。
    ServeWithoutLocation,
}

pub fn hop_decision(status: u16, current_url: &str, location: Option<&str>) -> HopDecision {
    if (300..=399).contains(&status) {
        if let Some(loc) = location {
            let target = resolve_redirect(current_url, loc);
            if uri_host(&target)
                .map(|h| h.eq_ignore_ascii_case(SEP_HOST))
                .unwrap_or(false)
            {
                return HopDecision::FollowInHost(target);
            }
            return HopDecision::LeaveHostRedirect(target);
        }
        return HopDecision::ServeWithoutLocation;
    }
    HopDecision::Serve
}

/// 每跳 Set-Cookie 回写决策 (SepXrwRequestInterceptor.kt:108-116):
/// header 名 == "Set-Cookie" 忽略大小写的每个值都回写, 归属 URL = 当前跳 URL
/// (不是最初请求 URL, 也不是 Location 目标)。其余 header 一律不回写。
pub fn set_cookie_writebacks<'a>(
    hop_url: &'a str,
    headers: &'a [(String, String)],
) -> Vec<(&'a str, &'a str)> {
    headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("Set-Cookie"))
        .map(|(_, value)| (hop_url, value.as_str()))
        .collect()
}

/// 代理请求头过滤 (SepXrwRequestInterceptor.kt:68-78): SKIP 列表键 (忽略大小写)
/// 剔除; 原头里没有 User-Agent 时用工厂期捕获的 webView UA 补 (空白不补);
/// Cookie 一律由 jar 按 URL 重新取 (getCookie 非空才带)。
pub fn proxy_request_headers(
    original: &[(String, String)],
    webview_user_agent: Option<&str>,
    jar_cookie_header: Option<&str>,
) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = original
        .iter()
        .filter(|(k, _)| {
            let lower = k.to_lowercase();
            !SKIP_REQUEST_HEADERS.contains(&lower.as_str())
        })
        .cloned()
        .collect();
    let has_ua = original
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("User-Agent"));
    if !has_ua {
        if let Some(ua) = webview_user_agent {
            if !ua.trim().is_empty() {
                out.push(("User-Agent".to_string(), ua.to_string()));
            }
        }
    }
    if let Some(cookie) = jar_cookie_header {
        if !cookie.is_empty() {
            out.push(("Cookie".to_string(), cookie.to_string()));
        }
    }
    out
}

/// cookie jar 注入接缝: 安卓 CookieManager 的桌面抽象。
/// 真实实现 = wry WebView::cookies_for_url / set_cookie + reqwest cookie_store,
/// 归 shell-3 平台接线批; 本批测试用内存 fake。
pub trait CookieJar {
    /// CookieManager.getCookie(url): 该 URL 应携带的 Cookie 请求头值;
    /// 无可携带 cookie 返回 None (安卓 null/空串同义)。
    fn cookie_header(&self, url: &str) -> Option<String>;
    /// CookieManager.setCookie(url, value): 逐跳 Set-Cookie 回写。
    fn set_cookie(&mut self, url: &str, set_cookie_value: &str);
}

/// 把一跳响应的 Set-Cookie 全量回写进 jar (决策见 set_cookie_writebacks)。
pub fn sync_set_cookies<J: CookieJar + ?Sized>(
    jar: &mut J,
    hop_url: &str,
    headers: &[(String, String)],
) {
    for (url, value) in set_cookie_writebacks(hop_url, headers) {
        jar.set_cookie(url, value);
    }
}

/// 下载实体 GET 决策 (JwWebViewLoginScreen.kt:1014-1048)。
#[derive(Clone, PartialEq, Eq)]
pub struct DownloadFetchPlan {
    pub url: String,
    /// CookieManager.getCookie(downloadUrl), 非空才带 (:1025-1027)。
    pub cookie_header: Option<String>,
    /// 下载监听给的 UA, isNotBlank 才带 (:1028)。
    pub user_agent: Option<String>,
    pub connect_timeout_ms: u64,
    pub read_timeout_ms: u64,
    /// instanceFollowRedirects = true (:1024)。
    pub follow_redirects: bool,
    /// 200..299 才读 body (:1030)。
    pub body_status_range: (u16, u16),
    /// readNBytes 上限 2MB (:1032-1044)。
    pub body_cap_bytes: usize,
}

impl std::fmt::Debug for DownloadFetchPlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DownloadFetchPlan")
            .field("connect_timeout_ms", &self.connect_timeout_ms)
            .field("read_timeout_ms", &self.read_timeout_ms)
            .field("body_cap_bytes", &self.body_cap_bytes)
            .finish_non_exhaustive()
    }
}

pub fn download_fetch_plan<J: CookieJar + ?Sized>(
    jar: &J,
    download_url: &str,
    download_user_agent: Option<&str>,
) -> DownloadFetchPlan {
    DownloadFetchPlan {
        url: download_url.to_string(),
        cookie_header: jar.cookie_header(download_url).filter(|c| !c.is_empty()),
        user_agent: download_user_agent
            .filter(|ua| !ua.trim().is_empty())
            .map(str::to_string),
        connect_timeout_ms: 10_000,
        read_timeout_ms: 15_000,
        follow_redirects: true,
        body_status_range: (200, 299),
        body_cap_bytes: 2 * 1024 * 1024,
    }
}

/// 下载结果只暂存在内存，后续诊断包可以主动取走；Debug 只报告大小。
pub struct NativeDownloadCapture {
    pub url: String,
    pub body: Result<Vec<u8>, String>,
    pub user_agent: String,
    pub content_disposition: String,
    pub mime: String,
    pub content_length: i64,
}

impl std::fmt::Debug for NativeDownloadCapture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativeDownloadCapture")
            .field("success", &self.body.is_ok())
            .field("bytes", &self.body.as_ref().map(Vec::len).unwrap_or(0))
            .finish_non_exhaustive()
    }
}

/// 全进程共享两个下载线程，对齐 Android DOWNLOAD_FETCH_EXECUTOR。
/// 任务与结果都有界，结果逐条排队，避免并发完成时覆盖正文。
pub const DOWNLOAD_WORKERS: usize = 2;
struct DownloadTask {
    plan: DownloadFetchPlan,
    results: std::sync::mpsc::SyncSender<NativeDownloadCapture>,
    active: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

fn download_executor() -> Result<std::sync::mpsc::SyncSender<DownloadTask>, String> {
    static EXECUTOR: std::sync::OnceLock<
        Result<std::sync::mpsc::SyncSender<DownloadTask>, &'static str>,
    > = std::sync::OnceLock::new();
    EXECUTOR
        .get_or_init(|| {
            let (tx, rx) = std::sync::mpsc::sync_channel::<DownloadTask>(4);
            let rx = std::sync::Arc::new(std::sync::Mutex::new(rx));
            for index in 0..DOWNLOAD_WORKERS {
                let rx = rx.clone();
                std::thread::Builder::new()
                    .name(format!("jw-download-{index}"))
                    .spawn(move || loop {
                        let task = match rx.lock() {
                            Ok(rx) => rx.recv(),
                            Err(_) => return,
                        };
                        let Ok(task) = task else { return };
                        if !task.active.load(std::sync::atomic::Ordering::Acquire) {
                            continue;
                        }
                        let mut capture = NativeDownloadCapture {
                            url: task.plan.url.clone(),
                            user_agent: task.plan.user_agent.clone().unwrap_or_default(),
                            content_disposition: String::new(),
                            mime: String::new(),
                            content_length: -1,
                            body: Err("Download failed".into()),
                        };
                        capture.body = execute_download_response(
                            &task.plan,
                            &mut capture.content_disposition,
                            &mut capture.mime,
                            &mut capture.content_length,
                        );
                        if task.active.load(std::sync::atomic::Ordering::Acquire) {
                            let _ = task.results.send(capture);
                        }
                    })
                    .map_err(|_| "Download worker initialization failed")?;
            }
            Ok(tx)
        })
        .clone()
        .map_err(str::to_owned)
}

pub struct NativeDownloadQueue {
    results_tx: std::sync::mpsc::SyncSender<NativeDownloadCapture>,
    results_rx: std::sync::mpsc::Receiver<NativeDownloadCapture>,
    active: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Default for NativeDownloadQueue {
    fn default() -> Self {
        let (results_tx, results_rx) = std::sync::mpsc::sync_channel(8);
        Self {
            results_tx,
            results_rx,
            active: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
        }
    }
}

impl NativeDownloadQueue {
    pub fn enqueue(&mut self, plan: DownloadFetchPlan) -> Result<(), String> {
        if !self.active.load(std::sync::atomic::Ordering::Acquire) {
            return Err("Download session closed".into());
        }
        download_executor()?
            .try_send(DownloadTask {
                plan,
                results: self.results_tx.clone(),
                active: self.active.clone(),
            })
            .map_err(|_| "Download queue unavailable".to_owned())
    }

    pub fn take_capture(&self) -> Option<NativeDownloadCapture> {
        self.results_rx.try_recv().ok()
    }
    pub fn cancel(&mut self) {
        self.active
            .store(false, std::sync::atomic::Ordering::Release);
    }
}

impl Drop for NativeDownloadQueue {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// 下载监听的真实 HTTP 执行体。Cookie 只取原始目标的一份快照；不启用
/// cookie_store，也不依赖网络库自动转发凭据。跨 origin 后永久移除 Cookie。
pub fn execute_download(plan: &DownloadFetchPlan) -> Result<Vec<u8>, String> {
    execute_download_response(plan, &mut String::new(), &mut String::new(), &mut -1)
}

fn execute_download_response(
    plan: &DownloadFetchPlan,
    disposition: &mut String,
    mime: &mut String,
    length: &mut i64,
) -> Result<Vec<u8>, String> {
    let initial = download_url(&plan.url)?;
    let client = reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .referer(false)
        .connect_timeout(std::time::Duration::from_millis(plan.connect_timeout_ms))
        // blocking 响应的每次 Read 重新计时，不能用 bytes() 整次收集。
        .timeout(std::time::Duration::from_millis(plan.read_timeout_ms))
        .build()
        .map_err(|_| "Download transport initialization failed".to_string())?;
    let mut target = initial.clone();
    let mut send_cookie = true;
    for _ in 0..=20 {
        let mut request = client.get(target.clone());
        if send_cookie {
            if let Some(cookie) = &plan.cookie_header {
                request = request.header(reqwest::header::COOKIE, cookie);
            }
        }
        if let Some(ua) = &plan.user_agent {
            request = request.header(reqwest::header::USER_AGENT, ua);
        }
        let response = request
            .send()
            .map_err(|_| "Download request failed".to_string())?;
        if plan.follow_redirects
            && matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308)
        {
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| "Download redirect has no valid destination".to_string())?;
            let next = target
                .join(location)
                .map_err(|_| "Invalid download redirect".to_string())?;
            let next = download_url(next.as_str())?;
            send_cookie &= next.origin() == initial.origin();
            target = next;
            continue;
        }
        *disposition = response
            .headers()
            .get(reqwest::header::CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_owned();
        *mime = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_owned();
        *length = response
            .content_length()
            .and_then(|v| i64::try_from(v).ok())
            .unwrap_or(-1);
        let status = response.status().as_u16();
        if !(plan.body_status_range.0..=plan.body_status_range.1).contains(&status) {
            return Err(format!("Download HTTP {status}"));
        }
        // Android readNBytes：达到 2 MiB 就停止，允许保留有界前缀。
        return super::sep_protocol::read_capped(response, plan.body_cap_bytes, false);
    }
    Err("Download redirect limit exceeded".to_string())
}

fn download_url(raw: &str) -> Result<reqwest::Url, String> {
    reqwest::Url::parse(raw)
        .ok()
        .filter(|url| {
            matches!(url.scheme(), "http" | "https")
                && url.host_str().is_some()
                && url.username().is_empty()
                && url.password().is_none()
        })
        .ok_or_else(|| "Invalid download URL".to_string())
}

/// 诊断包 cookie 全量值 (JwImportActivity.kt:513-521):
/// getCookie(webView.url), 空串/异常 → None。
pub fn diagnostic_cookie_value<J: CookieJar + ?Sized>(
    jar: &J,
    webview_url: Option<&str>,
) -> Option<String> {
    let url = webview_url?;
    jar.cookie_header(url).filter(|c| !c.is_empty())
}

/// RFC 3986 §5.3 组件重组 + §5.2.4 remove_dot_segments, 对位 java.net.URL(base, spec)。
fn join_url(base: &str, spec: &str) -> Option<String> {
    let b = split_url(base)?;
    if let Some(rest) = spec.strip_prefix("//") {
        // 协议相对: 继承 base scheme。
        let (authority, path_qf) = split_authority(rest);
        if authority.is_empty() {
            return None;
        }
        let (path, qf) = split_path_query(path_qf);
        return Some(format!(
            "{}://{}{}{}",
            b.scheme,
            authority,
            remove_dot_segments(&normalize_empty_path(path)),
            qf
        ));
    }
    if has_scheme(spec) {
        // 绝对 URL: 原样 (java URL 对合法绝对 spec 不再拼 base)。
        let sb = split_url(spec)?;
        return Some(format!(
            "{}://{}{}{}",
            sb.scheme,
            sb.authority,
            remove_dot_segments(&normalize_empty_path(sb.path)),
            sb.query_fragment
        ));
    }
    if let Some(rest) = spec.strip_prefix('?') {
        return Some(format!(
            "{}://{}{}?{}",
            b.scheme,
            b.authority,
            normalize_empty_path(b.path),
            rest.split_once('#')
                .map(|(q, f)| format!("{q}#{f}"))
                .unwrap_or_else(|| rest.to_string())
        ));
    }
    if let Some(fragment) = spec.strip_prefix('#') {
        return Some(format!(
            "{}://{}{}{}#{}",
            b.scheme,
            b.authority,
            normalize_empty_path(b.path),
            b.query_only(),
            fragment
        ));
    }
    let (rel_path, qf) = split_path_query(spec);
    let merged = if rel_path.starts_with('/') {
        rel_path.to_string()
    } else {
        let dir = match b.path.rfind('/') {
            Some(i) => &b.path[..=i],
            None => "/",
        };
        format!("{dir}{rel_path}")
    };
    Some(format!(
        "{}://{}{}{}",
        b.scheme,
        b.authority,
        remove_dot_segments(&normalize_empty_path(&merged)),
        qf
    ))
}

struct UrlParts<'a> {
    scheme: &'a str,
    authority: &'a str,
    path: &'a str,
    query_fragment: &'a str,
}

impl<'a> UrlParts<'a> {
    fn query_only(&self) -> String {
        if self.query_fragment.starts_with('?') {
            self.query_fragment
                .split('#')
                .next()
                .unwrap_or("")
                .to_string()
        } else {
            String::new()
        }
    }
}

fn has_scheme(s: &str) -> bool {
    match s.split_once(':') {
        Some((scheme, _)) => {
            !scheme.is_empty()
                && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        }
        None => false,
    }
}

fn split_url(url: &str) -> Option<UrlParts<'_>> {
    let (scheme, rest) = url.split_once("://")?;
    if scheme.is_empty() {
        return None;
    }
    let (authority, path_qf) = split_authority(rest);
    if authority.is_empty() {
        return None;
    }
    let (path, qf) = split_path_query(path_qf);
    Some(UrlParts {
        scheme,
        authority,
        path,
        query_fragment: qf,
    })
}

fn split_authority(rest: &str) -> (&str, &str) {
    match rest.find(['/', '?', '#']) {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    }
}

fn split_path_query(s: &str) -> (&str, &str) {
    match s.find(['?', '#']) {
        Some(i) => (&s[..i], &s[i..]),
        None => (s, ""),
    }
}

fn normalize_empty_path(path: &str) -> String {
    if path.is_empty() {
        "/".to_string()
    } else {
        path.to_string()
    }
}

/// RFC 3986 §5.2.4。
fn remove_dot_segments(path: &str) -> String {
    let mut input = path.to_string();
    let mut output = String::new();
    while !input.is_empty() {
        if let Some(rest) = input.strip_prefix("../") {
            input = rest.to_string();
        } else if let Some(rest) = input.strip_prefix("./") {
            input = rest.to_string();
        } else if let Some(rest) = input.strip_prefix("/./") {
            input = format!("/{rest}");
        } else if input == "/." {
            input = "/".to_string();
        } else if let Some(rest) = input.strip_prefix("/../") {
            input = format!("/{rest}");
            if let Some(i) = output.rfind('/') {
                output.truncate(i);
            } else {
                output.clear();
            }
        } else if input == "/.." {
            input = "/".to_string();
            if let Some(i) = output.rfind('/') {
                output.truncate(i);
            } else {
                output.clear();
            }
        } else if input == "." || input == ".." {
            input.clear();
        } else {
            let start = if input.starts_with('/') { 1 } else { 0 };
            let end = input[start..]
                .find('/')
                .map(|i| start + i)
                .unwrap_or(input.len());
            output.push_str(&input[..end]);
            input = input[end..].to_string();
        }
    }
    output
}

#[cfg(test)]
mod native_download_tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::Duration;

    struct EmptyJar;
    impl CookieJar for EmptyJar {
        fn cookie_header(&self, _: &str) -> Option<String> {
            None
        }
        fn set_cookie(&mut self, _: &str, _: &str) {}
    }

    fn headers(stream: &mut TcpStream) -> String {
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut reader = BufReader::new(stream);
        let mut result = String::new();
        loop {
            let mut line = String::new();
            assert!(reader.read_line(&mut line).unwrap() > 0);
            if line == "\r\n" {
                return result.to_ascii_lowercase();
            }
            result.push_str(&line);
        }
    }

    #[test]
    fn native_download_redirects_keep_cookie_only_on_initial_origin() {
        for cross_host in [false, true] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let worker = std::thread::spawn(move || {
                let (mut first, _) = listener.accept().unwrap();
                let first_headers = headers(&mut first);
                let location = if cross_host {
                    format!("http://localhost:{port}/next")
                } else {
                    "/next".to_string()
                };
                write!(first, "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                drop(first);
                let (mut second, _) = listener.accept().unwrap();
                let second_headers = headers(&mut second);
                second
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nbody",
                    )
                    .unwrap();
                (first_headers, second_headers)
            });
            let mut plan = download_fetch_plan(
                &EmptyJar,
                &format!("http://127.0.0.1:{port}/"),
                Some("download-agent"),
            );
            plan.cookie_header = Some("session=private-cookie".into());
            assert_eq!(execute_download(&plan).unwrap(), b"body");
            let (first, second) = worker.join().unwrap();
            assert!(first.contains("cookie: session=private-cookie\r\n"));
            assert!(first.contains("user-agent: download-agent\r\n"));
            assert_eq!(second.contains("cookie:"), !cross_host);
            assert_eq!(plan.connect_timeout_ms, 10_000);
            assert_eq!(plan.read_timeout_ms, 15_000);
        }
    }

    #[test]
    fn native_download_stops_at_two_mib_and_never_buffers_the_tail() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let cap = 2 * 1024 * 1024;
        let worker = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            headers(&mut stream);
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                cap + 1024
            )
            .unwrap();
            let _ = stream.write_all(&vec![b'x'; cap + 1024]);
        });
        let plan = download_fetch_plan(&EmptyJar, &url, None);
        let body = execute_download(&plan).unwrap();
        worker.join().unwrap();
        assert_eq!(body.len(), cap);
        assert!(body.iter().all(|byte| *byte == b'x'));
    }

    #[test]
    fn native_download_rejects_idle_body_without_exposing_request_secrets() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/private-account", listener.local_addr().unwrap());
        let worker = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            headers(&mut stream);
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\na")
                .unwrap();
            std::thread::sleep(Duration::from_millis(300));
            let _ = stream.write_all(b"bcd");
        });
        let mut plan = download_fetch_plan(&EmptyJar, &url, None);
        plan.cookie_header = Some("session=private-cookie".into());
        plan.read_timeout_ms = 100;
        let error = execute_download(&plan).unwrap_err();
        worker.join().unwrap();
        assert!(!error.contains("private"));
        assert!(!format!("{plan:?}").contains("private"));
        let capture = NativeDownloadCapture {
            url,
            body: Ok(b"private-body".to_vec()),
            user_agent: String::new(),
            content_disposition: String::new(),
            mime: String::new(),
            content_length: -1,
        };
        assert!(!format!("{capture:?}").contains("private"));
        assert!(execute_download(&download_fetch_plan(
            &EmptyJar,
            "file:///private-account",
            None
        ))
        .is_err());
    }
}
