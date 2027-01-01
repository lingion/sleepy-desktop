//! WebView 登录壳配置模型 — UA 重建表 / viewport 钉宽 JS / 初始 URL 规范化。
//! 基线 b356e2349:
//! - JwWebViewLoginScreen.kt:99-101 DESKTOP_USER_AGENT (逐字)。
//! - JwWebViewLoginScreen.kt:118-123 DESKTOP_VIEWPORT_JS (逐字, Kotlin 转义已还原为 JS 原文)。
//! - JwWebViewLoginScreen.kt:165 + ClassicEamsWebVpn.kt:10-17 桌面 UA 初值判据。
//! - JwWebViewLoginScreen.kt:434-452 submitUrl 地址栏规范化。
//! - JwWebViewClientBuilder.kt:70,149-154 桌面 viewport 注入 = 全协议, onPageFinished
//!   立即 + 300ms 双注入。
//! - JwWebViewLoginScreen.kt:2601-2624 SslBypassRegistry (SSL 豁免同注册域启发式)。
//!   全部纯逻辑, 不创建任何窗口/WebView。

use std::sync::OnceLock;

use fancy_regex::Regex;
use sleepy_jw::catalog::School;
use sleepy_jw::script::grammar::kotlin_trim;

/// Chrome 121 / Windows 10 桌面 UA — 无 Android; Safari 等 iPhone 词汇,
/// 触发门户桌面版布局。基线 JwWebViewLoginScreen.kt:99-101, 逐字。
pub const DESKTOP_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/121.0.0.0 Safari/537.36";

/// 审查条目 12: 安卓非桌面模式不显式设置 `userAgentString`, 直接用
/// Android WebView 自身的默认值——安卓源码里没有这段常量的"逐字"
/// 文本(基线只在 `desktopUa` 为真时才赋值, 见 JwWebViewLoginScreen.kt
/// :555-561), 该默认值本身就是一条真实的 Android WebView 移动端 UA。
/// 桌面三端(WebView2/WebKitGTK/WKWebView)的内核默认 UA 都是各自平台
/// 的桌面浏览器标识, 不会自然长成移动端的样子, 之前非桌面模式不覆盖
/// (`user_agent_for` 返回 `None`)会让按 UA 分流的门户(如需要手机版
/// 入口才显示的页面)在桌面上一直被当桌面版对待, 即使工具条已经显示
/// "手机版"。这里显式给一条典型的 Android WebView 移动端 UA 字符串,
/// 换来与安卓同一语义("手机版 = 看起来像手机"), 字符串本身不是基线
/// 逐字常量, 只是对位安卓默认值的真实形态。
pub const MOBILE_USER_AGENT: &str = "Mozilla/5.0 (Linux; Android 13; Pixel 7) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/121.0.0.0 Mobile Safari/537.36";

/// 桌面模式 viewport 覆盖 JS (issue #18 PCUA 修复)。
/// 基线 JwWebViewLoginScreen.kt:118-123: SEP 门户 Bootstrap 2 响应式布局纯宽度驱动
/// (@media min-width:980px), UA 字符串对布局零影响, 把 layout viewport 钉到
/// 1024px 才触发桌面分支。Kotlin 字符串拼接 + \" 转义还原后的 JS 原文, 逐字。
pub const DESKTOP_VIEWPORT_JS: &str = "(function(){var m=document.querySelector('meta[name=\"viewport\"]');if(m){m.setAttribute('content','width=1024');}else{m=document.createElement('meta');m.setAttribute('name','viewport');m.setAttribute('content','width=1024');document.head.appendChild(m);}setTimeout(function(){window.scrollTo(0,0);},0);})()";

/// viewport 覆盖第二次重注入延迟 (JwWebViewClientBuilder.kt:151-153 postDelayed 300ms,
/// chromium 对 meta 变更重排时机不定, 第二次兜底 SPA 迟挂的 meta 重写)。
pub const VIEWPORT_REINJECT_DELAY_MS: u64 = 300;

/// fetch JS 注入超时 (JwWebViewLoginScreen.kt:93): 20s 无桥回调即报超时。
pub const FETCH_TIMEOUT_MS: u64 = 20_000;

/// sg_asset 专用超时 (JwWebViewLoginScreen.kt:96): 逐周请求可达 60s+。
pub const SG_ASSET_TIMEOUT_MS: u64 = 120_000;

/// 桌面 viewport 注入决策 (JwWebViewClientBuilder.kt:70 desktopViewport = desktopMode,
/// :149 desktopViewport && url != null)。全协议启用, 不只 SEP 域。
pub fn should_inject_viewport(desktop_mode: bool, finished_url: Option<&str>) -> bool {
    desktop_mode && finished_url.is_some()
}

/// 桌面 UA 初值 (ClassicEamsWebVpn.kt:10-12): type==classic_eams ∧ enableFetch ∧
/// hostOf(url)=="webvpn.nbcc.edu.cn" (NBCC Q1 门户形态)。其余校恒 false。
pub fn initial_desktop_ua(school: &School) -> bool {
    school.ty.as_deref() == Some("classic_eams")
        && school.enable_fetch
        && uri_host(&school.url).as_deref() == Some("webvpn.nbcc.edu.cn")
}

/// ClassicEamsWebVpn.kt:14-17 hostOf: java.net.URI(url), scheme 小写后 ∈ {http,https}
/// 才取 host 并小写; URI 解析抛异常/无 host → None。
pub fn uri_host(url: &str) -> Option<String> {
    if url.chars().any(|c| c.is_whitespace() || (c as u32) < 0x20) {
        return None;
    }
    let (scheme, rest) = url.split_once(':')?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let rest = rest.strip_prefix("//")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let host = if let Some(stripped) = authority.strip_prefix('[') {
        let (host, tail) = stripped.split_once(']')?;
        if !tail.is_empty() && !valid_port_suffix(tail) {
            return None;
        }
        host
    } else {
        match authority.rsplit_once(':') {
            Some((host, port)) => {
                if !valid_port_suffix(&format!(":{port}")) {
                    return None;
                }
                host
            }
            None => authority,
        }
    };
    if host.is_empty() {
        return None;
    }
    Some(host.to_lowercase())
}

fn valid_port_suffix(suffix: &str) -> bool {
    match suffix.strip_prefix(':') {
        Some(digits) => !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()),
        None => false,
    }
}

/// 地址栏提交结果 (submitUrl 的可测形态)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlSubmission {
    /// raw 为空白: 直接 return, 不改编辑态不导航 (基线 :436)。
    Empty,
    /// scheme/host 校验失败: snackbar 提示, 不导航 (基线 :445-448)。
    Invalid,
    /// 通过: loadUrl(normalized), 退出编辑态并取消进行中的抓取 (基线 :449-451)。
    Navigate(String),
}

/// 浏览器式地址栏规范化 (JwWebViewLoginScreen.kt:434-452):
/// ① trim; 空 → 不动。② 已带 http://或 https://(忽略大小写)保留原文, 否则补
/// https:// — 挡 javascript: 等 scheme 注入。③ 校验 scheme==http|https 且
/// host 非空白, 否则拒绝。规范化不改大小写不改路径。
///
/// 校验用 android.net.Uri 语义 (基线 normalized.toUri() = Uri.parse, 宽松解析),
/// 与 initialDesktopUa 的 java.net.URI(严格) 是两套解析器, 不可混用:
/// - getScheme 原样保留大小写 → "HTTP://x" 的 scheme=="HTTP" != "http" → 拒绝
///   (startsWith 忽略大小写只决定是否补前缀, 校验区分大小写 — 基线原样行为)。
/// - getHost 取 authority 去 userinfo 后首个 ':' 前的子串, 不校验端口数字,
///   允许空格等宽松形态; "https://javascript:alert(1)" 补前缀后 host=
///   "javascript" → 放行导航 (注入已被 https 前缀中和, 加载失败由 WebView 兜底)。
pub fn normalize_submitted_url(raw: &str) -> UrlSubmission {
    let raw = kotlin_trim(raw);
    if raw.is_empty() {
        return UrlSubmission::Empty;
    }
    let lower = raw.to_lowercase();
    let normalized = if lower.starts_with("http://") || lower.starts_with("https://") {
        raw.to_string()
    } else {
        format!("https://{raw}")
    };
    let valid = android_uri_scheme_host(&normalized)
        .map(|(scheme, host)| {
            (scheme == "http" || scheme == "https") && !kotlin_trim(&host).is_empty()
        })
        .unwrap_or(false);
    if !valid {
        return UrlSubmission::Invalid;
    }
    UrlSubmission::Navigate(normalized)
}

/// android.net.Uri.parse 的 scheme/host 子集 (宽松): scheme = 首个 ':' 前原文;
/// authority 需 "//" 前缀, host = 去 userinfo(最后一个 '@')后, 方括号 IPv6 或
/// 首个 ':' 前子串; 无 authority/host → None。
fn android_uri_scheme_host(url: &str) -> Option<(String, String)> {
    let (scheme, rest) = url.split_once(':')?;
    if scheme.is_empty() {
        return None;
    }
    let rest = rest.strip_prefix("//")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.is_empty() {
        return None;
    }
    let after_userinfo = match authority.rfind('@') {
        Some(i) => &authority[i + 1..],
        None => authority,
    };
    let host = if let Some(stripped) = after_userinfo.strip_prefix('[') {
        stripped.split_once(']')?.0
    } else {
        after_userinfo
            .split_once(':')
            .map(|(h, _)| h)
            .unwrap_or(after_userinfo)
    };
    if host.is_empty() {
        return None;
    }
    Some((scheme.to_string(), host.to_string()))
}

/// SSL 豁免注册域启发式 (JwWebViewLoginScreen.kt:2603-2617, 无公共后缀库):
/// 小写 + trim + 去尾部点; ≤2 段原样; 末段 ∈ {cn,hk,uk,tw,jp} 且倒数第二段 ∈
/// {edu,ac,gov,org} 取末三段, 否则末两段。
pub fn registrable_domain(host: &str) -> String {
    let h = kotlin_trim(host).to_lowercase();
    let h = h.trim_end_matches('.');
    if h.is_empty() {
        return String::new();
    }
    let parts: Vec<&str> = h.split('.').collect();
    if parts.len() <= 2 {
        return h.to_string();
    }
    let second_level = parts[parts.len() - 2];
    let tld = parts[parts.len() - 1];
    if matches!(tld, "cn" | "hk" | "uk" | "tw" | "jp")
        && matches!(second_level, "edu" | "ac" | "gov" | "org")
    {
        return parts[parts.len() - 3..].join(".");
    }
    parts[parts.len() - 2..].join(".")
}

/// host 是否与 schoolHost 同注册域 (JwWebViewLoginScreen.kt:2620-2623)。
/// 任一为空白 → false。
pub fn ssl_bypass_allowed(host: &str, school_host: &str) -> bool {
    if kotlin_trim(host).is_empty() || kotlin_trim(school_host).is_empty() {
        return false;
    }
    registrable_domain(host) == registrable_domain(school_host)
}

/// SEP XRW 拦截装配门 (JwWebViewClientBuilder.kt:82,90):
/// school.url.contains("ucas.ac.cn", ignoreCase)。
pub fn assemble_sep_xrw(school_url: &str) -> bool {
    school_url.to_lowercase().contains("ucas.ac.cn")
}

/// 抓取路由: 专用 fetch JS 通路的协议判定 (JwFetchRouting.kt:5-15)。
/// WEBVPN_HTTP_HEX 是 containsMatchIn 子串语义 (非整串 matches), 逐调用点对齐。
fn webvpn_http_hex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new("/http/[0-9a-f]{4,8}/").unwrap())
}

/// shouldUseZfNewFetch (JwFetchRouting.kt:8-15): IEAS 优先排除, 其余按声明型
/// 或页面 URL 指纹 (/jwglxt/ /kbcx/ 忽略大小写子串, WebVPN hex 段小写子串)。
pub fn should_use_zf_new_fetch(school_type: Option<&str>, current_url: &str) -> bool {
    let lower = current_url.to_lowercase();
    let is_ieas = school_type == Some("qz_ieas") || lower.contains("/ieas2.1/");
    !is_ieas
        && (school_type == Some("zf_new")
            || lower.contains("/jwglxt/")
            || lower.contains("/kbcx/")
            || webvpn_http_hex().is_match(current_url).unwrap_or(false))
}
