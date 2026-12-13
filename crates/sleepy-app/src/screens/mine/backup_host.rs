//! host-runtime 义务 8: WebDavError 公共错误面宿主消费。
//! 基线 BackupScreen.kt:95-113 showWebDavError(error: Throwable):
//! is WebDavFailure → kind 八条文案(HTTP_STATUS 取 statusCode ?: 0),
//! else → webdav_error_generic(values-zh-rCN strings.xml:459 逐字)。
//! core 公共面 sleepy_core::backup::webdav::WebDavError{Failure, Io}:
//! Failure 经 failure() 取分类 + 状态码; Io = readLimited(:269-283) 响应体
//! IOException 原样外抛路径, 基线 catch(Exception) 落入 else → generic。
//! 文案单点仍走 backup_form::webdav_error_message(screens-4 已锁),
//! 本层只做 core 错误面 → 已锁文案面的桥接, 禁复制文案表。

use sleepy_core::backup::webdav::{WebDavError, WebDavFailureKind as CoreKind};

use super::backup_form::{webdav_error_message, WebDavFailureKind};

/// core kind → screens-4 已锁 UI 镜像(变体一一对应)。
fn app_kind(kind: CoreKind) -> WebDavFailureKind {
    match kind {
        CoreKind::InvalidConfiguration => WebDavFailureKind::InvalidConfiguration,
        CoreKind::HttpsRequired => WebDavFailureKind::HttpsRequired,
        CoreKind::Authentication => WebDavFailureKind::Authentication,
        CoreKind::Forbidden => WebDavFailureKind::Forbidden,
        CoreKind::HttpStatus => WebDavFailureKind::HttpStatus,
        CoreKind::FileTooLarge => WebDavFailureKind::FileTooLarge,
        CoreKind::InvalidResponse => WebDavFailureKind::InvalidResponse,
        CoreKind::Network => WebDavFailureKind::Network,
    }
}

/// Toast 文案决策(:95-113)。Failure → kind 映射; Io → generic。
/// HTTP_STATUS 状态码 u16 → i32(基线 Int 槽), None 走 ?: 0。
pub fn webdav_error_toast(error: &WebDavError) -> String {
    match error.failure() {
        Some(failure) => webdav_error_message(
            app_kind(failure.kind),
            failure.status_code.map(|code| i32::from(code)),
        ),
        None => crate::render::strings::resolve_string("webdav_error_generic"),
    }
}