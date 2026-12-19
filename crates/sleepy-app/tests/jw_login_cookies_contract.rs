//! jw-2 cookie 契约锁 — SEP XRW 拦截门 / 逐跳 Set-Cookie 回写 / 重定向解析 /
//! 下载 GET 计划 / 诊断 cookie 提取。
//! 基线 b356e2349 SepXrwRequestInterceptor.kt:62-196 + JwWebViewLoginScreen.kt:
//! 553,971-972,1014-1048 + JwImportActivity.kt:513-521。
//! 安卓对位测试类: SepXrwRequestInterceptorTest (15 用例逐条移植)。
//! 不创建任何窗口/WebView; jar 用内存 fake。

use std::collections::HashMap;

use sleepy_app::jw_login::cookies::{
    content_type_parts, diagnostic_cookie_value, download_fetch_plan, hop_decision,
    proxy_request_headers, resolve_redirect, set_cookie_writebacks, should_proxy, sync_set_cookies,
    CookieJar, HopDecision, MAX_HOPS, SEP_HOST, SKIP_REQUEST_HEADERS,
};

/// 内存 jar fake: set_cookie 按 URL host 归档 (CookieManager 语义近似,
/// 决策测试只关心"回写了哪些值、归到哪个 URL")。
#[derive(Default)]
struct FakeJar {
    writes: Vec<(String, String)>,
    by_host: HashMap<String, Vec<String>>,
}

impl CookieJar for FakeJar {
    fn cookie_header(&self, url: &str) -> Option<String> {
        let host = sleepy_app::jw_login::config::uri_host(url)?;
        let values = self.by_host.get(&host)?;
        if values.is_empty() {
            None
        } else {
            Some(values.join("; "))
        }
    }
    fn set_cookie(&mut self, url: &str, value: &str) {
        self.writes.push((url.to_string(), value.to_string()));
        if let Some(host) = sleepy_app::jw_login::config::uri_host(url) {
            let pair = value.split(';').next().unwrap_or("").to_string();
            self.by_host.entry(host).or_default().push(pair);
        }
    }
}

// ---------- shouldProxy: 拦截门 (SepXrwRequestInterceptorTest 逐条) ----------

#[test]
fn should_proxy_sep_get_true() {
    assert!(should_proxy(Some("sep.ucas.ac.cn"), Some("GET")));
}

#[test]
fn should_proxy_case_insensitive_host_and_method() {
    assert!(should_proxy(Some("SEP.UCAS.AC.CN"), Some("get")));
}

#[test]
fn should_proxy_post_passthrough_false() {
    assert!(!should_proxy(Some("sep.ucas.ac.cn"), Some("POST")));
}

#[test]
fn should_proxy_other_hosts_false() {
    assert!(!should_proxy(Some("xkgo.ucas.ac.cn"), Some("GET")));
    assert!(!should_proxy(Some("jwxt.example.edu"), Some("GET")));
}

#[test]
fn should_proxy_null_host_or_method_false() {
    assert!(!should_proxy(None, Some("GET")));
    assert!(!should_proxy(Some("sep.ucas.ac.cn"), None));
}

// ---------- contentTypeParts (逐条) ----------

#[test]
fn content_type_html_with_charset() {
    let (mime, enc) = content_type_parts(Some("text/html;charset=UTF-8"));
    assert_eq!(mime, "text/html");
    assert_eq!(enc.as_deref(), Some("utf-8"));
}

#[test]
fn content_type_json_with_charset() {
    let (mime, enc) = content_type_parts(Some("application/json;charset=UTF-8"));
    assert_eq!(mime, "application/json");
    assert_eq!(enc.as_deref(), Some("utf-8"));
}

#[test]
fn content_type_null_or_blank_falls_back_to_html() {
    assert_eq!(content_type_parts(None).0, "text/html");
    assert_eq!(content_type_parts(Some("")).0, "text/html");
    assert_eq!(content_type_parts(Some("   ")).0, "text/html");
}

#[test]
fn content_type_no_charset_encoding_none() {
    let (mime, enc) = content_type_parts(Some("text/html"));
    assert_eq!(mime, "text/html");
    assert_eq!(enc, None);
}

#[test]
fn content_type_quoted_charset_stripped_and_lowercased() {
    let (mime, enc) = content_type_parts(Some("text/html;charset=\"utf-8\""));
    assert_eq!(mime, "text/html");
    assert_eq!(enc.as_deref(), Some("utf-8"));
}

#[test]
fn content_type_multiple_params_charset_extracted() {
    let (mime, enc) = content_type_parts(Some("text/html; foo=bar; charset=UTF-8"));
    assert_eq!(mime, "text/html");
    assert_eq!(enc.as_deref(), Some("utf-8"));
}

// ---------- resolveRedirect (逐条) ----------

#[test]
fn resolve_redirect_absolute_location() {
    assert_eq!(
        resolve_redirect(
            "https://sep.ucas.ac.cn/appStore",
            "https://sep.ucas.ac.cn/?loginFrom=/appStore"
        ),
        "https://sep.ucas.ac.cn/?loginFrom=/appStore"
    );
}

#[test]
fn resolve_redirect_protocol_relative_location() {
    assert_eq!(
        resolve_redirect(
            "https://sep.ucas.ac.cn/appStore",
            "//sep.ucas.ac.cn/?loginFrom=/appStore"
        ),
        "https://sep.ucas.ac.cn/?loginFrom=/appStore"
    );
}

#[test]
fn resolve_redirect_absolute_path_location() {
    assert_eq!(
        resolve_redirect("http://sep.ucas.ac.cn/appStore", "/include/jump?to=x"),
        "http://sep.ucas.ac.cn/include/jump?to=x"
    );
}

#[test]
fn resolve_redirect_relative_path_location() {
    assert_eq!(
        resolve_redirect("http://sep.ucas.ac.cn/a/b", "c/d"),
        "http://sep.ucas.ac.cn/a/c/d"
    );
}

#[test]
fn resolve_redirect_blank_location_stays_on_current_url() {
    assert_eq!(
        resolve_redirect("https://sep.ucas.ac.cn/appStore", "  "),
        "https://sep.ucas.ac.cn/appStore"
    );
}

#[test]
fn resolve_redirect_dot_segments_and_empty_path() {
    // java.net.URL 语义: 相对路径以 base 目录为基; .. 上跳; 空 path 归 "/"。
    assert_eq!(
        resolve_redirect("http://sep.ucas.ac.cn/a/b/c", "../d"),
        "http://sep.ucas.ac.cn/a/d"
    );
    assert_eq!(
        resolve_redirect("http://sep.ucas.ac.cn", "/x"),
        "http://sep.ucas.ac.cn/x"
    );
    assert_eq!(
        resolve_redirect("http://sep.ucas.ac.cn/a/b", "?q=1"),
        "http://sep.ucas.ac.cn/a/b?q=1"
    );
}

// ---------- 逐跳 Set-Cookie 回写 + hop 决策 ----------

#[test]
fn set_cookie_writebacks_only_set_cookie_headers_case_insensitive() {
    let headers = vec![
        (
            "set-cookie".to_string(),
            "JSESSIONID=abc; Path=/".to_string(),
        ),
        (
            "Set-Cookie".to_string(),
            "CASTGC=tgt; Path=/cas".to_string(),
        ),
        ("Content-Type".to_string(), "text/html".to_string()),
        ("Location".to_string(), "/next".to_string()),
    ];
    let writes = set_cookie_writebacks("https://sep.ucas.ac.cn/login", &headers);
    assert_eq!(
        writes,
        vec![
            ("https://sep.ucas.ac.cn/login", "JSESSIONID=abc; Path=/"),
            ("https://sep.ucas.ac.cn/login", "CASTGC=tgt; Path=/cas"),
        ]
    );
}

/// 每跳回写归属当前跳 URL (不是最初 URL 也不是 Location 目标) —
/// appStore 302 → login 302 → xkgo 出域, 三跳各自的 Set-Cookie 各归其跳。
#[test]
fn sync_set_cookies_per_hop_attribution() {
    let mut jar = FakeJar::default();
    sync_set_cookies(
        &mut jar,
        "https://sep.ucas.ac.cn/appStore",
        &[("Set-Cookie".to_string(), "route=1; Path=/".to_string())],
    );
    sync_set_cookies(
        &mut jar,
        "https://sep.ucas.ac.cn/?loginFrom=/appStore",
        &[(
            "Set-Cookie".to_string(),
            "JSESSIONID=xyz; Path=/".to_string(),
        )],
    );
    assert_eq!(jar.writes.len(), 2);
    assert_eq!(jar.writes[0].0, "https://sep.ucas.ac.cn/appStore");
    assert_eq!(
        jar.writes[1].0,
        "https://sep.ucas.ac.cn/?loginFrom=/appStore"
    );
    // 同 host 下两条都进 jar → getCookie 合并携带。
    let header = jar
        .cookie_header("https://sep.ucas.ac.cn/anything")
        .unwrap();
    assert!(header.contains("route=1"));
    assert!(header.contains("JSESSIONID=xyz"));
}

#[test]
fn hop_decision_in_host_follow_out_of_host_302() {
    assert_eq!(
        hop_decision(
            302,
            "https://sep.ucas.ac.cn/appStore",
            Some("/?loginFrom=/appStore")
        ),
        HopDecision::FollowInHost("https://sep.ucas.ac.cn/?loginFrom=/appStore".to_string())
    );
    // 出域 → 302 交 WebView 原生跟随 (xkgo?ticket=…)。
    assert_eq!(
        hop_decision(
            302,
            "https://sep.ucas.ac.cn/login",
            Some("https://xkgo.ucas.ac.cn:3000/login?ticket=ST-1")
        ),
        HopDecision::LeaveHostRedirect(
            "https://xkgo.ucas.ac.cn:3000/login?ticket=ST-1".to_string()
        )
    );
    assert_eq!(
        hop_decision(200, "https://sep.ucas.ac.cn/", None),
        HopDecision::Serve
    );
    assert_eq!(
        hop_decision(401, "https://sep.ucas.ac.cn/", None),
        HopDecision::Serve
    );
    assert_eq!(
        hop_decision(302, "https://sep.ucas.ac.cn/", None),
        HopDecision::ServeWithoutLocation
    );
}

#[test]
fn hop_constants_match_baseline() {
    assert_eq!(SEP_HOST, "sep.ucas.ac.cn");
    assert_eq!(MAX_HOPS, 5);
    assert_eq!(
        SKIP_REQUEST_HEADERS,
        [
            "x-requested-with",
            "accept-encoding",
            "cookie",
            "host",
            "content-length",
            "connection"
        ]
    );
}

/// 请求头过滤: XRW/自管头剔除; 原头有 UA 不覆盖, 无 UA 用工厂期捕获值补;
/// Cookie 一律由 jar 重新给。
#[test]
fn proxy_request_headers_strip_and_refill() {
    let original = vec![
        (
            "X-Requested-With".to_string(),
            "com.lingion.sleepy".to_string(),
        ),
        ("Accept".to_string(), "text/html".to_string()),
        ("Cookie".to_string(), "stale=1".to_string()),
        ("Accept-Encoding".to_string(), "gzip".to_string()),
    ];
    let out = proxy_request_headers(&original, Some("UA-captured"), Some("fresh=2"));
    assert_eq!(
        out,
        vec![
            ("Accept".to_string(), "text/html".to_string()),
            ("User-Agent".to_string(), "UA-captured".to_string()),
            ("Cookie".to_string(), "fresh=2".to_string()),
        ]
    );
    // 原头带 UA → 不重复补; jar 无 cookie → 不带 Cookie; 空白 UA 不补。
    let with_ua = vec![("user-agent".to_string(), "orig".to_string())];
    let out2 = proxy_request_headers(&with_ua, Some("  "), None);
    assert_eq!(out2, vec![("user-agent".to_string(), "orig".to_string())]);
}

// ---------- 下载实体 GET (JwWebViewLoginScreen.kt:1014-1048) ----------

#[test]
fn download_fetch_plan_carries_cookie_and_ua() {
    let mut jar = FakeJar::default();
    jar.set_cookie(
        "https://jw.example.edu.cn/export",
        "ASP.NET_SessionId=s1; Path=/",
    );
    let plan = download_fetch_plan(
        &jar,
        "https://jw.example.edu.cn/export/kb.xls",
        Some("Mozilla/5.0"),
    );
    assert_eq!(plan.cookie_header.as_deref(), Some("ASP.NET_SessionId=s1"));
    assert_eq!(plan.user_agent.as_deref(), Some("Mozilla/5.0"));
    assert_eq!(plan.connect_timeout_ms, 10_000);
    assert_eq!(plan.read_timeout_ms, 15_000);
    assert!(plan.follow_redirects);
    assert_eq!(plan.body_status_range, (200, 299));
    assert_eq!(plan.body_cap_bytes, 2 * 1024 * 1024);
}

#[test]
fn download_fetch_plan_blank_ua_and_empty_jar_omit_headers() {
    let jar = FakeJar::default();
    let plan = download_fetch_plan(&jar, "https://jw.example.edu.cn/x.xls", Some("   "));
    assert_eq!(plan.cookie_header, None);
    assert_eq!(plan.user_agent, None);
    let plan2 = download_fetch_plan(&jar, "https://jw.example.edu.cn/x.xls", None);
    assert_eq!(plan2.user_agent, None);
}

/// 诊断 cookie 全量值 (JwImportActivity.kt:513-521): 空串/null URL → None。
#[test]
fn diagnostic_cookie_value_empty_becomes_none() {
    let mut jar = FakeJar::default();
    assert_eq!(
        diagnostic_cookie_value(&jar, Some("https://jw.example.edu.cn/")),
        None
    );
    assert_eq!(diagnostic_cookie_value(&jar, None), None);
    jar.set_cookie("https://jw.example.edu.cn/", "a=1");
    assert_eq!(
        diagnostic_cookie_value(&jar, Some("https://jw.example.edu.cn/any")).as_deref(),
        Some("a=1")
    );
}
