//! WebDavClient.kt 直译 (基线 b356e2349)。
//! 用户触发的 WebDAV 传输, 承载完整 .sleepybackup 归档。
//!
//! 守卫逐条对位:
//! - HTTPS_REQUIRED: 非 https 直接抛 (:178)。
//! - followRedirects(false)/followSslRedirects(false) (:294-295) → redirect Policy::none()。
//! - 同源白名单: multi-status 条目 scheme/host/port 与 directoryUrl 全等 (:224)。
//! - MAX_BACKUP_BYTES=100MiB / MAX_XML_BYTES=2MiB; readLimited 限长 (:269-283)。
//! - validateFileName/samePath/directoryPrefixes/MKCOL 405 容忍/PROPFIND depth 0/207 校验。
//! - 失败枚举八类, 消息格式 "WebDAV request failed: KIND" / "... KIND (code)" 逐字。
//!
//! HTTP 栈 (控制器裁决): reqwest 0.13.5 blocking + rustls, workspace 已锁零新依赖。
//! transport 抽 trait 注入, 测试零外联, 守卫断言在请求构造层。

use std::io::{self, Read};
use std::time::Duration;

use base64::Engine;
use reqwest::Url;

use super::xml;

pub const MAX_BACKUP_BYTES: u64 = 100 * 1024 * 1024;
pub const MAX_XML_BYTES: u64 = 2 * 1024 * 1024;

const PROPFIND_BODY: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<d:propfind xmlns:d=\"DAV:\"><d:prop><d:resourcetype/><d:getlastmodified/><d:getcontentlength/></d:prop></d:propfind>";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebDavConfig {
    pub server_url: String,
    pub directory: String,
    pub username: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebDavRemoteBackup {
    pub file_name: String,
    pub size_bytes: i64,
    pub last_modified: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebDavFailureKind {
    InvalidConfiguration,
    HttpsRequired,
    Authentication,
    Forbidden,
    HttpStatus,
    FileTooLarge,
    InvalidResponse,
    Network,
}

impl WebDavFailureKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::InvalidConfiguration => "INVALID_CONFIGURATION",
            Self::HttpsRequired => "HTTPS_REQUIRED",
            Self::Authentication => "AUTHENTICATION",
            Self::Forbidden => "FORBIDDEN",
            Self::HttpStatus => "HTTP_STATUS",
            Self::FileTooLarge => "FILE_TOO_LARGE",
            Self::InvalidResponse => "INVALID_RESPONSE",
            Self::Network => "NETWORK",
        }
    }
}

/// 失败消息逐字: "WebDAV request failed: $kind${statusCode?.let { \" ($it)\" } ?: \"\"}"。
#[derive(Debug)]
pub struct WebDavFailure {
    pub kind: WebDavFailureKind,
    pub status_code: Option<u16>,
    message: String,
}

impl WebDavFailure {
    pub fn new(kind: WebDavFailureKind, status_code: Option<u16>) -> Self {
        let message = match status_code {
            Some(code) => format!("WebDAV request failed: {} ({code})", kind.name()),
            None => format!("WebDAV request failed: {}", kind.name()),
        };
        Self {
            kind,
            status_code,
            message,
        }
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl std::fmt::Display for WebDavFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for WebDavFailure {}

/// 公共方法错误面: 基线 execute (WebDavClient.kt:149-154) 只把请求发送期 IOException
/// 包成 WebDavFailure.NETWORK; bodyText/download 里 readLimited (:269-283) 的响应体
/// 读取 IOException 原样外抛, 不包装。Io 变体对位后一条路径。
#[derive(Debug)]
pub enum WebDavError {
    Failure(WebDavFailure),
    Io(io::Error),
}

impl WebDavError {
    /// 失败分类断言便利面; Io 变体返回 None。
    pub fn failure(&self) -> Option<&WebDavFailure> {
        match self {
            Self::Failure(f) => Some(f),
            Self::Io(_) => None,
        }
    }
}

impl From<WebDavFailure> for WebDavError {
    fn from(failure: WebDavFailure) -> Self {
        Self::Failure(failure)
    }
}

impl From<io::Error> for WebDavError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl std::fmt::Display for WebDavError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Failure(failure) => failure.fmt(f),
            Self::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for WebDavError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Failure(failure) => Some(failure),
            Self::Io(error) => Some(error),
        }
    }
}

/// 请求构造层描述 — 守卫断言的可观测面。
#[derive(Debug, Clone)]
pub struct DavRequest {
    pub method: String,
    pub url: Url,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

pub struct DavResponse {
    pub status: u16,
    /// Content-Length 声明; 未知 (chunked) → None。
    pub content_length: Option<u64>,
    pub body: Box<dyn Read + Send>,
}

/// 传输抽象: 安卓 OkHttpClient 注入对位。IOException → NETWORK。
pub trait WebDavTransport {
    fn execute(&self, request: &DavRequest) -> io::Result<DavResponse>;
}

/// reqwest blocking 真实传输。守卫复刻:
/// followRedirects(false)+followSslRedirects(false) → Policy::none();
/// connectTimeout 15s / callTimeout 45s。
/// blocking ClientBuilder 无独立 read/write timeout 旋钮, 安卓 readTimeout/writeTimeout 30s
/// 由 45s 总时限覆盖 (报告记档)。
pub struct ReqwestTransport {
    client: reqwest::blocking::Client,
}

impl ReqwestTransport {
    pub fn new() -> Result<Self, WebDavFailure> {
        let client = reqwest::blocking::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(45))
            .build()
            .map_err(|_| WebDavFailure::new(WebDavFailureKind::Network, None))?;
        Ok(Self { client })
    }
}

impl WebDavTransport for ReqwestTransport {
    fn execute(&self, request: &DavRequest) -> io::Result<DavResponse> {
        let method =
            reqwest::Method::from_bytes(request.method.as_bytes()).map_err(io::Error::other)?;
        let mut builder = self.client.request(method, request.url.clone());
        for (name, value) in &request.headers {
            builder = builder.header(name.as_str(), value.as_str());
        }
        if let Some(body) = &request.body {
            builder = builder.body(body.clone());
        }
        let response = builder.send().map_err(io::Error::other)?;
        Ok(DavResponse {
            status: response.status().as_u16(),
            content_length: response.content_length(),
            body: Box::new(response),
        })
    }
}

pub struct WebDavClient<T: WebDavTransport> {
    transport: T,
}

impl WebDavClient<ReqwestTransport> {
    pub fn with_default_transport() -> Result<Self, WebDavFailure> {
        Ok(Self::new(ReqwestTransport::new()?))
    }
}

impl<T: WebDavTransport> WebDavClient<T> {
    pub fn new(transport: T) -> Self {
        Self { transport }
    }

    pub fn transport(&self) -> &T {
        &self.transport
    }

    pub fn test_connection(
        &self,
        config: &WebDavConfig,
        password: &str,
    ) -> Result<(), WebDavError> {
        let target = Target::resolve(config, password)?;
        let initial = self.execute(&build_request(
            &target.directory_url,
            "PROPFIND",
            Some(PROPFIND_BODY.as_bytes().to_vec()),
            Some("0"),
            &target,
        ))?;
        if initial.status == 207 {
            let entries =
                parse_multi_status(&body_text(initial, MAX_XML_BYTES)?, &target.directory_url)?;
            if !entries
                .iter()
                .any(|e| e.collection && same_path(&e.url, &target.directory_url))
            {
                return Err(WebDavError::Failure(WebDavFailure::new(
                    WebDavFailureKind::InvalidResponse,
                    None,
                )));
            }
            return Ok(());
        }
        if initial.status != 404 {
            require_status(initial.status, &[207])?;
        }

        for folder_url in &target.directory_prefixes {
            let response =
                self.execute(&build_request(folder_url, "MKCOL", None, None, &target))?;
            require_status(response.status, &[201, 405])?;
        }

        let verify = self.execute(&build_request(
            &target.directory_url,
            "PROPFIND",
            Some(PROPFIND_BODY.as_bytes().to_vec()),
            Some("0"),
            &target,
        ))?;
        require_status(verify.status, &[207])?;
        let entries =
            parse_multi_status(&body_text(verify, MAX_XML_BYTES)?, &target.directory_url)?;
        if !entries
            .iter()
            .any(|e| e.collection && same_path(&e.url, &target.directory_url))
        {
            return Err(WebDavError::Failure(WebDavFailure::new(
                WebDavFailureKind::InvalidResponse,
                None,
            )));
        }
        Ok(())
    }

    pub fn upload(
        &self,
        config: &WebDavConfig,
        password: &str,
        file_name: &str,
        bytes: &[u8],
    ) -> Result<(), WebDavError> {
        validate_file_name(file_name)?;
        if bytes.len() as u64 > MAX_BACKUP_BYTES {
            return Err(WebDavError::Failure(WebDavFailure::new(
                WebDavFailureKind::FileTooLarge,
                None,
            )));
        }
        let target = Target::resolve(config, password)?;
        let file_url = add_path_segment(&target.directory_url, file_name);
        let response = self.execute(&build_request(
            &file_url,
            "PUT",
            Some(bytes.to_vec()),
            None,
            &target,
        ))?;
        Ok(require_status(response.status, &[200, 201, 204])?)
    }

    pub fn list_backups(
        &self,
        config: &WebDavConfig,
        password: &str,
    ) -> Result<Vec<WebDavRemoteBackup>, WebDavError> {
        let target = Target::resolve(config, password)?;
        let response = self.execute(&build_request(
            &target.directory_url,
            "PROPFIND",
            Some(PROPFIND_BODY.as_bytes().to_vec()),
            Some("1"),
            &target,
        ))?;
        require_status(response.status, &[207])?;
        let entries =
            parse_multi_status(&body_text(response, MAX_XML_BYTES)?, &target.directory_url)?;
        let mut backups: Vec<WebDavRemoteBackup> = entries
            .iter()
            .filter(|e| !e.collection && is_child_of(&e.url, &target.directory_url))
            .filter_map(|e| {
                // pathSegments 已解码 (HttpUrl 语义), 末段为空串则过滤。
                let name = e
                    .url
                    .path_segments()
                    .and_then(|mut s| s.next_back())
                    .map(percent_decode)
                    .unwrap_or_default();
                if !is_safe_backup_name(&name) {
                    return None;
                }
                Some(WebDavRemoteBackup {
                    file_name: name,
                    size_bytes: e.size_bytes,
                    last_modified: e.last_modified.clone(),
                })
            })
            .collect();
        // sortedByDescending { parseTimestamp }: 稳定排序, 坏时间戳=0 沉底。
        backups.sort_by(|a, b| {
            parse_timestamp(&b.last_modified).cmp(&parse_timestamp(&a.last_modified))
        });
        Ok(backups)
    }

    pub fn download(
        &self,
        config: &WebDavConfig,
        password: &str,
        file_name: &str,
    ) -> Result<Vec<u8>, WebDavError> {
        validate_file_name(file_name)?;
        let target = Target::resolve(config, password)?;
        let file_url = add_path_segment(&target.directory_url, file_name);
        let response = self.execute(&build_request(&file_url, "GET", None, None, &target))?;
        require_status(response.status, &[200])?;
        if response.content_length.unwrap_or(0) > MAX_BACKUP_BYTES {
            return Err(WebDavError::Failure(WebDavFailure::new(
                WebDavFailureKind::FileTooLarge,
                None,
            )));
        }
        Ok(read_limited(response.body, MAX_BACKUP_BYTES)?)
    }

    fn execute(&self, request: &DavRequest) -> Result<DavResponse, WebDavFailure> {
        self.transport
            .execute(request)
            .map_err(|_| WebDavFailure::new(WebDavFailureKind::Network, None))
    }
}

fn build_request(
    url: &Url,
    method: &str,
    body: Option<Vec<u8>>,
    depth: Option<&str>,
    target: &Target,
) -> DavRequest {
    let mut headers = vec![(
        "Accept".to_string(),
        if method == "PROPFIND" {
            "application/xml"
        } else {
            "*/*"
        }
        .to_string(),
    )];
    if !target.username.is_empty() {
        let credentials = format!("{}:{}", target.username, target.password);
        let encoded = base64::engine::general_purpose::STANDARD.encode(credentials.as_bytes());
        headers.push(("Authorization".to_string(), format!("Basic {encoded}")));
    }
    if let Some(depth) = depth {
        headers.push(("Depth".to_string(), depth.to_string()));
    }
    if method == "PROPFIND" {
        headers.push((
            "Content-Type".to_string(),
            "application/xml; charset=utf-8".to_string(),
        ));
    }
    if method == "PUT" {
        headers.push((
            "Content-Type".to_string(),
            "application/octet-stream".to_string(),
        ));
    }
    DavRequest {
        method: method.to_string(),
        url: url.clone(),
        headers,
        body,
    }
}

fn require_status(status: u16, accepted: &[u16]) -> Result<(), WebDavFailure> {
    if accepted.contains(&status) {
        return Ok(());
    }
    let kind = match status {
        401 => WebDavFailureKind::Authentication,
        403 => WebDavFailureKind::Forbidden,
        413 => WebDavFailureKind::FileTooLarge,
        _ => WebDavFailureKind::HttpStatus,
    };
    Err(WebDavFailure::new(kind, Some(status)))
}

struct Target {
    username: String,
    password: String,
    directory_url: Url,
    directory_prefixes: Vec<Url>,
}

impl Target {
    /// target() 守卫链 (WebDavClient.kt:175-204), 全部在任何请求之前。
    fn resolve(config: &WebDavConfig, password: &str) -> Result<Target, WebDavFailure> {
        let invalid = || WebDavFailure::new(WebDavFailureKind::InvalidConfiguration, None);
        // OkHttp toHttpUrlOrNull 只认 http/https; 其余 scheme 与坏 URL 同判 INVALID_CONFIGURATION。
        let parsed = Url::parse(config.server_url.trim()).map_err(|_| invalid())?;
        if parsed.scheme() != "http" && parsed.scheme() != "https" {
            return Err(invalid());
        }
        if parsed.scheme() != "https" {
            return Err(WebDavFailure::new(WebDavFailureKind::HttpsRequired, None));
        }
        if !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.query().is_some()
            || parsed.fragment().is_some()
        {
            return Err(invalid());
        }
        let username = config.username.trim();
        if username.contains(':')
            || username.chars().any(char::is_control)
            || (username.is_empty() && !password.is_empty())
        {
            return Err(invalid());
        }
        let directory = config.directory.trim().trim_matches('/');
        let segments: Vec<&str> = directory.split('/').collect();
        if directory.is_empty()
            || segments.iter().any(|segment| {
                segment.is_empty()
                    || *segment == "."
                    || *segment == ".."
                    || segment.chars().any(char::is_control)
            })
        {
            return Err(invalid());
        }

        let mut base = parsed;
        let trimmed = base.path().trim_end_matches('/');
        let normalized_path = if trimmed.is_empty() { "/" } else { trimmed }.to_string();
        base.set_path(&normalized_path);
        let mut prefixes = Vec::with_capacity(segments.len());
        let mut prefix = base;
        for segment in segments {
            prefix = add_path_segment(&prefix, segment);
            prefixes.push(prefix.clone());
        }
        Ok(Target {
            username: username.to_string(),
            password: password.to_string(),
            directory_url: prefix,
            directory_prefixes: prefixes,
        })
    }
}

/// HttpUrl.newBuilder().addPathSegment(segment) 对位: 段内字符按路径段编码。
fn add_path_segment(url: &Url, segment: &str) -> Url {
    let mut out = url.clone();
    out.path_segments_mut()
        .expect("https URL is always hierarchical")
        .pop_if_empty()
        .push(segment);
    out
}

struct DavEntry {
    url: Url,
    collection: bool,
    size_bytes: i64,
    last_modified: String,
}

fn parse_multi_status(xml_text: &str, directory_url: &Url) -> Result<Vec<DavEntry>, WebDavFailure> {
    let document = xml::parse(xml_text)
        .map_err(|_| WebDavFailure::new(WebDavFailureKind::InvalidResponse, None))?;
    let mut entries = Vec::new();
    for response in document
        .root
        .all_elements()
        .into_iter()
        .filter(|e| e.local_name() == "response")
    {
        let Some(href) = response
            .child_elements()
            .find(|e| e.local_name() == "href")
            .map(|e| e.text().trim().to_string())
        else {
            continue;
        };
        let Ok(url) = directory_url.join(&href) else {
            continue;
        };
        // 同源白名单: scheme/host/port 全等 (默认端口归一后比较)。
        if url.scheme() != directory_url.scheme()
            || url.host_str() != directory_url.host_str()
            || url.port_or_known_default() != directory_url.port_or_known_default()
        {
            continue;
        }
        let all = response.all_elements();
        let prop = all
            .iter()
            .copied()
            .find(|e| e.local_name() == "prop")
            .unwrap_or(response);
        let prop_all = prop.all_elements();
        let collection = prop_all
            .iter()
            .copied()
            .find(|e| e.local_name() == "resourcetype")
            .map(|rt| {
                rt.all_elements()
                    .iter()
                    .any(|e| e.local_name() == "collection")
            })
            .unwrap_or(false);
        let size_bytes = prop_all
            .iter()
            .copied()
            .find(|e| e.local_name() == "getcontentlength")
            .and_then(|e| kotlin_to_long(e.text().trim()))
            .unwrap_or(0);
        let last_modified = prop_all
            .iter()
            .copied()
            .find(|e| e.local_name() == "getlastmodified")
            .map(|e| e.text().trim().to_string())
            .unwrap_or_default();
        entries.push(DavEntry {
            url,
            collection,
            size_bytes,
            last_modified,
        });
    }
    Ok(entries)
}

/// Kotlin String.toLongOrNull: 可选符号 + 纯数字, 溢出/杂字符 → None。
fn kotlin_to_long(text: &str) -> Option<i64> {
    let digits = text
        .strip_prefix('-')
        .or_else(|| text.strip_prefix('+'))
        .unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse::<i64>().ok()
}

fn same_path(first: &Url, second: &Url) -> bool {
    first.path().trim_end_matches('/') == second.path().trim_end_matches('/')
}

fn is_child_of(url: &Url, directory_url: &Url) -> bool {
    let prefix = format!("{}/", directory_url.path().trim_end_matches('/'));
    url.path().starts_with(&prefix)
}

fn validate_file_name(file_name: &str) -> Result<(), WebDavFailure> {
    if !is_safe_backup_name(file_name) {
        return Err(WebDavFailure::new(
            WebDavFailureKind::InvalidConfiguration,
            None,
        ));
    }
    Ok(())
}

/// Regex("[A-Za-z0-9._-]{1,180}\\.sleepybackup", IGNORE_CASE) 全匹配对位。
fn is_safe_backup_name(file_name: &str) -> bool {
    const SUFFIX: &str = ".sleepybackup";
    if file_name.len() <= SUFFIX.len()
        || !file_name[file_name.len() - SUFFIX.len()..].eq_ignore_ascii_case(SUFFIX)
    {
        return false;
    }
    let stem = &file_name[..file_name.len() - SUFFIX.len()];
    (1..=180).contains(&stem.len())
        && stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
        && file_name != "."
        && file_name != ".."
}

/// RFC_1123_DATE_TIME 解析 → epoch millis; 失败 → 0 (基线 WebDavClient.kt:257-261 catch Exception 归 0)。
///
/// java.time 的 RFC_1123_DATE_TIME 是 STRICT 解析 + SMART 日期归整, 与 chrono RFC2822 口径不同,
/// 按 jdk 17.0.18 探针实测逐条对位:
/// - 星期前缀可选, 存在时必须与归整后日期一致 (SMART 先钳日, 再校验星期);
/// - 日/年/时/分/秒是变宽无符号数字 (日可带 '+'), 月名与星期大小写不敏感;
/// - 年份是字面值, 无 RFC2822 的 +2000 两位窗口 ("26" 解析为公元 26 年, millis 为负);
/// - SMART: 日超当月天数钳到月末 (31 Apr 归 30), 时=24 且分秒为 0 翻次日零点, 其余 24 时拒绝;
/// - 时区只认字面 GMT 或 ±HHMM (小时上限 18, 分钟 0..59), EST/UT/注释/冒号偏移全拒;
/// - 尾部残留 (含空格) 一律拒绝。
fn parse_timestamp(value: &str) -> i64 {
    // 任何形态错误 (含尾部残留) 一律归 0, 对位基线 catch Exception 归 0L。
    match parse_rfc1123_fields(value) {
        Some((millis, consumed)) if consumed == value.len() => millis,
        _ => 0,
    }
}

/// 解析到字段并返回 (millis, 已消费字节数); 调用方检查尾部残留。
fn parse_rfc1123_fields(value: &str) -> Option<(i64, usize)> {
    use chrono::{Datelike, FixedOffset, NaiveDate, TimeZone, Weekday};

    const WEEKDAYS: [(&str, Weekday); 7] = [
        ("mon", Weekday::Mon),
        ("tue", Weekday::Tue),
        ("wed", Weekday::Wed),
        ("thu", Weekday::Thu),
        ("fri", Weekday::Fri),
        ("sat", Weekday::Sat),
        ("sun", Weekday::Sun),
    ];
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];

    let bytes = value.as_bytes();
    let mut i = 0usize;

    fn word_at(bytes: &[u8], i: usize, words: &[&str]) -> Option<(usize, usize)> {
        for (idx, word) in words.iter().enumerate() {
            let end = i + word.len();
            if end <= bytes.len() && bytes[i..end].eq_ignore_ascii_case(word.as_bytes()) {
                return Some((idx, end));
            }
        }
        None
    }
    fn digits_at(bytes: &[u8], mut i: usize) -> Option<(i64, usize)> {
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == start || i - start > 9 {
            return None;
        }
        let n: i64 = std::str::from_utf8(&bytes[start..i]).ok()?.parse().ok()?;
        Some((n, i))
    }
    fn space_at(bytes: &[u8], i: usize) -> Option<usize> {
        if bytes.get(i) == Some(&b' ') {
            Some(i + 1)
        } else {
            None
        }
    }

    // 可选星期前缀 "E, " (三字母缩写紧跟逗号再一个空格, 大小写不敏感; 探针 "Sat,14" 无空格拒绝)。
    let mut weekday: Option<Weekday> = None;
    if let Some((idx, end)) = word_at(
        bytes,
        i,
        &WEEKDAYS.iter().map(|(w, _)| *w).collect::<Vec<_>>(),
    ) {
        if bytes.get(end) != Some(&b',') {
            return None;
        }
        i = space_at(bytes, end + 1)?;
        weekday = Some(WEEKDAYS[idx].1);
    }

    // 日: 可选 '+' 前缀后跟变宽数字 (探针 "+4" 合法, 负号拒绝)。
    if bytes.get(i) == Some(&b'+') {
        i += 1;
    }
    let (day, next) = digits_at(bytes, i)?;
    if !(1..=31).contains(&day) {
        return None;
    }
    i = space_at(bytes, next)?;

    // 月名: 三字母缩写。
    let (month_idx, next) = word_at(bytes, i, &MONTHS)?;
    i = space_at(bytes, next)?;

    // 年: 字面年份, 无两位窗口。
    let (year, next) = digits_at(bytes, i)?;
    i = space_at(bytes, next)?;

    // 时:分[:秒], 各段变宽。
    let (hour, next) = digits_at(bytes, i)?;
    if bytes.get(next) != Some(&b':') {
        return None;
    }
    let (minute, next) = digits_at(bytes, next + 1)?;
    if !(0..=59).contains(&minute) {
        return None;
    }
    i = next;
    let mut second = 0i64;
    if bytes.get(i) == Some(&b':') {
        let (sec, next) = digits_at(bytes, i + 1)?;
        if !(0..=59).contains(&sec) {
            return None;
        }
        second = sec;
        i = next;
    }
    if !(0..=24).contains(&hour) || (hour == 24 && (minute != 0 || second != 0)) {
        return None;
    }
    i = space_at(bytes, i)?;

    // 时区: 字面 GMT 或 ±HHMM。
    let offset_seconds: i32 = if let Some((_, end)) = word_at(bytes, i, &["gmt"]) {
        i = end;
        0
    } else {
        let sign = match bytes.get(i) {
            Some(&b'+') => 1,
            Some(&b'-') => -1,
            _ => return None,
        };
        let rest = &bytes[i + 1..];
        if rest.len() != 4 || !rest.iter().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let hh: i32 = std::str::from_utf8(&rest[..2]).ok()?.parse().ok()?;
        let mm: i32 = std::str::from_utf8(&rest[2..]).ok()?.parse().ok()?;
        if hh > 18 || mm > 59 {
            return None;
        }
        i += 5;
        sign * (hh * 3600 + mm * 60)
    };

    // SMART 归整: 日钳到当月天数 (闰年二月 29)。
    let month = month_idx as u32 + 1;
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days_in_month: [i64; 12] = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let day = day.min(days_in_month[month_idx]);
    let mut date = NaiveDate::from_ymd_opt(year as i32, month, day as u32)?;
    let mut hour = hour;
    if hour == 24 {
        // SMART: 24:00:00 翻次日零点; NaiveTime 只认 0..23, 手动进位。
        date = date.succ_opt()?;
        hour = 0;
    }
    if let Some(expected) = weekday {
        if date.weekday() != expected {
            return None;
        }
    }
    let offset = FixedOffset::east_opt(offset_seconds)?;
    let dt = offset
        .from_local_datetime(&date.and_hms_opt(hour as u32, minute as u32, second as u32)?)
        .single()?;
    Some((dt.timestamp_millis(), i))
}

/// bodyText(maxBytes): 声明长度超限 → INVALID_RESPONSE; 流读超限 → FILE_TOO_LARGE;
/// 流读 IOException 原样外抛 (Io), 对位基线 :269-283 不包装。
fn body_text(response: DavResponse, max_bytes: u64) -> Result<String, WebDavError> {
    if response.content_length.unwrap_or(0) > max_bytes {
        return Err(WebDavError::Failure(WebDavFailure::new(
            WebDavFailureKind::InvalidResponse,
            None,
        )));
    }
    let bytes = read_limited(response.body.take(max_bytes.saturating_add(1)), max_bytes)?;
    // Kotlin toString(Charsets.UTF_8) 对非法字节替换 U+FFFD, 不抛。
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// readLimited: 8192 缓冲累计, total > maxBytes → FILE_TOO_LARGE;
/// read 的 IOException 原样外抛 (Io), 基线 :269-283 从 bodyText/download 直接上抛。
fn read_limited(mut body: impl Read, max_bytes: u64) -> Result<Vec<u8>, WebDavError> {
    let mut output = Vec::new();
    let mut buffer = [0u8; 8192];
    let mut total: u64 = 0;
    loop {
        let read = body.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        total += read as u64;
        if total > max_bytes {
            return Err(WebDavError::Failure(WebDavFailure::new(
                WebDavFailureKind::FileTooLarge,
                None,
            )));
        }
        output.extend_from_slice(&buffer[..read]);
    }
    Ok(output)
}

/// HttpUrl.pathSegments 解码语义的最小 %XX 解码 (非法转义原样保留)。
fn percent_decode(segment: &str) -> String {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = &segment[i + 1..i + 3];
            if let Ok(byte) = u8::from_str_radix(hex, 16) {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
