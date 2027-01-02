//! 登录页指纹 / 会话过期判定 (纯函数)。
//! 基线 b356e2349 JwWebViewFrameCapture.kt:
//! - :197-220 LOGIN_FINGERPRINTS 指纹表 (逐字, 顺序保持)。
//! - :227-240 looksLikeLoginPage: 硬指纹 logout-redirect 单条先判;
//!   其余小写包含计分, score>=2 才判登录页; type="password" 可由真实
//!   DOM password 控件补分 (Jsoup input[type=password], 属性引号/空白形态)。
//! - JwParseDiagnostics.kt:75-77 LOGOUT_REDIRECT 正则 (containsMatchIn 子串语义,
//!   (?is) 标志逐字保留; fancy-regex 承载, 非整串 matches)。

use std::sync::OnceLock;

use fancy_regex::Regex;
use scraper::{Html, Selector};

/// 登录页指纹表 (基线 :197-220)。每条 = (关键词, 来源协议)。顺序逐字。
pub const LOGIN_FINGERPRINTS: [(&str, &str); 19] = [
    ("__viewstate", "zf/ASP.NET"),
    ("type=\"password\"", "zf/ASP.NET"),
    ("checkcode.aspx", "zf"),
    ("logon.do", "qz"),
    ("verifycode.servlet", "qz"),
    ("logintoxk", "qz"),
    ("login_slogin.html", "zf_new"),
    ("/authserver/login", "cf"),
    ("/iaaa/oauth.jsp", "pku"),
    ("appid=syllabus", "pku"),
    ("action=\"default.aspx\"", "bnuz"),
    ("j_spring_security_check", "urp_new"),
    ("cas/login", "sso-cas"),
    ("password_account_input", "nankai-iam"),
    ("iam.nankai.edu.cn", "nankai-iam"),
    ("请输入密码", "通用"),
    ("会话已超时", "通用"),
    ("请重新登录", "通用"),
    ("您的账号在其它地方登录", "qz-顶号"),
];

/// 硬指纹 logout-redirect (JwParseDiagnostics.kt:75-77, 逐字):
/// 整段 script 体只含 (window.)?(parent|top).location(.href)?= 'logout.aspx' 一句;
/// (?i) 忽略大小写 (?s) dotall。containsMatchIn = 子串搜索, 非整串。
pub const LOGOUT_REDIRECT_PATTERN: &str = r#"(?is)<script[^>]*>\s*(?:window\.)?(?:parent|top)\.location(?:\.href)?\s*=\s*['"]logout\.aspx['"]\s*;?\s*</script>"#;

pub fn logout_redirect_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(LOGOUT_REDIRECT_PATTERN).unwrap())
}

/// 单条硬指纹命中 (基线 :231 containsMatchIn)。
pub fn has_logout_redirect(html: &str) -> bool {
    logout_redirect_regex().is_match(html).unwrap_or(false)
}

/// DOM 里是否存在真实 password 输入控件 (基线 :233-234:
/// lower.contains("password") 且 Jsoup.parse(html).select("input") 中任一
/// type 属性忽略大小写等于 "password" — 单双引号/无引号/等号旁空白都算)。
fn has_password_control(html: &str, lower: &str) -> bool {
    if !lower.contains("password") {
        return false;
    }
    let doc = Html::parse_document(html);
    let Ok(sel) = Selector::parse("input") else {
        return false;
    };
    doc.select(&sel).any(|el| {
        el.value()
            .attr("type")
            .map(|t| t.eq_ignore_ascii_case("password"))
            .unwrap_or(false)
    })
}

/// 登录页判定 (基线 :227-240): 空 → false; 硬指纹先判;
/// 指纹小写包含逐条计 1 分, type="password" 字面缺失时由真实控件补分;
/// score >= 2 才 true。
pub fn looks_like_login_page(html: &str) -> bool {
    if html.is_empty() {
        return false;
    }
    if has_logout_redirect(html) {
        return true;
    }
    let lower = html.to_lowercase();
    let password_control = has_password_control(html, &lower);
    let mut score = 0;
    for (kw, _) in LOGIN_FINGERPRINTS {
        if lower.contains(kw) || (kw == "type=\"password\"" && password_control) {
            score += 1;
        }
    }
    score >= 2
}
