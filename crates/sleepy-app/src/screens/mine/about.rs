//! 关于页纯逻辑: 卡序/外链/版本比较/release 解析/镜像改写与回退/镜像页提取/
//! Markdown 块与行内解析/更新状态机/七次连点/反馈 URL/QQ 加群链路/资产实物消费。
//! 基线证据 (冻结 b356e2349):
//! - AboutScreen.kt:318-608 卡序 (版本信息→获取更新→自动检查→反馈→QQ→作者→外链),
//!   :657-659 三外链常量; :670-712 AboutExternalLinks source→privacy→license
//!   (glass/else 两分支同序, WidgetMiscOrganizationContractTest 锁);
//!   :129-137/:343 两处版本入口共享 UnlockTapCounter; :207-258 更新状态机;
//!   :429-435 自动检查开关关闭时清缓存。
//! - UpdateChangelogDialog.kt:36-44 状态定义; :56-83 四态弹窗 + Downloading 吞 dismiss;
//!   :132-216 按钮布局 (经典 取消→下载/重试, Downloading 仅取消下载, Installing 无按钮);
//!   :619-623 (AboutScreen) Failed.isCheckFailure → 重查否则重下载。
//! - UpdateInfo.kt:32-52 parseReleaseJson: assets 数组序取第一个命中候选名
//!   (缺陷保留: 新命名在前时优先于 legacy), github 下载地址改写镜像;
//!   :61-65 toDirectGithubUrl 幂等回退; :80-139 parseMirrorPage 第一个
//!   markdown-body div 到第一个 </div>, 块级+行内 HTML→Markdown, 实体解码, 空行收敛。
//! - MarkdownBlocks.kt 全文: 块级 ATX 标题/列表拍平/段落合并; 行内四模式取最早,
//!   raw HTML 标签丢弃; Kotlin trim/isBlank 走 core 单点。
//! - UnlockTapCounter.kt:14-41: 7 次 / 60000ms, now-first > 窗才重置 (恰等不重置)。
//! - VersionUtils.kt: removePrefix("v") 后 \d+ 全取, 空则 [0], 缺段补 0。
//! - FeedbackComposer.kt / QqJoin.kt 全文 (URLEncoder UTF-8 空格→+, 保留 .-*_;
//!   QqJoin.urlEncode 保留集 Android Uri.encode)。
//! - UpdateManager.kt:107/:119 进度 total.coerceAtLeast(1) + coerceIn(0,100);
//!   下载失败镜像→直连回退一次 (传输层归 shell 批, 本层只留纯决策)。
//!   资产实物: assets/ 下 ATTRIBUTIONS.json(193 条)/PARSERS_NOTICE.json(1 条)/
//!   notices 6 份/release-notes-v1.1.0.md, 从参照树逐字节复制, sha256 已核验一致;
//!   禁编造清单 — 条目数/分组/首条 notice 由契约测试锁。

use fancy_regex::Regex;
use sleepy_core::format::{kotlin_is_blank, kotlin_trim};

// ── 卡序与外链 ─────────────────────────────────────────────────────────

pub const ABOUT_SOURCE_URL: &str = "https://github.com/lingion/sleepy-desktop";
pub const ABOUT_PRIVACY_URL: &str = "https://sleepy.qdp.qzz.io/privacy";
pub const ABOUT_LICENSE_URL: &str = "https://sleepy.is-my.app/licenses/";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AboutCard {
    pub key: &'static str,
}

pub fn about_page_cards() -> Vec<AboutCard> {
    [
        "about_version_detail",
        "about_update",
        "about_update_check",
        "about_feedback",
        "about_qq_title",
        "about_author",
        "about_external_links",
    ]
    .into_iter()
    .map(|key| AboutCard { key })
    .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AboutExternalLink {
    pub key: &'static str,
    pub destination: &'static str,
}

/// glass 与经典两分支同序 (基线 :680-711 只是卡片皮肤不同)。
pub fn about_external_links(_glass: bool) -> Vec<AboutExternalLink> {
    vec![
        AboutExternalLink {
            key: "about_source",
            destination: ABOUT_SOURCE_URL,
        },
        AboutExternalLink {
            key: "about_privacy",
            destination: ABOUT_PRIVACY_URL,
        },
        AboutExternalLink {
            key: "about_license_title",
            destination: ABOUT_LICENSE_URL,
        },
    ]
}

// ── 版本 ───────────────────────────────────────────────────────────────

/// 版本名取工程版本 (CARGO_PKG_VERSION, 即工作区 Cargo.toml 的 version);
/// 版本码沿用同一派生规则: 主版本×10000 + 次版本×100 + 修订号。
pub const VERSION_NAME: &str = env!("CARGO_PKG_VERSION");
pub const VERSION_CODE: i32 = 100;

/// 页顶应用名下的版本号文本 (AboutScreen.kt:330-339 "v${VERSION_NAME}"), 与
/// about_version_detail 卡片内完整版本串共享同一真源常量 (G10-001)。
pub fn about_top_version_label() -> String {
    format!("v{VERSION_NAME}")
}

/// 获取更新按钮文案键: Checking 态显示 about_update_checking, 否则 about_update
/// (AboutScreen.kt:402-406 Text(if (uiState is Checking) about_update_checking
/// else about_update))。G10-004。
pub fn about_update_button_text_key(checking: bool) -> &'static str {
    if checking {
        "about_update_checking"
    } else {
        "about_update"
    }
}

/// 作者卡外链目标: 作者 GitHub 个人主页, 与仓库地址 ABOUT_SOURCE_URL 不同
/// (AboutScreen.kt:589 "https://github.com/lingion" 固定字面量)。G10-007。
pub const ABOUT_AUTHOR_GITHUB_URL: &str = "https://github.com/lingion";

/// versionCode = major*10000 + minor*100 + patch。
pub fn version_code_of(version: &str) -> i32 {
    let parts = version_parts(version);
    let get = |i: usize| parts.get(i).copied().unwrap_or(0);
    get(0) * 10000 + get(1) * 100 + get(2)
}

/// VersionUtils.parts: removePrefix("v") 后取全部 \d+ 段, 空则 [0]。
fn version_parts(version: &str) -> Vec<i32> {
    let stripped = version.strip_prefix('v').unwrap_or(version);
    let re = Regex::new(r"\d+").unwrap();
    let mut parts = Vec::new();
    let mut pos = 0;
    while let Ok(Some(m)) = re.find_from_pos(stripped, pos) {
        // 基线 it.value.toInt(): 超 Int 范围抛 NumberFormatException, 崩溃语义
        // 照 core-2 cast_or_panic 先例 panic 传播 (message 含类型与输入)。
        let token = m.as_str();
        parts.push(
            match sleepy_core::wakeup::compat::grammar::java_parse_int(token) {
                Some(v) => v,
                None => panic!("NumberFormatException: For input string: {token:?}"),
            },
        );
        pos = m.end();
        if m.end() == m.start() {
            pos += 1;
        }
    }
    if parts.is_empty() {
        parts.push(0);
    }
    parts
}

/// VersionUtils.compare: 逐段比较, 缺段补 0。
pub fn compare_versions(left: &str, right: &str) -> i32 {
    let a = version_parts(left);
    let b = version_parts(right);
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return if x < y { -1 } else { 1 };
        }
    }
    0
}

// ── parseReleaseJson (UpdateInfo.kt) ───────────────────────────────────

const FORCE_FLAG: &str = "SLEEPY_FORCE_UPDATE=true";
const MIRROR_HOST: &str = "https://gh.qdp.qzz.io";
const GITHUB_DOWNLOAD_HOST: &str = "https://github.com";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub changelog: String,
    pub download_url: String,
    pub is_update_available: bool,
}

/// org.json optString 语义 (UpdateInfo.kt:34-35) 安卓 API35 生产面:
/// 缺失 → ""; 显式 JSON null → "null"(JVM 测试面才回 "");
/// 字符串原样, 数字 Double.toString, 嵌套对象/数组返回插入序紧凑 JSON 文本
/// (vts-fold: 原 serde 序列化面字母序/numberToString 偏差收口)。
/// 值级单点(资产 JSON 等无 sidecar 面)。
fn opt_string(value: Option<&serde_json::Value>) -> String {
    match value {
        None => String::new(),
        Some(v) => sleepy_core::wakeup::compat::orgjson::value_to_string(v),
    }
}

/// 保序键级 optString(发布 JSON 消费点, UpdateInfo.kt:34-35)。
fn opt_string_ordered(
    map: &serde_json::Map<String, serde_json::Value>,
    order: &sleepy_core::wakeup::compat::orgjson::KeyOrder,
    key: &str,
) -> String {
    sleepy_core::wakeup::compat::orgjson::opt_string_ordered(map, order, key)
}

pub fn parse_release_json(
    json: &str,
    current_version: &str,
    abi: &str,
) -> Result<UpdateInfo, String> {
    // 基线 :34 org.json.JSONObject(json): 安卓 API35 构造词法(拒对象尾逗号/
    // NaN/Inf, 尾部垃圾容忍), LinkedHashMap 插入序; 原 serde_json::from_str
    // 严格面双向偏差收口(vts-fold)。
    let (release, order) = sleepy_core::wakeup::compat::orgjson::android_object_construct(json)
        .ok_or_else(|| "release json parse error".to_string())?;
    let version = opt_string_ordered(&release, &order, "tag_name");
    let version = version.strip_prefix('v').unwrap_or(&version).to_string();
    let body = opt_string_ordered(&release, &order, "body");
    let candidates = [
        format!("app-{abi}-release.apk"),
        format!("app-{abi}.apk"),
        format!("Sleepy-v{version}-{abi}.apk"),
    ];
    let compare_key = if kotlin_is_blank(&version) {
        "0".to_string()
    } else {
        version.clone()
    };
    let assets = match release.get("assets").and_then(|v| v.as_array()) {
        None => {
            return Ok(UpdateInfo {
                version,
                changelog: body,
                download_url: String::new(),
                is_update_available: compare_versions(&compare_key, current_version) > 0,
            });
        }
        Some(a) => a,
    };
    let asset_orders = order
        .child(&["assets"])
        .map(|o| o.array_items())
        .unwrap_or(&[]);
    // 基线 :44-47 按 assets 数组序取第一个名字命中候选集的元素 (非按候选名优先级)。
    let mut download_url = String::new();
    for (index, asset) in assets.iter().enumerate() {
        let obj = asset
            .as_object()
            .ok_or_else(|| "asset is not an object".to_string())?;
        let asset_order = asset_orders
            .get(index)
            .unwrap_or(&sleepy_core::wakeup::compat::orgjson::KeyOrder::Leaf);
        let name = opt_string_ordered(obj, asset_order, "name");
        if candidates.iter().any(|c| c == &name) {
            download_url = mirror_download_url(&opt_string_ordered(
                obj,
                asset_order,
                "browser_download_url",
            ));
            break;
        }
    }
    let force = body.contains(FORCE_FLAG);
    let is_update_available = force || compare_versions(&compare_key, current_version) > 0;
    Ok(UpdateInfo {
        version,
        changelog: body,
        download_url,
        is_update_available,
    })
}

/// github.com 下载地址 → 镜像 (目录 1:1); 非下载路径原样。
pub fn mirror_download_url(url: &str) -> String {
    let prefix = format!("{GITHUB_DOWNLOAD_HOST}/lingion/sleepy-desktop/releases/download/");
    if url.starts_with(&prefix) {
        format!("{MIRROR_HOST}{}", &url[GITHUB_DOWNLOAD_HOST.len()..])
    } else {
        url.to_string()
    }
}

/// 镜像 → github 直连 (下载失败回退); 其余原样, 幂等。
pub fn to_direct_github_url(url: &str) -> String {
    let prefix = format!("{MIRROR_HOST}/lingion/sleepy-desktop/releases/download/");
    if url.starts_with(&prefix) {
        format!("{GITHUB_DOWNLOAD_HOST}{}", &url[MIRROR_HOST.len()..])
    } else {
        url.to_string()
    }
}

// ── parseMirrorPage (UpdateInfo.kt:80-139) ─────────────────────────────

pub fn parse_mirror_page(page_html: &str, _tag: &str) -> String {
    let open = Regex::new(r#"<div\b[^>]*class="[^"]*markdown-body[^"]*"[^>]*>"#).unwrap();
    let m = match open.find(page_html).unwrap() {
        Some(m) => m,
        None => return String::new(),
    };
    let rest = &page_html[m.end()..];
    let close = match rest.find("</div>") {
        Some(i) => i,
        None => return String::new(),
    };
    kotlin_trim(&html_to_markdown(&rest[..close])).to_string()
}

fn replace_all_captured(
    html: &str,
    pattern: &str,
    f: impl Fn(&fancy_regex::Captures) -> String,
) -> String {
    let re = Regex::new(pattern).unwrap();
    let mut out = String::new();
    let mut pos = 0;
    while let Ok(Some(caps)) = re.captures_from_pos(html, pos) {
        let m = caps.get(0).unwrap();
        out.push_str(&html[pos..m.start()]);
        out.push_str(&f(&caps));
        pos = m.end();
        if m.end() == m.start() {
            if m.end() < html.len() {
                out.push_str(&html[m.end()..m.end() + 1]);
                pos = m.end() + 1;
            } else {
                break;
            }
        }
    }
    out.push_str(&html[pos..]);
    out
}

fn cap(caps: &fancy_regex::Captures, i: usize) -> String {
    caps.get(i)
        .map(|m| m.as_str().to_string())
        .unwrap_or_default()
}

fn html_to_markdown(html: &str) -> String {
    // 块级: 标题/列表项/段落; Kotlin trim 走 core 单点。
    let s = replace_all_captured(html, r"(?s)<h([1-6])[^>]*>(.*?)</h\1>", |c| {
        let level: usize = cap(c, 1).parse().unwrap_or(1);
        format!("\n\n{} {}\n\n", "#".repeat(level), kotlin_trim(&cap(c, 2)))
    });
    let s = replace_all_captured(&s, r"(?s)<li[^>]*>(.*?)</li>", |c| {
        let content = replace_all_captured(&cap(c, 1), r"</?p\b[^>]*>", |_| String::new());
        format!("\n- {}", kotlin_trim(&content))
    });
    let s = replace_all_captured(&s, r"</?[uo]l[^>]*>", |_| "\n".to_string());
    let s = replace_all_captured(&s, r"(?s)<p[^>]*>(.*?)</p>", |c| {
        format!("\n\n{}\n\n", kotlin_trim(&cap(c, 1)))
    });
    // 行内: 加粗/斜体/代码/链接 (链接最后, 避免 href 内的 ** 被误转)。
    let s = replace_all_captured(&s, r"(?s)<(strong|b)[^>]*>(.*?)</\1>", |c| {
        format!("**{}**", kotlin_trim(&cap(c, 2)))
    });
    let s = replace_all_captured(&s, r"(?s)<(em|i)[^>]*>(.*?)</\1>", |c| {
        format!("*{}*", kotlin_trim(&cap(c, 2)))
    });
    let s = replace_all_captured(&s, r"(?s)<code[^>]*>(.*?)</code>", |c| {
        format!("`{}`", kotlin_trim(&cap(c, 1)))
    });
    let s = replace_all_captured(&s, r#"(?s)<a\b[^>]*href="([^"]*)"[^>]*>(.*?)</a>"#, |c| {
        format!("[{}]({})", kotlin_trim(&cap(c, 2)), cap(c, 1))
    });
    // 剥剩余标签, 实体解码, 空行收敛。
    let s = replace_all_captured(&s, r"<[^>]+>", |_| String::new());
    let s = s
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ");
    replace_all_captured(&s, r"\n{3,}", |_| "\n\n".to_string())
}

// ── MarkdownBlocks ─────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkdownBlock {
    Heading(usize, String),
    Bullet(Vec<String>),
    Paragraph(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkdownInline {
    Text(String),
    Bold(String),
    Code(String),
    Link(String, String),
}

impl MarkdownInline {
    pub fn text(&self) -> &str {
        match self {
            Self::Text(t) | Self::Bold(t) | Self::Code(t) | Self::Link(t, _) => t,
        }
    }
}

/// Kotlin String.lines(): \r\n / \r / \n 三种都切。
fn kotlin_lines(s: &str) -> Vec<&str> {
    s.split("\r\n")
        .flat_map(|part| part.split(['\r', '\n']))
        .collect()
}

/// Java \s (ASCII 白空格) — 行内已无换行符。
const JAVA_SPACE: &str = "[ \\t\\x0B\\f\\r]";

pub fn markdown_parse(markdown: &str) -> Vec<MarkdownBlock> {
    let raw_html = Regex::new(r"</?[A-Za-z][^>]*>").unwrap();
    let heading = Regex::new(&format!(r"^(#{{1,6}}){JAVA_SPACE}+(.*)$")).unwrap();
    let bullet = Regex::new(&format!(r"^[-*+]{JAVA_SPACE}+(.*)$")).unwrap();
    let mut blocks = Vec::new();
    let mut list_items: Vec<String> = Vec::new();
    let mut paragraph_lines: Vec<String> = Vec::new();
    fn flush_list(blocks: &mut Vec<MarkdownBlock>, items: &mut Vec<String>) {
        if !items.is_empty() {
            blocks.push(MarkdownBlock::Bullet(std::mem::take(items)));
        }
    }
    fn flush_paragraph(blocks: &mut Vec<MarkdownBlock>, lines: &mut Vec<String>) {
        if !lines.is_empty() {
            blocks.push(MarkdownBlock::Paragraph(
                kotlin_trim(&lines.join(" ")).to_string(),
            ));
            lines.clear();
        }
    }
    for raw_line in kotlin_lines(markdown) {
        let line = raw_line.trim_end_matches(|c: char| c.is_whitespace());
        let stripped = raw_html.replace_all(kotlin_trim(line), "");
        let t = kotlin_trim(&stripped);
        if t.is_empty() {
            flush_list(&mut blocks, &mut list_items);
            flush_paragraph(&mut blocks, &mut paragraph_lines);
        } else if let Ok(Some(caps)) = heading.captures(t) {
            flush_list(&mut blocks, &mut list_items);
            flush_paragraph(&mut blocks, &mut paragraph_lines);
            blocks.push(MarkdownBlock::Heading(
                cap(&caps, 1).len(),
                kotlin_trim(&cap(&caps, 2)).to_string(),
            ));
        } else if bullet.is_match(t).unwrap_or(false) {
            flush_paragraph(&mut blocks, &mut paragraph_lines);
            // removePrefix("-"/"*"/"+") 各去一次前缀再 trim (基线 :70)。
            let body = t
                .strip_prefix('-')
                .or_else(|| t.strip_prefix('*'))
                .or_else(|| t.strip_prefix('+'))
                .unwrap_or(t);
            list_items.push(kotlin_trim(body).to_string());
        } else {
            flush_list(&mut blocks, &mut list_items);
            paragraph_lines.push(t.to_string());
        }
    }
    flush_list(&mut blocks, &mut list_items);
    flush_paragraph(&mut blocks, &mut paragraph_lines);
    blocks
}

pub fn markdown_parse_inline(text: &str) -> Vec<MarkdownInline> {
    let patterns = [
        Regex::new(r"\*\*(.+?)\*\*").unwrap(),
        Regex::new(r"`([^`]+)`").unwrap(),
        Regex::new(r"\[([^\]]+)]\(([^)]+)\)").unwrap(),
        Regex::new(r"</?[A-Za-z][^>]*>").unwrap(),
    ];
    let mut spans = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let mut best: Option<(usize, usize, usize, String, String)> = None; // (start, end, kind, g1, g2)
        for (kind, p) in patterns.iter().enumerate() {
            if let Ok(Some(m)) = p.find_from_pos(text, i) {
                let take = match &best {
                    None => true,
                    Some((bs, _, _, _, _)) => m.start() < *bs,
                };
                if take {
                    let caps = p.captures_from_pos(text, i).unwrap().unwrap();
                    best = Some((m.start(), m.end(), kind, cap(&caps, 1), cap(&caps, 2)));
                }
            }
        }
        match best {
            None => {
                spans.push(MarkdownInline::Text(text[i..].to_string()));
                break;
            }
            Some((start, end, kind, g1, g2)) => {
                if start > i {
                    spans.push(MarkdownInline::Text(text[i..start].to_string()));
                }
                match kind {
                    0 => spans.push(MarkdownInline::Bold(g1)),
                    1 => spans.push(MarkdownInline::Code(g1)),
                    2 => spans.push(MarkdownInline::Link(g1, g2)),
                    _ => {} // raw HTML 标签不携带文本
                }
                i = end;
            }
        }
    }
    spans
        .into_iter()
        .filter(|s| !matches!(s, MarkdownInline::Text(t) if t.is_empty()))
        .collect()
}

// ── UpdateNoticeCore ───────────────────────────────────────────────────

pub fn notice_visible(update: Option<&UpdateInfo>, dismissed_version: Option<&str>) -> bool {
    match update {
        Some(u) => {
            u.is_update_available
                && !kotlin_is_blank(&u.version)
                && Some(u.version.as_str()) != dismissed_version
        }
        None => false,
    }
}

// ── UnlockTapCounter ───────────────────────────────────────────────────

pub const REQUIRED_TAPS: u32 = 7;
pub const TAP_WINDOW_MS: i64 = 60_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UnlockTapCounter {
    taps: u32,
    first_tap_at: i64,
}

impl UnlockTapCounter {
    /// true = 恰好本次达到 armed (基线还会调 DebugGate.armUnlock, 归 console 域)。
    pub fn register_tap(&mut self, now_ms: i64) -> bool {
        if self.taps == 0 || now_ms - self.first_tap_at > TAP_WINDOW_MS {
            self.taps = 1;
            self.first_tap_at = now_ms;
        } else {
            self.taps += 1;
        }
        if self.taps >= REQUIRED_TAPS {
            self.reset();
            return true;
        }
        false
    }

    pub fn reset(&mut self) {
        self.taps = 0;
        self.first_tap_at = 0;
    }
}

// ── FeedbackComposer ───────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub version_name: String,
    pub version_code: i32,
    pub android_version: String,
    pub brand: String,
    pub model: String,
    pub resolution: String,
    pub locale: String,
    pub is_debug: bool,
}

/// java.net.URLEncoder.encode(s, "UTF-8"): 保留 a-zA-Z0-9 .-*_ , 空格 → +。
fn form_url_encode(s: &str) -> String {
    const HEX: &[u8] = b"0123456789ABCDEF";
    let mut out = String::new();
    for b in s.as_bytes() {
        let c = *b as char;
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '*' | '_') {
            out.push(c);
        } else if c == ' ' {
            out.push('+');
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0xF) as usize] as char);
        }
    }
    out
}

fn escape_md(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if matches!(c, '*' | '_' | '`' | '[' | ']' | '(' | ')') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

pub fn format_diagnostic(d: &Diagnostic) -> String {
    format!(
        "---\n**Version:** {}\n**VersionCode:** {}\n**Android:** {}\n**Device:** {} {}\n**Resolution:** {}\n**Locale:** {}\n**Build:** {}",
        escape_md(&d.version_name),
        d.version_code,
        escape_md(&d.android_version),
        escape_md(&d.brand),
        escape_md(&d.model),
        escape_md(&d.resolution),
        escape_md(&d.locale),
        if d.is_debug { "Debug" } else { "Release" },
    )
}

/// 参数顺序 template → title → body (GitHub 优先识别模板)。
pub fn github_issue_url(
    title: &str,
    body: &str,
    diag: &Diagnostic,
    template: Option<&str>,
) -> String {
    let encoded_title = form_url_encode(title);
    let encoded_body = form_url_encode(&format!("{body}\n\n{}", format_diagnostic(diag)));
    let mut params = Vec::new();
    if let Some(t) = template {
        if !t.is_empty() {
            params.push(format!("template={}", form_url_encode(t)));
        }
    }
    params.push(format!("title={encoded_title}"));
    params.push(format!("body={encoded_body}"));
    format!(
        "https://github.com/lingion/sleepy-desktop/issues/new?{}",
        params.join("&")
    )
}

pub fn mailto_uri(subject: &str, body: &str, diag: &Diagnostic) -> String {
    let encoded_subject = form_url_encode(subject);
    let encoded_body = form_url_encode(&format!("{body}\n\n{}", format_diagnostic(diag)));
    format!("mailto:lingion@hrbeu.edu.cn?subject={encoded_subject}&body={encoded_body}")
}

// ── QqJoin ─────────────────────────────────────────────────────────────

pub fn qq_group_card_uri(group_number: &str) -> String {
    format!(
        "mqqapi://card/show_pslcard?src_type=internal&version=1&card_type=group&uin={group_number}"
    )
}

pub fn qq_group_card_uri_alt(group_number: &str) -> String {
    format!("mqqapi://card/show_pslg?src_type=internal&version=1&groupuin={group_number}")
}

/// android.net.Uri.encode 同保留集。
fn uri_encode(s: &str) -> String {
    const KEEP: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-!.~'()*";
    const HEX: &[u8] = b"0123456789ABCDEF";
    let mut out = String::new();
    for b in s.as_bytes() {
        let c = *b as char;
        if KEEP.contains(c) {
            out.push(c);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0xF) as usize] as char);
        }
    }
    out
}

/// 没有官方 key 绝不生成该通道 (旧实现"点了没反应"的根因)。
pub fn official_join_component_uri(_group_number: &str, key: Option<&str>) -> Option<String> {
    let key = key?;
    if kotlin_is_blank(key) {
        return None;
    }
    let inner =
        format!("https://qm.qq.com/cgi-bin/qm/qr?from=app&p=android&jump_from=webapi&k={key}");
    Some(format!(
        "mqqopensdkapi://bizAgent/qm/qr?url={}",
        uri_encode(&inner)
    ))
}

pub fn qq_web_fallback_uri(group_number: &str) -> String {
    format!("https://qm.qq.com/cgi-bin/qm/qr?from=app&jump_from=webapi&href={group_number}")
}

// ── 更新状态机 ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateUiState {
    Idle,
    Checking,
    NoUpdate(String),
    UpdateAvailable {
        version: String,
        changelog: String,
        url: String,
    },
    Downloading(i32),
    Installing,
    Failed {
        message: String,
        version: String,
        changelog: String,
        url: String,
        is_check_failure: bool,
    },
}

/// Checking 时重入直接 return (AboutScreen :207-209)。
pub fn check_update_guard(state: &UpdateUiState) -> bool {
    !matches!(state, UpdateUiState::Checking)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateDialogButton {
    Cancel,
    Download,
    CancelDownload,
    Retry,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateDialogView {
    pub visible: bool,
    pub dismiss_enabled: bool,
    pub title_key: &'static str,
    pub version: String,
    pub changelog: String,
    pub url: String,
    pub progress: Option<i32>,
    pub fail_message: Option<String>,
    pub buttons: Vec<UpdateDialogButton>,
    pub retry_is_recheck: Option<bool>,
}

/// UpdateChangelogDialog :56-220 折算; 经典布局按钮序 取消→下载/重试。
pub fn update_dialog_view(state: &UpdateUiState, _native_actions: bool) -> UpdateDialogView {
    let (version, changelog, url) = match state {
        UpdateUiState::UpdateAvailable {
            version,
            changelog,
            url,
        } => (version.clone(), changelog.clone(), url.clone()),
        UpdateUiState::Failed {
            version,
            changelog,
            url,
            ..
        } => (version.clone(), changelog.clone(), url.clone()),
        _ => (String::new(), String::new(), String::new()),
    };
    let visible = matches!(
        state,
        UpdateUiState::UpdateAvailable { .. }
            | UpdateUiState::Downloading(_)
            | UpdateUiState::Failed { .. }
            | UpdateUiState::Installing
    );
    let title_key = match state {
        UpdateUiState::Installing => "update_installing",
        UpdateUiState::Downloading(_) => "update_downloading",
        _ => "update_found_title",
    };
    let buttons = match state {
        UpdateUiState::UpdateAvailable { .. } => {
            vec![UpdateDialogButton::Cancel, UpdateDialogButton::Download]
        }
        UpdateUiState::Downloading(_) => vec![UpdateDialogButton::CancelDownload],
        UpdateUiState::Failed { .. } => vec![UpdateDialogButton::Cancel, UpdateDialogButton::Retry],
        _ => Vec::new(),
    };
    UpdateDialogView {
        visible,
        dismiss_enabled: !matches!(state, UpdateUiState::Downloading(_)),
        title_key,
        version,
        changelog,
        url,
        progress: match state {
            UpdateUiState::Downloading(p) => Some(*p),
            _ => None,
        },
        fail_message: match state {
            UpdateUiState::Failed { message, .. } => Some(message.clone()),
            _ => None,
        },
        buttons,
        retry_is_recheck: match state {
            UpdateUiState::Failed {
                is_check_failure, ..
            } => Some(*is_check_failure),
            _ => None,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdateCheckToggle {
    pub persist_value: bool,
    pub clear_cache: bool,
}

/// AboutScreen :429-435。
pub fn update_check_toggle(value: bool) -> UpdateCheckToggle {
    UpdateCheckToggle {
        persist_value: value,
        clear_cache: !value,
    }
}

/// UpdateManager :107/:119。
pub fn download_progress(downloaded: i64, total: i64) -> i32 {
    let total = total.max(1);
    ((downloaded * 100 / total).clamp(0, 100)) as i32
}

// ── 资产实物 ───────────────────────────────────────────────────────────

const ATTRIBUTIONS_JSON: &str = include_str!("assets/ATTRIBUTIONS.json");
const PARSERS_NOTICE_JSON: &str = include_str!("assets/PARSERS_NOTICE.json");
const RELEASE_NOTES_MD: &str = include_str!("assets/release-notes-v1.1.0.md");

pub fn release_notes_markdown() -> &'static str {
    RELEASE_NOTES_MD
}

/// ReleaseNotesCandidate.version: (?m)^# Sleepy v(\d+\.\d+\.\d+)$ 首个命中。
pub fn release_notes_version() -> String {
    let re = Regex::new(r"(?m)^# Sleepy v(\d+\.\d+\.\d+)$").unwrap();
    let caps = re
        .captures(RELEASE_NOTES_MD)
        .unwrap()
        .expect("release notes must carry version heading");
    cap(&caps, 1)
}

pub fn attributions_entries() -> Vec<serde_json::Value> {
    let doc: serde_json::Value =
        serde_json::from_str(ATTRIBUTIONS_JSON).expect("attributions asset must be valid JSON");
    doc["entries"].as_array().expect("entries array").clone()
}

pub fn attributions_groups() -> Vec<String> {
    let doc: serde_json::Value = serde_json::from_str(ATTRIBUTIONS_JSON).unwrap();
    doc["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g.as_str().unwrap().to_string())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParserNotice {
    pub name: String,
    pub license: String,
    pub source: String,
    pub modified_files: Vec<String>,
}

pub fn parsers_notices() -> Vec<ParserNotice> {
    let doc: serde_json::Value =
        serde_json::from_str(PARSERS_NOTICE_JSON).expect("parsers notice asset must be valid JSON");
    doc.as_array()
        .unwrap()
        .iter()
        .map(|e| ParserNotice {
            name: opt_string(e.get("name")),
            license: opt_string(e.get("license")),
            source: opt_string(e.get("source")),
            modified_files: e
                .get("modified_files")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().map(|f| opt_string(Some(f))).collect())
                .unwrap_or_default(),
        })
        .collect()
}
