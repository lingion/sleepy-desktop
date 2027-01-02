//! host-runtime 义务 8: WebDavError 公共错误面宿主消费。
//! 基线 BackupScreen.kt:95-113 showWebDavError(error: Throwable):
//! is WebDavFailure → 按 kind 映射八条文案(HTTP_STATUS 取 statusCode ?: 0),
//! else → webdav_error_generic(values-zh-rCN strings.xml:459 逐字)。
//! core 公共面 WebDavError{Failure, Io} (sleepy-core/src/backup/webdav.rs):
//! Failure 走 failure() 分类, Io(readLimited 响应体 IOException 原样外抛路径)
//! 对位基线 else 分支 → generic 文案。
//! 守卫常量真源切 sleepy_core::backup::{MAX_BACKUP_BYTES, MAX_XML_BYTES}
//! (WebDavClient.kt:286-287), backup_form 禁私藏数值副本。

use sleepy_app::screens::mine::backup_form::{
    upload_size_failure, webdav_error_message, xml_content_length_failure, WebDavFailureKind,
    WebDavGuards,
};
use sleepy_app::screens::mine::backup_host::webdav_error_toast;
use sleepy_core::backup::webdav::WebDavError;
use sleepy_core::backup::{WebDavFailure, MAX_BACKUP_BYTES, MAX_XML_BYTES};

#[test]
fn failure_branch_maps_all_eight_core_kinds_through_locked_message_table() {
    use sleepy_core::backup::WebDavFailureKind as CoreKind;
    let cases = [
        (
            CoreKind::InvalidConfiguration,
            WebDavFailureKind::InvalidConfiguration,
        ),
        (CoreKind::HttpsRequired, WebDavFailureKind::HttpsRequired),
        (CoreKind::Authentication, WebDavFailureKind::Authentication),
        (CoreKind::Forbidden, WebDavFailureKind::Forbidden),
        (CoreKind::HttpStatus, WebDavFailureKind::HttpStatus),
        (CoreKind::FileTooLarge, WebDavFailureKind::FileTooLarge),
        (
            CoreKind::InvalidResponse,
            WebDavFailureKind::InvalidResponse,
        ),
        (CoreKind::Network, WebDavFailureKind::Network),
    ];
    for (core_kind, app_kind) in cases {
        let error = WebDavError::Failure(WebDavFailure::new(core_kind, None));
        assert_eq!(
            webdav_error_toast(&error),
            webdav_error_message(app_kind, None)
        );
    }
}

#[test]
fn failure_http_status_keeps_status_code_and_none_falls_to_zero() {
    use sleepy_core::backup::WebDavFailureKind as CoreKind;
    let with_code = WebDavError::Failure(WebDavFailure::new(CoreKind::HttpStatus, Some(503)));
    assert_eq!(
        webdav_error_toast(&with_code),
        "服务器返回错误（HTTP 503）。"
    );
    let no_code = WebDavError::Failure(WebDavFailure::new(CoreKind::HttpStatus, None));
    assert_eq!(webdav_error_toast(&no_code), "服务器返回错误（HTTP 0）。");
}

#[test]
fn io_branch_shows_generic_message_verbatim_not_network_text() {
    let error = WebDavError::Io(std::io::Error::new(
        std::io::ErrorKind::BrokenPipe,
        "body read",
    ));
    let toast = webdav_error_toast(&error);
    assert_eq!(toast, "WebDAV 操作失败，请检查配置后重试。");
    assert_eq!(
        toast,
        sleepy_app::render::strings::resolve_string("webdav_error_generic")
    );
    assert_ne!(
        toast,
        webdav_error_message(WebDavFailureKind::Network, None)
    );
}

#[test]
fn guards_core_defaults_consume_core_constants_not_private_copies() {
    let g = WebDavGuards::core_defaults();
    assert_eq!(g.max_backup_bytes, MAX_BACKUP_BYTES);
    assert_eq!(g.max_xml_bytes, MAX_XML_BYTES);
    assert_eq!(g.max_backup_bytes, 100 * 1024 * 1024);
    assert_eq!(g.max_xml_bytes, 2 * 1024 * 1024);
    // 边界语义与已锁模型一致: > 才拒, == 放行; XML -1 未知放行。
    assert_eq!(upload_size_failure(MAX_BACKUP_BYTES, &g), None);
    assert_eq!(
        upload_size_failure(MAX_BACKUP_BYTES + 1, &g),
        Some(WebDavFailureKind::FileTooLarge)
    );
    assert_eq!(xml_content_length_failure(MAX_XML_BYTES as i64, &g), None);
    assert_eq!(
        xml_content_length_failure(MAX_XML_BYTES as i64 + 1, &g),
        Some(WebDavFailureKind::InvalidResponse)
    );
    assert_eq!(xml_content_length_failure(-1, &g), None);
}

#[test]
fn strings_single_point_resolves_webdav_error_generic_verbatim() {
    assert_eq!(
        sleepy_app::render::strings::resolve_string("webdav_error_generic"),
        "WebDAV 操作失败，请检查配置后重试。"
    );
}
