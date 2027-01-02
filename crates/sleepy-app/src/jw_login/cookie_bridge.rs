//! shell-4 cookie jar 真实接线 — reqwest cookie_store 承载 CookieManager 语义。
//!
//! 基线 b356e2349:
//! - CookieManager.getCookie(url) / setCookie(url, value) (SepXrwRequestInterceptor
//!   逐跳回写 :108-116; 下载/诊断 getCookie)。
//! - cookies.rs::CookieJar trait 是 jw-2 已锁决策层的注入口, 本模块给真实实现。
//!
//! 三路数据流 (全部真实对象, 测试零 WebView):
//! ① 读取: CookieStore::cookies(url) → "Cookie" 请求头值 (jar 按域/路径/安全过滤,
//!    与 CookieManager.getCookie 同语义; 空 → None)。
//! ② 回写: add_cookie_str(Set-Cookie 原文, url) — jar 自理 domain/path/secure
//!    缺省与过期 (RFC 6265)。
//! ③ 种子: WebView::cookies_for_url 输出 (wry cookie) → Set-Cookie 形态字符串
//!    → add_cookie_str; WebView 侧回写镜像走 shell::LoginShellCommand::SetCookie
//!    (MirroredCookieJar 两路同发, 安卓 CookieManager 单例的双端对位)。

use std::sync::mpsc::Sender;
use std::sync::Arc;

use reqwest::cookie::{CookieStore, Jar};
use reqwest::Url;

use super::cookies::CookieJar;
use super::shell::LoginShellCommand;

/// reqwest jar 的 CookieJar trait 实现 (读取 + 回写都是真实 cookie_store)。
pub struct ReqwestCookieJar {
    jar: Arc<Jar>,
}

impl ReqwestCookieJar {
    pub fn new(jar: Arc<Jar>) -> Self {
        Self { jar }
    }

    pub fn jar(&self) -> &Arc<Jar> {
        &self.jar
    }
}

impl CookieJar for ReqwestCookieJar {
    fn cookie_header(&self, url: &str) -> Option<String> {
        let url = Url::parse(url).ok()?;
        self.jar
            .cookies(&url)
            .and_then(|v| v.to_str().ok().map(str::to_string))
            .filter(|s| !s.is_empty())
    }

    fn set_cookie(&mut self, url: &str, set_cookie_value: &str) {
        // CookieManager.setCookie 坏 URL 容忍 (基线 runCatching): 丢弃不 panic。
        let Ok(url) = Url::parse(url) else { return };
        self.jar.add_cookie_str(set_cookie_value, &url);
    }
}

/// 双路镜像 jar: 本地 reqwest jar 回写 (代理下一跳 Cookie 来源) +
/// SetCookie 命令投宿主通道回写 WebView cookie store (登录链后续导航可见)。
/// 安卓侧 CookieManager 是单例天然双端共享; 桌面 wry 与 reqwest 是两份 store,
/// 必须显式镜像 (基线语义的结构性对位)。
pub struct MirroredCookieJar {
    local: ReqwestCookieJar,
    webview_commands: Sender<LoginShellCommand>,
}

impl MirroredCookieJar {
    pub fn new(jar: Arc<Jar>, webview_commands: Sender<LoginShellCommand>) -> Self {
        Self {
            local: ReqwestCookieJar::new(jar),
            webview_commands,
        }
    }

    pub fn jar(&self) -> &Arc<Jar> {
        self.local.jar()
    }
}

impl CookieJar for MirroredCookieJar {
    fn cookie_header(&self, url: &str) -> Option<String> {
        self.local.cookie_header(url)
    }

    fn set_cookie(&mut self, url: &str, set_cookie_value: &str) {
        self.local.set_cookie(url, set_cookie_value);
        let _ = self.webview_commands.send(LoginShellCommand::SetCookie {
            url: url.to_string(),
            value: set_cookie_value.to_string(),
        });
    }
}

/// wry cookie → Set-Cookie 形态字符串 (种子灌 jar 用; 属性逐个还原)。
pub fn cookie_seed_strings(cookies: &[wry::cookie::Cookie<'static>]) -> Vec<String> {
    cookies.iter().map(|c| c.to_string()).collect()
}

/// WebView cookies_for_url 输出灌进 reqwest jar (宿主提取时机: 下载/诊断/
/// 抓取前)。返回成功写入条数; URL 不可解析 → 0 (基线 runCatching 容忍)。
pub fn seed_jar(
    jar: &Arc<Jar>,
    webview_url: &str,
    cookies: &[wry::cookie::Cookie<'static>],
) -> usize {
    let Ok(url) = Url::parse(webview_url) else {
        return 0;
    };
    let strings = cookie_seed_strings(cookies);
    for s in &strings {
        jar.add_cookie_str(s, &url);
    }
    strings.len()
}
