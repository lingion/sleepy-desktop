//! issue #25 host-runtime 义务: typed URL 回映射学校目录条目
//! (SchoolDomainMatch.kt 直译)。
//!
//! 失败链回顾: 用户输入统一信息门户 URL (而非教务系统 URL), 若直接当成
//! 自定义条目 (type=null) 打开, 通用抓取拿不到课表。本模块在用户输入的
//! URL 与目录条目同域时, 优先把它映射回目录里拥有权威教务 URL 与协议
//! type 的条目。
//!
//! 命名与分层与安卓一致: 复用 `jw_login::config::registrable_domain`
//! (与 WebView SSL 豁免同一实现), 不另写一份域名启发式。

use sleepy_jw::catalog::{School, STATUS_SUPPORTED};
use sleepy_jw::script::grammar::kotlin_trim;

use crate::jw_login::config::registrable_domain;

/// `looksLikeUrl`(SchoolSelectScreen.kt:130-134) 的正则包装: 用
/// `protocol_detect.rs` 同款 `full_re` 手法把模式锚定成整串匹配。
fn full_re(pattern: &str) -> fancy_regex::Regex {
    fancy_regex::Regex::new(&format!("^(?:{pattern})$")).unwrap()
}

fn host_dot_pattern() -> &'static fancy_regex::Regex {
    use std::sync::OnceLock;
    static RE: OnceLock<fancy_regex::Regex> = OnceLock::new();
    RE.get_or_init(|| full_re(r"[a-zA-Z0-9][-a-zA-Z0-9]{0,62}\.[a-zA-Z]{2,}([/:].*)?"))
}

fn ip_pattern() -> &'static fancy_regex::Regex {
    use std::sync::OnceLock;
    static RE: OnceLock<fancy_regex::Regex> = OnceLock::new();
    RE.get_or_init(|| full_re(r"[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3}(:[0-9]+)?(/.*)?"))
}

/// `looksLikeUrl`(:130-134) 直译: trim 后先看 http/https 前缀(区分大小写),
/// 再按两条整串正则判型。只认一级点号的裸域名(`example.com`), 不带协议的
/// 多级子域(`jw.example.edu.cn`)不算网址——这是安卓现状, 照搬不放宽。
pub fn looks_like_url(s: &str) -> bool {
    let t = kotlin_trim(s);
    if t.starts_with("http://") || t.starts_with("https://") {
        return true;
    }
    if host_dot_pattern().is_match(t).unwrap_or(false) {
        return true;
    }
    if ip_pattern().is_match(t).unwrap_or(false) {
        return true;
    }
    false
}

/// `normalizeUrl`(:136-139) 直译: trim 后已带协议前缀原样返回, 否则补
/// `https://`。
pub fn normalize_url(s: &str) -> String {
    let t = kotlin_trim(s);
    if t.starts_with("http://") || t.starts_with("https://") {
        t.to_string()
    } else {
        format!("https://{t}")
    }
}

/// `java.net.URI` 子集的手动拆分结果, 字段都保留原始写法(未归一化
/// 大小写), 供 `same_entry`/`match_school` 按各自需要再处理。
#[derive(Clone, Debug, PartialEq, Eq)]
struct ParsedUrl {
    scheme: String,
    host: String,
    port: Option<u32>,
    path: String,
    query: Option<String>,
    fragment: Option<String>,
}

/// `java.net.URI` 对端口写法的判定: 冒号后为空合法(等于没写端口);
/// 全是 ASCII 数字且数值不超过 `i32::MAX` 合法, 数值原样保留(可能超过
/// 65535); 含任何非数字字符或数值超出范围一律非法。返回
/// `Some(None)` 表示合法且未写端口(用默认端口), `Some(Some(n))` 表示
/// 合法且写了端口, `None` 表示整个写法非法(调用方应让 `parsed` 整体
/// 返回 `None`)。注意 Rust 的 `str::parse` 会接受开头的 `+`, 必须先
/// 检查全是数字, 不能只看 parse 是否成功。
fn parse_port_suffix(s: &str) -> Option<Option<u32>> {
    if s.is_empty() {
        return Some(None);
    }
    if !s.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    match s.parse::<i64>() {
        Ok(n) if n <= i32::MAX as i64 => Some(Some(n as u32)),
        _ => None,
    }
}

/// `SchoolDomainMatch.parsed`(:19-24) 直译: 先用 `School::has_url` 判定
/// 合法性(它已排除非 http/https、空主机、带用户信息的写法), 合法后再
/// 自行拆分 scheme/host/port/path/query/fragment。IPv6 方括号主机保留
/// 方括号(`has_url` 同款拆法)。端口写法非法(含非数字字符或数值超过
/// `i32::MAX`)时整体返回 `None`, 不是丢掉端口继续匹配。
fn parsed(value: &str) -> Option<ParsedUrl> {
    let trimmed = kotlin_trim(value);
    let probe = School {
        url: trimmed.to_string(),
        ..School::default()
    };
    if !probe.has_url() {
        return None;
    }
    let (scheme, rest) = trimmed.split_once(':')?;
    let rest = rest.strip_prefix("//")?;
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let after_authority = &rest[authority_end..];

    let (host, port) = if let Some(stripped) = authority.strip_prefix('[') {
        let (addr, tail) = stripped.split_once(']')?;
        let host = format!("[{addr}]");
        // 右方括号之后只能是空(无端口), 或者冒号加合法端口写法;
        // 其他尾随内容(包括冒号之外的字符)整体非法。
        let port = match tail.strip_prefix(':') {
            Some(rest) => parse_port_suffix(rest)?,
            None if tail.is_empty() => None,
            None => return None,
        };
        (host, port)
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), parse_port_suffix(p)?),
            None => (authority.to_string(), None),
        }
    };

    let (path_and_query, fragment) = match after_authority.split_once('#') {
        Some((pq, f)) => (pq, Some(f.to_string())),
        None => (after_authority, None),
    };
    let (path, query) = match path_and_query.split_once('?') {
        Some((p, q)) => (p, Some(q.to_string())),
        None => (path_and_query, None),
    };

    Some(ParsedUrl {
        scheme: scheme.to_string(),
        host,
        port,
        path: path.to_string(),
        query,
        fragment,
    })
}

fn default_port_for_scheme(scheme: &str) -> u32 {
    if scheme.eq_ignore_ascii_case("https") {
        443
    } else {
        80
    }
}

/// `sameEntry`(:26-32) 直译: scheme/host 忽略大小写; 端口缺省按协议补
/// 默认端口后比较; 空路径当作 `/`; query/fragment 按原样 `Option`
/// 比较(不补默认值)。
fn same_entry(a: &ParsedUrl, b: &ParsedUrl) -> bool {
    if !a.scheme.eq_ignore_ascii_case(&b.scheme) {
        return false;
    }
    if !a.host.eq_ignore_ascii_case(&b.host) {
        return false;
    }
    let port_a = a.port.unwrap_or_else(|| default_port_for_scheme(&a.scheme));
    let port_b = b.port.unwrap_or_else(|| default_port_for_scheme(&b.scheme));
    if port_a != port_b {
        return false;
    }
    let path_a = if a.path.is_empty() {
        "/"
    } else {
        a.path.as_str()
    };
    let path_b = if b.path.is_empty() {
        "/"
    } else {
        b.path.as_str()
    };
    if path_a != path_b {
        return false;
    }
    a.query == b.query && a.fragment == b.fragment
}

/// `isVpnRewrite`(:78-82) 直译: 空白 host 不算改写(调用方才有真实 host
/// 可判); 含 `/webvpn/`、含 `.webvpn.` 或以 `webvpn.` 开头都算改写。
pub fn is_vpn_rewrite(host: &str) -> bool {
    if kotlin_trim(host).is_empty() {
        return false;
    }
    host.contains("/webvpn/") || host.contains(".webvpn.") || host.starts_with("webvpn.")
}

fn supported_single(matches: &[&School]) -> Option<School> {
    if matches.len() != 1 {
        return None;
    }
    let school = matches[0];
    if school.is_supported() && school.can_import() {
        Some(school.clone())
    } else {
        None
    }
}

/// `matchSchool`(:84-104) 直译: 解析失败或 WebVPN 改写直接返回
/// `None`; 依次按完全相同入口、同主机同端口原值、同注册域三层收窄,
/// 每层只在恰好一个候选且 `is_supported() && can_import()` 时返回,
/// 多个候选时不猜, 直接进入下一层或最终返回 `None`。
pub fn match_school(url: &str, catalog: &[School]) -> Option<School> {
    let target = parsed(url)?;
    let host_lower = target.host.to_lowercase();
    let host = host_lower.trim_end_matches('.');
    if is_vpn_rewrite(host) {
        return None;
    }

    let candidates: Vec<(&School, ParsedUrl)> = catalog
        .iter()
        .filter_map(|school| parsed(&school.url).map(|p| (school, p)))
        .collect();

    let exact: Vec<&School> = candidates
        .iter()
        .filter(|(_, entry)| same_entry(entry, &target))
        .map(|(school, _)| *school)
        .collect();
    if !exact.is_empty() {
        return supported_single(&exact);
    }

    let same_host: Vec<&School> = candidates
        .iter()
        .filter(|(_, entry)| entry.host.eq_ignore_ascii_case(host) && entry.port == target.port)
        .map(|(school, _)| *school)
        .collect();
    if !same_host.is_empty() {
        return supported_single(&same_host);
    }

    let domain = registrable_domain(host);
    let same_domain: Vec<&School> = candidates
        .iter()
        .filter(|(_, entry)| registrable_domain(&entry.host) == domain)
        .map(|(school, _)| *school)
        .collect();
    supported_single(&same_domain)
}

/// `selectionsForUrl`(:38-50) 直译: 先收集与输入 URL 完全相同入口的全部
/// 目录条目(保持目录顺序, 不看状态, UI 层职责是把这些选项原样交给用户
/// 挑, 不替用户猜); 非空就直接返回这些条目。否则退回 `match_school`
/// 的单一候选, 没有命中则造一个 `custom_name` 自定义条目, 状态固定
/// `STATUS_SUPPORTED`, 其余字段用默认值(与 `JwSchoolInfo` 的最小构造
/// 对齐)。
pub fn selections_for_url(
    url: &str,
    catalog: &[School],
    protocol_type: Option<&str>,
    custom_name: &str,
) -> Vec<School> {
    if let Some(target) = parsed(url) {
        let exact: Vec<School> = catalog
            .iter()
            .filter(|school| {
                parsed(&school.url)
                    .map(|entry| same_entry(&entry, &target))
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        if !exact.is_empty() {
            return exact;
        }
    }
    let fallback = match_school(url, catalog).unwrap_or_else(|| School {
        name: custom_name.to_string(),
        url: url.to_string(),
        ty: protocol_type.map(str::to_string),
        status: STATUS_SUPPORTED.to_string(),
        ..School::default()
    });
    vec![fallback]
}
