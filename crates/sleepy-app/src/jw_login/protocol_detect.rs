//! host-runtime 义务 6: 协议判型宿主移植 (JwImportViewModel.kt T6)。
//! 基线 b356e2349:
//! - :150-152 detectProtocolFromUrl: isBlank → null, lowercase 后进判型链;
//! - :159 detectProtocolFromHtml; :165-170 detectProtocol 组合(URL 命中直返);
//! - :327-487 detectProtocolFromUrlImpl 有序判型链(CAS 网关守卫 → webvpn
//!   重写子链 → 主链 26 分支, 顺序逐字);
//! - :493-591 detectProtocolFromHtmlImpl(一次性 lowercase + title 原文);
//! - :597-606 extractTitle(indexOf 截窗, 不依赖 Jsoup);
//! - :611-645 detectProtocolHitFeatures(命中特征表, 顺序逐字)。
//!   Kotlin Regex.matches = 整串匹配 → 模式包 ^(?:...)$;
//!   containsMatchIn = 子串搜索 → is_match 原样。

use std::sync::OnceLock;

use fancy_regex::Regex;
use sleepy_core::format::kotlin_is_blank;

fn full_re(pattern: &str) -> Regex {
    Regex::new(&format!("^(?:{pattern})$")).unwrap()
}

fn matches(re: &Regex, text: &str) -> bool {
    re.is_match(text).unwrap_or(false)
}

struct UrlPatterns {
    cas_login: Regex,
    authserver_login: Regex,
    webvpn_hex: Regex,
    xtgl: Regex,
    jxd: Regex,
    ieas: Regex,
    thu_host: Regex,
    cqu_host: Regex,
    yethan_host: Regex,
    xju_post_host: Regex,
    for_std: Regex,
    xsd: Regex,
}

fn url_patterns() -> &'static UrlPatterns {
    static P: OnceLock<UrlPatterns> = OnceLock::new();
    P.get_or_init(|| UrlPatterns {
        cas_login: full_re(r".*/cas/login.*"),
        authserver_login: full_re(r".*/authserver/login.*"),
        webvpn_hex: Regex::new(r"/http/[0-9a-f]+/").unwrap(),
        xtgl: full_re(r".*/xtgl(/|$).*"),
        jxd: full_re(r".*/jxd(/|$).*"),
        ieas: full_re(r".*/ieas2\.1(/|$).*"),
        thu_host: full_re(r"https?://zhjwxk\.cic\.tsinghua\.edu\.cn(/.*)?"),
        cqu_host: full_re(r"https?://my\.cqu\.edu\.cn(/.*)?"),
        yethan_host: full_re(r"https?://yhxt\.swjtu\.edu\.cn(/.*)?"),
        xju_post_host: full_re(r"https?://yjspy\.xju\.edu\.cn(/.*)?"),
        for_std: full_re(r".*/for-std(/|$).*"),
        xsd: full_re(r".*/xsd(/|$).*"),
    })
}

/// URL 入口 (:150-152)。isBlank 保护 + lowercase 归一。
pub fn detect_protocol_from_url(url: &str) -> Option<String> {
    if kotlin_is_blank(url) {
        return None;
    }
    detect_protocol_from_url_impl(&url.to_lowercase()).map(str::to_string)
}

/// webvpn 重写子链 (:337-364)。host 段不可见 → 跳过主链 ⑦-⑩。
fn webvpn_subchain(u: &str, p: &UrlPatterns) -> Option<&'static str> {
    if u.contains("coursetableforstd") {
        return Some("classic_eams");
    }
    if u.contains("jw.nuit.edu.cn") {
        return Some("nuit");
    }
    if u.contains("i.kust.edu.cn") || u.contains("kust.edu.cn") || u.contains("kmust.edu.cn") {
        return Some("kust");
    }
    if u.contains("/jwapp/") {
        return Some("wisedu");
    }
    if u.contains("jwglxt")
        || matches(&p.xtgl, u)
        || u.contains("/kbcx/")
        || u.contains("xskbcx_cx")
        || u.contains("/jwtottxuxsysb/")
    {
        return Some("zf_new");
    }
    if u.contains("default2.aspx") || u.contains("xskbcx.aspx") {
        return Some("zf");
    }
    if u.contains("/jsxsd/")
        || matches(&p.jxd, u)
        || u.contains("logon.do")
        || u.contains("verifycode.servlet")
    {
        return Some("qz");
    }
    if u.contains(".jw.chaoxing.com") || u.contains(".fanya.chaoxing.com") {
        return Some("chaoxing");
    }
    if u.contains("xkaction.do") || u.contains("actiontype=6") {
        return Some("urp");
    }
    if u.contains("thissemestercurriculum")
        || u.contains("courseselect")
        || u.contains("ajaxstudentschedule")
    {
        return Some("urp_new");
    }
    None
}

/// URL 有序判型链 (:327-487), 输入已 lowercase。顺序逐字, 禁重排。
fn detect_protocol_from_url_impl(u: &str) -> Option<&'static str> {
    let p = url_patterns();
    if sleepy_jw::parsers::chaoxing_share::is_share_url(u) {
        return Some("chaoxing_share");
    }
    // ⓪ CAS / authserver 网关页: 一跳中转, 不当任何协议指纹。
    if matches(&p.cas_login, u)
        || matches(&p.authserver_login, u)
        || u.contains("/cas/login")
        || u.contains("/authserver/login")
    {
        return None;
    }
    if u.contains("/webvpn/") || matches(&p.webvpn_hex, u) || u.contains(".webvpn.") {
        return webvpn_subchain(u, p);
    }
    // ① NUIT / KUST host 锚。
    if u.contains("jw.nuit.edu.cn") {
        return Some("nuit");
    }
    if u.contains("i.kust.edu.cn") || u.contains("kust.edu.cn") || u.contains("kmust.edu.cn") {
        return Some("kust");
    }
    // ①a2 BUAA byxt 金智 homeapp → NEU 族, 先于通用 /jwapp/。
    if u.contains("byxt.buaa.edu.cn") {
        return Some("neu");
    }
    if matches(&p.thu_host, u) {
        return Some("thu");
    }
    if u.contains("/jwapp/") {
        return Some("wisedu");
    }
    // ①a classic EAMS。
    if u.contains("coursetableforstd") || u.contains("/edu/lesson/std/timetable") {
        return Some("classic_eams");
    }
    // ①b EAMS5 supwisdom 三件套。
    if u.contains("jxglstu")
        || u.contains("/eams5-student")
        || u.contains("/for-std/")
        || matches(&p.for_std, u)
        || u.contains("jw.ahu.edu.cn")
        || u.contains("jwxt.cumtb.edu.cn")
    {
        return Some("eams5");
    }
    if matches(&p.cqu_host, u) {
        return Some("cqu");
    }
    if matches(&p.yethan_host, u) {
        return Some("yethan");
    }
    if matches(&p.xju_post_host, u) {
        return Some("xju_post");
    }
    if u.contains("xkgo.ucas.ac.cn") && u.contains("/course/personschedule") {
        return Some("ucas");
    }
    // ②b QZ_IEAS 先于通用 /kbcx/。
    if u.contains("/ieas2.1")
        || matches(&p.ieas, u)
        || u.contains("jwxt.buaa.edu.cn")
        || u.contains("jwxt-7001.e2.buaa.edu.cn")
    {
        return Some("qz_ieas");
    }
    // ② ZF_NEW。
    if u.contains("jwglxt")
        || matches(&p.xtgl, u)
        || u.contains("/kbcx/")
        || u.contains("xskbcx_cx")
        || u.contains("/jwtottxuxsysb/")
    {
        return Some("zf_new");
    }
    // ③ ZF 老正方。
    if u.contains("default2.aspx") || u.contains("xskbcx.aspx") {
        return Some("zf");
    }
    // ④ QZ 四件套。
    if u.contains("/jsxsd/")
        || matches(&p.jxd, u)
        || u.contains("logon.do")
        || u.contains("verifycode.servlet")
    {
        return Some("qz");
    }
    // ⑤ URP 老。
    if u.contains("xkaction.do") || u.contains("actiontype=6") {
        return Some("urp");
    }
    // ⑥ URP_NEW。
    if u.contains("thissemestercurriculum")
        || u.contains("courseselect")
        || u.contains("ajaxstudentschedule")
    {
        return Some("urp_new");
    }
    // ⑦ CF。
    if u.contains("/xsgrkbcx")
        || u.contains("/new/xskb")
        || u.contains("jxfw.gdut")
        || u.contains("zhjw.smu")
        || u.contains("jxgl.wyu")
        || u.contains("jw.hbmu")
    {
        return Some("cf");
    }
    // ⑦a CF_NEW。
    if u.contains("/new/student/xsgrkb") {
        return Some("cf_new");
    }
    // ⑦b CHAOXING(前导点防裸域与反向拼接)。
    if matches(&p.xsd, u)
        || u.contains("/xsd/pkgl/")
        || u.contains("querykbforgrdb")
        || u.contains("sdpkkblist")
        || u.contains(".jw.chaoxing.com")
        || u.contains(".fanya.chaoxing.com")
    {
        return Some("chaoxing");
    }
    // ⑧ PKU。
    if u.contains("elective.pku") || u.contains("iaaa.pku") {
        return Some("pku");
    }
    // ⑨ BNUZ。
    if u.contains("es.bnuz") {
        return Some("bnuz");
    }
    // ⑩ HNUST。
    if u.contains("kdjw.hnust") || u.contains("xxjw.hnust") || u.contains("jwgl.nepu") {
        return Some("hnust");
    }
    None
}

/// 抽 <title> (:597-606): indexOf 截窗, ASCII 忽略大小写, trim; 缺失回 ""。
pub fn extract_title(html: &str) -> String {
    fn index_of_ic(hay: &str, needle: &str, from: usize) -> Option<usize> {
        let bytes = hay.as_bytes();
        let n = needle.as_bytes();
        if from > bytes.len() || n.len() > bytes.len() {
            return None;
        }
        (from..=bytes.len() - n.len()).find(|&i| bytes[i..i + n.len()].eq_ignore_ascii_case(n))
    }
    let Some(start) = index_of_ic(html, "<title", 0) else {
        return String::new();
    };
    let Some(open_end) = html[start..].find('>').map(|i| start + i) else {
        return String::new();
    };
    let Some(close_start) = index_of_ic(html, "</title>", open_end + 1) else {
        return String::new();
    };
    html[open_end + 1..close_start].trim().to_string()
}

/// HTML 判型链 (:493-591)。大写原文进来, 一次性 lowercase; title 取原文。
pub fn detect_protocol_from_html(html: &str) -> Option<String> {
    if kotlin_is_blank(html) {
        return None;
    }
    let lower = html.to_lowercase();
    let title = extract_title(html);
    let ty = if ((lower.contains("es.bnuz") || lower.contains("action=\"default.aspx\""))
        && !lower.contains("default2.aspx"))
        || title.contains("北师大珠海")
        || title.contains("珠海分校")
    {
        "bnuz"
    } else if lower.contains("zftal-ui-")
        || title.contains("教学管理信息服务平台")
        || lower.contains("login_slogin.html")
        || (title.contains("统一身份认证") && lower.contains("csrftoken"))
    {
        "zf_new"
    } else if lower.contains("__viewstate")
        || lower.contains("asp.net_sessionid")
        || title.contains("欢迎使用正方教务管理系统")
        || title.contains("正方教务管理系统")
        || lower.contains("checkcode.aspx")
    {
        "zf"
    } else if lower.contains("/framework/")
        || lower.contains("verifycode.servlet")
        || lower.contains("qzdatasoft.com")
        || title.contains("强智")
        || title.contains("教学一体化服务平台")
        || lower.contains("logon.do")
        || lower.contains("randomcode")
    {
        "qz"
    } else if lower.contains("classdateandplace") {
        "nuit"
    } else if lower.contains("queryaweekschedule") || lower.contains("resultsjsonarr") {
        "kust"
    } else if lower.contains("/jwapp/sys/")
        || (lower.contains("authserver/login") && lower.contains("execution="))
    {
        "wisedu"
    } else if lower.contains("\"skzc\"")
        && lower.contains("\"kcm\"")
        && sleepy_jw::parsers::new_urp::has_flat_array_schema(html)
    {
        "new_urp_super"
    } else if lower.contains("/js/sm3/")
        || lower.contains("sm3web.js")
        || lower.contains("urpnova")
        || lower.contains("/js/login/login.js")
    {
        "urp_new"
    } else if lower.contains("/new/student/xsgrkb")
        || lower.contains("getcalendarweekdatas")
        || lower.contains("ntsscalendar")
    {
        "cf_new"
    } else if lower.contains("displaytag")
        || lower.contains("/checkcode")
        || lower.contains("/js/xkaction.js")
    {
        "urp"
    } else if lower.contains("乘方教务")
        || lower.contains("乘方科技")
        || lower.contains("/new/validatecode")
    {
        "cf"
    } else if lower.contains("powered by chaoxing") || lower.contains("超星综合教务") {
        "chaoxing"
    } else if lower.contains("iaaa.pku.edu.cn")
        || lower.contains("pku.edu.cn")
        || lower.contains("北京大学选课系统")
        || (lower.contains("oauth.jsp") && lower.contains("appid"))
        || (lower.contains("syllabus") && lower.contains("elective"))
    {
        "pku"
    } else if lower.contains("es.bnuz") {
        "bnuz"
    } else if lower.contains("hnust.cn")
        || lower.contains("hnust.edu.cn")
        || lower.contains("form-new-hnkjdx")
    {
        "hnust"
    } else {
        return None;
    };
    Some(ty.to_string())
}

/// 组合判型 (:165-170): URL 层命中(任何置信度)直返; 否则 HTML 层。
pub fn detect_protocol(html: &str, url: Option<&str>) -> Option<String> {
    if let Some(u) = url {
        if !kotlin_is_blank(u) {
            if let Some(ty) = detect_protocol_from_url_impl(&u.to_lowercase()) {
                return Some(ty.to_string());
            }
        }
    }
    detect_protocol_from_html(html)
}

/// 诊断特征表 (:611-645), 命中顺序逐字。空白 HTML → 空表。
pub fn detect_protocol_hit_features(html: &str) -> Vec<String> {
    if kotlin_is_blank(html) {
        return Vec::new();
    }
    let lower = html.to_lowercase();
    let title = extract_title(html);
    let mut hits: Vec<String> = Vec::new();
    let mut push = |cond: bool, name: &str| {
        if cond {
            hits.push(name.to_string());
        }
    };
    push(lower.contains("zftal-ui-"), "zftal-ui-");
    push(
        title.contains("教学管理信息服务平台"),
        "title:教学管理信息服务平台",
    );
    push(lower.contains("__viewstate"), "__VIEWSTATE");
    push(lower.contains("asp.net_sessionid"), "ASP.NET_SessionId");
    push(lower.contains("verifycode.servlet"), "verifycode.servlet");
    push(lower.contains("/framework/"), "/framework/");
    push(lower.contains("qzdatasoft.com"), "qzdatasoft.com");
    push(lower.contains("/jwapp/sys/"), "/jwapp/sys/");
    push(lower.contains("/js/sm3/"), "/js/sm3/");
    push(lower.contains("urpnova"), "URPNova");
    push(lower.contains("displaytag"), "displaytag");
    push(lower.contains("/js/xkaction.js"), "/js/xkAction.js");
    push(lower.contains("/checkcode"), "/checkCode");
    push(lower.contains("乘方教务"), "乘方教务");
    push(lower.contains("乘方科技"), "乘方科技");
    push(lower.contains("/new/student/xsgrkb"), "/new/student/xsgrkb");
    push(
        lower.contains("getcalendarweekdatas"),
        "getCalendarWeekDatas",
    );
    push(lower.contains("ntsscalendar"), "ntsscalendar");
    push(lower.contains("iaaa.pku.edu.cn"), "iaaa.pku.edu.cn");
    push(lower.contains("pku.edu.cn"), "pku.edu.cn");
    push(lower.contains("北京大学选课系统"), "北京大学选课系统");
    push(lower.contains("es.bnuz"), "es.bnuz");
    push(
        title.contains("北师大珠海") || title.contains("珠海分校"),
        "title:北师大珠海",
    );
    push(
        lower.contains("action=\"default.aspx\""),
        "form action=default.aspx",
    );
    push(lower.contains("hnust.cn"), "hnust.cn");
    push(lower.contains("hnust.edu.cn"), "hnust.edu.cn");
    push(lower.contains("form-new-hnkjdx"), "form-new-hnkjdx");
    hits
}
