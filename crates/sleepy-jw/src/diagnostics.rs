//! JwParseDiagnostics.kt(238 行, b356e2349)直译 — T9 教务直连导入失败诊断。
//! classify 页面级嗅探, 优先级: SessionExpired > EmptySemester > NoContainer >
//! HeaderNoNode > ImageOrEmpty > WrongProtocol > UnknownEmpty。
//! 关键约束: 绝不把学号/姓名/Cookie/token/完整 HTML 写入 user_message,
//! 只输出指纹片段。Category 复用 draft::DiagCategory(DiagMapper 消费面);
//! ParserAttempt 复用 registry::ParserAttempt(基线三字段为其子集)。

use scraper::Html;

use crate::catalog::School;
use crate::draft::DiagCategory;
use crate::parsers::common as c;
use crate::registry::ParserAttempt;

/// JwParseDiagnostics.Result(:47-53)完整诊断结果。
#[derive(Debug, Clone)]
pub struct DiagFullResult {
    pub category: DiagCategory,
    pub attempts: Vec<ParserAttempt>,
    pub matched_features: Vec<String>,
    pub course_count: usize,
    pub user_message: String,
}

/// JwImportActivity.kt:1166-1187 的空课分流, 文案由宿主按界面语言映射。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureParseOutcome {
    ContinueImport,
    ThuUnsupported,
    ClassifiedEmpty,
    EmptySemester,
}

/// 一次抓取解析后的判定数据, 不写入课程、草稿或备份。
#[derive(Debug, Clone)]
pub struct CaptureParseFeedback {
    pub outcome: CaptureParseOutcome,
    /// 非空课程仍携带跳过计数, 供确认页显示非阻断警告。
    pub thu_skipped_count: i32,
    /// 空课时保留原始页面诊断, THU 专用提示优先也不丢弃证据。
    pub diagnostic: Option<DiagFullResult>,
}

/// 对位 Android b356e2349 JwImportActivity.kt:1161-1185。
/// `raw_html` 必须是抓取原文, 与 UCAS 补全或 SHSMU 日期绑定后的解析输入区分。
/// 只读第一个 THU attempt 的第一个跳过计数特征, 不跨失败值回退或累加。
pub fn capture_parse_feedback(
    raw_html: &str,
    url: &str,
    school: Option<&School>,
    effective_type: Option<&str>,
    course_count: usize,
    attempts: &[ParserAttempt],
) -> CaptureParseFeedback {
    let thu_skipped_count = if effective_type == Some("thu") {
        attempts
            .iter()
            .find(|attempt| attempt.ty.as_deref() == Some("thu"))
            .and_then(|attempt| {
                attempt
                    .matched_features
                    .iter()
                    .find(|feature| feature.starts_with("thu:skipped-unsupported="))
            })
            .and_then(|feature| feature.strip_prefix("thu:skipped-unsupported="))
            .and_then(crate::draft::kotlin_to_int_or_null)
            .unwrap_or(0)
    } else {
        0
    };
    if course_count > 0 {
        return CaptureParseFeedback {
            outcome: CaptureParseOutcome::ContinueImport,
            thu_skipped_count,
            diagnostic: None,
        };
    }

    // 安卓 classify 的 require 拒绝空白, 外层 catch 后走普通空学期后备。
    let diagnostic = (!c::is_blank(raw_html)).then(|| classify(raw_html, url, school, attempts));
    let outcome = if thu_skipped_count > 0 {
        CaptureParseOutcome::ThuUnsupported
    } else if diagnostic.is_some() {
        CaptureParseOutcome::ClassifiedEmpty
    } else {
        CaptureParseOutcome::EmptySemester
    };
    CaptureParseFeedback {
        outcome,
        thu_skipped_count,
        diagnostic,
    }
}

/// 老正方通用"登录态失效"硬指纹(:75-77) — 整段 script 只含
/// (window.)(parent|top).location(.href)?='logout.aspx' 一条即判。
pub const LOGOUT_REDIRECT_PATTERN: &str = r#"(?is)<script[^>]*>\s*(?:window\.)?(?:parent|top)\.location(?:\.href)?\s*=\s*['"]logout\.aspx['"]\s*;?\s*</script>"#;

/// JwParseDiagnostics.classify(:83-237)。html 空白对位 require 抛
/// IllegalArgumentException(此处 panic); url 基线签名携带但正文未消费。
pub fn classify(
    html: &str,
    _url: &str,
    school: Option<&School>,
    parsers_attempted: &[ParserAttempt],
) -> DiagFullResult {
    assert!(!c::is_blank(html), "html 不能为空");
    let doc = Html::parse_document(html);
    let body_text = crate::html::select_first(&doc, "body")
        .map(c::text)
        .unwrap_or_default();
    let mut matched: Vec<String> = Vec::new();
    let result =
        |category: DiagCategory, matched: Vec<String>, user_message: String| DiagFullResult {
            category,
            attempts: parsers_attempted.to_vec(),
            matched_features: matched,
            course_count: 0,
            user_message,
        };

    // 1) 会话过期 / 登录页
    let login_markers: &[(&str, &str)] = &[
        ("logout-redirect", LOGOUT_REDIRECT_PATTERN),
        ("login_slogin", r"login_slogin|csrfToken|csrftoken"),
        (
            "登录",
            r"用户登录|请输入密码|请输入账号|登录系统|统一身份认证登录|请重新登录",
        ),
        (
            "captcha",
            r"kaptcha|verifycode|RANDOMCODE|输入验证码|CheckCode",
        ),
        (
            "logon",
            r"Logon\.do\?method=logon|/jsxsd/xk/LoginToXk|Logon\.do",
        ),
        ("cas", r"iaaa\.pku\.edu\.cn|/cas/login|casAuth"),
        ("viewstate", r"__VIEWSTATE|ASP\.NET_SessionId"),
    ];
    let mut login_hit = false;
    for (name, pattern) in login_markers {
        if c::java_regex(pattern).is_match(html).unwrap_or(false) {
            matched.push(name.to_string());
            login_hit = true;
        }
    }
    let form_action = crate::html::select_first(&doc, "form[action]")
        .and_then(|f| f.value().attr("action"))
        .unwrap_or("")
        .to_string();
    let form_lower = form_action.to_lowercase();
    let looks_like_login = login_hit
        || (!c::is_blank(&form_action)
            && (form_lower.contains("login")
                || form_lower.contains("logon")
                || form_lower.contains("slogin"))
            && !form_lower.contains("xskbcx")
            && !form_lower.contains("xskb"));
    if looks_like_login {
        return result(
            DiagCategory::SessionExpired,
            matched.clone(),
            format!(
                "登录页与会话过期：检测到 {}，请确认已完成登录并停留在「个人课表」页（而非登录页或首页）",
                matched.join("/")
            ),
        );
    }

    // 1.5) 可信空课表声明 — 优先于容器缺失判定
    let empty_semester_markers = [
        "暂无课表",
        "暂无课程",
        "本学期暂无",
        "本学期无课",
        "尚未产生课表数据",
        "本学期暂无课表数据",
        "未查询到课表",
        "没有可选的课程",
        "未排课",
    ];
    if let Some(empty_hit) = empty_semester_markers
        .iter()
        .find(|m| body_text.contains(*m))
    {
        matched.push(empty_hit.to_string());
        return result(
            DiagCategory::EmptySemester,
            matched.clone(),
            format!(
                "页面声明本学期暂无课程：\"{empty_hit}\"。请确认已选对学期，或下学期开学后再导入"
            ),
        );
    }

    // 2) 页面无课表容器
    let container_markers: &[(&str, &str)] = &[
        ("id=Table1", r#"(?i)id\s*=\s*["']Table1["']"#),
        ("id=kbtable", r#"(?i)id\s*=\s*["']kbtable["']"#),
        ("id=table1", r#"(?i)id\s*=\s*["']table1["']"#),
        ("kbList", r#"["']kbList["']"#),
        ("kbxx", r"var\s+kbxx\s*=|kbxx\s*=\s*\["),
        ("kbgrid", r"kbgrid_table|kbgrid_view"),
        ("kblist", r"kblist_table"),
        ("dateList", r#"["']dateList["']"#),
        ("datagrid", r#"\.datagrid\b|class\s*=\s*["'][^"']*datagrid"#),
        ("displayTag", r#"class\s*=\s*["'][^"']*displayTag"#),
    ];
    let container_hits: Vec<String> = container_markers
        .iter()
        .filter(|(_, pattern)| c::java_regex(pattern).is_match(html).unwrap_or(false))
        .map(|(name, _)| name.to_string())
        .collect();
    if container_hits.is_empty() {
        matched.push("no_container".to_string());
        return result(
            DiagCategory::NoTableContainer,
            matched.clone(),
            "未找到课表容器（Table1 / kbtable / kbList / dateList 均缺失）。\
             可能原因：①抓取协议与实际教务系统不匹配；②WebView 抓取时机过早，课表尚未加载；\
             ③页面为图片课表或跨域 iframe"
                .to_string(),
        );
    }
    matched.extend(container_hits.iter().cloned());

    // 3) 有容器但组头无逐节行头(纯 JSON 协议 kbList/dateList/kbxx 不做行头检查)
    let has_node_header = c::java_regex(r"第\s*[一二三四五六七八九十0-9]+\s*节")
        .is_match(&body_text)
        .unwrap_or(false);
    if !has_node_header
        && container_hits
            .iter()
            .any(|h| h != "kbList" && h != "dateList" && h != "kbxx")
    {
        return result(
            DiagCategory::HeaderNoNode,
            matched.clone(),
            format!(
                "找到课表容器（{}）但未识别到逐节行头。\
                 可能原因：①该课表为图片截图，请改用 HTML/CSV 文件导入或手动添加；\
                 ②组头被合并（如'第一节-第二节'），请反馈开发者适配",
                container_hits.join("/")
            ),
        );
    }

    // 4) 容器在但课程格 <img> — 图片课表
    let img_in_table =
        crate::html::select(&doc, "table img").len() + crate::html::select(&doc, "td img").len();
    let img_with_long_alt = crate::html::select(&doc, "img")
        .iter()
        .filter(|img| img.value().attr("alt").unwrap_or("").encode_utf16().count() >= 3)
        .count();
    if img_in_table >= 2 || img_with_long_alt >= 1 {
        matched.push("img_in_table".to_string());
        return result(
            DiagCategory::ImageOrEmptyCells,
            matched.clone(),
            format!(
                "课表单元格为图片（检测到 {img_in_table} 个 <img>），Sleepy 无法识别。\
                 建议改用 HTML/CSV 文件导入，或手动添加课程"
            ),
        );
    }

    // 6) 抓取协议不匹配
    let school_type = school.and_then(|s| s.ty.as_deref());
    let expected_family: Option<&[&str]> = match school_type {
        Some("zf") | Some("zf_1") => Some(&["id=Table1"]),
        Some("zf_new") => Some(&["kbList", "kbgrid", "kblist"]),
        Some("qz") | Some("qz_crazy") | Some("qz_br") | Some("qz_with_node") | Some("qz_old") => {
            Some(&["id=kbtable"])
        }
        Some("urp_new") => Some(&["dateList"]),
        Some("urp") => Some(&["displayTag"]),
        Some("cf") => Some(&["kbxx"]),
        Some("pku") => Some(&["datagrid"]),
        Some("bnuz") => Some(&["id=table1", "id=Table1"]),
        _ => None,
    };
    if let Some(family) = expected_family {
        if !container_hits.iter().any(|h| family.contains(&h.as_str())) {
            let ty_label = school_type.unwrap_or("null");
            return result(
                DiagCategory::WrongProtocol,
                matched.clone(),
                format!(
                    "抓取协议与学校配置不一致：学校标注 {ty_label}，但页面容器为 {}。\
                     可能原因：①学校已切换教务系统，请反馈开发者更新 schools.json；\
                     ②抓取时机过早；③页面为图片课表",
                    container_hits.join("/")
                ),
            );
        }
    }

    // 7) 兜底
    let diag_features: String = matched
        .iter()
        .take(5)
        .cloned()
        .collect::<Vec<_>>()
        .join("/");
    result(
        DiagCategory::UnknownEmpty,
        matched.clone(),
        format!("解析结果为空，但未找到明确原因。请尝试重新加载页面或反馈开发者。（诊断特征：{diag_features}）"),
    )
}
