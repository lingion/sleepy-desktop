//! JwSgAssetInteraction.kt(b356e2349)纯 CPU 移植 — 拾光异步交互状态机。
//!
//! 基线本类只传输用户答案(不执行来源 validator), 弹窗是 Android
//! AlertDialog; 桌面侧无 GUI, 以状态对象对位弹窗的显示面(输入文本/
//! 错误文本/选中项/确认键可用性), 队列、attempt、ack、取消与等待
//! 回调逐点照搬。平台面(真实控件渲染、Looper 投递、Activity 生命周期、
//! WebView 主线程/评估)不在本模块, 逐方法归报告缺口表。
//!
//! 输入解析走安卓生产面 org.json(AndroidValue::Object 插入序),
//! 脚本回灌格式与 eval::RespondValue 编码单点共用。

use std::collections::{HashSet, VecDeque};

use crate::orgjson::{android_array, android_object, AndroidValue};

use super::eval::RespondValue;
use super::quote;

/// 基线 :258 Kind。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Alert,
    Prompt,
    Selection,
}

/// 基线 :260-271 Request 数据类。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InteractionRequest {
    pub session_id: String,
    pub id: i64,
    pub kind: Kind,
    pub title: String,
    pub content: String,
    pub confirm_text: String,
    pub tip: String,
    pub default_text: String,
    pub items: Vec<String>,
    pub default_selected_index: Option<i32>,
}

/// 基线 :248-256 Active; generation 对位 Kotlin 引用相等(active === current)。
struct Active {
    request: InteractionRequest,
    input_text: Option<String>,
    error_text: String,
    error_visible: bool,
    selected_index: Option<i32>,
    attempt_id: i64,
    submitting: bool,
    generation: u64,
}

/// 基线 :25-34 状态容器; 回灌脚本与等待日志是本类可观察面。
pub struct SgInteraction {
    session_id: Option<String>,
    queue: VecDeque<InteractionRequest>,
    seen_requests: HashSet<i64>,
    active: Option<Active>,
    waiting: bool,
    generation: u64,
    waiting_log: Vec<bool>,
    scripts: Vec<String>,
    user_cancellations: usize,
    on_waiting_changed: fn(&mut SgInteraction, bool),
}

fn noop_waiting(_host: &mut SgInteraction, _waiting: bool) {}

impl SgInteraction {
    pub fn new() -> Self {
        Self::with_waiting_hook(noop_waiting)
    }

    /// 基线构造参数 onWaitingChanged(宿主恢复预算的回调);
    /// 回调可同步调用 cancelSession, 故以可重入函数指针对位。
    pub fn with_waiting_hook(on_waiting_changed: fn(&mut SgInteraction, bool)) -> Self {
        Self {
            session_id: None,
            queue: VecDeque::new(),
            seen_requests: HashSet::new(),
            active: None,
            waiting: false,
            generation: 0,
            waiting_log: Vec::new(),
            scripts: Vec::new(),
            user_cancellations: 0,
            on_waiting_changed,
        }
    }

    /// 基线 :36-41 beginSession: 非空白校验, 先取消旧会话再落新值。
    pub fn begin_session(&mut self, session_id: &str) {
        assert!(
            !crate::parsers::common::is_blank(session_id),
            "A session ID is required"
        );
        self.cancel_session();
        self.session_id = Some(session_id.to_string());
    }

    /// 基线 :43-49 handleRequest: 解析失败静默丢弃; 外会话/重复 id 丢弃;
    /// 入队后立即展示。
    pub fn handle_request(&mut self, json: &str) {
        let Some(request) = parse_request(json) else {
            return;
        };
        if Some(request.session_id.as_str()) != self.session_id.as_deref() {
            return;
        }
        if !self.seen_requests.insert(request.id) {
            return;
        }
        self.queue.push_back(request);
        self.show_next();
    }

    /// 基线 :51-75 handleAcknowledged: 只消费 active 且提交中的匹配 ack。
    pub fn handle_acknowledged(&mut self, json: &str) {
        let Some(current) = self.active.as_ref() else {
            return;
        };
        let Some(ack) = android_object(json) else {
            return;
        };
        let ack_session = as_string_opt(object_opt(&ack, "sessionId"));
        if ack_session != self.session_id {
            return;
        }
        if positive_id(object_opt(&ack, "requestId")) != Some(current.request.id)
            || positive_id(object_opt(&ack, "attemptId")) != Some(current.attempt_id)
            || !current.submitting
        {
            return;
        }
        match object_opt(&ack, "accepted") {
            Some(AndroidValue::Bool(true)) => {
                self.release_dialog();
                self.show_next();
            }
            Some(AndroidValue::Bool(false)) => {
                let active = self.active.as_mut().unwrap();
                active.submitting = false;
                active.error_text = as_string_opt(object_opt(&ack, "error"))
                    .filter(|text| !crate::parsers::common::is_blank(text))
                    .unwrap_or_else(|| "抓取返回格式异常".to_string());
                active.error_visible = true;
                self.update_controls();
                self.update_waiting();
            }
            _ => {}
        }
    }

    /// 基线 :77-94 cancelSession: 清会话/队列/去重, 释放弹窗,
    /// 等待态更新, 挂起项尽力回放(active 用 attempt+1, 队列用 1);
    /// 外部取消不回调 onSessionCancelled。
    pub fn cancel_session(&mut self) {
        let old_session = self.session_id.take();
        let mut pending: Vec<(InteractionRequest, i64)> = Vec::new();
        if let Some(active) = self.active.as_ref() {
            pending.push((active.request.clone(), active.attempt_id + 1));
        }
        for request in &self.queue {
            pending.push((request.clone(), 1));
        }
        self.queue.clear();
        self.seen_requests.clear();
        self.release_dialog();
        self.update_waiting();
        if old_session.is_some() {
            for (request, attempt) in pending {
                let value = if request.kind == Kind::Alert {
                    RespondValue::Bool(false)
                } else {
                    RespondValue::Null
                };
                self.reply(&request, attempt, value);
            }
        }
    }

    /// 基线 :96-178 showNext 的状态面: active 占用时不前移; 会话为空或
    /// 队列空只更新等待态; 其余按 kind 建 Active(平台控件面见报告)。
    fn show_next(&mut self) {
        if self.active.is_some() {
            return;
        }
        if self.session_id.is_none() {
            self.update_waiting();
            return;
        }
        let Some(request) = self.queue.pop_front() else {
            self.update_waiting();
            return;
        };
        let selected = request
            .default_selected_index
            .filter(|index| (0..request.items.len() as i32).contains(index));
        let input_text = if request.kind == Kind::Prompt {
            Some(request.default_text.clone())
        } else {
            None
        };
        self.generation += 1;
        self.active = Some(Active {
            request,
            input_text,
            error_text: String::new(),
            error_visible: false,
            selected_index: selected,
            attempt_id: 0,
            submitting: false,
            generation: self.generation,
        });
        self.update_waiting();
    }

    /// 基线 :180-200 submit: 身份/提交中/会话三重闸; attempt 递增,
    /// 等待回调返回后必须重新核对(恢复预算可同步取消)。
    fn submit(&mut self) {
        let Some(active) = self.active.as_ref() else {
            return;
        };
        if active.submitting
            || self.session_id.as_deref() != Some(active.request.session_id.as_str())
        {
            return;
        }
        let answer = match active.request.kind {
            Kind::Alert => RespondValue::Bool(true),
            // 基线 :184 `current.input?.text?.toString() ?: return`:
            // 无输入控件静默不提交, 不是提交空串。
            Kind::Prompt => match active.input_text.clone() {
                Some(text) => RespondValue::Text(text),
                None => return,
            },
            Kind::Selection => match active.selected_index {
                Some(index) if (0..active.request.items.len() as i32).contains(&index) => {
                    RespondValue::Int(index as i64)
                }
                _ => return,
            },
        };
        let generation = active.generation;
        let request = active.request.clone();
        {
            let active = self.active.as_mut().unwrap();
            active.attempt_id += 1;
            active.submitting = true;
            active.error_visible = false;
        }
        let attempt = self.active.as_ref().unwrap().attempt_id;
        self.update_controls();
        self.update_waiting();
        if self.active.as_ref().map(|a| a.generation) != Some(generation) {
            return;
        }
        if self.session_id.as_deref() != Some(request.session_id.as_str()) {
            return;
        }
        self.reply(&request, attempt, answer);
    }

    /// 基线 :202-213 reply: 脚本格式与值编码逐字节对位。
    fn reply(&mut self, request: &InteractionRequest, attempt_id: i64, value: RespondValue) {
        self.scripts.push(format!(
            "window.SleepySgShim.respond({},{},{},{});",
            quote(&request.session_id),
            request.id,
            attempt_id,
            value.encode()
        ));
    }

    /// 基线 :215-219 cancelFromDialog: 只有主动取消才回调宿主。
    fn cancel_from_dialog(&mut self) {
        if self.session_id.is_none() {
            return;
        }
        self.cancel_session();
        self.user_cancellations += 1;
    }

    /// 基线 :221-226 updateControls。
    fn update_controls(&self) {
        // 控件状态由状态对象承载: positive_enabled 见访问器。
    }

    /// 基线 :228-234 updateWaiting: 仅变化时通知。
    fn update_waiting(&mut self) {
        let next = self
            .active
            .as_ref()
            .map(|active| !active.submitting)
            .unwrap_or(false);
        if next != self.waiting {
            self.waiting = next;
            self.waiting_log.push(next);
            let hook = self.on_waiting_changed;
            hook(self, next);
        }
    }

    /// 基线 :236-246 releaseDialog: 清监听并关闭(平台监听面见报告)。
    fn release_dialog(&mut self) {
        if let Some(mut active) = self.active.take() {
            active.submitting = false;
        }
    }

    /// 确认键(基线 :167 BTN_POSITIVE → submit)。
    pub fn click_positive(&mut self) {
        self.submit();
    }

    /// 取消键(基线 :168 BTN_NEGATIVE → cancelFromDialog)。
    pub fn click_negative(&mut self) {
        self.cancel_from_dialog();
    }

    /// 单选列表点击(基线 :141-147): 提交中不改变选中项。
    pub fn click_item(&mut self, which: i32) {
        let Some(active) = self.active.as_mut() else {
            return;
        };
        if active.submitting {
            return;
        }
        active.selected_index = Some(which);
        active.error_visible = false;
    }

    /// 平台面: 弹窗未挂输入控件(基线 Active.input 为 EditText?,
    ///  inflate 失败/无输入框时为 null)。submit 对此必须静默不提交。
    pub fn detach_input_control(&mut self) {
        if let Some(active) = self.active.as_mut() {
            active.input_text = None;
        }
    }

    /// 输入框文本(基线 :124-129 EditText.setText 对位)。
    pub fn set_input_text(&mut self, text: &str) {
        if let Some(active) = self.active.as_mut() {
            if let Some(input) = active.input_text.as_mut() {
                *input = text.to_string();
            }
        }
    }

    /// 返回键/点击外部(基线 :164 onCancel → cancelFromDialog)。
    pub fn dialog_cancel(&mut self) {
        if self.active.is_some() {
            self.cancel_from_dialog();
        }
    }

    /// 弹窗自行 dismiss(基线 :165 onDismiss, active 已清时不动作)。
    pub fn dialog_dismiss(&mut self) {
        if self.active.is_some() {
            self.cancel_from_dialog();
        }
    }

    pub fn waiting_log(&self) -> &[bool] {
        &self.waiting_log
    }

    pub fn scripts(&self) -> &[String] {
        &self.scripts
    }

    pub fn user_cancellations(&self) -> usize {
        self.user_cancellations
    }

    pub fn dialog_showing(&self) -> bool {
        self.active.is_some()
    }

    pub fn active_request_id(&self) -> Option<i64> {
        self.active.as_ref().map(|active| active.request.id)
    }

    pub fn active_kind(&self) -> Option<Kind> {
        self.active.as_ref().map(|active| active.request.kind)
    }

    /// 桌面弹窗接线点: 当前待答请求的完整字段(标题/正文/items 等),
    /// 安卓侧弹窗直接持有 `Active.request`, 桌面没有常驻弹窗控件,
    /// 每帧据此现画(`render::sg_interaction_dialog::show_sg_interaction_
    /// dialog`)。
    pub fn active_request(&self) -> Option<&InteractionRequest> {
        self.active.as_ref().map(|active| &active.request)
    }

    pub fn checked_item(&self) -> i32 {
        self.active
            .as_ref()
            .and_then(|active| active.selected_index)
            .unwrap_or(-1)
    }

    pub fn positive_enabled(&self) -> bool {
        self.active
            .as_ref()
            .map(|active| {
                !active.submitting
                    && (active.request.kind != Kind::Selection || active.selected_index.is_some())
            })
            .unwrap_or(false)
    }

    pub fn error_text(&self) -> &str {
        self.active
            .as_ref()
            .map(|active| active.error_text.as_str())
            .unwrap_or("")
    }

    pub fn error_visible(&self) -> bool {
        self.active
            .as_ref()
            .map(|active| active.error_visible)
            .unwrap_or(false)
    }

    pub fn input_text(&self) -> Option<String> {
        self.active
            .as_ref()
            .and_then(|active| active.input_text.clone())
    }
}

impl Default for SgInteraction {
    fn default() -> Self {
        Self::new()
    }
}

/// JSONObject.opt(key): 缺键 → None; 其余原值(含 JavaNull 哨兵)。
fn object_opt<'a>(entries: &'a [(String, AndroidValue)], key: &str) -> Option<&'a AndroidValue> {
    entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// `opt(key) as? String`: 只有字符串类型通过, 其余(Kotlin 里 JSONObject.NULL
/// 或数字)一律 None。
fn as_string_opt(value: Option<&AndroidValue>) -> Option<String> {
    match value {
        Some(AndroidValue::Str(units)) => AndroidValue::Str(units.clone()).get_string(),
        _ => None,
    }
}

/// 基线 :301-303 positiveId: Number → toDouble, 有限、1..2^53-1 且整值。
fn positive_id(value: Option<&AndroidValue>) -> Option<i64> {
    let number = match value? {
        AndroidValue::Int(v) => *v as f64,
        AndroidValue::Long(v) => *v as f64,
        AndroidValue::Double(v) => *v,
        _ => return None,
    };
    if number.is_finite()
        && (1.0..=9_007_199_254_740_991.0).contains(&number)
        && number == (number as i64) as f64
    {
        Some(number as i64)
    } else {
        None
    }
}

/// 基线 :290-292 defaultSelectedIndex: Number → toDouble, 有限且整值 → toInt。
fn selected_index(value: Option<&AndroidValue>) -> Option<i32> {
    let number = match value? {
        AndroidValue::Int(v) => *v as f64,
        AndroidValue::Long(v) => *v as f64,
        AndroidValue::Double(v) => *v,
        _ => return None,
    };
    if number.is_finite() && number == (number as i32) as f64 {
        Some(number as i32)
    } else {
        None
    }
}

/// 基线 :273-297 Request.parse: runCatching 内任何异常一律 None。
fn parse_request(json: &str) -> Option<InteractionRequest> {
    let object = android_object(json)?;
    let session_id = as_string_opt(object_opt(&object, "sessionId"))
        .filter(|text| !crate::parsers::common::is_blank(text))?;
    let id = positive_id(object_opt(&object, "requestId"))?;
    let raw_kind = as_string_opt(object_opt(&object, "kind"))?;
    let kind = match raw_kind.as_str() {
        "alert" => Kind::Alert,
        "prompt" => Kind::Prompt,
        "singleSelection" | "selection" => Kind::Selection,
        _ => return None,
    };
    let items = if kind == Kind::Selection {
        let array = match object_opt(&object, "items") {
            Some(AndroidValue::Array(items)) => items.clone(),
            _ => {
                let text = as_string_opt(object_opt(&object, "itemsJsonString"))?;
                android_array(&text)?
            }
        };
        if array.is_empty() {
            return None;
        }
        let mut names = Vec::with_capacity(array.len());
        for item in &array {
            match item {
                AndroidValue::Str(units) => {
                    names.push(AndroidValue::Str(units.clone()).get_string()?)
                }
                _ => return None,
            }
        }
        names
    } else {
        Vec::new()
    };
    Some(InteractionRequest {
        session_id,
        id,
        kind,
        title: as_string_opt(object_opt(&object, "title")).unwrap_or_default(),
        content: as_string_opt(object_opt(&object, "content")).unwrap_or_default(),
        confirm_text: as_string_opt(object_opt(&object, "confirmText")).unwrap_or_default(),
        tip: as_string_opt(object_opt(&object, "tip")).unwrap_or_default(),
        default_text: as_string_opt(object_opt(&object, "defaultText")).unwrap_or_default(),
        items,
        default_selected_index: selected_index(object_opt(&object, "defaultSelectedIndex")),
    })
}
