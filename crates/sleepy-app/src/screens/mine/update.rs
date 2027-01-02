//! D6 更新红点纯逻辑(修复批 B2 单元 10): 基线 util/VersionUtils.kt、
//! util/UpdateInfo.kt(parseReleaseJson/镜像改写/parseMirrorPage)、
//! util/UpdateNoticeCore.kt 逐字移植, 零 IO。真实外呼与宿主会话态在
//! host/update_notice.rs; 本模块全部可 fixture 单测。

/// 远端 release 信息(UpdateInfo.kt data class, 纯数据)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub changelog: String,
    pub download_url: String,
    pub is_update_available: bool,
}

const FORCE_FLAG: &str = "SLEEPY_FORCE_UPDATE=true";
const MIRROR_HOST: &str = "https://gh.qdp.qzz.io";
const GITHUB_DOWNLOAD_HOST: &str = "https://github.com";

/// VersionUtils.parts: removePrefix("v") 后取全部 \d+ 段, 空表 → [0]。
fn version_parts(version: &str) -> Vec<i64> {
    let v = version.strip_prefix('v').unwrap_or(version);
    let mut parts = Vec::new();
    let mut cur = String::new();
    for ch in v.chars() {
        if ch.is_ascii_digit() {
            cur.push(ch);
        } else if !cur.is_empty() {
            parts.push(cur.parse::<i64>().unwrap_or(i64::MAX));
            cur.clear();
        }
    }
    if !cur.is_empty() {
        parts.push(cur.parse::<i64>().unwrap_or(i64::MAX));
    }
    if parts.is_empty() {
        parts.push(0);
    }
    parts
}

/// VersionUtils.compare: 数字段逐位比较, 缺位补 0。
pub fn compare_versions(left: &str, right: &str) -> i32 {
    let a = version_parts(left);
    let b = version_parts(right);
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return if x > y { 1 } else { -1 };
        }
    }
    0
}

/// UpdateNoticeCore.isVisible: 有更新 && 版本非空白 && 未被同版本 dismiss。
pub fn notice_visible(update: Option<&UpdateInfo>, dismissed_version: &str) -> bool {
    match update {
        Some(u) => {
            u.is_update_available && !u.version.trim().is_empty() && u.version != dismissed_version
        }
        None => false,
    }
}

/// github.com 下载地址 → 镜像(目录 1:1); 非下载路径原样返回。
fn to_mirror_download_url(url: &str) -> String {
    let prefix = format!("{GITHUB_DOWNLOAD_HOST}/lingion/sleepy-desktop/releases/download/");
    if let Some(rest) = url.strip_prefix(&prefix) {
        format!("{MIRROR_HOST}/lingion/sleepy-desktop/releases/download/{rest}")
    } else {
        url.to_string()
    }
}

/// 镜像下载地址 → github 直连(下载失败回退); 其余原样返回。
pub fn to_direct_github_url(url: &str) -> String {
    let prefix = format!("{MIRROR_HOST}/lingion/sleepy-desktop/releases/download/");
    if let Some(rest) = url.strip_prefix(&prefix) {
        format!("{GITHUB_DOWNLOAD_HOST}/lingion/sleepy-desktop/releases/download/{rest}")
    } else {
        url.to_string()
    }
}

/// parseReleaseJson(UpdateInfo.kt:32-51, 纯函数无 IO):
/// tag_name 剥 v; body 原样; asset 候选名三形态按序命中; github 下载地址改写镜像;
/// assets 缺席 → 版本比较分支 + 空 download_url; force flag 压过版本比较。
pub fn parse_release_json(json: &str, current_version: &str, abi: &str) -> UpdateInfo {
    let release: serde_json::Value = serde_json::from_str(json).unwrap_or(serde_json::Value::Null);
    let version = release
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .strip_prefix('v')
        .unwrap_or(
            release
                .get("tag_name")
                .and_then(|v| v.as_str())
                .unwrap_or(""),
        )
        .to_string();
    let body = release
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let Some(assets) = release.get("assets").and_then(|v| v.as_array()) else {
        let is_update_available = compare_versions(
            if version.is_empty() {
                "0"
            } else {
                version.as_str()
            },
            current_version,
        ) > 0;
        return UpdateInfo {
            version,
            changelog: body,
            download_url: String::new(),
            is_update_available,
        };
    };
    let candidates = [
        format!("app-{abi}-release.apk"),
        format!("app-{abi}.apk"),
        format!("Sleepy-v{version}-{abi}.apk"),
    ];
    let download_url = assets
        .iter()
        .filter_map(|a| a.as_object())
        .find(|a| {
            a.get("name")
                .and_then(|v| v.as_str())
                .map(|n| candidates.iter().any(|c| c == n))
                .unwrap_or(false)
        })
        .and_then(|a| a.get("browser_download_url").and_then(|v| v.as_str()))
        .map(to_mirror_download_url)
        .unwrap_or_default();
    let force = body.contains(FORCE_FLAG);
    let is_update_available = force
        || compare_versions(
            if version.is_empty() {
                "0"
            } else {
                version.as_str()
            },
            current_version,
        ) > 0;
    UpdateInfo {
        version,
        changelog: body,
        download_url,
        is_update_available,
    }
}

/// parseMirrorPage(UpdateInfo.kt:81-89): 取第一个 markdown-body div 块,
/// HTML→Markdown 两级转换; 无块/无闭标签 → 空串。
/// 已知局限(基线原样保留): 嵌套 <div>(details)在第一个 </div> 截断。
pub fn parse_mirror_page(page_html: &str, _tag: &str) -> String {
    use fancy_regex::Regex;
    let open = Regex::new(r#"<div\b[^>]*class="[^"]*markdown-body[^"]*"[^>]*>"#).unwrap();
    let Some(m) = open.find(page_html).ok().flatten() else {
        return String::new();
    };
    let rest = &page_html[m.end()..];
    let Some(close) = rest.find("</div>") else {
        return String::new();
    };
    html_to_markdown(&rest[..close]).trim().to_string()
}

/// htmlToMarkdown(UpdateInfo.kt:92-129): 块级+行内两级, 只覆盖 GitHub
/// release notes 用到的标签; 剩余标签剥除保文本; 实体解码; 空行收敛。
fn html_to_markdown(html: &str) -> String {
    use fancy_regex::Regex;
    let mut s = html.to_string();
    let re = |p: &str| Regex::new(p).unwrap();
    s = re(r"(?s)<h([1-6])[^>]*>(.*?)</h\1>")
        .replace_all(&s, |c: &fancy_regex::Captures| {
            let level: usize = c.get(1).unwrap().as_str().parse().unwrap_or(1);
            format!(
                "\n\n{} {}\n\n",
                "#".repeat(level),
                c.get(2).unwrap().as_str().trim()
            )
        })
        .into_owned();
    s = re(r"(?s)<li[^>]*>(.*?)</li>")
        .replace_all(&s, |c: &fancy_regex::Captures| {
            let content = re(r"</?p\b[^>]*>")
                .replace_all(c.get(1).unwrap().as_str(), "")
                .trim()
                .to_string();
            format!("\n- {content}")
        })
        .into_owned();
    s = re(r"</?[uo]l[^>]*>").replace_all(&s, "\n").into_owned();
    s = re(r"(?s)<p[^>]*>(.*?)</p>")
        .replace_all(&s, |c: &fancy_regex::Captures| {
            format!("\n\n{}\n\n", c.get(1).unwrap().as_str().trim())
        })
        .into_owned();
    s = re(r"(?s)<(strong|b)[^>]*>(.*?)</\1>")
        .replace_all(&s, |c: &fancy_regex::Captures| {
            format!("**{}**", c.get(2).unwrap().as_str().trim())
        })
        .into_owned();
    s = re(r"(?s)<(em|i)[^>]*>(.*?)</\1>")
        .replace_all(&s, |c: &fancy_regex::Captures| {
            format!("*{}*", c.get(2).unwrap().as_str().trim())
        })
        .into_owned();
    s = re(r"(?s)<code[^>]*>(.*?)</code>")
        .replace_all(&s, |c: &fancy_regex::Captures| {
            format!("`{}`", c.get(1).unwrap().as_str().trim())
        })
        .into_owned();
    s = re(r#"(?s)<a\b[^>]*href="([^"]*)"[^>]*>(.*?)</a>"#)
        .replace_all(&s, |c: &fancy_regex::Captures| {
            format!(
                "[{}]({})",
                c.get(2).unwrap().as_str().trim(),
                c.get(1).unwrap().as_str()
            )
        })
        .into_owned();
    s = re(r"<[^>]+>").replace_all(&s, "").into_owned();
    s = s
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ");
    re(r"\n{3,}").replace_all(&s, "\n\n").into_owned()
}
