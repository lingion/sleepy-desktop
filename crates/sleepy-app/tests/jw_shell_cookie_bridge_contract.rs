//! shell-4 reqwest cookie jar 真实回写契约。
//! 读取 = CookieStore::cookies(url) (CookieManager.getCookie 对位);
//! 回写 = add_cookie_str + WebView SetCookie 命令镜像 (SEP 逐跳回写两路都到)。
//! 种子 = WebView::cookies_for_url 输出灌进 jar (纯核心可测, 真实 WebView 归 CI)。
//! 全部纯内存, 零窗口/WebView。

use std::sync::mpsc::channel;
use std::sync::Arc;

use sleepy_app::jw_login::cookie_bridge::{
    cookie_seed_strings, seed_jar, MirroredCookieJar, ReqwestCookieJar,
};
use sleepy_app::jw_login::cookies::{sync_set_cookies, CookieJar};
use sleepy_app::jw_login::shell::LoginShellCommand;

fn cookie(s: &str) -> wry::cookie::Cookie<'static> {
    wry::cookie::Cookie::parse(s.to_string())
        .unwrap()
        .into_owned()
}

#[test]
fn set_cookie_then_read_back_on_matching_url_and_none_on_other_domain() {
    let mut jar = ReqwestCookieJar::new(Arc::default());
    jar.set_cookie("https://sep.ucas.ac.cn/appStore", "JSESSIONID=abc; Path=/");
    assert_eq!(
        jar.cookie_header("https://sep.ucas.ac.cn/login"),
        Some("JSESSIONID=abc".to_string())
    );
    assert_eq!(jar.cookie_header("https://xkgo.ucas.ac.cn:3000/"), None);
}

#[test]
fn invalid_url_write_is_swallowed_and_invalid_url_read_is_none() {
    let mut jar = ReqwestCookieJar::new(Arc::default());
    // CookieManager.setCookie 对坏 URL 容忍 (runCatching), 不 panic。
    jar.set_cookie("not a url", "a=1");
    assert_eq!(jar.cookie_header("not a url"), None);
    assert_eq!(jar.cookie_header("https://sep.ucas.ac.cn/"), None);
}

#[test]
fn mirrored_jar_stores_locally_and_forwards_set_cookie_command_verbatim() {
    let (tx, rx) = channel();
    let mut jar = MirroredCookieJar::new(Arc::default(), tx);
    jar.set_cookie("https://sep.ucas.ac.cn/hop2", "SEPSESSION=tok; Path=/");
    assert_eq!(
        rx.try_recv(),
        Ok(LoginShellCommand::SetCookie {
            url: "https://sep.ucas.ac.cn/hop2".to_string(),
            value: "SEPSESSION=tok; Path=/".to_string(),
        })
    );
    // 本地 jar 同步可读 — 下一跳 proxy_request_headers 的 Cookie 来源。
    assert_eq!(
        jar.cookie_header("https://sep.ucas.ac.cn/hop3"),
        Some("SEPSESSION=tok".to_string())
    );
}

#[test]
fn sync_set_cookies_writes_every_set_cookie_header_to_both_paths() {
    let (tx, rx) = channel();
    let mut jar = MirroredCookieJar::new(Arc::default(), tx);
    let headers = vec![
        ("Set-Cookie".to_string(), "a=1; Path=/".to_string()),
        ("Content-Type".to_string(), "text/html".to_string()),
        ("set-cookie".to_string(), "b=2; Path=/".to_string()),
    ];
    sync_set_cookies(&mut jar, "https://sep.ucas.ac.cn/login", &headers);
    let cmds: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert_eq!(cmds.len(), 2, "只有 Set-Cookie 回写, 其余头不回写");
    let header = jar.cookie_header("https://sep.ucas.ac.cn/next").unwrap();
    assert!(header.contains("a=1"));
    assert!(header.contains("b=2"));
}

#[test]
fn seed_preserves_domain_path_secure_flags_for_cross_subdomain_reads() {
    let jar = Arc::new(reqwest::cookie::Jar::default());
    let cookies = vec![
        cookie("SSO=ticket; Domain=ucas.ac.cn; Path=/; Secure; HttpOnly"),
        cookie("LOCAL=x; Path=/portal"),
    ];
    assert_eq!(
        seed_jar(&jar, "https://sep.ucas.ac.cn/portal/home", &cookies),
        2
    );
    let read = ReqwestCookieJar::new(jar);
    // 域 cookie 跨子域可见 (SEP→xkgo SSO 语义)。
    let xkgo = read.cookie_header("https://xkgo.ucas.ac.cn:3000/").unwrap();
    assert!(xkgo.contains("SSO=ticket"));
    // host-only cookie 不出域。
    assert_eq!(read.cookie_header("https://other.example.edu/"), None);
    // path 过滤: /portal cookie 只随 /portal 前缀路径。
    let portal = read
        .cookie_header("https://sep.ucas.ac.cn/portal/x")
        .unwrap();
    assert!(portal.contains("LOCAL=x"));
    let root = read.cookie_header("https://sep.ucas.ac.cn/").unwrap();
    assert!(!root.contains("LOCAL=x"));
}

#[test]
fn cookie_seed_strings_reconstruct_set_cookie_with_attributes() {
    let strings = cookie_seed_strings(&[
        cookie("a=1; Domain=ucas.ac.cn; Path=/p; Secure; HttpOnly"),
        cookie("b=2"),
    ]);
    assert_eq!(strings.len(), 2);
    assert!(strings[0].starts_with("a=1"));
    assert!(strings[0].contains("Domain=ucas.ac.cn"));
    assert!(strings[0].contains("Path=/p"));
    assert!(strings[0].contains("Secure"));
    assert!(strings[0].contains("HttpOnly"));
    assert_eq!(strings[1], "b=2");
}

#[test]
fn seed_with_unparsable_url_is_noop_returning_zero() {
    let jar = Arc::new(reqwest::cookie::Jar::default());
    assert_eq!(seed_jar(&jar, "not a url", &[cookie("a=1")]), 0);
}
