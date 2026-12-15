//! host-runtime 义务 6b: JwParseDiagnostics.classify 宿主移植。
//! 基线 b356e2349 JwParseDiagnostics.kt:83-237:
//! 优先级 SessionExpired(:90-123) > EmptySemester(:126-143, 先于容器缺失)
//! > NoContainer(:146-168) > HeaderNoNode(:171-183, 纯 JSON 协议免检)
//! > ImageOrEmptyCells(:186-196) > WrongProtocol(:200-225) > UnknownEmpty(:228-236)。
//! loginMarkers/emptySemesterMarkers/containerMarkers 正则与顺序逐字;
//! logout-redirect 硬指纹复用 detect::logout_redirect_regex(同基线 LOGOUT_REDIRECT)。
//! 分类枚举消费 sleepy_jw::draft::DiagCategory(jw 批已锁单点, 禁复制)。
//! userMessage 文案逐字; 绝不把学号/姓名/Cookie/token/完整 HTML 写入文案。

use std::sync::OnceLock;

use fancy_regex::Regex;
use scraper::{Html, Selector};
use sleepy_core::format::kotlin_is_blank;
use sleepy_jw::catalog::School;

pub use sleepy_jw::draft::DiagCategory;

/// 单次 parser 尝试快照 (基线 ParserAttempt :40-44)。
#[derive(Debug, Clone)]
pub struct ParserAttempt {
    pub parser_name: String,
    pub course_count: usize,
    pub exception: Option<String>,
}

/// 完整诊断结果 (基线 Result :47-53)。
#[derive(Debug, Clone)]
pub struct ClassifyResult {
    pub category: DiagCategory,
    pub attempts: Vec<ParserAttempt>,
    pub matched_features: Vec<String>,
    pub course_count: usize,
    pub user_message: String,
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap()
}

fn hit(r: &Regex, text: &str) -> bool {
    r.is_match(text).unwrap_or(false)
}

/// 登录页标记表 (:90-98), (特征名, 正则) 顺序逐字; 大小写敏感(基线无 flag)。
fn login_markers() -> &'static [(&'static str, Regex)] {
    static M: OnceLock<Vec<(&'static str, Regex)>> = OnceLock::new();
    M.get_or_init(|| {
        vec![
            ("login_slogin", re(r"login_slogin|csrfToken|csrftoken")),
            (
                "登录",
                re(r"用户登录|请输入密码|请输入账号|登录系统|统一身份认证登录|请重新登录"),
            ),
            (
                "captcha",
                re(r"kaptcha|verifycode|RANDOMCODE|输入验证码|CheckCode"),
            ),
            (
                "logon",
                re(r"Logon\.do\?method=logon|/jsxsd/xk/LoginToXk|Logon\.do"),
            ),
            ("cas", re(r"iaaa\.pku\.edu\.cn|/cas/login|casAuth")),
            ("viewstate", re(r"__VIEWSTATE|ASP\.NET_SessionId")),
        ]
    })
}

/// 容器标记表 (:146-157), 顺序逐字。
fn container_markers() -> &'static [(&'static str, Regex)] {
    static M: OnceLock<Vec<(&'static str, Regex)>> = OnceLock::new();
    M.get_or_init(|| {
        vec![
            ("id=Table1", re(r#"(?i)id\s*=\s*["']Table1["']"#)),
            ("id=kbtable", re(r#"(?i)id\s*=\s*["']kbtable["']"#)),
            ("id=table1", re(r#"(?i)id\s*=\s*["']table1["']"#)),
            ("kbList", re(r#"["']kbList["']"#)),
            ("kbxx", re(r#"var\s+kbxx\s*=|kbxx\s*=\s*\["#)),
            ("kbgrid", re(r"kbgrid_table|kbgrid_view")),
            ("kblist", re(r"kblist_table")),
            ("dateList", re(r#"["']dateList["']"#)),
            (
                "datagrid",
                re(r#"\.datagrid\b|class\s*=\s*["'][^"']*datagrid"#),
            ),
            ("displayTag", re(r#"class\s*=\s*["'][^"']*displayTag"#)),
        ]
    })
}

/// 可信空课表声明 (:127-131), 顺序逐字, firstOrNull 命中即用。
const EMPTY_SEMESTER_MARKERS: [&str; 9] = [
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

/// Jsoup body.text() 对位: 复用 sleepy_jw::html::text 已锁单点
/// (scraper 后代文本节点拼接, jw-1 批已核对该协议族页面等价), 再折叠空白。
fn body_text(doc: &Html) -> String {
    let Ok(sel) = Selector::parse("body") else {
        return String::new();
    };
    let Some(body) = doc.select(&sel).next() else {
        return String::new();
    };
    let raw = sleepy_jw::html::text(body);
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 页面级嗅探 (:83-237)。require(html.isNotBlank) 对位 panic。
pub fn classify(
    html: &str,
    _url: &str,
    school: Option<&School>,
    parsers_attempted: &[ParserAttempt],
) -> ClassifyResult {
    assert!(!kotlin_is_blank(html), "html 不能为空");
    let doc = Html::parse_document(html);
    let body = body_text(&doc);
    let mut matched: Vec<String> = Vec::new();
    let attempts = parsers_attempted.to_vec();
    let result =
        |category: DiagCategory, matched: Vec<String>, user_message: String| ClassifyResult {
            category,
            attempts: attempts.clone(),
            matched_features: matched,
            course_count: 0,
            user_message,
        };

    // 1) 会话过期 / 登录页。logout-redirect 硬指纹列首(基线 loginMarkers 首项)。
    let mut login_hit = false;
    if super::detect::has_logout_redirect(html) {
        matched.push("logout-redirect".to_string());
        login_hit = true;
    }
    for (name, r) in login_markers() {
        if hit(r, html) {
            matched.push(name.to_string());
            login_hit = true;
        }
    }
    let form_action = Selector::parse("form[action]")
        .ok()
        .and_then(|sel| doc.select(&sel).next())
        .and_then(|el| el.value().attr("action").map(str::to_string))
        .unwrap_or_default();
    let fa_lower = form_action.to_lowercase();
    let looks_like_login = login_hit
        || (!kotlin_is_blank(&form_action)
            && (fa_lower.contains("login")
                || fa_lower.contains("logon")
                || fa_lower.contains("slogin"))
            && !fa_lower.contains("xskbcx")
            && !fa_lower.contains("xskb"));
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

    // 1.5) 可信空课表声明 — 先于容器缺失。
    if let Some(empty_hit) = EMPTY_SEMESTER_MARKERS.iter().find(|m| body.contains(*m)) {
        matched.push(empty_hit.to_string());
        return result(
            DiagCategory::EmptySemester,
            matched.clone(),
            format!(
                "页面声明本学期暂无课程：\"{empty_hit}\"。请确认已选对学期，或下学期开学后再导入"
            ),
        );
    }

    // 2) 页面无课表容器。
    let container_hits: Vec<String> = container_markers()
        .iter()
        .filter(|(_, r)| hit(r, html))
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

    // 3) 有容器但组头无逐节行头; 纯 JSON 协议(kbList/dateList/kbxx)免检。
    let has_node_header = hit(&re(r"第\s*[一二三四五六七八九十0-9]+\s*节"), &body);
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

    // 4) 容器在但课程格 <img> — 图片课表。
    let count_sel = |s: &str| -> usize {
        Selector::parse(s)
            .map(|sel| doc.select(&sel).count())
            .unwrap_or(0)
    };
    let img_in_table = count_sel("table img") + count_sel("td img");
    let img_with_long_alt = Selector::parse("img")
        .map(|sel| {
            doc.select(&sel)
                .filter(|el| {
                    el.value()
                        .attr("alt")
                        .map(|a| a.encode_utf16().count() >= 3)
                        .unwrap_or(false)
                })
                .count()
        })
        .unwrap_or(0);
    if img_in_table >= 2 || img_with_long_alt >= 1 {
        let mut m = matched.clone();
        m.push("img_in_table".to_string());
        return result(
            DiagCategory::ImageOrEmptyCells,
            m,
            format!(
                "课表单元格为图片（检测到 {img_in_table} 个 <img>），Sleepy 无法识别。\
                 建议改用 HTML/CSV 文件导入，或手动添加课程"
            ),
        );
    }

    // 6) 抓取协议不匹配。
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
            return result(
                DiagCategory::WrongProtocol,
                matched.clone(),
                format!(
                    "抓取协议与学校配置不一致：学校标注 {}，但页面容器为 {}。\
                     可能原因：①学校已切换教务系统，请反馈开发者更新 schools.json；\
                     ②抓取时机过早；③页面为图片课表",
                    school_type.unwrap_or("null"),
                    container_hits.join("/")
                ),
            );
        }
    }

    // 7) 兜底。
    result(
        DiagCategory::UnknownEmpty,
        matched.clone(),
        format!(
            "解析结果为空，但未找到明确原因。请尝试重新加载页面或反馈开发者。（诊断特征：{}）",
            matched
                .iter()
                .take(5)
                .cloned()
                .collect::<Vec<_>>()
                .join("/")
        ),
    )
}
