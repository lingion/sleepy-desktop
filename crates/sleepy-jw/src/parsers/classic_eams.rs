//! JwClassicEamsParser.kt(299 行) + ClassicEamsWebVpn.kt(21 行)直译。
//! 生成面复用 ecupl::classic(前批直译, 含 newActivity+addActivityByTime →
//! JwEcuplScriptParser 分叉); confidence/matched_features 静态锚单点在
//! ecupl::classic(禁调 generate, unitCount 锚共用 unit_count_from_page)。
//! WebVpn.initialDesktopUa: type==classic_eams 且 enableFetch 且
//! hostOf(url)=="webvpn.nbcc.edu.cn"; hostOf = java.net.URI 子集
//! (scheme http/https 大小写不敏感, host lowercase)。

use crate::catalog::School;
use crate::course::Course;
use crate::ecupl::classic;

/// `JwWebViewLoginScreen.kt:2342-2453` `CLASSIC_EAMS_FETCH_JS`(Kotlin 三引号
/// 原文, 逐字节移植, 夹具锁)。仅 `school.type == classic_eams &&
/// school.enableFetch` 分支 `onCapturePage` 调用
/// `evaluateFetchWithTimeout(wv, CLASSIC_EAMS_FETCH_JS)`;
/// `enable_fetch` 门槛判定在 `jw_capture_router::route` 已落地, 本常量
/// 不重复该判定。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/classic_eams_fetch.js");

pub fn generate(source: &str) -> Vec<Course> {
    classic::generate(source)
}

pub fn confidence(source: &str) -> i32 {
    classic::confidence(source)
}

pub fn matched_features(source: &str) -> Vec<String> {
    classic::matched_features(source)
}

/// java.net.URI(url).host 子集: 与 catalog::School::has_url 同族校验,
/// 返回 lowercase host; URI 语法非法/无 host → None。
fn host_of(url: &str) -> Option<String> {
    if url.chars().any(|c| c.is_whitespace() || (c as u32) < 0x20) {
        return None;
    }
    let (scheme, rest) = url.split_once(':')?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let rest = rest.strip_prefix("//")?;
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    // 递延边缘差异(审查 F5): authority 含 '@'(userinfo)直接 None;
    // 基线 java.net.URI 接受 userinfo 并返回其后的 host。仅影响 nbcc
    // WebVpn host 判定在带 userinfo URL 的病态输入, 实际教务 URL 无此形态;
    // 本轮只记档不改行为。
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let host = if let Some(stripped) = authority.strip_prefix('[') {
        let (host, _) = stripped.split_once(']')?;
        host
    } else {
        match authority.rsplit_once(':') {
            Some((host, port)) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => {
                host
            }
            Some((_, _)) => return None,
            None => authority,
        }
    };
    if host.is_empty() {
        return None;
    }
    Some(host.to_ascii_lowercase())
}

pub fn initial_desktop_ua(school: &School) -> bool {
    school.ty.as_deref() == Some("classic_eams")
        && school.enable_fetch
        && host_of(&school.url).as_deref() == Some("webvpn.nbcc.edu.cn")
}
