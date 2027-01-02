//! jw-2 config 契约锁 — UA 重建表 / viewport 钉宽 JS / 初始 URL 规范化 /
//! SSL 豁免域 / SEP 装配门 / ZF fetch 路由。
//! 基线 b356e2349 JwWebViewLoginScreen.kt:99-123,434-452,2601-2624 +
//! ClassicEamsWebVpn.kt:10-17 + JwWebViewClientBuilder.kt:70,82,149-154 +
//! JwFetchRouting.kt:5-15。安卓对位测试类: ClassicEamsWebVpnTest,
//! JwFetchRoutingTest, SchoolDomainMatchTest(registrableDomain 节)。
//! 本文件不创建任何窗口/WebView。

use sleepy_app::jw_login::config::{
    assemble_sep_xrw, initial_desktop_ua, normalize_submitted_url, registrable_domain,
    should_inject_viewport, should_use_zf_new_fetch, ssl_bypass_allowed, uri_host, UrlSubmission,
    DESKTOP_USER_AGENT, DESKTOP_VIEWPORT_JS, FETCH_TIMEOUT_MS, SG_ASSET_TIMEOUT_MS,
    VIEWPORT_REINJECT_DELAY_MS,
};
use sleepy_jw::catalog::School;

/// UA 逐字锁 (基线 :99-101 拼接后的完整串)。任何字符漂移都改变门户分流。
#[test]
fn desktop_user_agent_verbatim() {
    assert_eq!(
        DESKTOP_USER_AGENT,
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/121.0.0.0 Safari/537.36"
    );
    assert!(!DESKTOP_USER_AGENT.contains("Android"));
    assert!(!DESKTOP_USER_AGENT.contains("iPhone"));
}

/// viewport JS 逐字锁 (基线 :118-123 Kotlin 拼接 + \" 转义还原后的 JS 原文)。
/// 期望串独立手写, 不从实现反推。
#[test]
fn desktop_viewport_js_verbatim() {
    let expected = "(function(){var m=document.querySelector('meta[name=\"viewport\"]');\
if(m){m.setAttribute('content','width=1024');}\
else{m=document.createElement('meta');m.setAttribute('name','viewport');\
m.setAttribute('content','width=1024');document.head.appendChild(m);}\
setTimeout(function(){window.scrollTo(0,0);},0);})()";
    assert_eq!(DESKTOP_VIEWPORT_JS, expected);
}

/// 注入时机与门 (JwWebViewClientBuilder.kt:70,149-154): 全协议桌面模式,
/// onPageFinished 且 url != null; 双注入间隔 300ms。
#[test]
fn viewport_injection_gate_all_protocols_desktop_only() {
    assert!(should_inject_viewport(
        true,
        Some("https://jw.example.edu.cn/x")
    ));
    assert!(!should_inject_viewport(true, None));
    assert!(!should_inject_viewport(
        false,
        Some("https://sep.ucas.ac.cn/appStore")
    ));
    assert!(!should_inject_viewport(false, None));
    assert_eq!(VIEWPORT_REINJECT_DELAY_MS, 300);
}

#[test]
fn fetch_timeout_constants_match_baseline() {
    assert_eq!(FETCH_TIMEOUT_MS, 20_000);
    assert_eq!(SG_ASSET_TIMEOUT_MS, 120_000);
}

fn school(url: &str, ty: Option<&str>, enable_fetch: bool) -> School {
    let mut s = School::new("测", "测试校", url, ty);
    s.enable_fetch = enable_fetch;
    s
}

/// ClassicEamsWebVpnTest 全 8 断言逐条移植。
#[test]
fn initial_desktop_ua_only_nbcc_q1_portal() {
    assert!(initial_desktop_ua(&school(
        "https://webvpn.nbcc.edu.cn/login",
        Some("classic_eams"),
        true
    )));
    assert!(initial_desktop_ua(&school(
        "https://webvpn.nbcc.edu.cn/https/77726476/eams/courseTableForStd.action",
        Some("classic_eams"),
        true
    )));
    assert!(!initial_desktop_ua(&school(
        "https://jwgl.webvpn.nbcc.cn/eams/courseTableForStd.action",
        Some("classic_eams"),
        true
    )));
    assert!(!initial_desktop_ua(&school(
        "https://jwgl.hpu.edu.cn/eams/courseTableForStd.action",
        Some("classic_eams"),
        false
    )));
    assert!(!initial_desktop_ua(&school(
        "https://webvpn.other.edu.cn/login",
        Some("classic_eams"),
        true
    )));
    assert!(!initial_desktop_ua(&school(
        "https://webvpn.nbcc.edu.cn/login",
        Some("shuwei_json"),
        true
    )));
    assert!(!initial_desktop_ua(&school("", Some("classic_eams"), true)));
    assert!(!initial_desktop_ua(&school(
        "ht tp://bad url",
        Some("classic_eams"),
        true
    )));
}

/// hostOf: scheme 大小写不敏感, host 小写化; 非 http(s)/非法 → None。
#[test]
fn uri_host_scheme_case_and_lowercasing() {
    assert_eq!(
        uri_host("HTTPS://WEBVPN.NBCC.EDU.CN/login").as_deref(),
        Some("webvpn.nbcc.edu.cn")
    );
    assert_eq!(uri_host("ftp://x.example.edu.cn/a"), None);
    assert_eq!(uri_host("https:///nohost"), None);
    assert_eq!(uri_host("https://user@host.example/a"), None);
    assert_eq!(
        uri_host("http://jw.example.edu.cn:8080/x").as_deref(),
        Some("jw.example.edu.cn")
    );
    assert_eq!(uri_host("http://jw.example.edu.cn:bad/x"), None);
}

/// submitUrl (基线 :434-452): trim → 补 https:// → scheme/host 校验。
#[test]
fn submit_url_trims_and_defaults_https() {
    assert_eq!(
        normalize_submitted_url("  jw.example.edu.cn/default2.aspx  "),
        UrlSubmission::Navigate("https://jw.example.edu.cn/default2.aspx".to_string())
    );
    assert_eq!(normalize_submitted_url("   "), UrlSubmission::Empty);
    assert_eq!(normalize_submitted_url(""), UrlSubmission::Empty);
}

/// startsWith 忽略大小写只决定是否补前缀; Uri.getScheme 校验区分大小写
/// (基线 :443 uri.scheme == "http" 原样比较) → 大写 HTTP:// 保留原文但被拒。
#[test]
fn submit_url_scheme_validation_is_case_sensitive_like_android_uri() {
    assert_eq!(
        normalize_submitted_url("HTTP://jw.example.edu.cn/x"),
        UrlSubmission::Invalid
    );
    assert_eq!(
        normalize_submitted_url("http://jw.example.edu.cn/x"),
        UrlSubmission::Navigate("http://jw.example.edu.cn/x".to_string())
    );
    assert_eq!(
        normalize_submitted_url("https://jw.example.edu.cn/x"),
        UrlSubmission::Navigate("https://jw.example.edu.cn/x".to_string())
    );
}

/// javascript: 等 scheme 注入必须被挡 (基线注释 ①): 无 http 前缀的输入补
/// https:// 后 host 非空才可能放行, scheme 恒 https — 注入串不再是可执行 scheme。
#[test]
fn submit_url_blocks_script_scheme_injection() {
    // "javascript:alert(1)" → "https://javascript:alert(1)": Uri host="javascript"
    // (首个 ':' 前), 放行的是 https 导航而非 javascript 执行 — 与基线一致。
    assert_eq!(
        normalize_submitted_url("javascript:alert(1)"),
        UrlSubmission::Navigate("https://javascript:alert(1)".to_string())
    );
    // 显式非 http scheme 同样先补 https:// 前缀 (基线无 scheme 白名单预检),
    // "file:///etc/passwd" → "https://file:///etc/passwd" host="file" → https 导航。
    assert_eq!(
        normalize_submitted_url("file:///etc/passwd"),
        UrlSubmission::Navigate("https://file:///etc/passwd".to_string())
    );
    assert_eq!(normalize_submitted_url("https://"), UrlSubmission::Invalid);
}

/// SslBypassRegistry (基线 :2603-2623) + SchoolDomainMatchTest:188-203 同构断言。
#[test]
fn registrable_domain_heuristic() {
    assert_eq!(registrable_domain("one.hfut.edu.cn"), "hfut.edu.cn");
    assert_eq!(registrable_domain("jxglstu.hfut.edu.cn"), "hfut.edu.cn");
    assert_eq!(registrable_domain("jw.ahu.edu.cn"), "ahu.edu.cn");
    assert_eq!(registrable_domain("jwxt.cumtb.edu.cn"), "cumtb.edu.cn");
    assert_eq!(registrable_domain("a.b.example.com"), "example.com");
    assert_eq!(registrable_domain("localhost"), "localhost");
    assert_eq!(registrable_domain("edu.cn"), "edu.cn");
    assert_eq!(registrable_domain(" ONE.HFUT.EDU.CN. "), "hfut.edu.cn");
    assert_eq!(registrable_domain(""), "");
    assert_eq!(registrable_domain("a.b.ox.ac.uk"), "ox.ac.uk");
    assert_eq!(registrable_domain("x.example.co.jp"), "co.jp");
}

#[test]
fn ssl_bypass_same_registrable_domain_only() {
    assert!(ssl_bypass_allowed("sso.hfut.edu.cn", "jxglstu.hfut.edu.cn"));
    assert!(ssl_bypass_allowed("hfut.edu.cn", "one.hfut.edu.cn"));
    assert!(!ssl_bypass_allowed("evil.example.com", "jw.hfut.edu.cn"));
    assert!(!ssl_bypass_allowed("", "jw.hfut.edu.cn"));
    assert!(!ssl_bypass_allowed("jw.hfut.edu.cn", " "));
}

/// SEP 装配门 (JwWebViewClientBuilder.kt:82): url.contains("ucas.ac.cn", ignoreCase)。
#[test]
fn sep_xrw_assembly_by_school_url_substring() {
    assert!(assemble_sep_xrw("https://sep.ucas.ac.cn/appStore"));
    assert!(assemble_sep_xrw("https://SEP.UCAS.AC.CN/"));
    assert!(assemble_sep_xrw(
        "https://xkgo.ucas.ac.cn:3000/course/personSchedule"
    ));
    assert!(!assemble_sep_xrw("https://jw.hfut.edu.cn/"));
}

/// JwFetchRoutingTest 6 用例逐条移植。
#[test]
fn zf_fetch_routing_declared_and_fingerprints() {
    assert!(should_use_zf_new_fetch(Some("zf_new"), ""));
    for path in ["/jwglxt/", "/kbcx/", "/JWGLXT/", "/KBCX/"] {
        assert!(
            should_use_zf_new_fetch(None, &format!("https://jw.example.edu.cn{path}index")),
            "{path}"
        );
    }
    for url in [
        "https://vpn.example.edu.cn/http/7f3a9c/index",
        "https://vpn.example.edu.cn/webvpn/jw.example.edu.cn/jwglxt/kbcx/index",
    ] {
        assert!(should_use_zf_new_fetch(None, url), "{url}");
    }
    assert!(!should_use_zf_new_fetch(
        Some("qz_ieas"),
        "https://vpn.example.edu.cn/http/7f3a9c/kbcx/index"
    ));
    for url in [
        "https://jw.example.edu.cn/ieas2.1/kbcx/index",
        "https://vpn.example.edu.cn/http/7f3a9c/IEAS2.1/kbcx/index",
    ] {
        assert!(!should_use_zf_new_fetch(Some("zf_new"), url), "{url}");
    }
    for path in [
        "",
        "/xskbcx.aspx",
        "/jsxsd/xskb/xskb_list.do",
        "/jwapp/index",
    ] {
        assert!(
            !should_use_zf_new_fetch(Some("zf"), &format!("https://jw.example.edu.cn{path}")),
            "{path}"
        );
    }
}

/// WEBVPN_HTTP_HEX 是 containsMatchIn 子串语义且 hex 段小写敏感:
/// 大写 hex / 3 位 / 9 位都不命中 (基线正则 [0-9a-f]{4,8} 无 IGNORE_CASE)。
#[test]
fn webvpn_hex_regex_substring_lowercase_only() {
    assert!(should_use_zf_new_fetch(
        None,
        "https://v.edu.cn/http/abcd/index"
    ));
    assert!(should_use_zf_new_fetch(
        None,
        "https://v.edu.cn/http/abcdef12/index"
    ));
    assert!(!should_use_zf_new_fetch(
        None,
        "https://v.edu.cn/http/ABCD/index"
    ));
    assert!(!should_use_zf_new_fetch(
        None,
        "https://v.edu.cn/http/abc/index"
    ));
    assert!(!should_use_zf_new_fetch(
        None,
        "https://v.edu.cn/http/abcdef123/index"
    ));
}
