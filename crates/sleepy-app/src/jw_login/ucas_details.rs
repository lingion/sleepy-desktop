//! UCAS 网格在解析前补齐详情。Android 固定基线 b356e2349f2faa35fb760a9d76a66e573ba207dc：
//! `UcasDetailFetch.kt:21-88`、`JwImportActivity.kt:1135-1139`。
//!
//! 宿主仅在已判定协议为 `ucas` 时，在后台调用 `enrich`，把成功结果作为
//! `WiseduCapture.data` 交给原有解析管线；失败沿用抓取错误路径。原生 GET
//! 不带 WebView Cookie 或 Referer，使用固定桌面 UA，跟随重定向且只接受 200。
//! URL 提取、50 页上限、详情完整性及组合格式复用 `ucas::enrich_with`。
//! 已有详情按 URL 复用，完整组合源保持原文，部分组合源只请求缺页。
//!
//! 生产传输复用现有 `SepTransport` 接缝及 reqwest，不复用固定禁用重定向的
//! `ReqwestSepTransport`。reqwest blocking 只有连接和整次请求超时，故保留
//! 连接 10 秒，并用整次请求 10 秒收紧 Android 独立读取 10 秒的上界。
//! workspace 未开启 reqwest charset 功能；此处支持默认 UTF-8 和显式 UTF-8，
//! 其他声明字符集明确失败，避免把错误解码的课程当成成功结果。

use std::collections::BTreeMap;
use std::time::Duration;

use sleepy_jw::parsers::ucas;

use super::cookies::content_type_parts;
use super::sep_protocol::{SepTransport, SepTransportRequest, SepTransportResponse};

/// Android `UcasDetailFetch.kt:21-22`。
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
pub const READ_TIMEOUT: Duration = Duration::from_secs(10);
/// Android `UcasDetailFetch.kt:75-77`，不使用登录窗当前 UA。
pub const USER_AGENT: &str = concat!(
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 ",
    "(KHTML, like Gecko) Chrome/152.0.0.0 Safari/537.36"
);

const INCOMPLETE_DETAIL: &str = "课程详情未提供完整上课安排，请重新进入课表页后重试";

/// 真实 HTTP 入口。阻塞网络仅由宿主后台任务调用；测试使用下方注入入口。
pub fn enrich(grid_html: &str) -> Result<String, String> {
    enrich_with_transport(grid_html, &ReqwestUcasDetailTransport)
}

/// 假网络注入口。已有有效详情不会重新请求，任一缺页失败都不返回部分组合源。
pub fn enrich_with_transport(source: &str, transport: &dyn SepTransport) -> Result<String, String> {
    let (grid, cached) = split_source(source)?;
    let combined = ucas::enrich_with(&grid, |url| match cached.get(url) {
        Some(html) => Ok(html.clone()),
        None => fetch_one(url, transport),
    })?;
    let fetched = ucas::extract_detail_urls(&grid)
        .iter()
        .any(|url| !cached.contains_key(url));
    if fetched {
        Ok(combined)
    } else {
        // 无详情链接或全部已补齐时不重复添加分段，也保留原始诊断文本。
        Ok(source.to_string())
    }
}

fn detail_request(url: &str) -> SepTransportRequest {
    SepTransportRequest {
        url: url.to_string(),
        headers: vec![("User-Agent".to_string(), USER_AGENT.to_string())],
        webview_user_agent: None,
        connect_timeout: CONNECT_TIMEOUT,
        read_timeout: READ_TIMEOUT,
        follow_redirects: true,
    }
}

fn fetch_one(url: &str, transport: &dyn SepTransport) -> Result<String, String> {
    let response = transport.get(detail_request(url))?;
    if response.status != 200 {
        return Err(format!("HTTP {}", response.status));
    }
    let content_type = response
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("Content-Type"))
        .map(|(_, value)| value.as_str());
    let (_, charset) = content_type_parts(content_type);
    if let Some(charset) = charset {
        if charset != "utf-8" && charset != "utf8" {
            return Err(format!("不支持课程详情字符集: {charset}"));
        }
    }
    // 对位 InputStreamReader 的坏字节替换；完整安排仍由核心解析器验证。
    Ok(String::from_utf8_lossy(&response.body).into_owned())
}

/// 只从网格提取请求 URL，避免组合源标记或详情正文里的链接触发额外抓取。
fn split_source(source: &str) -> Result<(String, BTreeMap<String, String>), String> {
    let mut grid = String::new();
    let mut cached = BTreeMap::new();
    let mut rest = source;
    while let Some(start) = rest.find(ucas::DETAIL_MARKER_OPEN) {
        let before = &rest[..start];
        if before.contains(ucas::DETAIL_MARKER_CLOSE) {
            return Err(INCOMPLETE_DETAIL.to_string());
        }
        grid.push_str(before);
        let section = &rest[start + ucas::DETAIL_MARKER_OPEN.len()..];
        let (url, section) = section
            .split_once("-->")
            .ok_or_else(|| INCOMPLETE_DETAIL.to_string())?;
        let (html, tail) = section
            .split_once(ucas::DETAIL_MARKER_CLOSE)
            .ok_or_else(|| INCOMPLETE_DETAIL.to_string())?;
        if url.is_empty()
            || html.contains(ucas::DETAIL_MARKER_OPEN)
            || ucas::parse_detail_pages(html).is_empty()
        {
            return Err(INCOMPLETE_DETAIL.to_string());
        }
        if let Some(previous) = cached.insert(url.to_string(), html.to_string()) {
            if previous != html {
                return Err(INCOMPLETE_DETAIL.to_string());
            }
        }
        rest = tail;
    }
    if rest.contains(ucas::DETAIL_MARKER_CLOSE) {
        return Err(INCOMPLETE_DETAIL.to_string());
    }
    grid.push_str(rest);
    Ok((grid, cached))
}

/// UCAS 免登录详情 GET。构造本身没有网络副作用，不接入 SEP/WebView Cookie jar。
#[derive(Debug, Default, Clone, Copy)]
pub struct ReqwestUcasDetailTransport;

fn request_builder(
    request: &SepTransportRequest,
) -> Result<reqwest::blocking::RequestBuilder, String> {
    let redirects = if request.follow_redirects {
        reqwest::redirect::Policy::default()
    } else {
        reqwest::redirect::Policy::none()
    };
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(request.connect_timeout)
        .timeout(None)
        .redirect(redirects)
        // reqwest 默认会为重定向生成 Referer；Android 此通路没有设置该头。
        .referer(false)
        .build()
        .map_err(|err| err.to_string())?;
    let mut builder = client.get(&request.url).timeout(request.read_timeout);
    for (name, value) in &request.headers {
        builder = builder.header(name.as_str(), value.as_str());
    }
    Ok(builder)
}

impl SepTransport for ReqwestUcasDetailTransport {
    fn get(&self, request: SepTransportRequest) -> Result<SepTransportResponse, String> {
        let response = request_builder(&request)?
            .send()
            .map_err(|err| err.to_string())?;
        let status = response.status().as_u16();
        // Android 在读正文前检查 code；错误响应不读取、也不交给解析器。
        if status != 200 {
            return Ok(SepTransportResponse {
                status,
                headers: Vec::new(),
                body: Vec::new(),
            });
        }
        let headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                value
                    .to_str()
                    .ok()
                    .map(|value| (name.as_str().to_string(), value.to_string()))
            })
            .collect();
        let body = response.bytes().map_err(|err| err.to_string())?.to_vec();
        Ok(SepTransportResponse {
            status,
            headers,
            body,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    use super::*;

    const URL: &str = "https://xkcts.ucas.ac.cn:8443/course/coursetime/101";
    const OTHER_URL: &str = "https://xkcts.ucas.ac.cn:8443/course/coursetime/102";
    const DETAIL: &str = r#"<div class="mc-body"><p>课程名称：课程甲</p><table>
<tr><th>上课时间</th><td>星期一： 第1、2、3节。</td></tr>
<tr><th>上课地点</th><td>教学楼甲101</td></tr>
<tr><th>上课周次</th><td>1、3、6</td></tr>
<tr><th>上课时间</th><td>星期二： 第5、6节。</td></tr>
<tr><th>上课地点</th><td>不在网格内的教室</td></tr>
<tr><th>上课周次</th><td>1-8</td></tr></table></div>"#;

    /// 仅返回预置响应；意外多取一页直接失败，永远不会回退到真实网络。
    struct FakeTransport {
        requests: RefCell<Vec<SepTransportRequest>>,
        replies: RefCell<VecDeque<Result<SepTransportResponse, String>>>,
    }

    impl FakeTransport {
        fn new(replies: Vec<Result<SepTransportResponse, String>>) -> Self {
            Self {
                requests: RefCell::new(Vec::new()),
                replies: RefCell::new(replies.into()),
            }
        }
    }

    impl SepTransport for FakeTransport {
        fn get(&self, request: SepTransportRequest) -> Result<SepTransportResponse, String> {
            self.requests.borrow_mut().push(request);
            self.replies
                .borrow_mut()
                .pop_front()
                .expect("unexpected HTTP request; fake transport never uses the network")
        }
    }

    fn response(status: u16, html: &str) -> Result<SepTransportResponse, String> {
        Ok(SepTransportResponse {
            status,
            headers: vec![(
                "Content-Type".to_string(),
                "text/html; charset=UTF-8".to_string(),
            )],
            body: html.as_bytes().to_vec(),
        })
    }

    fn grid(url: &str) -> String {
        format!(
            r#"<html><title>个人课表</title><table><thead><tr>
<th>节次/星期</th><th>星期一</th></tr></thead><tbody>
<tr><th>1</th><td><a href="{url}">课程甲</a></td></tr>
<tr><th>2</th><td><a href="{url}">课程甲</a></td></tr>
</tbody></table></html>"#
        )
    }

    #[test]
    fn requests_core_urls_once_with_android_headers_and_timeouts() {
        let source = format!(
            r#"<a href="/course/coursetime/101">甲</a>
<a href="{OTHER_URL}">乙</a><a href="{OTHER_URL}">乙</a>
<a href="/course/coursetime/101">甲</a>"#
        );
        let http = FakeTransport::new(vec![response(200, DETAIL), response(200, DETAIL)]);
        let combined = enrich_with_transport(&source, &http).unwrap();
        let requests = http.requests.borrow();
        assert_eq!(requests.len(), 2);
        // 核心层先收集绝对 URL，再收集相对 URL，各自去重保序。
        assert_eq!(requests[0].url, OTHER_URL);
        assert_eq!(requests[1].url, URL);
        for request in requests.iter() {
            assert_eq!(
                request.headers,
                vec![("User-Agent".to_string(), USER_AGENT.to_string())]
            );
            assert_eq!(request.webview_user_agent, None);
            assert_eq!(request.connect_timeout, Duration::from_secs(10));
            assert_eq!(request.read_timeout, Duration::from_secs(10));
            assert!(request.follow_redirects);
        }
        assert!(combined.starts_with(&source));
        assert_eq!(ucas::detail_sections(&combined).len(), 2);
    }

    #[test]
    fn builds_production_get_without_sending_it() {
        let request = request_builder(&detail_request(URL))
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(request.method(), reqwest::Method::GET);
        assert_eq!(request.url().as_str(), URL);
        assert_eq!(request.headers()[reqwest::header::USER_AGENT], USER_AGENT);
        assert!(!request.headers().contains_key(reqwest::header::REFERER));
        assert!(!request.headers().contains_key(reqwest::header::COOKIE));
        assert_eq!(request.timeout().copied(), Some(READ_TIMEOUT));
    }

    #[test]
    fn merges_weeks_and_room_without_adding_detail_only_nodes_or_days() {
        let source = grid(URL);
        assert!(ucas::generate(&source).is_empty());
        let http = FakeTransport::new(vec![response(200, DETAIL)]);
        let combined = enrich_with_transport(&source, &http).unwrap();
        let courses = ucas::generate(&combined);
        assert_eq!(courses.len(), 2);
        for course in &courses {
            assert_eq!(course.name, "课程甲");
            assert_eq!(course.room, "教学楼甲101");
            assert_eq!(course.day, 1);
            assert_eq!((course.start_node, course.end_node), (1, 2));
        }
        assert_eq!(
            courses
                .iter()
                .map(|c| (c.start_week, c.end_week, c.course_type))
                .collect::<Vec<_>>(),
            vec![(1, 3, ucas::TYPE_ODD), (6, 6, ucas::TYPE_DEFAULT)]
        );
        assert_eq!(http.requests.borrow().len(), 1);
    }

    #[test]
    fn no_detail_urls_leaves_source_unchanged_without_http() {
        let http = FakeTransport::new(Vec::new());
        for source in ["<html>空课表</html>", r#"{"courseTimeList":[]}"#] {
            assert_eq!(enrich_with_transport(source, &http).unwrap(), source);
        }
        assert!(http.requests.borrow().is_empty());
    }

    #[test]
    fn complete_source_is_preserved_and_enrichment_is_idempotent() {
        let first = FakeTransport::new(vec![response(200, DETAIL)]);
        let combined = enrich_with_transport(&grid(URL), &first).unwrap();
        let never_http = FakeTransport::new(Vec::new());
        assert_eq!(
            enrich_with_transport(&combined, &never_http).unwrap(),
            combined
        );
        assert_eq!(
            enrich_with_transport(&combined, &never_http).unwrap(),
            combined
        );
        assert!(never_http.requests.borrow().is_empty());
    }

    #[test]
    fn partial_source_only_fetches_missing_url_and_keeps_one_section_per_url() {
        let source = format!(r#"{}<a href="{OTHER_URL}">课程甲</a>"#, grid(URL));
        let partial = ucas::combine(&source, &[(URL.to_string(), DETAIL.to_string())]);
        let http = FakeTransport::new(vec![response(200, DETAIL)]);
        let combined = enrich_with_transport(&partial, &http).unwrap();
        let requests = http.requests.borrow();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].url, OTHER_URL);
        assert_eq!(ucas::detail_sections(&combined).len(), 2);
        assert!(combined.starts_with(&source));
        let never_http = FakeTransport::new(Vec::new());
        assert_eq!(
            enrich_with_transport(&combined, &never_http).unwrap(),
            combined
        );
    }

    #[test]
    fn detail_body_links_do_not_trigger_new_requests() {
        let detail = format!(r#"{DETAIL}<a href="{OTHER_URL}">其他课程</a>"#);
        let combined = ucas::combine(&grid(URL), &[(URL.to_string(), detail)]);
        let http = FakeTransport::new(Vec::new());
        assert_eq!(enrich_with_transport(&combined, &http).unwrap(), combined);
        assert!(http.requests.borrow().is_empty());
    }

    #[test]
    fn more_than_fifty_details_fails_before_any_http() {
        let source: String = (1..=51)
            .map(|id| format!(r#"<a href="/course/coursetime/{id}">课</a>"#))
            .collect();
        let http = FakeTransport::new(Vec::new());
        assert_eq!(
            enrich_with_transport(&source, &http),
            Err("课程详情数量超过单次导入上限，无法完整导入".to_string())
        );
        assert!(http.requests.borrow().is_empty());
    }

    #[test]
    fn rejects_every_non_200_even_with_valid_detail_body() {
        for status in [201, 204, 302, 401, 403, 404, 500] {
            let http = FakeTransport::new(vec![response(status, DETAIL)]);
            assert_eq!(
                enrich_with_transport(&grid(URL), &http),
                Err(format!("HTTP {status}"))
            );
            assert_eq!(http.requests.borrow().len(), 1);
        }
    }

    #[test]
    fn connection_and_read_failures_propagate_without_empty_success() {
        for error in [
            "connect timed out",
            "body read timed out",
            "connection reset",
        ] {
            let http = FakeTransport::new(vec![Err(error.to_string())]);
            assert_eq!(
                enrich_with_transport(&grid(URL), &http),
                Err(error.to_string())
            );
            assert_eq!(http.requests.borrow().len(), 1);
        }
    }

    #[test]
    fn later_failure_returns_no_partial_combination_and_stops_fetching() {
        let source = format!(
            r#"<a href="{URL}">甲</a><a href="{OTHER_URL}">乙</a>
<a href="/course/coursetime/103">丙</a>"#
        );
        let http = FakeTransport::new(vec![response(200, DETAIL), Err("read failed".to_string())]);
        assert_eq!(
            enrich_with_transport(&source, &http),
            Err("read failed".to_string())
        );
        assert_eq!(http.requests.borrow().len(), 2);
    }

    #[test]
    fn login_empty_and_incomplete_detail_pages_fail_integrity_validation() {
        for body in [
            "",
            "<html><form>登录</form></html>",
            "<p>课程名称：课程甲</p>",
            "<p>课程名称：课程甲</p><table><tr><th>上课时间</th><td>星期一：第1节。</td></tr></table>",
        ] {
            let http = FakeTransport::new(vec![response(200, body)]);
            assert_eq!(
                enrich_with_transport(&grid(URL), &http),
                Err(INCOMPLETE_DETAIL.to_string())
            );
        }
    }

    #[test]
    fn broken_cached_sections_fail_without_refetch_or_partial_success() {
        let source = grid(URL);
        for combined in [
            format!("{source}{}{URL}-->\n{DETAIL}", ucas::DETAIL_MARKER_OPEN),
            format!("{source}{}{URL}", ucas::DETAIL_MARKER_OPEN),
            ucas::combine(&source, &[(URL.to_string(), "<p>登录</p>".to_string())]),
        ] {
            let http = FakeTransport::new(Vec::new());
            assert_eq!(
                enrich_with_transport(&combined, &http),
                Err(INCOMPLETE_DETAIL.to_string())
            );
            assert!(http.requests.borrow().is_empty());
        }
    }

    #[test]
    fn defaults_to_utf8_and_recognizes_content_type_header_case() {
        for headers in [
            Vec::new(),
            vec![(
                "content-type".to_string(),
                "text/html; charset=utf8".to_string(),
            )],
        ] {
            let http = FakeTransport::new(vec![Ok(SepTransportResponse {
                status: 200,
                headers,
                body: DETAIL.as_bytes().to_vec(),
            })]);
            let combined = enrich_with_transport(&grid(URL), &http).unwrap();
            assert_eq!(ucas::generate(&combined).len(), 2);
        }
    }

    #[test]
    fn unsupported_declared_charset_fails_explicitly() {
        let http = FakeTransport::new(vec![Ok(SepTransportResponse {
            status: 200,
            headers: vec![(
                "Content-Type".to_string(),
                "text/html; charset=GB18030".to_string(),
            )],
            body: DETAIL.as_bytes().to_vec(),
        })]);
        assert_eq!(
            enrich_with_transport(&grid(URL), &http),
            Err("不支持课程详情字符集: gb18030".to_string())
        );
    }
}
