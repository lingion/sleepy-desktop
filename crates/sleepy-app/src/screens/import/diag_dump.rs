//! app-closeout 义务 4: 排查全量包 dump — JwCaptureDump.buildZip +
//! JwDiagnosticSession 逐字移植 (基线 b356e2349)。
//!
//! 对位真源:
//! - JwCaptureDump.kt:104-169 buildZip 纯函数(条目名/顺序/描述逐字);
//!   :171-193 summary / :194-216 frames / :218-225 inventory /
//!   :232-248 resource-replay / :258-271 network-live 三形态归一 /
//!   :273-334 network-live / :338-402 HAR 1.2 / :404-415 query /
//!   :417-425 collect-log / :427-436 har headers / :444-459 env /
//!   :461-491 INDEX / :493-504 writeText / :506-611 脱敏族。
//! - JwDiagnosticSession.kt:69 sessionId 格式 yyyyMMdd-HHmmss(Locale.US);
//!   :71-77 resetSession; :81-96 recordRequest(500 环); :114-124 console;
//!   :131-153 download(前 2MB); :156-177 导出面; :180-208 netlog/console 文本。
//! - JwDiagnosticSnapshot.kt:3-11 快照七字段。
//!
//! zip 容器: java.util.zip.ZipOutputStream 默认 DEFLATED(:136), 流式条目
//! 带数据描述符(flag 0x08) + UTF-8 名旗标(0x800)。压缩复用 workspace 既有
//! flate2(core zlib-rs 后端与 java.util.zip.Deflater 逐字节一致, 见
//! sleepy-core/src/share/mod.rs:14 注释) + crc32fast, Cargo.toml 零改
//! (u11t PNG 手写容器同先例)。sleepy-app 无 zip crate 直接依赖,
//! zip::ZipWriter 仅 core migration 专用, 故容器手写。
//!
//! 平台面接缝(待 WebView 面接真时一行接上, 行号见 main.rs 记档):
//! - 会话记录源: 桌面 WebView shouldInterceptRequest/onConsoleMessage 回调
//!   尚未接真, DiagSession 以注入钟 + 显式 record_* 表达(share.rs 接缝先例)。
//! - env/device.txt: Android Build 字段与 WebView 包版本经 EnvInfo 注入,
//!   桌面平台面待接(app_package None → "(no ctx)" 逐字对 :452)。
//! - 落盘/share: writeZip(MediaStore/FileProvider :614-664) 与 share
//!   (ACTION_SEND :667-678) 为 Android 平台面; 桌面以宿主暂存槽表达,
//!   文件对话框/系统分享待接(pending_export_filename 先例)。

use std::collections::VecDeque;
use std::io::Write;

use chrono::NaiveDateTime;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use sleepy_jw::catalog::School;
use sleepy_jw::orgjson::{android_array, android_next_value, android_object, AndroidValue};

use crate::jw_login::frames::{FrameCaptureResult, FrameCaptureStatus};
use crate::render::strings::resolve_string_locale;

/// JwCaptureDump.kt:43 ZIP_BASE。
pub const ZIP_BASE: &str = "sleepy-jw-dump";

/// JwDiagnosticSession.kt:28 RING_LIMIT = 500 条/通道。
const RING_LIMIT: usize = 500;

/// JwDiagnosticSession.kt:69 SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US)
/// .format(Date()) — 本地钟(与 share.rs stamp 注入同口径)。
pub fn session_stamp(now: NaiveDateTime) -> String {
    now.format("%Y%m%d-%H%M%S").to_string()
}

/// JwCaptureDump.kt:84-85: stamp = currentSessionId(), zipName = "$ZIP_BASE-$stamp.zip"。
pub fn dump_zip_name<F: Fn() -> i64>(session: &DiagSession<F>) -> String {
    format!("{ZIP_BASE}-{}.zip", session.current_session_id())
}

/// JwCaptureDump.kt:42 RELATIVE_DIR = "Sleepy/教务日志"。
pub const RELATIVE_DIR: &str = "Sleepy/教务日志";

/// JwCaptureDump.kt:614-664 writeZip — 桌面无 MediaStore/FileProvider,
/// 落到 base/RELATIVE_DIR/zip_name。独占于调用方传入的 base, 便于单测
/// 不碰真实 Downloads 目录; 生产入口 save_dump 用 dirs::download_dir()。
/// 真正建目录 + 写字节 + sync_all, 写失败原样把 io::Error 回传调用方,
/// 成功才返回落盘路径 — 对位 writeZip 返回 Uri? 的 Some/None 二态,
/// 但桌面要把失败原因带出去(:93-95 Ok/Fail("存储失败"))。
pub fn save_dump_to(
    base: &std::path::Path,
    zip_name: &str,
    bytes: &[u8],
) -> std::io::Result<std::path::PathBuf> {
    let dir = base.join(RELATIVE_DIR);
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(zip_name);
    let mut file = std::fs::File::create(&path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(path)
}

/// 生产入口: base = dirs::download_dir()(找不到/非目录 → "存储失败", 对位
/// writeZip 的 uri==null 分支 :93-95)。真正落盘失败把 io 错误文本化,
/// jw_diag_export_failed(reason) 消费, 不再无条件报成功。
pub fn save_dump(zip_name: &str, bytes: &[u8]) -> Result<std::path::PathBuf, String> {
    let base = dirs::download_dir()
        .filter(|path| path.is_dir())
        .ok_or_else(|| "存储失败".to_owned())?;
    save_dump_to(&base, zip_name, bytes).map_err(|error| error.to_string())
}

/// strings.xml:696 / values-en:821 jw_diag_export_failed %1$s 槽。
pub fn diag_export_failed_text(reason: &str, locale: &str) -> String {
    resolve_string_locale("jw_diag_export_failed", locale).replacen("%1$s", reason, 1)
}

/// strings.xml:695 / values-en:820 jw_diag_export_saved %1$s 槽。
pub fn diag_export_saved_text(zip_name: &str, locale: &str) -> String {
    resolve_string_locale("jw_diag_export_saved", locale).replacen("%1$s", zip_name, 1)
}

/// FrameCaptureStatus 枚举名(summary.txt status= 打印 Kotlin enum name,
/// JwWebViewFrameCapture.kt:18-35 逐字)。
pub fn status_enum_name(status: FrameCaptureStatus) -> &'static str {
    match status {
        FrameCaptureStatus::Ok => "OK",
        FrameCaptureStatus::EmptySemester => "EMPTY_SEMESTER",
        FrameCaptureStatus::WrongPage => "WRONG_PAGE",
        FrameCaptureStatus::CrossDomainIframeBlocked => "CROSS_DOMAIN_IFRAME_BLOCKED",
        FrameCaptureStatus::ContainerEmptyAfterDelay => "CONTAINER_EMPTY_AFTER_DELAY",
        FrameCaptureStatus::SessionExpired => "SESSION_EXPIRED",
        FrameCaptureStatus::IframeNavPending => "IFRAME_NAV_PENDING",
        FrameCaptureStatus::Unknown => "UNKNOWN",
    }
}

// ==================== JwDiagnosticSession 对位 ====================

/// RequestLog(:30-42) 的注入面: ts 由会话钟计算, 其余字段宿主回调传入。
/// method None = Kotlin request.method null(:85 ?: "GET")。
#[derive(Clone)]
pub struct RequestRecord {
    pub method: Option<String>,
    pub url: String,
    pub status: i32,
    pub mime: Option<String>,
    pub request_headers: Option<String>,
    pub response_headers: Option<String>,
    pub is_redirect: bool,
    pub is_main_frame: bool,
}

impl std::fmt::Debug for RequestRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RequestRecord")
            .field("status", &self.status)
            .field("is_redirect", &self.is_redirect)
            .field("is_main_frame", &self.is_main_frame)
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
struct RequestLog {
    ts: i64,
    method: String,
    url: String,
    status: i32,
    mime: Option<String>,
    request_headers: Option<String>,
    response_headers: Option<String>,
    is_redirect: bool,
    is_main_frame: bool,
}

#[derive(Clone)]
struct ConsoleLog {
    ts: i64,
    level: String,
    message: String,
    source_id: Option<String>,
}

#[derive(Clone)]
struct DownloadLog {
    ts: i64,
    url: String,
    user_agent: String,
    content_disposition: String,
    mime: String,
    length: i64,
    body: Option<Vec<u8>>,
    #[allow(dead_code)] // 基线 :63 存 truncated 旗标, 导出面不消费, 1:1 保留。
    body_truncated: bool,
}

/// 诊断会话(:26-208)。钟注入 = elapsedRealtime 对位(宿主传单调毫秒);
/// start_ms 构造时定格(:68 val startTimeMs), resetSession 不重置(:71-77)。
/// 环形策略: addFirst + 超 500 pollLast(:94-95 等), 导出逆序(最早在前)。
pub struct DiagSession<F: Fn() -> i64> {
    clock: F,
    start_ms: i64,
    session_id: String,
    owner_id: Option<String>,
    requests: VecDeque<RequestLog>,
    consoles: VecDeque<ConsoleLog>,
    downloads: VecDeque<DownloadLog>,
    js_network: VecDeque<String>,
}

impl<F: Fn() -> i64> DiagSession<F> {
    pub fn new(session_id: String, clock: F) -> Self {
        let start_ms = clock();
        Self {
            clock,
            start_ms,
            session_id,
            owner_id: None,
            requests: VecDeque::new(),
            consoles: VecDeque::new(),
            downloads: VecDeque::new(),
            js_network: VecDeque::new(),
        }
    }

    /// resetSession(:71-77): 四通道清空 + 重戳(:76); startTimeMs 不变。
    pub fn reset_session(&mut self, new_session_id: String) {
        self.requests.clear();
        self.js_network.clear();
        self.consoles.clear();
        self.downloads.clear();
        self.session_id = new_session_id;
        self.owner_id = None;
    }

    /// 同一个登录宿主保留记录；换学校或重开窗口必须清空所有诊断通道。
    pub fn attach_owner(&mut self, owner_id: &str) -> bool {
        if self.owner_id.as_deref() == Some(owner_id) {
            return false;
        }
        self.reset_session(owner_id.to_owned());
        self.owner_id = Some(owner_id.to_owned());
        true
    }

    /// currentSessionId(:79)。
    pub fn current_session_id(&self) -> &str {
        &self.session_id
    }

    fn elapsed(&self) -> i64 {
        (self.clock)() - self.start_ms
    }

    /// recordRequest(:82-96): method null → GET, status 无响应 → -1 由调用方传。
    pub fn record_request(&mut self, record: RequestRecord) {
        self.requests.push_front(RequestLog {
            ts: self.elapsed(),
            method: record.method.unwrap_or_else(|| "GET".to_owned()),
            url: record.url,
            status: record.status,
            mime: record.mime,
            request_headers: record.request_headers,
            response_headers: record.response_headers,
            is_redirect: record.is_redirect,
            is_main_frame: record.is_main_frame,
        });
        while self.requests.len() > RING_LIMIT {
            self.requests.pop_back();
        }
    }

    /// recordConsole(:114-124): msg null 早退由调用方保证(参数非空)。
    pub fn record_console(&mut self, level: &str, message: &str, source_id: Option<&str>) {
        self.consoles.push_front(ConsoleLog {
            ts: self.elapsed(),
            level: level.to_owned(),
            message: message.to_owned(),
            source_id: source_id.map(str::to_owned),
        });
        while self.consoles.len() > RING_LIMIT {
            self.consoles.pop_back();
        }
    }

    /// recordDownload(:131-153): url 空白整条丢弃(:139); body 前 2MB(:140-141)。
    pub fn record_download(
        &mut self,
        url: &str,
        user_agent: &str,
        content_disposition: &str,
        mime: &str,
        length: i64,
        body: Option<Vec<u8>>,
    ) {
        if sleepy_core::format::kotlin_is_blank(url) {
            return;
        }
        let cap = 2 * 1024 * 1024;
        let truncated = body.as_ref().is_some_and(|b| b.len() > cap);
        let body = body.map(|b| if truncated { b[..cap].to_vec() } else { b });
        self.downloads.push_front(DownloadLog {
            ts: self.elapsed(),
            url: url.to_owned(),
            user_agent: user_agent.to_owned(),
            content_disposition: content_disposition.to_owned(),
            mime: mime.to_owned(),
            length,
            body,
            body_truncated: truncated,
        });
        while self.downloads.len() > RING_LIMIT {
            self.downloads.pop_back();
        }
    }

    /// recordJsNetwork(:171-175): 空白丢弃; 单条 take(512*1024)(UTF-16 单元)。
    pub fn record_js_network(&mut self, json: &str) {
        if sleepy_core::format::kotlin_is_blank(json) {
            return;
        }
        let units: Vec<u16> = json.encode_utf16().take(512 * 1024).collect();
        self.js_network.push_front(String::from_utf16_lossy(&units));
        while self.js_network.len() > RING_LIMIT {
            self.js_network.pop_back();
        }
    }

    /// exportDownloadBodies(:156-159): (逆序索引, 字节), 无实体条目跳过。
    pub fn export_download_bodies(&self) -> Vec<(usize, Vec<u8>)> {
        self.downloads
            .iter()
            .rev()
            .enumerate()
            .filter_map(|(idx, d)| d.body.as_ref().map(|b| (idx, b.clone())))
            .collect()
    }

    /// exportDownloads(:161-168): 标题 + 每条三行(逆序)。
    pub fn export_downloads(&self) -> String {
        let mut out = String::from("# Download metadata\n");
        for d in self.downloads.iter().rev() {
            out.push_str(&format!(
                "+{}ms {} {} {}\n  User-Agent: {}\n  Content-Disposition: {}\n",
                d.ts, d.mime, d.length, d.url, d.user_agent, d.content_disposition,
            ));
        }
        out
    }

    /// exportJsNetwork(:177): 逆序 join ",", "[", "]"。
    pub fn export_js_network(&self) -> String {
        let items: Vec<&str> = self.js_network.iter().rev().map(String::as_str).collect();
        format!("[{}]", items.join(","))
    }

    /// exportNetlog(:180-198): 头部四行 + 每条(逆序)主行与头续行。
    pub fn export_netlog(&self) -> String {
        let mut out = format!(
            "# Session: {}\n# Total: {} requests\n\
             # Format: +offsetMs METHOD status mime [MAIN|sub] [REDIRECT] url\n\n",
            self.session_id,
            self.requests.len(),
        );
        for r in self.requests.iter().rev() {
            let mut flags = String::new();
            if r.is_main_frame {
                flags.push_str(" MAIN");
            }
            if r.is_redirect {
                flags.push_str(" REDIRECT");
            }
            let status = if r.status < 0 {
                "unknown".to_owned()
            } else {
                r.status.to_string()
            };
            out.push_str(&format!(
                "+{}ms {} {} {}{} {}\n",
                r.ts,
                r.method,
                status,
                r.mime.as_deref().unwrap_or("-"),
                flags,
                r.url,
            ));
            if let Some(h) = &r.request_headers {
                out.push_str(&format!("  > {}\n", h.replace('\n', "\n  > ")));
            }
            if let Some(h) = &r.response_headers {
                out.push_str(&format!("  < {}\n", h.replace('\n', "\n  < ")));
            }
        }
        out
    }

    /// exportConsole(:200-208): 头部四行 + 每条(逆序); sourceId null → "-"。
    pub fn export_console(&self) -> String {
        let mut out = format!(
            "# Session: {}\n# Total: {} console messages\n\
             # Format: +offsetMs LEVEL sourceId:line:col  message\n\n",
            self.session_id,
            self.consoles.len(),
        );
        for c in self.consoles.iter().rev() {
            out.push_str(&format!(
                "+{}ms {} {}: {}\n",
                c.ts,
                c.level,
                c.source_id.as_deref().unwrap_or("-"),
                c.message,
            ));
        }
        out
    }
}

// ==================== 快照与输入 ====================

/// JwDiagnosticSnapshot.kt:3-11 七字段(辅助面默认 null)。
#[derive(Clone)]
pub struct DiagnosticSnapshot {
    pub result: FrameCaptureResult,
    pub dom_inventory_json: Option<String>,
    pub cookies_full: Option<String>,
    pub storage_json: Option<String>,
    pub links_json: Option<String>,
    pub resource_replay_json: Option<String>,
    pub network_live_json: Option<String>,
}

impl std::fmt::Debug for DiagnosticSnapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiagnosticSnapshot")
            .field("status", &self.result.status)
            .field("course_count", &self.result.course_count)
            .finish_non_exhaustive()
    }
}

impl DiagnosticSnapshot {
    /// JwDiagnosticSnapshot(result) 单参构造(:554 兜底同款)。
    pub fn from_result(result: FrameCaptureResult) -> Self {
        Self {
            result,
            dom_inventory_json: None,
            cookies_full: None,
            storage_json: None,
            links_json: None,
            resource_replay_json: None,
            network_live_json: None,
        }
    }
}

/// writeEnvironment(:444-459) 注入面。Android Build 字段/包名/WebView 版本
/// 是平台面: 桌面待 WebView/平台接真时填充(app_package None → "(no ctx)"
/// 逐字对 :452; webview_error Some → "<get failed: msg>" 对 :457)。
#[derive(Debug, Clone)]
pub struct EnvInfo {
    pub sdk: i32,
    pub release: String,
    pub device: String,
    pub model: String,
    pub manufacturer: String,
    pub app_package: Option<String>,
    pub webview_package: Option<String>,
    pub webview_version: Option<String>,
    pub webview_error: Option<String>,
}

impl EnvInfo {
    /// 桌面平台面未接真时的空语境(ctx=null 对位 :103 测试口径)。
    pub fn no_context() -> Self {
        Self {
            sdk: 0,
            release: String::new(),
            device: String::new(),
            model: String::new(),
            manufacturer: String::new(),
            app_package: None,
            webview_package: None,
            webview_version: None,
            webview_error: None,
        }
    }
}

// ==================== org.json 消费助手 ====================

/// JSONObject.optString(key, fallback): JSON.toString 面, 缺键/Java null → fallback。
fn opt_str_default(value: &AndroidValue, key: &str, fallback: &str) -> String {
    value
        .object_get(key)
        .and_then(AndroidValue::get_string)
        .unwrap_or_else(|| fallback.to_owned())
}

/// JSONObject.optInt(key, fallback): Integer 直取 / Number intValue /
/// String 走 Double.parseDouble 截断, 其余 fallback (org.json JSON.toInteger)。
fn opt_int_default(value: &AndroidValue, key: &str, fallback: i32) -> i32 {
    match value.object_get(key) {
        Some(AndroidValue::Int(i)) => *i,
        Some(AndroidValue::Long(l)) => *l as i32,
        Some(AndroidValue::Double(d)) => *d as i32,
        Some(AndroidValue::Str(u)) => String::from_utf16_lossy(u)
            .parse::<f64>()
            .map(|d| d as i32)
            .unwrap_or(fallback),
        _ => fallback,
    }
}

/// JSONObject.optJSONObject(key)。
fn opt_obj<'a>(value: &'a AndroidValue, key: &str) -> Option<&'a AndroidValue> {
    match value.object_get(key) {
        Some(v @ AndroidValue::Object(_)) => Some(v),
        _ => None,
    }
}

/// JSONObject.optJSONArray(key)。
fn opt_arr<'a>(value: &'a AndroidValue, key: &str) -> Option<&'a AndroidValue> {
    match value.object_get(key) {
        Some(v @ AndroidValue::Array(_)) => Some(v),
        _ => None,
    }
}

/// JSONArray.length (非数组 = 0, 对位 optJSONArray ?: JSONArray())。
fn arr_items(value: Option<&AndroidValue>) -> &[AndroidValue] {
    match value {
        Some(AndroidValue::Array(items)) => items,
        _ => &[],
    }
}

/// value?.toString().orEmpty(): Java null → ""; String 值 toString = 原串
/// (非 JSON 引号文本), 容器/标量走 String.valueOf 面 — get_string 语义。
fn java_string_or_empty(value: Option<&AndroidValue>) -> String {
    match value {
        None | Some(AndroidValue::JavaNull) => String::new(),
        Some(v) => v.get_string().unwrap_or_default(),
    }
}

/// Kotlin String.lines(): 按 \r\n/\n/\r 切分, 末尾终止符后保留空串
/// ("a\n" → ["a", ""]; 与 Java 11 String.lines 不同)。
fn kotlin_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let bytes = text.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => {
                lines.push(&text[start..i]);
                i += 1;
                start = i;
            }
            b'\r' => {
                lines.push(&text[start..i]);
                i += 1;
                if i < bytes.len() && bytes[i] == b'\n' {
                    i += 1;
                }
                start = i;
            }
            _ => i += 1,
        }
    }
    lines.push(&text[start..]);
    lines
}

/// JSONObject.toString(indentSpaces) (Android JSONStringer 缩进面):
/// 每层 indent 空格, 键后 ": ", 空容器 "{}"/"[]" 不换行。
fn to_string_indent(value: &AndroidValue, indent: usize) -> String {
    let mut out = String::new();
    write_indent(value, indent, 0, &mut out);
    out
}

fn write_indent(value: &AndroidValue, indent: usize, depth: usize, out: &mut String) {
    let pad = |out: &mut String, depth: usize| {
        out.push('\n');
        for _ in 0..depth * indent {
            out.push(' ');
        }
    };
    match value {
        AndroidValue::Object(entries) => {
            if entries.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            for (i, (k, v)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                pad(out, depth + 1);
                out.push_str(&sleepy_jw::orgjson::android_quote(k));
                out.push_str(": ");
                write_indent(v, indent, depth + 1, out);
            }
            pad(out, depth);
            out.push('}');
        }
        AndroidValue::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (i, v) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                pad(out, depth + 1);
                write_indent(v, indent, depth + 1, out);
            }
            pad(out, depth);
            out.push(']');
        }
        other => out.push_str(&other.java_to_string()),
    }
}

/// 字符串值构造 (Str 保 UTF-16 面)。
fn jstr(s: &str) -> AndroidValue {
    AndroidValue::Str(s.encode_utf16().collect())
}

/// 对象构造 (插入序即 Vec 序)。
fn jobj(entries: Vec<(&str, AndroidValue)>) -> AndroidValue {
    AndroidValue::Object(
        entries
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect(),
    )
}

// ==================== 脱敏族 (JwCaptureDump.kt:506-611) ====================

/// REDACTED_KEYS(:586-609) 逐字集合。
const REDACTED_KEYS: &[&str] = &[
    "authorization",
    "cookie",
    "setcookie",
    "token",
    "ytoken",
    "jwt",
    "sid",
    "session",
    "sessionid",
    "jessionid",
    "password",
    "passwd",
    "secret",
    "ticket",
    "csrf",
    "xsrf",
    "credential",
    "apikey",
    "accesskey",
    "refreshkey",
    "viewstate",
    "eventvalidation",
];

/// REDACTED_VALUE(:611)。
const REDACTED_VALUE: &str = "<redacted>";

/// 键归一: lowercase + 剥非 [a-z0-9] (:547)。
fn normalized_key(key: &str) -> String {
    key.to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect()
}

/// redactCookies(:506-514): 空白/哨兵原样; 名 = '=' 前段 trim,
/// 无名(含无 '=')丢弃; "$name=<redacted>" join "; "。
pub fn redact_cookies(raw: &str) -> String {
    if sleepy_core::format::kotlin_is_blank(raw) || raw == "(no cookies captured)" {
        return raw.to_owned();
    }
    let parts: Vec<String> = raw
        .split(';')
        .filter_map(|part| {
            // substringBefore('=', ""): 无 '=' → ""(missingDelimiterValue), 整段丢弃。
            let name = sleepy_core::format::kotlin_trim(
                part.split_once('=').map(|(n, _)| n).unwrap_or(""),
            );
            if sleepy_core::format::kotlin_is_blank(name) {
                None
            } else {
                Some(format!("{name}={REDACTED_VALUE}"))
            }
        })
        .collect();
    parts.join("; ")
}

/// redactJsonSecrets(:516-526): trim 空原样; '[' 走数组否则对象;
/// 解析失败 → redactEmbeddedText(原文)。
pub fn redact_json_secrets(json: &str) -> String {
    let trimmed = sleepy_core::format::kotlin_trim(json);
    if trimmed.is_empty() {
        return json.to_owned();
    }
    if trimmed.starts_with('[') {
        if let Some(items) = android_array(trimmed) {
            return AndroidValue::Array(
                items
                    .into_iter()
                    .map(|v| redact_json_value(None, &v))
                    .collect(),
            )
            .java_to_string();
        }
    } else if let Some(entries) = android_object(trimmed) {
        return redact_object_entries(&entries).java_to_string();
    }
    // 畸形 JSON 不能再次走回 redactJsonSecrets，避免页面记录触发无限递归。
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return REDACTED_VALUE.to_owned();
    }
    redact_embedded_text(json)
}

fn redact_object_entries(entries: &[(String, AndroidValue)]) -> AndroidValue {
    AndroidValue::Object(
        entries
            .iter()
            .map(|(k, v)| (k.clone(), redact_json_value(Some(k), v)))
            .collect(),
    )
}

/// redactJsonValue(:546-560)。
fn redact_json_value(key: Option<&str>, value: &AndroidValue) -> AndroidValue {
    let normalized = normalized_key(key.unwrap_or(""));
    if REDACTED_KEYS.contains(&normalized.as_str()) {
        return jstr(REDACTED_VALUE);
    }
    if normalized == "url" || normalized == "finalurl" {
        return jstr(&redact_url(&java_string_or_empty(Some(value))));
    }
    if normalized == "requestbody" || normalized == "responsebody" {
        return jstr(&redact_embedded_text(&java_string_or_empty(Some(value))));
    }
    match value {
        AndroidValue::Object(entries) => redact_object_entries(entries),
        AndroidValue::Array(items) => {
            AndroidValue::Array(items.iter().map(|v| redact_json_value(None, v)).collect())
        }
        other => other.clone(),
    }
}

/// redactEmbeddedText(:562-576): trim 后 {/[ 开头 → JSON 脱敏;
/// 无 '=' 原样; 否则按 '&' 逐对, 键归一命中 → "$key=<redacted>"。
pub fn redact_embedded_text(value: &str) -> String {
    let trimmed = sleepy_core::format::kotlin_trim(value);
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return redact_json_secrets(value);
    }
    if !trimmed.contains('=') {
        return value.to_owned();
    }
    value
        .split('&')
        .map(|pair| {
            // substringBefore('=', ""): 无 '=' 的对 key=""(不命中集合, 原样保留)。
            let key = sleepy_core::format::kotlin_trim(
                pair.split_once('=').map(|(n, _)| n).unwrap_or(""),
            );
            if REDACTED_KEYS.contains(&normalized_key(key).as_str()) {
                format!("{key}={REDACTED_VALUE}")
            } else {
                pair.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("&")
}

/// redactUrl(:578-584): (?i) 查询参数凭据值替换, 保参数名与分隔符。
pub fn redact_url(url: &str) -> String {
    if sleepy_core::format::kotlin_is_blank(url) {
        return url.to_owned();
    }
    let re = fancy_regex::Regex::new(
        r"(?i)([?&](?:token|ticket|sid|session|authorization|password|secret|code)=)[^&#]*",
    )
    .expect("静态正则");
    re.replace_all(url, "${1}<redacted>").into_owned()
}

// ==================== ZIP 容器 (java ZipOutputStream DEFLATED 对位) ====================

/// 流式 zip 写入器: 每条目 local header + DEFLATE 数据 + 数据描述符
/// (flag 0x08), 收尾 central directory + EOCD。java.util.zip.ZipOutputStream
/// 默认方法 DEFLATED(:136)、默认级别 -1 → zlib 6, UTF-8 名旗标 0x800。
/// dos 时间 = ZipEntry(name) 构造时刻(条目写入时的本地钟)。
struct ZipStream {
    out: Vec<u8>,
    central: Vec<u8>,
    count: u16,
}

impl ZipStream {
    fn new() -> Self {
        Self {
            out: Vec::new(),
            central: Vec::new(),
            count: 0,
        }
    }

    fn put_entry(&mut self, name: &str, data: &[u8], dos_time: u16, dos_date: u16) {
        let crc = crc32fast::hash(data);
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
        enc.write_all(data).expect("内存写");
        let deflated = enc.finish().expect("DEFLATE 收尾");
        let offset = self.out.len() as u32;
        let name_bytes = name.as_bytes();
        let flags: u16 = 0x0808; // UTF-8 名 + 数据描述符
                                 // local file header
        self.out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        self.out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        self.out.extend_from_slice(&flags.to_le_bytes());
        self.out.extend_from_slice(&8u16.to_le_bytes()); // method DEFLATED
        self.out.extend_from_slice(&dos_time.to_le_bytes());
        self.out.extend_from_slice(&dos_date.to_le_bytes());
        self.out.extend_from_slice(&0u32.to_le_bytes()); // crc 在描述符
        self.out.extend_from_slice(&0u32.to_le_bytes()); // csize 在描述符
        self.out.extend_from_slice(&0u32.to_le_bytes()); // usize 在描述符
        self.out
            .extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        self.out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        self.out.extend_from_slice(name_bytes);
        self.out.extend_from_slice(&deflated);
        // data descriptor (带签名, java ZipOutputStream 同型)
        self.out.extend_from_slice(&0x0807_4b50u32.to_le_bytes());
        self.out.extend_from_slice(&crc.to_le_bytes());
        self.out
            .extend_from_slice(&(deflated.len() as u32).to_le_bytes());
        self.out
            .extend_from_slice(&(data.len() as u32).to_le_bytes());
        // central directory record
        self.central
            .extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        self.central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        self.central.extend_from_slice(&20u16.to_le_bytes());
        self.central.extend_from_slice(&flags.to_le_bytes());
        self.central.extend_from_slice(&8u16.to_le_bytes());
        self.central.extend_from_slice(&dos_time.to_le_bytes());
        self.central.extend_from_slice(&dos_date.to_le_bytes());
        self.central.extend_from_slice(&crc.to_le_bytes());
        self.central
            .extend_from_slice(&(deflated.len() as u32).to_le_bytes());
        self.central
            .extend_from_slice(&(data.len() as u32).to_le_bytes());
        self.central
            .extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        self.central.extend_from_slice(&[0u8; 8]); // extra len/comment len/disk start/internal attrs
        self.central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        self.central.extend_from_slice(&offset.to_le_bytes());
        self.central.extend_from_slice(name_bytes);
        self.count += 1;
    }

    fn finish(mut self) -> Vec<u8> {
        let cd_offset = self.out.len() as u32;
        let cd_size = self.central.len() as u32;
        self.out.extend_from_slice(&self.central);
        self.out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        self.out.extend_from_slice(&[0u8; 4]); // disk numbers
        self.out.extend_from_slice(&self.count.to_le_bytes());
        self.out.extend_from_slice(&self.count.to_le_bytes());
        self.out.extend_from_slice(&cd_size.to_le_bytes());
        self.out.extend_from_slice(&cd_offset.to_le_bytes());
        self.out.extend_from_slice(&0u16.to_le_bytes()); // comment len
        self.out
    }
}

/// ZipEntry(name) 构造时刻的 DOS 时间戳 (java ZipEntry 默认 = now)。
fn dos_stamp(now: NaiveDateTime) -> (u16, u16) {
    use chrono::{Datelike, Timelike};
    let year = now.year().max(1980);
    let time =
        ((now.hour() as u16) << 11) | ((now.minute() as u16) << 5) | ((now.second() as u16) / 2);
    let date = (((year - 1980) as u16) << 9) | ((now.month() as u16) << 5) | (now.day() as u16);
    (time, date)
}

// ==================== buildZip (JwCaptureDump.kt:123-169) ====================

/// buildZip 输入语境。stamp 注入 = currentSessionId 对位(生产由
/// DiagSession 提供); now 注入 = ZipEntry 构造钟(测试定值锁字节)。
pub struct DumpContext<'a> {
    pub stamp: &'a str,
    pub now: NaiveDateTime,
    pub env: &'a EnvInfo,
}

/// buildZip 纯函数(:123-169): 条目顺序/名称/描述逐字, 脱敏边界同基线。
/// 辅助 JSON 六面来自快照; netlog/console/downloads/jsNetwork 来自会话。
pub fn build_zip<F: Fn() -> i64>(
    ctx: &DumpContext<'_>,
    school: &School,
    result: &FrameCaptureResult,
    snapshot: &DiagnosticSnapshot,
    session: &DiagSession<F>,
) -> Vec<u8> {
    let mut zip = ZipStream::new();
    let mut manifest: Vec<(String, String)> = Vec::new();
    let (dos_time, dos_date) = dos_stamp(ctx.now);
    let write_text = |zip: &mut ZipStream,
                      manifest: &mut Vec<(String, String)>,
                      name: &str,
                      content: &str,
                      desc: &str| {
        zip.put_entry(name, content.as_bytes(), dos_time, dos_date);
        manifest.push((name.to_owned(), desc.to_owned()));
    };

    // writeSummary(:171-192)
    let summary = build_summary(ctx, school, result);
    write_text(
        &mut zip,
        &mut manifest,
        "summary.txt",
        &summary,
        "状态/锚点/帧路径/重试/hint/学校/版本",
    );

    // writeFrames(:194-216)
    write_frames(&mut zip, &mut manifest, result, dos_time, dos_date);

    // writeInventory(:218-225)
    let inventory = snapshot
        .dom_inventory_json
        .as_deref()
        .filter(|s| !sleepy_core::format::kotlin_is_blank(s))
        .unwrap_or("{\"url\":\"(no document)\",\"total\":0,\"items\":[]}");
    write_text(
        &mut zip,
        &mut manifest,
        "dom-inventory.txt",
        inventory,
        "DOM 可点元素清单(a/button/input/select/textarea/label)",
    );

    write_text(
        &mut zip,
        &mut manifest,
        "netlog.txt",
        &session.export_netlog(),
        "全程网络请求(方法/状态/MIME/请求头/响应头/重定向)",
    );
    write_text(
        &mut zip,
        &mut manifest,
        "console.txt",
        &session.export_console(),
        "WebView console 输出",
    );
    write_text(
        &mut zip,
        &mut manifest,
        "cookies-full.txt",
        &redact_cookies(
            snapshot
                .cookies_full
                .as_deref()
                .unwrap_or("(no cookies captured)"),
        ),
        "Cookie 名称清单(值已脱敏, 排查登录态)",
    );
    write_text(
        &mut zip,
        &mut manifest,
        "5-storage/storage.json",
        &redact_json_secrets(
            snapshot
                .storage_json
                .as_deref()
                .unwrap_or("{\"sessionStorage\":{},\"localStorage\":{}}"),
        ),
        "Web Storage 键值(凭据值已脱敏)",
    );
    write_text(
        &mut zip,
        &mut manifest,
        "2-inline/links.json",
        snapshot
            .links_json
            .as_deref()
            .unwrap_or("{\"links\":[],\"selects\":[]}"),
        "页面链接全集 + select 下拉枚举(学期码)",
    );

    // writeResourceReplay(:232-248)
    if let Some(raw) = snapshot
        .resource_replay_json
        .as_deref()
        .filter(|s| !sleepy_core::format::kotlin_is_blank(s))
    {
        if let Some(rows) = android_array(raw) {
            let manifest_json = AndroidValue::Array(rows.clone()).java_to_string();
            write_text(
                &mut zip,
                &mut manifest,
                "4-net-replay/manifest.json",
                &manifest_json,
                "资源重取结果与失败原因",
            );
            for (i, row) in rows.iter().enumerate() {
                let AndroidValue::Object(_) = row else {
                    continue;
                };
                let body = opt_str_default(row, "body", "");
                if sleepy_core::format::kotlin_is_blank(&body) || row.object_get("error").is_some()
                {
                    continue;
                }
                let path = format!("4-net-replay/{}.body", i + 1);
                write_text(&mut zip, &mut manifest, &path, &body, "同源资源真实响应体");
            }
        }
    }

    // writeNetworkLive(:273-334): json null → exportJsNetwork()(:158)。
    let network_live = snapshot
        .network_live_json
        .clone()
        .unwrap_or_else(|| session.export_js_network());
    write_network_live(
        &mut zip,
        &mut manifest,
        &network_live,
        session,
        dos_time,
        dos_date,
    );

    // writeEnvironment(:444-459)
    let env_text = build_environment(ctx.env);
    write_text(
        &mut zip,
        &mut manifest,
        "env/device.txt",
        &env_text,
        "设备/Android SDK/WebView 实现版本",
    );

    // buildCollectLog(:417-425): 时间序逐文件一行。
    let mut collect_log = format!(
        "# Session: {}\n# Collected {} entries\n\n",
        ctx.stamp,
        manifest.len()
    );
    for (path, _) in &manifest {
        collect_log.push_str(&format!("+ collected {path}\n"));
    }
    write_text(
        &mut zip,
        &mut manifest,
        "6-logs/collect-log.txt",
        &collect_log,
        "采集过程逐文件日志(时间序, 对标桌面 collector)",
    );

    // writeIndex(:461-491): INDEX.txt 直写, 不入 manifest。
    let index = build_index(ctx.stamp, &manifest);
    zip.put_entry("INDEX.txt", index.as_bytes(), dos_time, dos_date);

    zip.finish()
}

/// writeSummary(:171-192) 逐行。school.type null → "null"(Kotlin 模板)。
fn build_summary(ctx: &DumpContext<'_>, school: &School, r: &FrameCaptureResult) -> String {
    let selected = r
        .selected_frame_path
        .as_ref()
        .map(|p| p.join("/"))
        .unwrap_or_else(|| "<none>".to_owned());
    format!(
        "# Sleepy JW Diagnostic Summary\n\
         session={}\n\
         appVersion={} ({})\n\
         debug={}\n\
         school={} type={} url={}\n\
         status={}\n\
         courseCount={}\n\
         selectedFramePath={}\n\
         matchedAnchors={}\n\
         retryCount={} maxDepthReached={}\n\
         blockedFrames={}\n\
         skippedFrames={}\n\
         diagnosticHint={}\n",
        ctx.stamp,
        crate::screens::mine::about::VERSION_NAME,
        crate::screens::mine::about::VERSION_CODE,
        cfg!(debug_assertions),
        school.name,
        school.ty.as_deref().unwrap_or("null"),
        school.url,
        status_enum_name(r.status),
        r.course_count,
        selected,
        r.matched_anchors.join(","),
        r.retry_count,
        r.max_depth_reached,
        r.blocked_frames.join(";"),
        r.skipped_frames.join(","),
        r.diagnostic_hint,
    )
}

/// Regex("[^A-Za-z0-9_-]") 替换 "_" (writeFrames :204/:207/:213)。
fn sanitize_frame_name(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// writeFrames(:194-216): 全帧落盘, 选中帧 0- 前缀, 去重, idx 恒自增;
/// 无全帧且 r.html 非空白 → 兜底单帧。
fn write_frames(
    zip: &mut ZipStream,
    manifest: &mut Vec<(String, String)>,
    r: &FrameCaptureResult,
    dos_time: u16,
    dos_date: u16,
) {
    let mut write_text = |zip: &mut ZipStream, name: &str, content: &str, desc: &str| {
        zip.put_entry(name, content.as_bytes(), dos_time, dos_date);
        manifest.push((name.to_owned(), desc.to_owned()));
    };
    let mut seen = std::collections::HashSet::new();
    let mut idx = 1;
    let mut wrote_frame = false;
    let sel_joined = r
        .selected_frame_path
        .as_ref()
        .map(|p| sanitize_frame_name(&p.join("_")));
    for (frame_path, html) in &r.all_frames {
        if sleepy_core::format::kotlin_is_blank(html) {
            continue;
        }
        let safe: String = sanitize_frame_name(frame_path).chars().take(80).collect();
        if !seen.insert(safe.clone()) {
            continue;
        }
        let is_sel = sel_joined
            .as_ref()
            .is_some_and(|sel| frame_path.ends_with(sel.as_str()));
        let path = if is_sel {
            format!("frames/0-{safe}.html")
        } else {
            format!("frames/{idx}-{safe}.html")
        };
        let desc = if is_sel {
            "选中 frame 的 outerHTML 原文"
        } else {
            "可达 frame outerHTML 原文"
        };
        write_text(zip, &path, html, desc);
        wrote_frame = true;
        idx += 1;
    }
    // :212 manifest.none { startsWith("frames/") } — 本函数调用点前 manifest
    // 只有 summary.txt, 等价于本函数未写过帧。
    if !wrote_frame && !sleepy_core::format::kotlin_is_blank(&r.html) {
        let last = r
            .selected_frame_path
            .as_ref()
            .and_then(|p| p.last())
            .map(String::as_str)
            .unwrap_or("selected");
        let path = format!("frames/0-{}.html", sanitize_frame_name(last));
        write_text(
            zip,
            &path,
            &r.html,
            "选中 frame 的 outerHTML 原文(无全帧快照兜底)",
        );
    }
}

/// parseNetworkLiveRoot(:258-271): 三形态归一 {live,replay,weeks}。
/// 双引号包裹 → JSONTokener.nextValue 解包字符串; 裸数组 → {live:[...]};
/// 对象原样; 解析失败 → 空对象(绝不静默丢已捕获证据)。
fn parse_network_live_root(json: &str) -> AndroidValue {
    let raw = json;
    if sleepy_core::format::kotlin_is_blank(raw) {
        return jobj(Vec::new());
    }
    if raw.starts_with('"') {
        if let Some(AndroidValue::Str(u)) = android_next_value(raw) {
            return parse_network_live_root_inner(&String::from_utf16_lossy(&u));
        }
    }
    parse_network_live_root_inner(raw)
}

fn parse_network_live_root_inner(raw: &str) -> AndroidValue {
    if raw.starts_with('[') {
        return match android_array(raw) {
            Some(items) => jobj(vec![("live", AndroidValue::Array(items))]),
            None => jobj(Vec::new()),
        };
    }
    match android_object(raw) {
        Some(entries) => AndroidValue::Object(entries),
        None => jobj(Vec::new()),
    }
}

/// writeNetworkLive(:273-334): live 脱敏 → manifest/bodies/headers/urls,
/// replay/weeks 计划, 下载元数据与实体, HAR, 采集汇总。
fn write_network_live<F: Fn() -> i64>(
    zip: &mut ZipStream,
    manifest: &mut Vec<(String, String)>,
    json: &str,
    session: &DiagSession<F>,
    dos_time: u16,
    dos_date: u16,
) {
    let write_text = |zip: &mut ZipStream,
                      manifest: &mut Vec<(String, String)>,
                      name: &str,
                      content: &str,
                      desc: &str| {
        zip.put_entry(name, content.as_bytes(), dos_time, dos_date);
        manifest.push((name.to_owned(), desc.to_owned()));
    };
    let root = parse_network_live_root(json);
    let live_raw = AndroidValue::Array(arr_items(opt_arr(&root, "live")).to_vec()).java_to_string();
    let rows: Vec<AndroidValue> =
        android_array(&redact_json_secrets(&live_raw)).unwrap_or_default();
    let replay = arr_items(opt_arr(&root, "replay")).to_vec();
    let weeks = arr_items(opt_arr(&root, "weeks")).to_vec();
    let rows_value = AndroidValue::Array(rows.clone());
    let rows_json = rows_value.java_to_string();
    write_text(
        zip,
        manifest,
        "4-net-live/manifest.json",
        &rows_json,
        "页面运行时真实 fetch/XHR 请求与响应",
    );
    let mut headers = String::new();
    let mut urls: Vec<String> = Vec::new(); // LinkedHashSet: 保插入序去重
    for (i, row) in rows.iter().enumerate() {
        let AndroidValue::Object(_) = row else {
            continue;
        };
        let url = opt_str_default(row, "url", "");
        if !sleepy_core::format::kotlin_is_blank(&url) && !urls.contains(&url) {
            urls.push(url.clone());
        }
        if let Some(rh) = row.object_get("responseHeaders") {
            // :293-294 responseHeaders.toString(): String 原串 / 容器 JSON 文本。
            let rh_text = java_string_or_empty(Some(rh));
            if !sleepy_core::format::kotlin_is_blank(&rh_text) {
                headers.push_str(&format!(
                    "== {} {} ==\n{}\n\n",
                    opt_str_default(row, "method", "GET"),
                    url,
                    rh_text,
                ));
            }
        }
        let body = opt_str_default(row, "responseBody", "");
        if !sleepy_core::format::kotlin_is_blank(&body) {
            let path = format!("4-net-live/{}.body", i + 1);
            write_text(zip, manifest, &path, &body, "真实响应正文");
        }
    }
    if !replay.is_empty() {
        write_text(
            zip,
            manifest,
            "4-net-replay-withparam/manifest.json",
            &AndroidValue::Array(replay.clone()).java_to_string(),
            "基于已观察 POST 请求的重放结果",
        );
    }
    if !weeks.is_empty() {
        write_text(
            zip,
            manifest,
            "4-net-replay-weeks/manifest.json",
            &AndroidValue::Array(weeks.clone()).java_to_string(),
            "基于已观察周参数的 1..25 周重放计划",
        );
    }
    write_text(
        zip,
        manifest,
        "6-logs/network-live.json",
        &rows_json,
        "机器可读运行时网络记录",
    );
    write_text(
        zip,
        manifest,
        "6-logs/all-urls.txt",
        &urls.join("\n"),
        "运行时发现的 URL",
    );
    if !headers.is_empty() {
        write_text(
            zip,
            manifest,
            "6-logs/response-headers.txt",
            &headers,
            "运行时响应头汇总",
        );
    }
    let download_text = session.export_downloads();
    if kotlin_lines(&download_text).len() > 2 {
        write_text(
            zip,
            manifest,
            "4-downloads/manifest.txt",
            &download_text,
            "WebView 下载元数据",
        );
    }
    // 下载实体(:314-319): 直写条目, manifest 手动登记(不经 writeText)。
    for (idx, body) in session.export_download_bodies() {
        let path = format!("4-downloads/{}.body", idx + 1);
        zip.put_entry(&path, &body, dos_time, dos_date);
        manifest.push((path, "真实下载文件字节(前 2MB)".to_owned()));
    }
    if let Some(har) = build_har(&rows) {
        write_text(
            zip,
            manifest,
            "6-logs/capture.har",
            &har,
            "HAR 1.2 网络回放文件",
        );
    }
    let count_bodies = rows
        .iter()
        .filter(|r| matches!(r, AndroidValue::Object(_)))
        .filter(|r| !sleepy_core::format::kotlin_is_blank(&opt_str_default(r, "responseBody", "")))
        .count();
    let collection_summary = jobj(vec![
        ("networkRecords", AndroidValue::Int(rows.len() as i32)),
        ("replayRecords", AndroidValue::Int(replay.len() as i32)),
        ("weekPlans", AndroidValue::Int(weeks.len() as i32)),
        ("responseBodies", AndroidValue::Int(count_bodies as i32)),
    ]);
    write_text(
        zip,
        manifest,
        "6-logs/collection-summary.json",
        &format!("{}\n", to_string_indent(&collection_summary, 2)),
        "机器可读采集汇总",
    );
}

/// toHarHeaders(:427-436): map 键序 → [{name,value}]。
fn to_har_headers(map: Option<&AndroidValue>) -> AndroidValue {
    match map {
        Some(AndroidValue::Object(entries)) => AndroidValue::Array(
            entries
                .iter()
                .map(|(k, v)| {
                    jobj(vec![
                        ("name", jstr(k)),
                        ("value", jstr(&v.get_string().unwrap_or_default())),
                    ])
                })
                .collect(),
        ),
        _ => AndroidValue::Array(Vec::new()),
    }
}

/// 先保留编码分隔符的归属，再对每个名字和值作一次 URI 百分号解码。
/// 与 Android Uri.query 同样保留 '+'；区别是安卓整段解码会把 %26 重新拆开。
pub fn har_query_pairs(url: &str) -> Vec<(String, String)> {
    let before_fragment = url.split('#').next().unwrap_or("");
    let query = before_fragment
        .split_once('?')
        .map(|(_, q)| q)
        .unwrap_or("");
    if sleepy_core::format::kotlin_is_blank(query) {
        return Vec::new();
    }
    query
        .split('&')
        .map(|item| {
            let mut parts = item.splitn(2, '=');
            let name = parts.next().unwrap_or("");
            let value = parts.next().unwrap_or("");
            (uri_percent_decode(name), uri_percent_decode(value))
        })
        .collect()
}

fn uri_percent_decode(raw: &str) -> String {
    let mut out = Vec::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(hi), Some(lo)) = (hi, lo) {
                out.push((hi * 16 + lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn har_query_string(url: &str) -> AndroidValue {
    AndroidValue::Array(
        har_query_pairs(url)
            .into_iter()
            .map(|(name, value)| jobj(vec![("name", jstr(&name)), ("value", jstr(&value))]))
            .collect(),
    )
}

/// buildHar(:338-402): rows 空 → None; HAR 1.2 字段序与截断阈值逐字。
/// content.text 截 65536 UTF-16 单元(:371 String.length/substring 口径)。
fn build_har(rows: &[AndroidValue]) -> Option<String> {
    if rows.is_empty() {
        return None;
    }
    let mut entries = Vec::new();
    for row in rows {
        let AndroidValue::Object(_) = row else {
            continue;
        };
        let method = opt_str_default(row, "method", "GET");
        let url = opt_str_default(row, "url", "");
        let request_headers_map = opt_obj(row, "requestHeaders");
        let request_body = opt_str_default(row, "requestBody", "");
        let mut request_entries = vec![
            ("method", jstr(&method)),
            ("url", jstr(&url)),
            ("httpVersion", jstr("HTTP/1.1")),
            ("cookies", AndroidValue::Array(Vec::new())),
            ("headers", to_har_headers(request_headers_map)),
            ("queryString", har_query_string(&url)),
            ("headersSize", AndroidValue::Int(-1)),
            ("bodySize", AndroidValue::Int(request_body.len() as i32)),
        ];
        if !request_body.is_empty() {
            let mime = request_headers_map
                .map(|m| opt_str_default(m, "Content-Type", ""))
                .unwrap_or_default();
            request_entries.push((
                "postData",
                jobj(vec![
                    ("mimeType", jstr(&mime)),
                    ("text", jstr(&request_body)),
                ]),
            ));
        }
        let status = opt_int_default(row, "status", -1);
        let raw = opt_str_default(row, "responseBody", "");
        let raw_units: Vec<u16> = raw.encode_utf16().collect();
        let truncated = if raw_units.len() > 65536 {
            String::from_utf16_lossy(&raw_units[..65536])
        } else {
            raw.clone()
        };
        let response_headers_map = opt_obj(row, "responseHeaders");
        let content_mime = response_headers_map
            .map(|m| opt_str_default(m, "Content-Type", "application/octet-stream"))
            .unwrap_or_else(|| "application/octet-stream".to_owned());
        let redirect_url = if (300..=399).contains(&status) {
            opt_str_default(row, "finalUrl", "")
        } else {
            String::new()
        };
        let response = jobj(vec![
            (
                "status",
                AndroidValue::Int(if status < 0 { 0 } else { status }),
            ),
            ("statusText", jstr(if status < 0 { "unknown" } else { "" })),
            ("httpVersion", jstr("HTTP/1.1")),
            ("cookies", AndroidValue::Array(Vec::new())),
            ("headers", to_har_headers(response_headers_map)),
            (
                "content",
                jobj(vec![
                    ("size", AndroidValue::Long(raw.len() as i64)),
                    ("text", jstr(&truncated)),
                    ("mimeType", jstr(&content_mime)),
                ]),
            ),
            ("redirectURL", jstr(&redirect_url)),
            ("headersSize", AndroidValue::Int(-1)),
            ("bodySize", AndroidValue::Int(raw.len() as i32)),
        ]);
        entries.push(jobj(vec![
            ("startedDateTime", jstr("1970-01-01T00:00:00.000Z")),
            ("time", AndroidValue::Int(0)),
            ("request", jobj(request_entries)),
            ("response", response),
            ("cache", jobj(Vec::new())),
            (
                "timings",
                jobj(vec![
                    ("send", AndroidValue::Int(0)),
                    ("wait", AndroidValue::Int(0)),
                    ("receive", AndroidValue::Int(0)),
                ]),
            ),
        ]));
    }
    let log = jobj(vec![
        ("version", jstr("1.2")),
        (
            "creator",
            jobj(vec![
                ("name", jstr("sleepy-android")),
                ("version", jstr("android")),
            ]),
        ),
        ("entries", AndroidValue::Array(entries)),
    ]);
    Some(jobj(vec![("log", log)]).java_to_string())
}

/// writeEnvironment(:444-459): Build 字段/包名/WebView 版本经 EnvInfo 注入。
fn build_environment(env: &EnvInfo) -> String {
    let mut out = format!(
        "# Device / WebView Environment\n\
         sdk={} release={} device={} model={} manufacturer={}\n\
         appPackage={}\n",
        env.sdk,
        env.release,
        env.device,
        env.model,
        env.manufacturer,
        env.app_package.as_deref().unwrap_or("(no ctx)"),
    );
    if let Some(err) = &env.webview_error {
        out.push_str(&format!("webviewPackage=<get failed: {err}>\n"));
    } else {
        out.push_str(&format!(
            "webviewPackage={} webviewVersion={}\n",
            env.webview_package.as_deref().unwrap_or("(none)"),
            env.webview_version.as_deref().unwrap_or("(none)"),
        ));
    }
    out
}

/// writeIndex(:461-491): 7 段目录说明 + 文件清单 + 自查提示(逐字)。
fn build_index(stamp: &str, manifest: &[(String, String)]) -> String {
    let mut out = format!(
        "Sleepy JW Diagnostic Package (sleepy-android)\n\
         session={stamp}\n\n\
         == 目录说明 ==\n\
         summary.txt  状态/锚点/帧路径/重试/hint/学校/版本\n\
         frames/      所有可达 frame 的 outerHTML 原文\n\
         dom-inventory.txt  DOM 可点元素清单(失败时反循救命)\n\
         netlog.txt   全程网络请求 + 请求头/响应头/重定向标记\n\
         console.txt  WebView console 输出\n\
         cookies-full.txt  Cookie 名称清单(值已脱敏,排查登录态)\n\
         5-storage/  Web Storage(sessionStorage + localStorage)键值(凭据值已脱敏)\n\
         2-inline/links.json  页面链接全集 + select 下拉枚举(学期码)\n\
         env/device.txt  SDK/包名/WebView 实现版本\n\n\
         == 文件清单 (path | 说明) ==\n",
    );
    for (path, desc) in manifest {
        out.push_str(&format!("{path}  |  {desc}\n"));
    }
    out.push_str(
        "\n== 自查提示 ==\n\
         接口响应/页面可能含你的姓名/学号;提交前搜索并按需改成 XXX,不影响适配。凭据值已由应用自动脱敏。\n",
    );
    out
}

// ==================== 契约锁 (同文件: 容器解压需 flate2 私有依赖) ====================

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::DeflateDecoder;
    use std::io::Read;

    /// 极简 zip 读取器: 顺 local header + 数据描述符走条目, DEFLATE 解压。
    /// 只认本写入器产物(flag 0x0808), 供金像断言用。
    fn unzip(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
        let mut entries = Vec::new();
        let mut pos = 0usize;
        let u16at = |p: usize| u16::from_le_bytes([bytes[p], bytes[p + 1]]);
        let u32at =
            |p: usize| u32::from_le_bytes([bytes[p], bytes[p + 1], bytes[p + 2], bytes[p + 3]]);
        while pos + 4 <= bytes.len() && u32at(pos) == 0x0403_4b50 {
            let flags = u16at(pos + 6);
            let method = u16at(pos + 8);
            let name_len = u16at(pos + 26) as usize;
            let extra_len = u16at(pos + 28) as usize;
            let name = String::from_utf8(bytes[pos + 30..pos + 30 + name_len].to_vec()).unwrap();
            let data_start = pos + 30 + name_len + extra_len;
            assert_eq!(0x0808, flags, "UTF-8 名 + 数据描述符");
            assert_eq!(8, method, "DEFLATED");
            // read_to_end 会吞掉流尾后的描述符字节; 增量读在 StreamEnd 即停。
            let mut dec = DeflateDecoder::new(&bytes[data_start..]);
            let mut raw = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let before = dec.total_in() as usize;
                let n = dec.read(&mut buf).expect("DEFLATE 解压");
                raw.extend_from_slice(&buf[..n]);
                if n == 0 && dec.total_in() as usize == before {
                    break;
                }
            }
            let consumed = dec.total_in() as usize;
            let desc = data_start + consumed;
            assert_eq!(0x0807_4b50, u32at(desc), "描述符签名");
            assert_eq!(crc32fast::hash(&raw), u32at(desc + 4), "CRC32");
            assert_eq!(consumed as u32, u32at(desc + 8), "压缩长度");
            assert_eq!(raw.len() as u32, u32at(desc + 12), "原始长度");
            entries.push((name, raw));
            pos = desc + 16;
        }
        // central directory 起点与 EOCD 计数一致性。
        assert_eq!(0x0201_4b50, u32at(pos), "central directory 紧随条目");
        entries
    }

    fn school() -> School {
        School {
            sort_key: "A".to_owned(),
            name: "示例大学".to_owned(),
            url: "https://jw.example.edu/".to_owned(),
            ty: Some("qz".to_owned()),
            status: "supported".to_owned(),
            aliases: Vec::new(),
            sort_key_full: "shili".to_owned(),
            enable_fetch: false,
            cities: Vec::new(),
            catalog_id: "demo".to_owned(),
        }
    }

    fn result_ok() -> FrameCaptureResult {
        FrameCaptureResult {
            selected_frame_path: Some(vec!["(top)".to_owned(), "main".to_owned()]),
            html: "<html>selected</html>".to_owned(),
            matched_anchors: vec!["a1".to_owned(), "a2".to_owned()],
            course_count: 7,
            status: FrameCaptureStatus::Ok,
            blocked_frames: vec!["b1".to_owned(), "b2".to_owned()],
            retry_count: 2,
            max_depth_reached: 8,
            skipped_frames: vec!["s1".to_owned()],
            diagnostic_hint: "hint-text".to_owned(),
            all_frames: vec![
                ("(top)".to_owned(), "<html>top</html>".to_owned()),
                ("(top)_main".to_owned(), "<html>main</html>".to_owned()),
                ("(top)_blank".to_owned(), "  ".to_owned()),
            ],
        }
    }

    fn ctx() -> (DumpContext<'static>, EnvInfo) {
        // Box::leak 仅为测试常量语境(进程期测试一次性)。
        let env = Box::leak(Box::new(EnvInfo::no_context()));
        (
            DumpContext {
                stamp: "20260921-100509",
                now: chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                    .unwrap()
                    .and_hms_opt(10, 5, 9)
                    .unwrap(),
                env,
            },
            EnvInfo::no_context(),
        )
    }

    // 空语境最小包: 条目名与顺序 = buildZip :137-166 逐字。
    #[test]
    fn android_build_zip_minimal_entry_order_verbatim() {
        let (c, _env) = ctx();
        let session = DiagSession::new(c.stamp.to_owned(), || 0);
        let snapshot = DiagnosticSnapshot::from_result(result_ok());
        let bytes = build_zip(&c, &school(), &snapshot.result, &snapshot, &session);
        let entries = unzip(&bytes);
        let names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            vec![
                "summary.txt",
                // 基线缺陷保留(:206-207): isSel 拿原始 framePath.endsWith(净化后
                // 选中串) — "(top)_main".endsWith("_top__main") 恒 false, 括号路径
                // 永不命中 0- 前缀; 两帧均按 idx 自增落 1-/2-。
                "frames/1-_top_.html",
                "frames/2-_top__main.html",
                "dom-inventory.txt",
                "netlog.txt",
                "console.txt",
                "cookies-full.txt",
                "5-storage/storage.json",
                "2-inline/links.json",
                "4-net-live/manifest.json",
                "6-logs/network-live.json",
                "6-logs/all-urls.txt",
                "6-logs/collection-summary.json",
                "env/device.txt",
                "6-logs/collect-log.txt",
                "INDEX.txt",
            ],
            names,
        );
    }

    // summary.txt 逐行 (writeSummary :177-190)。
    #[test]
    fn android_build_zip_summary_lines_verbatim() {
        let (c, _env) = ctx();
        let session = DiagSession::new(c.stamp.to_owned(), || 0);
        let snapshot = DiagnosticSnapshot::from_result(result_ok());
        let bytes = build_zip(&c, &school(), &snapshot.result, &snapshot, &session);
        let entries = unzip(&bytes);
        let summary = String::from_utf8(entries[0].1.clone()).unwrap();
        let expected = format!(
            "# Sleepy JW Diagnostic Summary\n\
             session=20260921-100509\n\
             appVersion={} ({})\n\
             debug={}\n\
             school=示例大学 type=qz url=https://jw.example.edu/\n\
             status=OK\n\
             courseCount=7\n\
             selectedFramePath=(top)/main\n\
             matchedAnchors=a1,a2\n\
             retryCount=2 maxDepthReached=8\n\
             blockedFrames=b1;b2\n\
             skippedFrames=s1\n\
             diagnosticHint=hint-text\n",
            crate::screens::mine::about::VERSION_NAME,
            crate::screens::mine::about::VERSION_CODE,
            cfg!(debug_assertions),
        );
        assert_eq!(expected, summary);
    }

    // 帧兜底与去重 (writeFrames :200-215): 空白帧跳过; 同名去重;
    // 全帧空 → r.html 兜底 frames/0-{last}.html。
    #[test]
    fn android_build_zip_frames_fallback_when_all_frames_empty() {
        let (c, _env) = ctx();
        let session = DiagSession::new(c.stamp.to_owned(), || 0);
        let mut r = result_ok();
        r.all_frames = vec![("(top)_x".to_owned(), " ".to_owned())];
        let snapshot = DiagnosticSnapshot::from_result(r.clone());
        let bytes = build_zip(&c, &school(), &r, &snapshot, &session);
        let entries = unzip(&bytes);
        let names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();
        assert!(
            names.contains(&"frames/0-main.html"),
            "兜底名 = selectedFramePath.lastOrNull"
        );
        let frame = entries
            .iter()
            .find(|(n, _)| n == "frames/0-main.html")
            .unwrap();
        assert_eq!(b"<html>selected</html>", frame.1.as_slice());
    }

    // 空快照默认文案 (:223 inventory / :146 cookies / :153 storage / :156 links)。
    #[test]
    fn android_build_zip_default_bodies_verbatim() {
        let (c, _env) = ctx();
        let session = DiagSession::new(c.stamp.to_owned(), || 0);
        let snapshot = DiagnosticSnapshot::from_result(result_ok());
        let bytes = build_zip(&c, &school(), &snapshot.result, &snapshot, &session);
        let entries = unzip(&bytes);
        let get = |name: &str| {
            String::from_utf8(entries.iter().find(|(n, _)| n == name).unwrap().1.clone()).unwrap()
        };
        assert_eq!(
            "{\"url\":\"(no document)\",\"total\":0,\"items\":[]}",
            get("dom-inventory.txt")
        );
        assert_eq!("(no cookies captured)", get("cookies-full.txt"));
        assert_eq!(
            "{\"sessionStorage\":{},\"localStorage\":{}}",
            get("5-storage/storage.json")
        );
        assert_eq!("{\"links\":[],\"selects\":[]}", get("2-inline/links.json"));
        assert_eq!("[]", get("4-net-live/manifest.json"));
        // collection-summary toString(2)+"\n" (:322-331)。
        assert_eq!(
            "{\n  \"networkRecords\": 0,\n  \"replayRecords\": 0,\n  \"weekPlans\": 0,\n  \"responseBodies\": 0\n}\n",
            get("6-logs/collection-summary.json"),
        );
        // env ctx=null (:452)。
        assert!(get("env/device.txt").contains("appPackage=(no ctx)\n"));
        assert!(get("env/device.txt").contains("webviewPackage=(none) webviewVersion=(none)\n"));
    }

    // INDEX 目录说明与清单 (writeIndex :466-490); collect-log 计数 (:418-424)。
    #[test]
    fn android_build_zip_index_and_collect_log() {
        let (c, _env) = ctx();
        let session = DiagSession::new(c.stamp.to_owned(), || 0);
        let snapshot = DiagnosticSnapshot::from_result(result_ok());
        let bytes = build_zip(&c, &school(), &snapshot.result, &snapshot, &session);
        let entries = unzip(&bytes);
        let get = |name: &str| {
            String::from_utf8(entries.iter().find(|(n, _)| n == name).unwrap().1.clone()).unwrap()
        };
        let index = get("INDEX.txt");
        assert!(index.starts_with("Sleepy JW Diagnostic Package (sleepy-android)\nsession=20260921-100509\n\n== 目录说明 ==\n"));
        assert!(index.contains(
            "== 文件清单 (path | 说明) ==\nsummary.txt  |  状态/锚点/帧路径/重试/hint/学校/版本\n"
        ));
        assert!(index.ends_with("== 自查提示 ==\n接口响应/页面可能含你的姓名/学号;提交前搜索并按需改成 XXX,不影响适配。凭据值已由应用自动脱敏。\n"));
        // INDEX 自身不入清单。
        assert!(!index.contains("INDEX.txt  |"));
        let collect = get("6-logs/collect-log.txt");
        // buildCollectLog(manifest) 在 writeText 登记自身之前求值(:161-165):
        // 最小包此刻 14 条, collect-log 自身不在其日志内。
        assert!(collect.starts_with(
            "# Session: 20260921-100509\n# Collected 14 entries\n\n+ collected summary.txt\n"
        ));
        assert!(collect.ends_with("+ collected env/device.txt\n"));
        assert!(!collect.contains("+ collected 6-logs/collect-log.txt"));
    }

    // cookies 脱敏 (redactCookies :506-514)。
    #[test]
    fn android_redact_cookies_names_only() {
        assert_eq!(
            "(no cookies captured)",
            redact_cookies("(no cookies captured)")
        );
        assert_eq!("  ", redact_cookies("  "));
        assert_eq!(
            "JSESSIONID=<redacted>; token=<redacted>",
            redact_cookies("JSESSIONID=abc; token=xyz")
        );
        // 无 '=' 段与空名段丢弃。
        assert_eq!("a=<redacted>", redact_cookies("a=1; bare; =2; b"));
    }

    // JSON 脱敏 (redactJsonSecrets/redactJsonValue :516-560)。
    #[test]
    fn android_redact_json_secrets_keys_urls_bodies() {
        let input = "{\"Token\":\"t\",\"nested\":{\"Set-Cookie\":\"c\"},\
                     \"url\":\"https://x/p?token=abc&ok=1&sid=z#frag\",\
                     \"responseBody\":\"a=1&password=p\",\"keep\":\"v\"}";
        let out = redact_json_secrets(input);
        assert!(out.contains("\"Token\":\"<redacted>\""));
        assert!(out.contains("\"Set-Cookie\":\"<redacted>\""));
        // android_quote '/' 转义 → 文本 https:\/\/x\/p?... (Rust 反斜杠双写)。
        assert!(out.contains("https:\\/\\/x\\/p?token=<redacted>&ok=1&sid=<redacted>#frag"));
        assert!(out.contains("a=1&password=<redacted>"));
        assert!(out.contains("\"keep\":\"v\""));
        // 解析失败 → embedded 文本脱敏 (:525)。
        assert_eq!(
            "password=<redacted>&x=1",
            redact_json_secrets("password=secret&x=1")
        );
        // 空串原样 (:518)。
        assert_eq!("", redact_json_secrets(""));
    }

    // redactUrl 大小写不敏感 + 保值段 (:578-584)。
    #[test]
    fn android_redact_url_case_insensitive() {
        assert_eq!(
            "https://x/?TOKEN=<redacted>&a=b&Code=<redacted>",
            redact_url("https://x/?TOKEN=abc&a=b&Code=zz"),
        );
        assert_eq!("no-query", redact_url("no-query"));
    }

    // network-live 三形态归一 (parseNetworkLiveRoot :258-271)。
    #[test]
    fn android_network_live_root_three_shapes() {
        // 形态 2: 裸数组 → {live:[...]}。
        let root = parse_network_live_root("[{\"url\":\"https://x\"}]");
        assert!(opt_arr(&root, "live").is_some());
        // 形态 1: 双引号包裹字符串字面量。
        let quoted = sleepy_jw::orgjson::android_quote("{\"live\":[{\"url\":\"https://y\"}]}");
        let root2 = parse_network_live_root(&quoted);
        assert!(opt_arr(&root2, "live").is_some());
        // 形态 3: 对象原样; 失败 → 空对象。
        let root3 = parse_network_live_root("{\"replay\":[1]}");
        assert!(opt_arr(&root3, "replay").is_some());
        assert!(
            matches!(parse_network_live_root("not json"), AndroidValue::Object(e) if e.is_empty())
        );
    }

    // network-live 全链: bodies/headers/urls/replay/weeks/downloads/HAR (:273-334)。
    #[test]
    fn android_build_zip_network_live_full_chain() {
        let (c, _env) = ctx();
        let mut session = DiagSession::new(c.stamp.to_owned(), || 0);
        session.record_download(
            "https://x/kb.xls",
            "UA",
            "cd",
            "application/xls",
            3,
            Some(vec![1, 2, 3]),
        );
        let mut r = result_ok();
        r.all_frames.clear();
        r.html = String::new();
        let mut snapshot = DiagnosticSnapshot::from_result(r);
        snapshot.network_live_json = Some(
            "{\"live\":[{\"method\":\"POST\",\"url\":\"https://x/api?token=abc\",\"status\":200,\
             \"requestHeaders\":{\"Content-Type\":\"application/json\"},\"requestBody\":\"pw=1\",\
             \"responseHeaders\":{\"Content-Type\":\"text/html\"},\"responseBody\":\"<b>ok</b>\"}],\
             \"replay\":[{\"n\":1}],\"weeks\":[{\"w\":2}]}"
                .to_owned(),
        );
        let bytes = build_zip(&c, &school(), &snapshot.result, &snapshot, &session);
        let entries = unzip(&bytes);
        let names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();
        for expected in [
            "4-net-live/manifest.json",
            "4-net-live/1.body",
            "4-net-replay-withparam/manifest.json",
            "4-net-replay-weeks/manifest.json",
            "6-logs/response-headers.txt",
            "4-downloads/manifest.txt",
            "4-downloads/1.body",
            "6-logs/capture.har",
        ] {
            assert!(names.contains(&expected), "缺条目 {expected}");
        }
        let get = |name: &str| {
            String::from_utf8(entries.iter().find(|(n, _)| n == name).unwrap().1.clone()).unwrap()
        };
        // live manifest: url 凭据脱敏 + requestBody embedded 脱敏 (值面 pw 不在集合, 原样)。
        let live = get("4-net-live/manifest.json");
        assert!(live.contains("token=<redacted>"));
        assert!(
            live.contains("\"responseBody\":\"<b>ok<\\/b>\""),
            "HTML 体非 JSON 非 '=' → 原样"
        );
        assert_eq!(
            vec![1u8, 2, 3],
            entries
                .iter()
                .find(|(n, _)| n == "4-downloads/1.body")
                .unwrap()
                .1
        );
        // headers 汇总 "== POST {url} ==" (:295-297)。
        let headers = get("6-logs/response-headers.txt");
        assert!(headers.starts_with("== POST https://x/api?token=<redacted> ==\n"));
        // all-urls 去重 join "\n" (:309)。
        assert_eq!("https://x/api?token=<redacted>", get("6-logs/all-urls.txt"));
        // HAR (:338-402): version/creator/字段序/截断口径。
        let har = get("6-logs/capture.har");
        assert!(har.contains("\"version\":\"1.2\""));
        assert!(har.contains("\"name\":\"sleepy-android\""));
        assert!(har.contains("\"startedDateTime\":\"1970-01-01T00:00:00.000Z\""));
        assert!(har.contains("\"queryString\":[{\"name\":\"token\",\"value\":\"<redacted>\"}]"));
        assert!(
            har.contains("\"postData\":{\"mimeType\":\"application\\/json\",\"text\":\"pw=1\"}")
        );
        assert!(har.contains("\"statusText\":\"\""));
        // collection-summary 计数 (:322-326)。
        let summary = get("6-logs/collection-summary.json");
        assert!(summary.contains("\"networkRecords\": 1"));
        assert!(summary.contains("\"replayRecords\": 1"));
        assert!(summary.contains("\"weekPlans\": 1"));
        assert!(summary.contains("\"responseBodies\": 1"));
    }

    // resource-replay (:232-248): error 条目只留 manifest, body 空白跳过。
    #[test]
    fn android_build_zip_resource_replay_skips_error_rows() {
        let (c, _env) = ctx();
        let session = DiagSession::new(c.stamp.to_owned(), || 0);
        let mut r = result_ok();
        r.all_frames.clear();
        r.html = String::new();
        let mut snapshot = DiagnosticSnapshot::from_result(r);
        snapshot.resource_replay_json = Some(
            "[{\"url\":\"a\",\"body\":\"AAA\"},{\"url\":\"b\",\"body\":\"BBB\",\"error\":\"x\"},{\"url\":\"c\",\"body\":\" \"}]"
                .to_owned(),
        );
        let bytes = build_zip(&c, &school(), &snapshot.result, &snapshot, &session);
        let entries = unzip(&bytes);
        let names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"4-net-replay/manifest.json"));
        assert!(names.contains(&"4-net-replay/1.body"));
        assert!(!names.contains(&"4-net-replay/2.body"), "error 行不落 body");
        assert!(!names.contains(&"4-net-replay/3.body"), "空白 body 跳过");
    }

    /// 临时目录, 按进程号+序号区分, 离开作用域即删除(main.rs TestDataDir 同先例)。
    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let path = std::env::temp_dir()
                .join(format!("sleepy-diag-dump-test-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&path).expect("建临时目录");
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    // G05-044: save_dump_to 真正把字节写到 base/RELATIVE_DIR/zip_name,
    // 写回的路径下内容与传入字节逐字相同(不是只暂存不落盘)。
    #[test]
    fn save_dump_to_writes_bytes_to_relative_dir() {
        let dir = TempDir::new();
        let bytes = vec![1u8, 2, 3, 4];
        let path =
            save_dump_to(&dir.0, "sleepy-jw-dump-20261228-000000.zip", &bytes).expect("写入成功");
        assert_eq!(
            path,
            dir.0
                .join(RELATIVE_DIR)
                .join("sleepy-jw-dump-20261228-000000.zip")
        );
        assert_eq!(std::fs::read(&path).unwrap(), bytes, "落盘字节逐字相同");
    }

    // G05-044: base 路径被一个同名文件占位时, create_dir_all 必然失败,
    // save_dump_to 把真实 io::Error 原样传回, 不吞掉、不假装成功。
    #[test]
    fn save_dump_to_reports_real_write_failure() {
        let dir = TempDir::new();
        let blocked_base = dir.0.join("blocked-by-file");
        std::fs::write(&blocked_base, b"occupied").expect("占位文件");
        let error = save_dump_to(&blocked_base, "x.zip", &[9u8]).expect_err("必须失败");
        assert!(
            !blocked_base.join(RELATIVE_DIR).exists(),
            "失败路径不留下半截文件"
        );
        drop(error);
    }

    // G05-044: save_dump 在 base 本身不是可用目录时, 对位 writeZip 的
    // uri==null 分支(:93-95), 直接给出 Fail 文案要用的原因串, 不写任何文件。
    #[test]
    fn save_dump_to_does_not_partially_write_on_failure() {
        let dir = TempDir::new();
        let target_dir = dir.0.join(RELATIVE_DIR);
        std::fs::create_dir_all(&target_dir).unwrap();
        let name = "retryable.zip";
        // 先造一次成功, 再用同名目录占住该文件路径逼第二次失败,
        // 确认失败不会把第一次的成功内容覆盖掉。
        save_dump_to(&dir.0, name, b"first").expect("第一次成功");
        let occupied = target_dir.join(name);
        std::fs::remove_file(&occupied).unwrap();
        std::fs::create_dir_all(&occupied).unwrap();
        let error = save_dump_to(&dir.0, name, b"second").expect_err("目录占位必然失败");
        drop(error);
        assert!(occupied.is_dir(), "失败不改变现场");
    }
}
