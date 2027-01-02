//! host-runtime 义务 11: 教务抓取运行时装配 (sg-bridge 宿主面)。
//! 基线(b356e2349) JwWebViewLoginScreen.kt:
//! - :417-427 evaluateFetchWithTimeout: cancelCapture → budget.begin →
//!   sgAsset 时 sgSessionId=captureId + interaction.beginSession →
//!   evaluate(sgAsset ? 原脚本 : scopeJwFetchScript) → scheduleFetchTimeout。
//! - :223-238 scheduleFetchTimeout: remainingMs null 即停; 延迟
//!   max(remaining,1); 到点 left==0 → cancelCapture +
//!   CONTAINER_EMPTY_AFTER_DELAY 报错; left>0 → 重排; null → 静默终止。
//! - :196-212 cancelCapture: budget.cancel + interaction.cancelSession +
//!   shim cancelSession(JSONObject.quote(sessionId)) 注入。
//! - :877-881 onWaitingChanged: setWaiting; !waiting 重排超时。
//!   桌面缝: WebView.postDelayed → 宿主帧 tick 驱动的到期表(基线定时器
//!   可叠, 每个到期回调独立判预算); evaluate 产物返回给宿主在真实 wry
//!   WebView 执行(本机禁 WebView, CI 冒烟); shim 取消脚本经
//!   take_pending_scripts 交宿主注入, quote 消费 orgjson 安卓生产面单点。

use sleepy_jw::catalog::School;
use sleepy_jw::parsers::sg_bridge::interaction::SgInteraction;

use crate::host::jw_fetch::{scope_jw_fetch_script, JwFetchBudget};
use crate::jw_login::frames::{FrameCaptureResult, FrameCaptureStatus};
use crate::render::strings::{resolve_string, resolve_string_locale};

/// sleepy-jw interaction.rs 的 ack.error 缺省兜底字面量(与基线
/// jw_fetch_format_error 资源中文取值逐字一致), 宿主侧据此识别缺省态。
const SG_INTERACTION_FALLBACK_ERROR_TEXT_ZH: &str = "抓取返回格式异常";

/// 抓取报错产物 (基线 onCaptureError(result, hint) 双参)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JwCaptureError {
    pub result: FrameCaptureResult,
    pub hint: String,
}

impl JwCaptureError {
    /// onCaptureError(FrameCaptureResult(status=UNKNOWN, hint), hint) 对位。
    pub fn unknown(hint: &str) -> Self {
        Self::bare(FrameCaptureStatus::Unknown, hint)
    }

    fn bare(status: FrameCaptureStatus, hint: &str) -> Self {
        Self {
            result: FrameCaptureResult {
                selected_frame_path: None,
                html: String::new(),
                matched_anchors: Vec::new(),
                course_count: 0,
                status,
                blocked_frames: Vec::new(),
                retry_count: 0,
                max_depth_reached: 0,
                skipped_frames: Vec::new(),
                diagnostic_hint: hint.to_owned(),
                all_frames: Vec::new(),
            },
            hint: hint.to_owned(),
        }
    }
}

/// 抓取运行时: 预算 + sg 交互会话 + 超时到期表 + 待注入脚本队列。
pub struct JwFetchRuntime<F: Fn() -> i64 + Clone> {
    now: F,
    budget: JwFetchBudget<F>,
    school: School,
    sg_session_id: Option<String>,
    interaction: SgInteraction,
    /// (到期毫秒, captureId) — postDelayed 对位, 可叠。
    timers: Vec<(i64, String)>,
    pending_scripts: Vec<String>,
    waiting_seen: usize,
    /// currentUrl(:158): 导航回调回写, handleWiseduResult chaoxing-share 判型消费。
    current_url: String,
    /// sgAdapterChoice(:180): 会话内适配器选择, 信封 adapter 键与 url 改判消费。
    sg_adapter_choice: Option<sleepy_jw::parsers::sg_bridge::SchoolEntry>,
}

impl<F: Fn() -> i64 + Clone> JwFetchRuntime<F> {
    pub fn new(now: F, school: School) -> Self {
        let current_url = school.url.clone();
        Self {
            budget: JwFetchBudget::new(now.clone()),
            now,
            school,
            sg_session_id: None,
            interaction: SgInteraction::new(),
            timers: Vec::new(),
            pending_scripts: Vec::new(),
            waiting_seen: 0,
            current_url,
            sg_adapter_choice: None,
        }
    }

    /// onNavigationUrlChanged(:869-871): currentUrl 回写。
    pub fn set_current_url(&mut self, url: &str) {
        self.current_url = url.to_owned();
    }

    pub fn current_url(&self) -> &str {
        &self.current_url
    }

    /// sgAdapterChoice 会话内选择(:216-221 chooseSgAdapter 回调对位)。
    pub fn set_sg_adapter_choice(
        &mut self,
        adapter: Option<sleepy_jw::parsers::sg_bridge::SchoolEntry>,
    ) {
        self.sg_adapter_choice = adapter;
    }

    pub fn sg_adapter_choice(&self) -> Option<&sleepy_jw::parsers::sg_bridge::SchoolEntry> {
        self.sg_adapter_choice.as_ref()
    }

    /// handleWiseduResult 过门清会话(:290 sgSessionId=null), 不发 shim 脚本。
    pub(crate) fn clear_sg_session(&mut self) {
        self.sg_session_id = None;
    }

    pub fn school(&self) -> &School {
        &self.school
    }

    pub fn budget(&self) -> &JwFetchBudget<F> {
        &self.budget
    }

    pub fn budget_mut(&mut self) -> &mut JwFetchBudget<F> {
        &mut self.budget
    }

    pub fn sg_session_id(&self) -> Option<&str> {
        self.sg_session_id.as_deref()
    }

    pub fn sg_interaction(&self) -> &SgInteraction {
        &self.interaction
    }

    pub fn sg_interaction_mut(&mut self) -> &mut SgInteraction {
        &mut self.interaction
    }

    /// G06-18d: S/interaction.rs:141-147(sleepy-jw 纯 CPU 层, 无字符串资源
    /// 访问) 在 ack.error 为空白时写死安卓基线(A67-68)资源键
    /// jw_fetch_format_error 对应的中文字面量 "抓取返回格式异常",
    /// 未走字符串资源机制。该键的解析归宿主层单点(见本文件顶部
    /// resolve_string 引用), 故在宿主侧识别该已知缺省字面量并换成随
    /// 当前语言环境解析的字符串资源取值; 真实脚本回传的错误文案原样
    /// 透传, 不做资源替换。
    pub fn sg_interaction_error_text(&self) -> String {
        let raw = self.interaction.error_text();
        if raw == SG_INTERACTION_FALLBACK_ERROR_TEXT_ZH {
            resolve_string("jw_fetch_format_error")
        } else {
            raw.to_owned()
        }
    }

    /// 原生交互由登录页当前语言绘制，不依赖线程上的缺省语言。
    pub fn sg_interaction_error_text_for_locale(&self, locale: &str) -> String {
        let raw = self.interaction.error_text();
        if raw == SG_INTERACTION_FALLBACK_ERROR_TEXT_ZH {
            resolve_string_locale("jw_fetch_format_error", locale)
        } else {
            raw.to_owned()
        }
    }

    /// evaluateFetchWithTimeout(:417-427)。返回应 evaluate 的脚本,
    /// 真实 WebView 执行归宿主/CI。
    pub fn evaluate_fetch_with_timeout(
        &mut self,
        js: &str,
        timeout_ms: i64,
        capture_id: &str,
        sg_asset: bool,
    ) -> String {
        self.cancel_capture();
        self.budget.begin(capture_id, timeout_ms);
        if sg_asset {
            self.sg_session_id = Some(capture_id.to_owned());
            self.interaction.begin_session(capture_id);
        }
        let script = if sg_asset {
            js.to_owned()
        } else {
            scope_jw_fetch_script(js, capture_id)
        };
        self.schedule_fetch_timeout(capture_id);
        script
    }

    /// cancelCapture(:196-212)。shim 取消脚本入待注入队列。
    pub fn cancel_capture(&mut self) {
        self.budget.cancel();
        self.interaction.cancel_session();
        if let Some(id) = self.sg_session_id.take() {
            let quoted = sleepy_jw::orgjson::android_quote(&id);
            self.pending_scripts.push(format!(
                "window.SleepySgShim && window.SleepySgShim.cancelSession({quoted});"
            ));
        }
    }

    /// scheduleFetchTimeout(:223-238) 登记面: null 即停, max(remaining,1)。
    fn schedule_fetch_timeout(&mut self, id: &str) {
        if let Some(remaining) = self.budget.remaining_ms(id) {
            self.timers
                .push(((self.now)() + remaining.max(1), id.to_owned()));
        }
    }

    /// 宿主帧 tick: 到期回调逐个执行(postDelayed 回调体对位)。
    /// left==0 → cancelCapture + 超时报错(首个); left>0 → 重排; null → 终止。
    pub fn tick(&mut self) -> Option<JwCaptureError> {
        let now = (self.now)();
        let mut due: Vec<(i64, String)> = Vec::new();
        let mut future: Vec<(i64, String)> = Vec::new();
        for (at, id) in self.timers.drain(..) {
            if at <= now {
                due.push((at, id));
            } else {
                future.push((at, id));
            }
        }
        self.timers = future;
        due.sort_by_key(|(at, _)| *at);
        let mut error = None;
        for (_, id) in due {
            match self.budget.remaining_ms(&id) {
                Some(0) => {
                    self.cancel_capture();
                    if error.is_none() {
                        let msg = resolve_string("jw_fetch_timeout");
                        error = Some(JwCaptureError::bare(
                            FrameCaptureStatus::ContainerEmptyAfterDelay,
                            &msg,
                        ));
                    }
                }
                Some(_) => self.schedule_fetch_timeout(&id),
                None => {}
            }
        }
        error
    }

    /// onWaitingChanged(:877-881): setWaiting; !waiting 重排超时。
    pub fn set_waiting(&mut self, waiting: bool) {
        if let Some(id) = self.budget.capture_id().map(str::to_owned) {
            self.budget.set_waiting(&id, waiting);
            if !waiting {
                self.schedule_fetch_timeout(&id);
            }
        }
    }

    /// 交互层 waiting_log 增量消费 (onWaitingChanged 回调的帧驱动对位;
    /// SgInteraction 回调是 fn 指针无法捕获宿主, 以日志增量等价接线)。
    pub fn drain_waiting_changes(&mut self) {
        while self.waiting_seen < self.interaction.waiting_log().len() {
            let waiting = self.interaction.waiting_log()[self.waiting_seen];
            self.waiting_seen += 1;
            self.set_waiting(waiting);
        }
    }

    /// 待注入脚本取走 (宿主 drain 后在真实 WebView evaluate)。
    pub fn take_pending_scripts(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pending_scripts)
    }
}
