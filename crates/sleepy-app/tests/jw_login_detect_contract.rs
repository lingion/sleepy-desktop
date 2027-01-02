//! jw-2 登录页指纹契约锁。
//! 基线 b356e2349 JwWebViewFrameCapture.kt:197-240 + JwParseDiagnostics.kt:75-77。
//! 安卓对位: JwWebViewFrameCaptureTest (nankai IAM 节) + JwAutomaticSchemaFrameTest
//! (password 控件形态节) + JwGdutFrameCaptureTest (缓存课表登录否决节)。
//! 夹具: tests/fixtures/android/jw/fixtures/classic_eams/ + adversarial/login-expired/。

use sleepy_app::jw_login::detect::{
    has_logout_redirect, looks_like_login_page, LOGIN_FINGERPRINTS, LOGOUT_REDIRECT_PATTERN,
};

fn fixture(rel: &str) -> String {
    let path = format!(
        "{}/../../tests/fixtures/android/jw/{rel}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("fixture {rel}: {e}"))
}

/// 指纹表逐字锁 (19 条, 顺序保持 — 计分与来源标注依赖)。
/// 期望值独立书写, 对位基线 JwWebViewFrameCapture.kt:197-220 全表。
#[test]
fn login_fingerprints_verbatim_ordered() {
    let expected: [(&str, &str); 19] = [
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
    assert_eq!(LOGIN_FINGERPRINTS, expected);
}

/// LOGOUT_REDIRECT 正则逐字锁 (containsMatchIn 子串语义, (?is) 保留)。
#[test]
fn logout_redirect_pattern_verbatim() {
    assert_eq!(
        LOGOUT_REDIRECT_PATTERN,
        r#"(?is)<script[^>]*>\s*(?:window\.)?(?:parent|top)\.location(?:\.href)?\s*=\s*['"]logout\.aspx['"]\s*;?\s*</script>"#
    );
}

/// 硬指纹形态 (JwParseDiagnostics.kt:60-73 doc): 整段 script 只含一句赋值;
/// 菜单退出按钮/多语句 script 不误伤; 大小写不敏感; 子串命中 (前后有别的 HTML)。
#[test]
fn logout_redirect_single_statement_script_hits() {
    let page = "<html><head><script>window.parent.location.href='logout.aspx'</script></head>\
<body><table id=\"Table1\"></table></body></html>";
    assert!(has_logout_redirect(page));
    assert!(looks_like_login_page(page));
    // top + 无 window 前缀 + 无 .href + 大写 + 分号 + 双引号。
    assert!(has_logout_redirect(
        "<SCRIPT>top.location = \"LOGOUT.ASPX\" ; </SCRIPT>"
    ));
    // 属性化 script 标签。
    assert!(has_logout_redirect(
        "<script type='text/javascript'>parent.location='logout.aspx';</script>"
    ));
}

#[test]
fn logout_redirect_rejects_menu_button_and_extra_statements() {
    // <a onclick> 菜单退出按钮不是硬指纹。
    assert!(!has_logout_redirect(
        "<a onclick=\"parent.location.href='logout.aspx'\">退出</a>"
    ));
    // script 体内含其他语句不得误伤。
    assert!(!has_logout_redirect(
        "<script>var x=1; window.parent.location.href='logout.aspx';</script>"
    ));
    // 目标不是 logout.aspx。
    assert!(!has_logout_redirect(
        "<script>top.location='login.aspx'</script>"
    ));
}

/// score>=2 门槛: 单指纹不判, 双指纹判 (JwWebViewFrameCaptureTest nankai 节)。
#[test]
fn nankai_iam_login_page_trips_score() {
    let html = fixture("fixtures/classic_eams/nankai-iam-login-page.html");
    assert!(looks_like_login_page(&html));
    let single = "<html><link href=\"https://iam.nankai.edu.cn/x.css\"></html>";
    assert!(!looks_like_login_page(single));
}

/// 空桩页 (148 字节形态) 不判登录页。
#[test]
fn empty_stub_is_not_login_page() {
    let stub = "<html><head><title></title></head><body></body></html>";
    assert!(!looks_like_login_page(stub));
    assert!(!looks_like_login_page(""));
}

/// password 控件补分: 单引号/无引号/等号旁空白都算真实控件
/// (JwAutomaticSchemaFrameTest 逐条)。
#[test]
fn password_control_quoting_and_whitespace_variants() {
    for input in [
        "<input type='password'>",
        "<input type = \"password\">",
        "<input type=password>",
    ] {
        let html = format!("<form action='/authserver/login'>{input}</form>");
        assert!(looks_like_login_page(&html), "{input}");
    }
    // 只有 form action 无 password 控件/字面 → 1 分不足。
    assert!(!looks_like_login_page(
        "<form action='/authserver/login'></form>"
    ));
    // "password" 词出现但没有真实 input 控件 → 不补分。
    assert!(!looks_like_login_page(
        "<form action='/authserver/login'><p>password forgotten?</p></form>"
    ));
}

/// login-expired 组夹具: 合并 frameset 登录页 (JwWebViewFrameCaptureTest:173-181)。
#[test]
fn merged_login_frameset_fixture_is_login_page() {
    let html = fixture("fixtures/adversarial/login-expired/zf_expired_merged.html");
    assert!(looks_like_login_page(&html));
}

/// 通用中文指纹对: 会话已超时 + 请重新登录 → 2 分。
#[test]
fn generic_chinese_session_expiry_pair() {
    assert!(looks_like_login_page(
        "<html><body>会话已超时，请重新登录</body></html>"
    ));
    assert!(!looks_like_login_page(
        "<html><body>请重新登录</body></html>"
    ));
}
