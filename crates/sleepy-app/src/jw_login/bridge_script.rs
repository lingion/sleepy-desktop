//! M-071 批次 A — `__sleepyBridge` 常驻桥初始化脚本 + IPC 消息纯解析。
//!
//! 基线对位 (b356e2349, `JwWebViewLoginScreen.kt:992,2558-2570`):
//! 安卓用 `addJavascriptInterface(WiseduBridge(...), "__sleepyBridge")` 把一个
//! 常驻 JS 全局对象挂到页面上, 页面可在任意时刻异步调用其上的三个方法
//! `onWiseduResult(json)` / `onSgInteraction(json)` / `onSgInteractionAcknowledged(json)`。
//! wry 没有 `addJavascriptInterface` 对位, 本批用 `with_initialization_script`
//! 在 `document_start` 阶段注入等价的 `window.__sleepyBridge` 对象, 其三个方法
//! 内部转调 `window.ipc.postMessage(JSON.stringify({kind, payload}))`,
//! 宿主侧用 `with_ipc_handler` 接住后经 [`parse_bridge_ipc_message`] 纯函数
//! 分流成 [`BridgeIpcMessage`] 三个变体, 不在本文件内碰任何 `JwFetchRuntime`
//! 状态机 (留给批次 C/D)。
//!
//! 三个回调名字与对象名字必须与安卓逐字节一致, 页面侧抓取脚本
//! (`crates/sleepy-app/src/host/jw_fetch.rs` 的 `scopeJwFetchScript`) 和
//! sg_asset 协议脚本 (`window.SleepySgShim`) 都硬编码调用这三个名字。

/// 常驻桥对象名 (安卓 `addJavascriptInterface` 的第二个参数)。
pub const BRIDGE_OBJECT_NAME: &str = "__sleepyBridge";

/// 三个回调方法名, 逐字节对位安卓 `WiseduBridge` 的 `@JavascriptInterface` 方法。
pub const CALLBACK_WISEDU_RESULT: &str = "onWiseduResult";
pub const CALLBACK_SG_INTERACTION: &str = "onSgInteraction";
pub const CALLBACK_SG_INTERACTION_ACKNOWLEDGED: &str = "onSgInteractionAcknowledged";

/// `with_initialization_script` 注入脚本: 在 `document_start` 阶段挂
/// `window.__sleepyBridge`, 三个方法各自把 `{kind, payload}` 经
/// `window.ipc.postMessage` 送回宿主。`kind` 取值即三个回调名字本身,
/// [`parse_bridge_ipc_message`] 按该字符串分流。
pub const SLEEPY_BRIDGE_INIT_JS: &str = concat!(
    "(function(){",
    "function post(kind, payload){",
    "window.ipc.postMessage(JSON.stringify({kind: kind, payload: payload}));",
    "}",
    "window.__sleepyBridge = {",
    "onWiseduResult: function(json){ post('onWiseduResult', json); },",
    "onSgInteraction: function(json){ post('onSgInteraction', json); },",
    "onSgInteractionAcknowledged: function(json){ post('onSgInteractionAcknowledged', json); }",
    "};",
    "})();"
);

/// 分流后的桥 IPC 消息 (纯数据, 对应 [`LoginShellEvent`] 的三个新变体)。
///
/// [`LoginShellEvent`]: crate::jw_login::shell::LoginShellEvent
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeIpcMessage {
    /// 对位安卓 `onWiseduResult(json)`。
    WiseduResult(String),
    /// 对位安卓 `onSgInteraction(json)`。
    SgInteraction(String),
    /// 对位安卓 `onSgInteractionAcknowledged(json)`。
    SgInteractionAcknowledged(String),
}

/// 解析 `with_ipc_handler` 收到的原始消息体 (期望形如
/// `{"kind": "...", "payload": "..."}` 的 JSON 字符串), 按 `kind` 分流成
/// [`BridgeIpcMessage`]; 非法 JSON、缺字段、`kind` 不识别均返回 `None`
/// (宿主侧静默丢弃, 不 panic — 对位安卓 `handleWiseduResult` 等的防御式写法)。
pub fn parse_bridge_ipc_message(raw: &str) -> Option<BridgeIpcMessage> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    let kind = value.get("kind")?.as_str()?;
    let payload = value.get("payload")?.as_str()?.to_string();
    match kind {
        CALLBACK_WISEDU_RESULT => Some(BridgeIpcMessage::WiseduResult(payload)),
        CALLBACK_SG_INTERACTION => Some(BridgeIpcMessage::SgInteraction(payload)),
        CALLBACK_SG_INTERACTION_ACKNOWLEDGED => {
            Some(BridgeIpcMessage::SgInteractionAcknowledged(payload))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wisedu_result() {
        let raw = r#"{"kind":"onWiseduResult","payload":"{\"ok\":true}"}"#;
        assert_eq!(
            parse_bridge_ipc_message(raw),
            Some(BridgeIpcMessage::WiseduResult("{\"ok\":true}".to_string()))
        );
    }

    #[test]
    fn parses_sg_interaction() {
        let raw = r#"{"kind":"onSgInteraction","payload":"{\"type\":\"alert\"}"}"#;
        assert_eq!(
            parse_bridge_ipc_message(raw),
            Some(BridgeIpcMessage::SgInteraction(
                "{\"type\":\"alert\"}".to_string()
            ))
        );
    }

    #[test]
    fn parses_sg_interaction_acknowledged() {
        let raw = r#"{"kind":"onSgInteractionAcknowledged","payload":"{\"id\":1}"}"#;
        assert_eq!(
            parse_bridge_ipc_message(raw),
            Some(BridgeIpcMessage::SgInteractionAcknowledged(
                "{\"id\":1}".to_string()
            ))
        );
    }

    #[test]
    fn unknown_kind_is_none() {
        let raw = r#"{"kind":"onSomethingElse","payload":"{}"}"#;
        assert_eq!(parse_bridge_ipc_message(raw), None);
    }

    #[test]
    fn missing_payload_field_is_none() {
        let raw = r#"{"kind":"onWiseduResult"}"#;
        assert_eq!(parse_bridge_ipc_message(raw), None);
    }

    #[test]
    fn missing_kind_field_is_none() {
        let raw = r#"{"payload":"{}"}"#;
        assert_eq!(parse_bridge_ipc_message(raw), None);
    }

    #[test]
    fn non_json_text_is_none() {
        let raw = "not json at all";
        assert_eq!(parse_bridge_ipc_message(raw), None);
    }
}
