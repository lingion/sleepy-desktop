//! WebDavClientTest.kt 直译 + 守卫逐分支反例 (基线 b356e2349, WebDavClient.kt)。
//! 网络零外联: mock transport 注入, 守卫断言在请求构造层。
//! 失败消息格式逐字: "WebDAV request failed: KIND" / "WebDAV request failed: KIND (code)"。

use std::collections::VecDeque;
use std::io::{self, Read};
use std::sync::Mutex;

use sleepy_core::backup::webdav::{
    DavRequest, DavResponse, WebDavClient, WebDavConfig, WebDavError, WebDavFailureKind,
    WebDavTransport, MAX_BACKUP_BYTES, MAX_XML_BYTES,
};

#[derive(Debug, Clone)]
struct RecordedRequest {
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    body: Option<Vec<u8>>,
}

impl RecordedRequest {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

struct MockResponse {
    status: u16,
    content_length: Option<u64>,
    body: Box<dyn Read + Send>,
}

impl MockResponse {
    fn new(status: u16, body: impl Into<Vec<u8>>) -> Self {
        let body = body.into();
        Self {
            status,
            content_length: Some(body.len() as u64),
            body: Box::new(io::Cursor::new(body)),
        }
    }
    fn streamed(status: u16, body: Box<dyn Read + Send>) -> Self {
        Self {
            status,
            content_length: None,
            body,
        }
    }
    fn with_length(status: u16, declared: u64, body: impl Into<Vec<u8>>) -> Self {
        let body = body.into();
        Self {
            status,
            content_length: Some(declared),
            body: Box::new(io::Cursor::new(body)),
        }
    }
}

#[derive(Default)]
struct MockTransport {
    requests: Mutex<Vec<RecordedRequest>>,
    responses: Mutex<VecDeque<MockResponse>>,
}

impl MockTransport {
    fn enqueue(&self, response: MockResponse) {
        self.responses.lock().unwrap().push_back(response);
    }
    fn requests(&self) -> Vec<RecordedRequest> {
        self.requests.lock().unwrap().clone()
    }
    fn request_count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}

impl WebDavTransport for MockTransport {
    fn execute(&self, request: &DavRequest) -> io::Result<DavResponse> {
        self.requests.lock().unwrap().push(RecordedRequest {
            method: request.method.clone(),
            url: request.url.to_string(),
            headers: request.headers.clone(),
            body: request.body.clone(),
        });
        let response = self
            .responses
            .lock()
            .unwrap()
            .pop_front()
            .ok_or_else(|| io::Error::other("mock queue exhausted"))?;
        Ok(DavResponse {
            status: response.status,
            content_length: response.content_length,
            body: response.body,
        })
    }
}

/// 先吐一段字节再抛 IO 错误的响应体: 模拟响应流中断 (基线 readLimited 的 IOException 原样外抛)。
struct InterruptedBody {
    sent: bool,
}

impl Read for InterruptedBody {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if !self.sent {
            self.sent = true;
            let n = buf.len().min(4);
            buf[..n].fill(b'x');
            return Ok(n);
        }
        Err(io::Error::new(
            io::ErrorKind::ConnectionReset,
            "stream broke",
        ))
    }
}

struct NetworkFailTransport;

impl WebDavTransport for NetworkFailTransport {
    fn execute(&self, _request: &DavRequest) -> io::Result<DavResponse> {
        Err(io::Error::new(io::ErrorKind::ConnectionRefused, "boom"))
    }
}

fn config() -> WebDavConfig {
    WebDavConfig {
        server_url: "https://example.test/remote.php/dav/".into(),
        directory: "Sleepy/backups".into(),
        username: "alice".into(),
    }
}

fn client_with(responses: Vec<MockResponse>) -> WebDavClient<MockTransport> {
    let transport = MockTransport::default();
    for r in responses {
        transport.enqueue(r);
    }
    WebDavClient::new(transport)
}

fn collection_response(href: &str) -> String {
    format!(
        "<D:response>\n  <D:href>{href}</D:href>\n  <D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop>\n    <D:status>HTTP/1.1 200 OK</D:status>\n  </D:propstat>\n</D:response>"
    )
}

fn file_response(href: &str, modified: &str, size: &str) -> String {
    format!(
        "<D:response>\n  <D:href>{href}</D:href>\n  <D:propstat><D:prop><D:resourcetype/><D:getlastmodified>{modified}</D:getlastmodified>\n    <D:getcontentlength>{size}</D:getcontentlength></D:prop>\n    <D:status>HTTP/1.1 200 OK</D:status>\n  </D:propstat>\n</D:response>"
    )
}

fn multistatus(inner: &str) -> String {
    format!("<D:multistatus xmlns:D=\"DAV:\">{inner}</D:multistatus>")
}

const DIR: &str = "/remote.php/dav/Sleepy/backups";

// ── testConnection ──

#[test]
fn test_connection_creates_missing_folders_and_verifies_collection() {
    let client = client_with(vec![
        MockResponse::new(404, vec![]),
        MockResponse::new(201, vec![]),
        MockResponse::new(201, vec![]),
        MockResponse::new(207, multistatus(&collection_response(&format!("{DIR}/")))),
    ]);
    client.test_connection(&config(), "secret").unwrap();

    let requests = client.transport().requests();
    assert_eq!(requests.len(), 4);
    assert_eq!(requests[0].method, "PROPFIND");
    assert_eq!(requests[0].header("Depth"), Some("0"));
    assert_eq!(
        requests[0].header("Authorization"),
        Some("Basic YWxpY2U6c2VjcmV0") // Credentials.basic("alice","secret",UTF_8)
    );
    assert_eq!(requests[0].url, format!("https://example.test{DIR}"));
    assert_eq!(requests[0].header("Accept"), Some("application/xml"));
    assert_eq!(
        requests[0].header("Content-Type"),
        Some("application/xml; charset=utf-8")
    );
    assert!(requests[0].body.as_ref().unwrap().starts_with(b"<?xml"));
    assert_eq!(requests[1].method, "MKCOL");
    assert_eq!(
        requests[1].url,
        "https://example.test/remote.php/dav/Sleepy"
    );
    assert_eq!(requests[2].method, "MKCOL");
    assert_eq!(requests[2].url, format!("https://example.test{DIR}"));
    assert_eq!(requests[3].method, "PROPFIND");
    assert_eq!(requests[3].header("Depth"), Some("0"));
}

#[test]
fn test_connection_existing_collection_short_circuits_mkcol() {
    let client = client_with(vec![MockResponse::new(
        207,
        multistatus(&collection_response(DIR)), // 无尾斜杠同路径也认
    )]);
    client.test_connection(&config(), "secret").unwrap();
    assert_eq!(client.transport().request_count(), 1);
}

#[test]
fn test_connection_mkcol_405_is_tolerated() {
    let client = client_with(vec![
        MockResponse::new(404, vec![]),
        MockResponse::new(405, vec![]),
        MockResponse::new(405, vec![]),
        MockResponse::new(207, multistatus(&collection_response(&format!("{DIR}/")))),
    ]);
    client.test_connection(&config(), "secret").unwrap();
    assert_eq!(client.transport().request_count(), 4);
}

#[test]
fn test_connection_207_without_collection_entry_is_invalid_response() {
    let client = client_with(vec![MockResponse::new(
        207,
        multistatus(&file_response(
            &format!("{DIR}/x.sleepybackup"),
            "Sat, 14 Nov 2026 12:34:56 GMT",
            "4",
        )),
    )]);
    let err = client.test_connection(&config(), "secret").unwrap_err();
    assert_eq!(
        err.failure().unwrap().kind,
        WebDavFailureKind::InvalidResponse
    );
    assert_eq!(
        err.failure().unwrap().message(),
        "WebDAV request failed: INVALID_RESPONSE"
    );
}

#[test]
fn test_connection_verify_step_without_collection_is_invalid_response() {
    let client = client_with(vec![
        MockResponse::new(404, vec![]),
        MockResponse::new(201, vec![]),
        MockResponse::new(201, vec![]),
        MockResponse::new(207, multistatus("")),
    ]);
    let err = client.test_connection(&config(), "secret").unwrap_err();
    assert_eq!(
        err.failure().unwrap().kind,
        WebDavFailureKind::InvalidResponse
    );
}

#[test]
fn test_connection_unexpected_status_maps_http_status_with_code() {
    let client = client_with(vec![MockResponse::new(500, vec![])]);
    let err = client.test_connection(&config(), "secret").unwrap_err();
    assert_eq!(err.failure().unwrap().kind, WebDavFailureKind::HttpStatus);
    assert_eq!(err.failure().unwrap().status_code, Some(500));
    assert_eq!(
        err.failure().unwrap().message(),
        "WebDAV request failed: HTTP_STATUS (500)"
    );
}

#[test]
fn authentication_forbidden_and_payload_too_large_map_kinds() {
    for (code, kind, name) in [
        (401u16, WebDavFailureKind::Authentication, "AUTHENTICATION"),
        (403, WebDavFailureKind::Forbidden, "FORBIDDEN"),
        (413, WebDavFailureKind::FileTooLarge, "FILE_TOO_LARGE"),
    ] {
        let client = client_with(vec![MockResponse::new(code, vec![])]);
        let err = client.test_connection(&config(), "secret").unwrap_err();
        assert_eq!(err.failure().unwrap().kind, kind);
        assert_eq!(err.failure().unwrap().status_code, Some(code));
        assert_eq!(
            err.failure().unwrap().message(),
            format!("WebDAV request failed: {name} ({code})")
        );
    }
}

#[test]
fn redirect_status_is_not_followed_and_surfaces_http_status() {
    // followRedirects(false): 302 不追, 直接按非接受状态失败。
    let client = client_with(vec![MockResponse::new(302, vec![])]);
    let err = client.test_connection(&config(), "secret").unwrap_err();
    assert_eq!(err.failure().unwrap().kind, WebDavFailureKind::HttpStatus);
    assert_eq!(err.failure().unwrap().status_code, Some(302));
    assert_eq!(client.transport().request_count(), 1);
}

#[test]
fn transport_io_error_maps_network() {
    let client = WebDavClient::new(NetworkFailTransport);
    let err = client.test_connection(&config(), "secret").unwrap_err();
    assert_eq!(err.failure().unwrap().kind, WebDavFailureKind::Network);
    assert_eq!(
        err.failure().unwrap().message(),
        "WebDAV request failed: NETWORK"
    );
}

// ── 配置守卫: 全部在任何请求之前拒绝 ──

#[test]
fn plaintext_server_is_rejected_before_any_request() {
    let client = client_with(vec![]);
    let mut cfg = config();
    cfg.server_url = "http://example.test/dav".into();
    let err = client.test_connection(&cfg, "secret").unwrap_err();
    assert_eq!(
        err.failure().unwrap().kind,
        WebDavFailureKind::HttpsRequired
    );
    assert_eq!(
        err.failure().unwrap().message(),
        "WebDAV request failed: HTTPS_REQUIRED"
    );
    assert_eq!(client.transport().request_count(), 0);
}

#[test]
fn invalid_configuration_variants_rejected_before_any_request() {
    let bad_urls = [
        "not a url",
        "ftp://example.test/dav", // OkHttp toHttpUrlOrNull 只认 http/https
        "https://user:pass@example.test/dav", // URL 内嵌凭据
        "https://example.test/dav?x=1", // query
        "https://example.test/dav#frag", // fragment
        "   ",                    // trim 后空
    ];
    for url in bad_urls {
        let client = client_with(vec![]);
        let mut cfg = config();
        cfg.server_url = url.into();
        let err = client.test_connection(&cfg, "secret").unwrap_err();
        assert_eq!(
            err.failure().unwrap().kind,
            WebDavFailureKind::InvalidConfiguration,
            "url={url}"
        );
        assert_eq!(client.transport().request_count(), 0);
    }
}

#[test]
fn invalid_usernames_rejected_before_any_request() {
    for username in ["a:b", "a\u{0000}b", "a\u{007f}b", "a\u{009f}b"] {
        let client = client_with(vec![]);
        let mut cfg = config();
        cfg.username = username.into();
        let err = client.test_connection(&cfg, "secret").unwrap_err();
        assert_eq!(
            err.failure().unwrap().kind,
            WebDavFailureKind::InvalidConfiguration,
            "username={username:?}"
        );
        assert_eq!(client.transport().request_count(), 0);
    }
    // 空用户名 + 非空密码 → 拒绝
    let client = client_with(vec![]);
    let mut cfg = config();
    cfg.username = "  ".into();
    let err = client.test_connection(&cfg, "secret").unwrap_err();
    assert_eq!(
        err.failure().unwrap().kind,
        WebDavFailureKind::InvalidConfiguration
    );
    // 空用户名 + 空密码 → 匿名合法, 无 Authorization 头
    let client = client_with(vec![MockResponse::new(
        207,
        multistatus(&collection_response(DIR)),
    )]);
    let mut cfg = config();
    cfg.username = String::new();
    client.test_connection(&cfg, "").unwrap();
    assert!(client.transport().requests()[0]
        .header("Authorization")
        .is_none());
}

#[test]
fn username_is_trimmed_before_basic_auth() {
    let client = client_with(vec![MockResponse::new(
        207,
        multistatus(&collection_response(DIR)),
    )]);
    let mut cfg = config();
    cfg.username = "  alice  ".into();
    client.test_connection(&cfg, "secret").unwrap();
    assert_eq!(
        client.transport().requests()[0].header("Authorization"),
        Some("Basic YWxpY2U6c2VjcmV0")
    );
}

#[test]
fn invalid_directories_rejected_before_any_request() {
    for directory in [
        "",
        "/",
        "  ",
        "a//b",
        ".",
        "..",
        "a/./b",
        "a/../b",
        "/a/",
        "a/\u{0001}b",
    ] {
        let client = client_with(vec![]);
        let mut cfg = config();
        cfg.directory = directory.into();
        // "/a/" trim('/') 后合法; 只有真正非法项应拒绝
        let result = client.test_connection(&cfg, "secret");
        if directory == "/a/" {
            // 合法目录会走到网络层 (mock 队列空 → NETWORK), 证明未拦配置
            assert_eq!(
                result.unwrap_err().failure().unwrap().kind,
                WebDavFailureKind::Network
            );
        } else {
            assert_eq!(
                result.unwrap_err().failure().unwrap().kind,
                WebDavFailureKind::InvalidConfiguration,
                "directory={directory:?}"
            );
            assert_eq!(client.transport().request_count(), 0);
        }
    }
}

#[test]
fn server_url_path_and_directory_are_normalized_into_prefix_chain() {
    let client = client_with(vec![
        MockResponse::new(404, vec![]),
        MockResponse::new(201, vec![]),
        MockResponse::new(201, vec![]),
        MockResponse::new(207, multistatus(&collection_response("/dav/a/b/"))),
    ]);
    let cfg = WebDavConfig {
        server_url: "  https://example.test/dav///  ".into(),
        directory: "/a/b/".into(),
        username: String::new(),
    };
    client.test_connection(&cfg, "").unwrap();
    let requests = client.transport().requests();
    assert_eq!(requests[0].url, "https://example.test/dav/a/b");
    assert_eq!(requests[1].url, "https://example.test/dav/a");
    assert_eq!(requests[2].url, "https://example.test/dav/a/b");
}

#[test]
fn root_server_url_directory_prefixes_start_at_root() {
    let client = client_with(vec![
        MockResponse::new(404, vec![]),
        MockResponse::new(201, vec![]),
        MockResponse::new(207, multistatus(&collection_response("/Sleepy/"))),
    ]);
    let cfg = WebDavConfig {
        server_url: "https://example.test".into(),
        directory: "Sleepy".into(),
        username: String::new(),
    };
    client.test_connection(&cfg, "").unwrap();
    let requests = client.transport().requests();
    assert_eq!(requests[0].url, "https://example.test/Sleepy");
    assert_eq!(requests[1].url, "https://example.test/Sleepy");
}

// ── upload / list / download ──

#[test]
fn upload_list_and_download_use_only_safe_files_under_configured_directory() {
    let file_name = "sleepy-backup-20261114-123456-789.sleepybackup";
    let archive = vec![1u8, 2, 3, 4];
    let listing = multistatus(&format!(
        "{}{}{}{}",
        collection_response(&format!("{DIR}/")),
        file_response(
            &format!("{DIR}/{file_name}"),
            "Sat, 14 Nov 2026 12:34:56 GMT",
            "4"
        ),
        file_response(
            "https://other.example/steal.sleepybackup",
            "Sat, 14 Nov 2026 12:34:56 GMT",
            "4"
        ),
        file_response(
            "/outside/not-in-this-folder.sleepybackup",
            "Sat, 14 Nov 2026 12:34:56 GMT",
            "4"
        ),
    ));
    let client = client_with(vec![
        MockResponse::new(201, vec![]),
        MockResponse::new(207, listing),
        MockResponse::new(200, archive.clone()),
    ]);

    client
        .upload(&config(), "secret", file_name, &archive)
        .unwrap();
    let backups = client.list_backups(&config(), "secret").unwrap();
    let restored = client.download(&config(), "secret", file_name).unwrap();

    assert_eq!(
        backups
            .iter()
            .map(|b| b.file_name.as_str())
            .collect::<Vec<_>>(),
        vec![file_name]
    );
    assert_eq!(backups[0].size_bytes, 4);
    assert_eq!(restored, archive);

    let requests = client.transport().requests();
    assert_eq!(requests[0].method, "PUT");
    assert_eq!(
        requests[0].url,
        format!("https://example.test{DIR}/{file_name}")
    );
    assert_eq!(
        requests[0].header("Authorization"),
        Some("Basic YWxpY2U6c2VjcmV0")
    );
    assert_eq!(
        requests[0].header("Content-Type"),
        Some("application/octet-stream")
    );
    assert_eq!(requests[0].header("Accept"), Some("*/*"));
    assert_eq!(requests[0].body.as_deref(), Some(&archive[..]));
    assert_eq!(requests[1].method, "PROPFIND");
    assert_eq!(requests[1].header("Depth"), Some("1"));
    assert_eq!(requests[2].method, "GET");
    assert_eq!(
        requests[2].url,
        format!("https://example.test{DIR}/{file_name}")
    );
    assert!(requests[2].body.is_none());
}

#[test]
fn upload_accepts_200_201_204() {
    for code in [200u16, 201, 204] {
        let client = client_with(vec![MockResponse::new(code, vec![])]);
        client
            .upload(&config(), "secret", "a.sleepybackup", &[9])
            .unwrap();
    }
}

#[test]
fn remote_file_name_cannot_escape_backup_directory() {
    let client = client_with(vec![]);
    let err = client
        .download(&config(), "secret", "../other.zip")
        .unwrap_err();
    assert_eq!(
        err.failure().unwrap().kind,
        WebDavFailureKind::InvalidConfiguration
    );
    assert_eq!(client.transport().request_count(), 0);
}

#[test]
fn unsafe_file_names_rejected_for_upload_and_download() {
    let long_stem = "a".repeat(181);
    let bad_names = [
        "plain.zip".to_string(),
        "a/b.sleepybackup".to_string(),
        "a\\b.sleepybackup".to_string(),
        ".sleepybackup".to_string(), // 词干空
        format!("{long_stem}.sleepybackup"),
        "a b.sleepybackup".to_string(),
        "a\u{0000}.sleepybackup".to_string(),
        "中文.sleepybackup".to_string(),
    ];
    for name in bad_names {
        let client = client_with(vec![]);
        let err = client.upload(&config(), "secret", &name, &[1]).unwrap_err();
        assert_eq!(
            err.failure().unwrap().kind,
            WebDavFailureKind::InvalidConfiguration,
            "name={name:?}"
        );
        let err = client.download(&config(), "secret", &name).unwrap_err();
        assert_eq!(
            err.failure().unwrap().kind,
            WebDavFailureKind::InvalidConfiguration,
            "name={name:?}"
        );
        assert_eq!(client.transport().request_count(), 0);
    }
    // 后缀大小写不敏感 + 180 词干上限边界合法
    let max_stem = "b".repeat(180);
    let client = client_with(vec![MockResponse::new(204, vec![])]);
    client
        .upload(
            &config(),
            "secret",
            &format!("{max_stem}.SLEEPYBACKUP"),
            &[1],
        )
        .unwrap();
}

#[test]
fn upload_over_limit_is_file_too_large_before_any_request() {
    let client = client_with(vec![]);
    let bytes = vec![0u8; MAX_BACKUP_BYTES as usize + 1];
    let err = client
        .upload(&config(), "secret", "a.sleepybackup", &bytes)
        .unwrap_err();
    assert_eq!(err.failure().unwrap().kind, WebDavFailureKind::FileTooLarge);
    assert_eq!(
        err.failure().unwrap().message(),
        "WebDAV request failed: FILE_TOO_LARGE"
    );
    assert_eq!(client.transport().request_count(), 0);
    // 恰在限上合法
    let client = client_with(vec![MockResponse::new(204, vec![])]);
    let bytes = vec![0u8; MAX_BACKUP_BYTES as usize];
    client
        .upload(&config(), "secret", "a.sleepybackup", &bytes)
        .unwrap();
}

#[test]
fn download_declared_length_over_limit_is_file_too_large() {
    let client = client_with(vec![MockResponse::with_length(
        200,
        MAX_BACKUP_BYTES + 1,
        vec![1, 2, 3],
    )]);
    let err = client
        .download(&config(), "secret", "a.sleepybackup")
        .unwrap_err();
    assert_eq!(err.failure().unwrap().kind, WebDavFailureKind::FileTooLarge);
}

#[test]
fn download_stream_over_limit_is_file_too_large_even_without_content_length() {
    let reader = io::repeat(0).take(MAX_BACKUP_BYTES + 1);
    let client = client_with(vec![MockResponse::streamed(200, Box::new(reader))]);
    let err = client
        .download(&config(), "secret", "a.sleepybackup")
        .unwrap_err();
    assert_eq!(err.failure().unwrap().kind, WebDavFailureKind::FileTooLarge);
}

#[test]
fn download_stream_read_error_propagates_raw_io_not_network_failure() {
    // 基线 WebDavClient.kt:269-283 readLimited 的 IOException 从 download 直接外抛,
    // execute :149-154 只把请求发送期 IOException 包成 NETWORK; 响应体读取错误不包装。
    let client = client_with(vec![MockResponse::streamed(
        200,
        Box::new(InterruptedBody { sent: false }),
    )]);
    let err = client
        .download(&config(), "secret", "a.sleepybackup")
        .unwrap_err();
    match err {
        WebDavError::Io(io_err) => {
            assert_eq!(io_err.kind(), io::ErrorKind::ConnectionReset);
            assert_eq!(io_err.to_string(), "stream broke");
        }
        other => panic!("expected raw Io error, got {other:?}"),
    }
}

#[test]
fn xml_stream_read_error_propagates_raw_io_not_network_failure() {
    // bodyText 路径同口径: 207 响应体读取中断原样外抛 IOException, 不归 NETWORK。
    let client = client_with(vec![MockResponse::streamed(
        207,
        Box::new(InterruptedBody { sent: false }),
    )]);
    let err = client.test_connection(&config(), "secret").unwrap_err();
    match err {
        WebDavError::Io(io_err) => assert_eq!(io_err.kind(), io::ErrorKind::ConnectionReset),
        other => panic!("expected raw Io error, got {other:?}"),
    }
}

#[test]
fn download_requires_200() {
    let client = client_with(vec![MockResponse::new(206, vec![])]);
    let err = client
        .download(&config(), "secret", "a.sleepybackup")
        .unwrap_err();
    assert_eq!(err.failure().unwrap().kind, WebDavFailureKind::HttpStatus);
    assert_eq!(err.failure().unwrap().status_code, Some(206));
}

#[test]
fn xml_declared_length_over_limit_is_invalid_response() {
    let client = client_with(vec![MockResponse::with_length(
        207,
        MAX_XML_BYTES + 1,
        multistatus(&collection_response(DIR)),
    )]);
    let err = client.test_connection(&config(), "secret").unwrap_err();
    assert_eq!(
        err.failure().unwrap().kind,
        WebDavFailureKind::InvalidResponse
    );
}

#[test]
fn xml_stream_over_limit_is_file_too_large() {
    let reader = io::repeat(b' ').take(MAX_XML_BYTES + 1);
    let client = client_with(vec![MockResponse::streamed(207, Box::new(reader))]);
    let err = client.test_connection(&config(), "secret").unwrap_err();
    assert_eq!(err.failure().unwrap().kind, WebDavFailureKind::FileTooLarge);
}

#[test]
fn list_backups_filters_origin_directory_collections_and_unsafe_names() {
    let listing = multistatus(&format!(
        "{}{}{}{}{}{}",
        collection_response(&format!("{DIR}/")),
        collection_response(&format!("{DIR}/subdir")),
        file_response(
            &format!("{DIR}/ok.sleepybackup"),
            "Sat, 14 Nov 2026 12:34:56 GMT",
            "4"
        ),
        file_response(
            "https://other.example/steal.sleepybackup",
            "Sat, 14 Nov 2026 12:34:56 GMT",
            "4"
        ),
        file_response(
            "/outside/x.sleepybackup",
            "Sat, 14 Nov 2026 12:34:56 GMT",
            "4"
        ),
        file_response(
            &format!("{DIR}/bad name.sleepybackup"),
            "Sat, 14 Nov 2026 12:34:56 GMT",
            "4"
        ),
    ));
    let client = client_with(vec![MockResponse::new(207, listing)]);
    let backups = client.list_backups(&config(), "secret").unwrap();
    assert_eq!(
        backups
            .iter()
            .map(|b| b.file_name.as_str())
            .collect::<Vec<_>>(),
        vec!["ok.sleepybackup"]
    );
}

#[test]
fn list_backups_sorts_by_last_modified_descending_and_bad_timestamps_sink() {
    let listing = multistatus(&format!(
        "{}{}{}{}",
        file_response(
            &format!("{DIR}/old.sleepybackup"),
            "Fri, 13 Nov 2026 12:00:00 GMT",
            "1"
        ),
        file_response(
            &format!("{DIR}/new.sleepybackup"),
            "Sun, 15 Nov 2026 12:00:00 GMT",
            "2"
        ),
        file_response(&format!("{DIR}/bad.sleepybackup"), "not a date", "3"),
        file_response(
            &format!("{DIR}/mid.sleepybackup"),
            "Sat, 14 Nov 2026 12:34:56 GMT",
            "4"
        ),
    ));
    let client = client_with(vec![MockResponse::new(207, listing)]);
    let backups = client.list_backups(&config(), "secret").unwrap();
    assert_eq!(
        backups
            .iter()
            .map(|b| b.file_name.as_str())
            .collect::<Vec<_>>(),
        vec![
            "new.sleepybackup",
            "mid.sleepybackup",
            "old.sleepybackup",
            "bad.sleepybackup"
        ]
    );
    assert_eq!(backups[0].size_bytes, 2);
    assert_eq!(backups[0].last_modified, "Sun, 15 Nov 2026 12:00:00 GMT");
}

#[test]
fn list_backups_accepts_last_modified_without_weekday_prefix() {
    // 基线 WebDavClient.kt:257-258 用 RFC_1123_DATE_TIME: 星期前缀是可选字段,
    // "14 Nov 2026 12:34:56 GMT" 合法且必须参与排序; chrono RFC2822 公共入口拒绝该形态,
    // 会把这类时间戳归零沉底, 与安卓排序分歧。
    let listing = multistatus(&format!(
        "{}{}{}",
        file_response(
            &format!("{DIR}/no-weekday.sleepybackup"),
            "14 Nov 2026 12:34:56 GMT",
            "1"
        ),
        file_response(
            &format!("{DIR}/old.sleepybackup"),
            "Fri, 13 Nov 2026 12:00:00 GMT",
            "2"
        ),
        file_response(&format!("{DIR}/bad.sleepybackup"), "not a date", "3"),
    ));
    let client = client_with(vec![MockResponse::new(207, listing)]);
    let backups = client.list_backups(&config(), "secret").unwrap();
    assert_eq!(
        backups
            .iter()
            .map(|b| b.file_name.as_str())
            .collect::<Vec<_>>(),
        vec![
            "no-weekday.sleepybackup",
            "old.sleepybackup",
            "bad.sleepybackup"
        ]
    );
}

#[test]
fn list_backups_timestamp_forms_match_java_rfc1123() {
    // Java RFC_1123_DATE_TIME 探针实测 (jdk 17.0.18, /tmp/m1probe): 年份是字面值无 +2000 窗口
    // ("26" 解析为公元 26 年, millis 为负沉到最底); 时分秒各允许一位, 秒可省, 星期前缀可选;
    // GMT 与 ±HHMM 数字偏移之外一律拒绝 (EST/UT/注释/冒号偏移), 尾部空格与多余空白拒绝。
    // chrono RFC2822 会接受 EST/尾随空格并把两位年份套 2026 窗口, 这条锁真实分叉。
    let listing = multistatus(&format!(
        "{}{}{}{}{}{}{}{}{}{}",
        file_response(
            &format!("{DIR}/lowercase-gmt.sleepybackup"),
            "sat, 14 nov 2026 12:34:56 gmt",
            "1"
        ),
        file_response(
            &format!("{DIR}/no-seconds.sleepybackup"),
            "Sat, 14 Nov 2026 12:34 GMT",
            "2"
        ),
        file_response(
            &format!("{DIR}/short-time.sleepybackup"),
            "Sat, 14 Nov 2026 2:34:56 GMT",
            "3"
        ),
        file_response(
            &format!("{DIR}/two-digit-year.sleepybackup"),
            "14 Nov 26 12:34:56 GMT",
            "4"
        ),
        file_response(
            &format!("{DIR}/bad-est.sleepybackup"),
            "Sat, 14 Nov 2026 12:34:56 EST",
            "5"
        ),
        // 基线 :233 提取层 .text()?.trim(): 首尾空白在进 parse_timestamp 前已被裁掉, 合法。
        file_response(
            &format!("{DIR}/trimmed-trailing.sleepybackup"),
            "  Sat, 14 Nov 2026 12:34:56 GMT  ",
            "6"
        ),
        file_response(
            &format!("{DIR}/bad-weekday.sleepybackup"),
            "Mon, 14 Nov 2026 12:34:56 GMT",
            "7"
        ),
        file_response(
            &format!("{DIR}/bad-comment.sleepybackup"),
            "Sat, 14 Nov 2026 12:34:56 GMT (comment)",
            "8"
        ),
        file_response(
            &format!("{DIR}/bad-ut.sleepybackup"),
            "Sat, 14 Nov 2026 12:34:56 UT",
            "9"
        ),
        file_response(
            &format!("{DIR}/bad-colon-offset.sleepybackup"),
            "Sat, 14 Nov 2026 12:34:56 +08:00",
            "10"
        ),
    ));
    let client = client_with(vec![MockResponse::new(207, listing)]);
    let backups = client.list_backups(&config(), "secret").unwrap();
    // 期望顺序 (Java 口径): lowercase-gmt 与 trimmed-trailing 同值 1794659696000 (稳定排序按原序),
    // no-seconds 1794659640000, short-time 1794623696000; 五个非法形态归 0 按原序沉底;
    // two-digit-year 公元 26 年 millis 为负最底。
    assert_eq!(
        backups
            .iter()
            .map(|b| b.file_name.as_str())
            .collect::<Vec<_>>(),
        vec![
            "lowercase-gmt.sleepybackup",
            "trimmed-trailing.sleepybackup",
            "no-seconds.sleepybackup",
            "short-time.sleepybackup",
            "bad-est.sleepybackup",
            "bad-weekday.sleepybackup",
            "bad-comment.sleepybackup",
            "bad-ut.sleepybackup",
            "bad-colon-offset.sleepybackup",
            "two-digit-year.sleepybackup",
        ]
    );
}

#[test]
fn list_backups_timestamp_smart_resolution_matches_java() {
    // Java SMART 归整实测: 日超月末钳到月末 (31 Apr 归 30, 31 Feb 归 28), 24:00:00 翻次日零点,
    // 24:01 拒绝; 星期前缀在钳制后的日期上校验; 数字偏移小时上限 18 (+1800 合法, +1900 拒绝)。
    let listing = multistatus(&format!(
        "{}{}{}{}{}{}{}",
        file_response(
            &format!("{DIR}/midnight-roll.sleepybackup"),
            "14 Nov 2026 24:00:00 GMT",
            "1"
        ),
        file_response(
            &format!("{DIR}/offset-1800.sleepybackup"),
            "14 Nov 2026 12:34:56 +1800",
            "2"
        ),
        file_response(
            &format!("{DIR}/clamp-day.sleepybackup"),
            "31 Apr 2026 12:34:56 GMT",
            "3"
        ),
        file_response(
            &format!("{DIR}/sat-clamp.sleepybackup"),
            "Sat, 31 Feb 2026 12:34:56 GMT",
            "4"
        ),
        file_response(
            &format!("{DIR}/bad-offset-1900.sleepybackup"),
            "14 Nov 2026 12:34:56 +1900",
            "5"
        ),
        file_response(
            &format!("{DIR}/bad-hour24.sleepybackup"),
            "14 Nov 2026 24:01:00 GMT",
            "6"
        ),
        file_response(
            &format!("{DIR}/bad-weekday-clamped.sleepybackup"),
            "Tue, 31 Feb 2026 12:34:56 GMT",
            "7"
        ),
    ));
    let client = client_with(vec![MockResponse::new(207, listing)]);
    let backups = client.list_backups(&config(), "secret").unwrap();
    // midnight-roll 1794700800000, offset-1800 1794594896000, clamp-day 1777552496000,
    // sat-clamp 1772282096000; 三个非法形态归 0 按原序沉底。
    assert_eq!(
        backups
            .iter()
            .map(|b| b.file_name.as_str())
            .collect::<Vec<_>>(),
        vec![
            "midnight-roll.sleepybackup",
            "offset-1800.sleepybackup",
            "clamp-day.sleepybackup",
            "sat-clamp.sleepybackup",
            "bad-offset-1900.sleepybackup",
            "bad-hour24.sleepybackup",
            "bad-weekday-clamped.sleepybackup",
        ]
    );
}

#[test]
fn list_backups_timestamp_variable_width_digits_match_java() {
    // JDK 17.0.18 探针(修复批 B2 单元 1, core-6 D1 同族): RFC_1123 各数字段变宽 1..=9 位,
    // 前导零按数值归整("045"→45 分, "030"→30 秒, 九位前导零仍合法), 十位拒绝。
    // 旧实现 digits_at 消费全部数字再按 >9 位/超范围拒, 三位前导零形态被误杀。
    let listing = multistatus(&format!(
        "{}{}{}{}{}{}",
        file_response(
            &format!("{DIR}/three-digit-minute.sleepybackup"),
            "14 Nov 2026 12:045:30 GMT",
            "1"
        ),
        file_response(
            &format!("{DIR}/three-digit-second.sleepybackup"),
            "14 Nov 2026 12:45:030 GMT",
            "2"
        ),
        file_response(
            &format!("{DIR}/nine-digit-padded.sleepybackup"),
            "14 Nov 2026 12:000000045:000000030 GMT",
            "3"
        ),
        file_response(
            &format!("{DIR}/bad-ten-digit-minute.sleepybackup"),
            "14 Nov 2026 12:0000000045:30 GMT",
            "4"
        ),
        file_response(
            &format!("{DIR}/bad-minute-overflow.sleepybackup"),
            "14 Nov 2026 12:60:30 GMT",
            "5"
        ),
        file_response(
            &format!("{DIR}/anchor.sleepybackup"),
            "14 Nov 2026 12:45:29 GMT",
            "6"
        ),
    ));
    let client = client_with(vec![MockResponse::new(207, listing)]);
    let backups = client.list_backups(&config(), "secret").unwrap();
    // 前三个同毫秒 1794660330000 按原序稳定; anchor 1794660329000 次之; 两个非法归 0 沉底。
    assert_eq!(
        backups
            .iter()
            .map(|b| b.file_name.as_str())
            .collect::<Vec<_>>(),
        vec![
            "three-digit-minute.sleepybackup",
            "three-digit-second.sleepybackup",
            "nine-digit-padded.sleepybackup",
            "anchor.sleepybackup",
            "bad-ten-digit-minute.sleepybackup",
            "bad-minute-overflow.sleepybackup",
        ]
    );
}

#[test]
fn list_backups_invalid_size_falls_back_to_zero() {
    let listing = multistatus(&file_response(
        &format!("{DIR}/x.sleepybackup"),
        "Sat, 14 Nov 2026 12:34:56 GMT",
        "not-a-number",
    ));
    let client = client_with(vec![MockResponse::new(207, listing)]);
    let backups = client.list_backups(&config(), "secret").unwrap();
    assert_eq!(backups[0].size_bytes, 0);
}

#[test]
fn foreign_port_entry_is_rejected_but_default_port_is_same_origin() {
    let listing = multistatus(&format!(
        "{}{}",
        file_response(
            "https://example.test:8443/remote.php/dav/Sleepy/backups/evil.sleepybackup",
            "Sat, 14 Nov 2026 12:34:56 GMT",
            "1"
        ),
        file_response(
            "https://example.test:443/remote.php/dav/Sleepy/backups/ok.sleepybackup",
            "Sat, 14 Nov 2026 12:34:56 GMT",
            "2"
        ),
    ));
    let client = client_with(vec![MockResponse::new(207, listing)]);
    let backups = client.list_backups(&config(), "secret").unwrap();
    assert_eq!(
        backups
            .iter()
            .map(|b| b.file_name.as_str())
            .collect::<Vec<_>>(),
        vec!["ok.sleepybackup"]
    );
}

#[test]
fn http_scheme_entry_on_https_directory_is_rejected() {
    let listing = multistatus(&file_response(
        "http://example.test/remote.php/dav/Sleepy/backups/plain.sleepybackup",
        "Sat, 14 Nov 2026 12:34:56 GMT",
        "1",
    ));
    let client = client_with(vec![MockResponse::new(207, listing)]);
    let backups = client.list_backups(&config(), "secret").unwrap();
    assert!(backups.is_empty());
}

#[test]
fn response_without_href_is_skipped() {
    let listing = multistatus(
        "<D:response><D:propstat><D:prop><D:resourcetype/></D:prop></D:propstat></D:response>",
    );
    let client = client_with(vec![MockResponse::new(207, listing)]);
    let backups = client.list_backups(&config(), "secret").unwrap();
    assert!(backups.is_empty());
}

#[test]
fn file_name_is_percent_decoded_from_href() {
    let listing = multistatus(&file_response(
        &format!("{DIR}/a%20b.sleepybackup"),
        "Sat, 14 Nov 2026 12:34:56 GMT",
        "1",
    ));
    let client = client_with(vec![MockResponse::new(207, listing)]);
    let backups = client.list_backups(&config(), "secret").unwrap();
    // 解码后含空格 → 不安全名过滤 (安卓 pathSegments 已解码)
    assert!(backups.is_empty());
}

#[test]
fn percent_encoded_file_name_uploads_to_encoded_segment() {
    // 词干含 '.' '-' '_' 合法; 上传路径段与文件名一致
    let client = client_with(vec![MockResponse::new(201, vec![])]);
    client
        .upload(&config(), "secret", "a.b-c_d.sleepybackup", &[1])
        .unwrap();
    assert_eq!(
        client.transport().requests()[0].url,
        format!("https://example.test{DIR}/a.b-c_d.sleepybackup")
    );
}

#[test]
fn propfind_body_is_the_android_constant() {
    let client = client_with(vec![MockResponse::new(
        207,
        multistatus(&collection_response(DIR)),
    )]);
    client.test_connection(&config(), "secret").unwrap();
    let body = String::from_utf8(client.transport().requests()[0].body.clone().unwrap()).unwrap();
    assert_eq!(
        body,
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<d:propfind xmlns:d=\"DAV:\"><d:prop><d:resourcetype/><d:getlastmodified/><d:getcontentlength/></d:prop></d:propfind>"
    );
}

#[test]
fn mkcol_failure_maps_kind_and_stops_chain() {
    let client = client_with(vec![
        MockResponse::new(404, vec![]),
        MockResponse::new(403, vec![]),
    ]);
    let err = client.test_connection(&config(), "secret").unwrap_err();
    assert_eq!(err.failure().unwrap().kind, WebDavFailureKind::Forbidden);
    assert_eq!(client.transport().request_count(), 2);
}

#[test]
fn max_constants_match_android() {
    assert_eq!(MAX_BACKUP_BYTES, 100 * 1024 * 1024);
    assert_eq!(MAX_XML_BYTES, 2 * 1024 * 1024);
}
