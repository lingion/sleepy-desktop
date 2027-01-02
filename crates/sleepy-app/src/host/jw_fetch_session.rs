//! M-071 批次 C — 宿主主循环状态机 `JwFetchSession`。
//!
//! 把 `JwFetchRuntime` 与 `SgInteraction`(经 `runtime.sg_interaction_mut()`)
//! 归集到一个会话对象里, 提供 [`JwFetchSession::on_shell_event`] 把批次 A
//! 新增的三个 `LoginShellEvent` 桥事件变体(`WiseduResult`/`SgInteraction`/
//! `SgInteractionAcknowledged`)分流到已有纯逻辑
//! (`JwFetchRuntime::handle_wisedu_result`、`SgInteraction::handle_request`、
//! `SgInteraction::handle_acknowledged`), 提供 [`JwFetchSession::tick`]
//! 推进到期表, 并把两处脚本来源(`take_pending_scripts` 的 shim 取消脚本 +
//! `SgInteraction::scripts()` 的交互回灌脚本增量)合并成统一的待注入脚本
//! 列表。时间来源沿用 `JwFetchRuntime` 已有的可注入 `Fn() -> i64` 时钟,
//! 本文件不创建任何真实 WebView, 全部用假事件与假时钟单测
//! (对位安卓 `JwWebViewLoginScreen.kt` 里 `WiseduBridge` 三个回调的宿主
//! 处理: `handleWiseduResult`/`sgInteraction?.handleRequest`/
//! `sgInteraction?.handleAcknowledged`, 批次 A 事件进口的消费端)。

use crate::host::jw_fetch_runtime::{JwCaptureError, JwFetchRuntime};
use crate::host::jw_wisedu::WiseduOutcome;
use crate::jw_login::shell::LoginShellEvent;

pub use crate::host::jw_wisedu::WiseduCapture;

/// `on_shell_event`/`tick` 的统一产物: 会话动作 + 本轮新增待注入脚本
/// (调用方把 `scripts` 逐条经命令通道 evaluate 到真实 WebView)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JwFetchSessionEffect {
    pub action: JwFetchSessionAction,
    pub scripts: Vec<String>,
}

impl JwFetchSessionEffect {
    fn none() -> Self {
        Self {
            action: JwFetchSessionAction::None,
            scripts: Vec::new(),
        }
    }
}

/// `on_shell_event` 分流出的会话动作 (对位 `WiseduOutcome` 三分支;
/// 非桥事件统一落 `None`, 与基线 `complete()` 未过门的迟到结果
/// — 即旧 `captureId` 的 `onWiseduResult` — 静默丢弃同一取值)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JwFetchSessionAction {
    /// 非桥事件, 或迟到/不过门的 `onWiseduResult`(基线 :288 静默)。
    None,
    Captured(WiseduCapture),
    Error(JwCaptureError),
}

/// 归集 `JwFetchRuntime`(含其持有的 `SgInteraction`)的会话对象。
pub struct JwFetchSession<F: Fn() -> i64 + Clone> {
    runtime: JwFetchRuntime<F>,
    /// `SgInteraction::scripts()` 是只增不减的累计列表(非队列), 本字段
    /// 记已读到的长度, 每次收尾只取新增切片 — 对位 `take_pending_scripts`
    /// 取走语义, 不重复下发同一条回灌脚本。
    scripts_seen: usize,
}

impl<F: Fn() -> i64 + Clone> JwFetchSession<F> {
    pub fn new(runtime: JwFetchRuntime<F>) -> Self {
        Self {
            runtime,
            scripts_seen: 0,
        }
    }

    pub fn runtime(&self) -> &JwFetchRuntime<F> {
        &self.runtime
    }

    pub fn runtime_mut(&mut self) -> &mut JwFetchRuntime<F> {
        &mut self.runtime
    }

    /// 把一条 `LoginShellEvent` 分流给已有纯逻辑; 非三个桥事件变体
    /// (`UrlChanged`/`PageFinished`/`DownloadStarted`/`DownloadCompleted`/
    /// `FrameSnapshot`)在本批次(C)不消费, 原样产出空动作 + 空脚本
    /// (接线留给批次 D/E, 本方法对它们是纯粹的 no-op, 不改 runtime 状态)。
    pub fn on_shell_event(&mut self, event: &LoginShellEvent) -> JwFetchSessionEffect {
        let action = match event {
            LoginShellEvent::WiseduResult(json) => match self.runtime.handle_wisedu_result(json) {
                WiseduOutcome::Ignored => JwFetchSessionAction::None,
                WiseduOutcome::Captured(capture) => JwFetchSessionAction::Captured(capture),
                WiseduOutcome::Error(err) => JwFetchSessionAction::Error(err),
            },
            LoginShellEvent::SgInteraction(json) => {
                self.runtime.sg_interaction_mut().handle_request(json);
                JwFetchSessionAction::None
            }
            LoginShellEvent::SgInteractionAcknowledged(json) => {
                self.runtime.sg_interaction_mut().handle_acknowledged(json);
                JwFetchSessionAction::None
            }
            _ => return JwFetchSessionEffect::none(),
        };
        JwFetchSessionEffect {
            action,
            scripts: self.drain_scripts(),
        }
    }

    /// 宿主帧 tick: 推进 `JwFetchRuntime` 的到期表(对位安卓
    /// `postDelayed` 到期回调), 到期超时产出 `Error`; 会话已结束
    /// (无到期/无等待态变化/无新交互脚本)时产出空动作 + 空脚本, 不再
    /// 产出任何脚本 — `take_pending_scripts`/`scripts()` 增量在会话结束
    /// 后天然不再增长, 本方法不需要额外状态即满足"结束后不再产出脚本"。
    pub fn tick(&mut self) -> JwFetchSessionEffect {
        let action = match self.runtime.tick() {
            Some(err) => JwFetchSessionAction::Error(err),
            None => JwFetchSessionAction::None,
        };
        JwFetchSessionEffect {
            action,
            scripts: self.drain_scripts(),
        }
    }

    /// 统一收尾: 先 `drain_waiting_changes()`(消费 `SgInteraction.waiting_log()`
    /// 增量, 驱动 `set_waiting`/到期表重排 — 对位安卓 `onWaitingChanged`),
    /// 再合并 `take_pending_scripts()`(shim 取消脚本, 时序上先于交互脚本,
    /// 对位基线 `cancelCapture` 早于页面后续交互回灌)与
    /// `sg_interaction().scripts()` 的未读增量(交互回灌脚本, 按产生顺序)。
    fn drain_scripts(&mut self) -> Vec<String> {
        self.runtime.drain_waiting_changes();
        let mut scripts = self.runtime.take_pending_scripts();
        let all = self.runtime.sg_interaction().scripts();
        if self.scripts_seen < all.len() {
            scripts.extend(all[self.scripts_seen..].iter().cloned());
            self.scripts_seen = all.len();
        }
        scripts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sleepy_jw::catalog::School;

    fn fake_school() -> School {
        School {
            url: "https://jw.example.edu.cn/".to_string(),
            ..School::default()
        }
    }

    fn session_with_clock(
        now: impl Fn() -> i64 + Clone + 'static,
    ) -> JwFetchSession<impl Fn() -> i64 + Clone> {
        JwFetchSession::new(JwFetchRuntime::new(now, fake_school()))
    }

    fn captured_wisedu_json(capture_id: &str) -> String {
        format!(r#"{{"ok":true,"captureId":"{capture_id}","data":"<html></html>","periods":[]}}"#)
    }

    #[test]
    fn wisedu_result_success_produces_captured_action() {
        let mut session = session_with_clock(|| 0);
        session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-1", false);
        let effect = session.on_shell_event(&LoginShellEvent::WiseduResult(captured_wisedu_json(
            "cap-1",
        )));
        assert!(matches!(effect.action, JwFetchSessionAction::Captured(_)));
        assert!(effect.scripts.is_empty());
    }

    #[test]
    fn wisedu_result_failure_produces_error_action() {
        let mut session = session_with_clock(|| 0);
        session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-1", false);
        let json = r#"{"ok":false,"captureId":"cap-1","err":"boom"}"#;
        let effect = session.on_shell_event(&LoginShellEvent::WiseduResult(json.to_string()));
        assert!(matches!(effect.action, JwFetchSessionAction::Error(_)));
    }

    #[test]
    fn stale_capture_id_is_ignored() {
        let mut session = session_with_clock(|| 0);
        session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-current", false);
        // 迟到的旧 captureId 结果: budget.complete 不过门 → 静默 Ignored。
        let effect = session.on_shell_event(&LoginShellEvent::WiseduResult(captured_wisedu_json(
            "cap-old",
        )));
        assert_eq!(effect.action, JwFetchSessionAction::None);
        assert!(effect.scripts.is_empty());
    }

    #[test]
    fn sg_interaction_question_and_answer_round_trip() {
        let mut session = session_with_clock(|| 0);
        session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-sg", true);
        let request = r#"{"sessionId":"cap-sg","requestId":1,"kind":"alert","title":"t","content":"c","confirmText":"ok","tip":"","defaultText":"","items":[]}"#;
        let ask = session.on_shell_event(&LoginShellEvent::SgInteraction(request.to_string()));
        assert_eq!(ask.action, JwFetchSessionAction::None);
        assert!(
            session.runtime().sg_interaction().dialog_showing(),
            "入队的交互请求应立即展示"
        );

        session.runtime_mut().sg_interaction_mut().click_positive();
        let ack = r#"{"sessionId":"cap-sg","requestId":1}"#;
        let answered =
            session.on_shell_event(&LoginShellEvent::SgInteractionAcknowledged(ack.to_string()));
        assert_eq!(answered.action, JwFetchSessionAction::None);
        assert!(
            !answered.scripts.is_empty(),
            "确认回执后应产出待注入的回灌脚本"
        );
    }

    #[test]
    fn non_bridge_event_is_noop() {
        let mut session = session_with_clock(|| 0);
        let effect = session.on_shell_event(&LoginShellEvent::PageFinished(
            "https://jw.example.edu.cn/".to_string(),
        ));
        assert_eq!(effect, JwFetchSessionEffect::none());
    }

    #[test]
    fn tick_before_timeout_is_noop() {
        let mut session = session_with_clock(|| 0);
        session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-1", false);
        let effect = session.tick();
        assert_eq!(effect.action, JwFetchSessionAction::None);
    }

    #[test]
    fn tick_after_timeout_produces_error_and_cancel_script() {
        use std::cell::Cell;
        use std::rc::Rc;

        let now = Rc::new(Cell::new(0_i64));
        let now_clone = now.clone();
        let mut session = session_with_clock(move || now_clone.get());
        session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 1000, "cap-sg", true);
        now.set(5000);
        let effect = session.tick();
        assert!(matches!(effect.action, JwFetchSessionAction::Error(_)));
        assert!(
            effect.scripts.iter().any(|s| s.contains("cancelSession")),
            "超时应产出 shim 取消脚本"
        );
    }

    #[test]
    fn no_scripts_after_session_ends() {
        let mut session = session_with_clock(|| 0);
        session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-1", false);
        session.on_shell_event(&LoginShellEvent::WiseduResult(captured_wisedu_json(
            "cap-1",
        )));
        // 会话已结束(complete 过门并清空), 再 tick 不应产出任何脚本。
        let effect = session.tick();
        assert_eq!(effect, JwFetchSessionEffect::none());
    }
}
