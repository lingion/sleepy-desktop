//! boa_engine 0.22 执行面 — 基线 WebView `evaluateJavascript` 等价物。
//!
//! 基线合同逐点对位(JwSgAssetBridge.kt / JwWebViewLoginScreen.kt b356e2349):
//! 1. 注入口径: WebView 侧只有 `__sleepyBridge` 三个 JavascriptInterface 方法
//!    (onWiseduResult / onSgInteraction / onSgInteractionAcknowledged,
//!    JwWebViewLoginScreen.kt :2558-2575), 其余 window/document/fetch/timer
//!    由 WebView 平台自带, 不属于本模块注入面; 桌面侧平台面缺口见报告
//!    缺口归属表(不虚构 DOM/网络实现)。
//! 2. 执行口径: sg_asset 整段 bridgeJs = SHIM + install + vendor + finish
//!    一次 evaluate(JwWebViewLoginScreen.kt :654-683), 本模块
//!    `start` 用同一 `assemble_bridge_js` 装配后一次 `Context::eval`。
//! 3. 结果回收: 只经 `__sleepyBridge.onWiseduResult(json)` 字符串;
//!    基线三回调各自 `main.post{...}`(:2562-2570) = 执行线程与回调线程
//!    解耦, 本模块以事件队列对位: 原生回调只入队, 宿主在 JS 同步段与
//!    microtask 排空之后取(兼容同步/异步脚本两种卡点)。
//! 4. 交互回灌: `window.SleepySgShim.respond(sessionId, requestId,
//!    attemptId, value)` 二次 evaluate; 值编码 null→"null",
//!    String→JSONObject.quote, Boolean/Int→toString
//!    (JwSgAssetInteraction.kt reply :202-213)。
//! 5. 超时: SG_ASSET_TIMEOUT_MS = 120_000(:96)属宿主调度面
//!    (scheduleFetchTimeout), 纯 CPU 解释器无墙钟定时器, 常量在此登记,
//!    闸门行为归桌面宿主事件循环, 见报告缺口归属。

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use boa_engine::gc::{Finalize, Trace};
use boa_engine::{
    js_string, object::ObjectInitializer, property::Attribute, Context, JsValue, NativeFunction,
    Source,
};

use super::quote;

/// 基线 JwWebViewLoginScreen.kt :96 `SG_ASSET_TIMEOUT_MS = 120_000L`。
/// 本批只登记常量; 计时与取消由宿主调度面执行(报告缺口表)。
pub const SG_ASSET_TIMEOUT_MS: u64 = 120_000;

/// 基线 `__sleepyBridge` 三回调的载荷, 按到达顺序入队。
/// 载荷 = Java String 的 UTF-16 码元序列(@JavascriptInterface String
/// 形参面, JwWebViewLoginScreen.kt :2558-2575): 孤立代理对原样保留,
/// 禁转义文本替换与 U+FFFD 有损转换(AndroidValue::Str 同口径)。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BridgeEvent {
    WiseduResult(Vec<u16>),
    SgInteraction(Vec<u16>),
    SgInteractionAcknowledged(Vec<u16>),
}

impl BridgeEvent {
    /// 原始 UTF-16 载荷(Java String 逐码元对位)。
    pub fn payload_utf16(&self) -> &[u16] {
        match self {
            BridgeEvent::WiseduResult(u)
            | BridgeEvent::SgInteraction(u)
            | BridgeEvent::SgInteractionAcknowledged(u) => u,
        }
    }

    /// 良构 UTF-16 时给 Rust String; 含孤立代理对时 None(调用方应走
    /// payload_utf16 保真面)。
    pub fn payload_text(&self) -> Option<String> {
        String::from_utf16(self.payload_utf16()).ok()
    }
}

/// 基线 reply 的值编码面(JwSgAssetInteraction.kt :202-213):
/// null 恒 "null"; String 走 JSONObject.quote; Boolean/Int 走 toString。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RespondValue {
    Null,
    Bool(bool),
    Int(i64),
    Text(String),
}

impl RespondValue {
    /// 基线 reply 的值编码(JwSgAssetInteraction.kt :203-207),
    /// interaction.rs 回灌共用此单点。
    pub fn encode(&self) -> String {
        match self {
            RespondValue::Null => "null".to_string(),
            RespondValue::Bool(v) => v.to_string(),
            RespondValue::Int(v) => v.to_string(),
            RespondValue::Text(v) => quote(v),
        }
    }
}

/// 三回调共享的延迟队列(main.post 对位)。
#[derive(Clone)]
struct EventQueue(Rc<RefCell<VecDeque<BridgeEvent>>>);

impl Finalize for EventQueue {}

// SAFETY: 队列只含 String/枚举, 不含任何 Gc 指针。
unsafe impl Trace for EventQueue {
    boa_engine::gc::empty_trace!();
}

fn callback_native(queue: &EventQueue, pick: fn(Vec<u16>) -> BridgeEvent) -> NativeFunction {
    let captures = queue.clone();
    NativeFunction::from_copy_closure_with_captures(
        move |_this, args, queue: &EventQueue, context| {
            let Some(arg) = args.first() else {
                return Ok(JsValue::undefined());
            };
            // 非字符串实参走 JS ToString(Java bridge String 形参同语义);
            // JsString 内部即 UTF-16, iter() 逐码元回收, 孤代理保真。
            let text = arg.to_string(context)?;
            let units: Vec<u16> = text.iter().collect();
            queue.0.borrow_mut().push_back(pick(units));
            Ok(JsValue::undefined())
        },
        captures,
    )
}

/// 一次 sg_asset 采集会话: 持有解释器与事件队列。
pub struct SgBridgeSession {
    context: Context,
    queue: EventQueue,
    session_id: String,
    errors: Vec<String>,
}

impl SgBridgeSession {
    /// 基线 evaluateJavascript 的等价入口: 注入 `__sleepyBridge` + window,
    /// 装配并执行整段 bridgeJs。基线对脚本同步异常表现为 console 报错
    /// 且无回调, 调用方无异常路径(evaluateJavascript(script, null)):
    /// 同步异常吞掉记入 error_log, 返回可用会话。
    pub fn start(session_id: &str, vendor_js: &str) -> Self {
        let queue = EventQueue(Rc::new(RefCell::new(VecDeque::new())));
        let mut context = Context::default();
        let mut errors = Vec::new();

        // window === globalThis(WebView 文档面), 平台对象本身不注入。
        let global = context.global_object();
        if let Err(e) =
            context.register_global_property(js_string!("window"), global.clone(), Attribute::all())
        {
            errors.push(e.to_string());
        }

        let bridge = ObjectInitializer::new(&mut context)
            .function(
                callback_native(&queue, BridgeEvent::WiseduResult),
                js_string!("onWiseduResult"),
                1,
            )
            .function(
                callback_native(&queue, BridgeEvent::SgInteraction),
                js_string!("onSgInteraction"),
                1,
            )
            .function(
                callback_native(&queue, BridgeEvent::SgInteractionAcknowledged),
                js_string!("onSgInteractionAcknowledged"),
                1,
            )
            .build();

        if let Err(e) =
            context.register_global_property(js_string!("__sleepyBridge"), bridge, Attribute::all())
        {
            errors.push(e.to_string());
        }

        let script = super::assemble_bridge_js(session_id, vendor_js);
        if let Err(e) = context.eval(Source::from_bytes(script.as_bytes())) {
            // 基线 console 报错面: 只记日志, 不上抛。
            errors.push(e.to_string());
        }
        if let Err(e) = context.run_jobs() {
            errors.push(e.to_string());
        }

        Self {
            context,
            queue,
            session_id: session_id.to_string(),
            errors,
        }
    }

    /// 同步段异常日志(基线 console 报错面的桌面对位)。
    pub fn error_log(&self) -> &[String] {
        &self.errors
    }

    /// 排空 microtask(Promise 链): 基线 evaluate 的同步段结束点。
    pub fn run_until_idle(&mut self) {
        let _ = self.context.run_jobs();
    }

    /// 取走截至当前的延迟回调事件(顺序 = 到达顺序)。
    pub fn drain_events(&mut self) -> Vec<BridgeEvent> {
        self.queue.0.borrow_mut().drain(..).collect()
    }

    /// 基线 reply 的二次 evaluate(含 microtask 排空)。
    pub fn respond(
        &mut self,
        session_id: &str,
        request_id: i64,
        attempt_id: i64,
        value: RespondValue,
    ) -> Result<(), String> {
        let js = format!(
            "window.SleepySgShim.respond({},{},{},{});",
            quote(session_id),
            request_id,
            attempt_id,
            value.encode()
        );
        self.eval(&js)
    }

    /// 基线 JwSgAssetInteraction.cancelSession 的 shim 口:
    /// `SleepySgShim.cancelSession(quote(sessionId))` — 挂起项按 kind
    /// 回放 typed 值(alert→false, 其余 null), 会话转 cancelled。
    pub fn cancel_session(&mut self) {
        let js = format!(
            "window.SleepySgShim.cancelSession({});",
            quote(&self.session_id)
        );
        let _ = self.eval(&js);
    }

    /// 执行一段语句(二次 evaluate 语义), 同步异常上抛。
    pub fn eval_statement(&mut self, js: &str) -> Result<(), String> {
        self.eval(js)
    }

    /// 基线 evaluateJavascript 的结果字符串: `JSON.stringify(expr)`,
    /// undefined 按安卓序列化面回 "null"。
    pub fn eval_global(&mut self, expr: &str) -> Result<String, String> {
        let js = format!("JSON.stringify({expr})");
        self.context.run_jobs().map_err(|e| e.to_string())?;
        let value = self
            .context
            .eval(Source::from_bytes(js.as_bytes()))
            .map_err(|e| e.to_string())?;
        self.context.run_jobs().map_err(|e| e.to_string())?;
        if value.is_undefined() {
            return Ok("null".to_string());
        }
        value
            .to_string(&mut self.context)
            .map(|s| s.to_std_string_escaped())
            .map_err(|e| e.to_string())
    }

    fn eval(&mut self, js: &str) -> Result<(), String> {
        self.context.run_jobs().map_err(|e| e.to_string())?;
        self.context
            .eval(Source::from_bytes(js.as_bytes()))
            .map_err(|e| e.to_string())?;
        self.context.run_jobs().map_err(|e| e.to_string())?;
        Ok(())
    }
}
