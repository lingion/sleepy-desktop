//! host-runtime 义务 11: JwFetchBudget 执行预算 + scopeJwFetchScript 词法包装。
//! 基线(b356e2349) JwFetchBudget.kt 全文直译:
//! - :7-45 预算只由协议结果终结, 绝不由 evaluateJavascript 返回值终结;
//!   remainingMs 仅 id 匹配且在跑给值, elapsed 与结果双侧 coerceAtLeast(0);
//!   setWaiting 暂停折算剩余/恢复重起表; complete 匹配才 cancel。
//! - :48-62 IIFE 词法捕获原生桥: 迟到结果无法冒领他次捕获的 captureId;
//!   JSON.parse 失败/非对象/数组回 {ok:false,err:'教务响应格式无效'};
//!   captureId 经 JSONObject.quote(安卓生产面, 消费 sleepy-jw orgjson 单点)。
//!   时钟注入对位 JwFetchBudget(android.os.SystemClock::elapsedRealtime):
//!   宿主生产接单调毫秒, 测试注入假钟。
//!   超时常量 JwWebViewLoginScreen.kt:93/:96 (sg 常量与 sleepy-jw
//!   parsers::sg_bridge::eval::SG_ASSET_TIMEOUT_MS 同值, 消费单点)。

/// 基线 FETCH_TIMEOUT_MS = 20_000L (JwWebViewLoginScreen.kt:93)。
pub const FETCH_TIMEOUT_MS: i64 = 20_000;
/// 基线 SG_ASSET_TIMEOUT_MS = 120_000L (:96), 消费 jw 批常量单点。
pub const SG_ASSET_TIMEOUT_MS: i64 =
    sleepy_jw::parsers::sg_bridge::eval::SG_ASSET_TIMEOUT_MS as i64;

/// 执行预算 (JwFetchBudget.kt:7-45)。now 注入单调毫秒。
pub struct JwFetchBudget<F: Fn() -> i64> {
    now: F,
    capture_id: Option<String>,
    remaining: i64,
    running_since: Option<i64>,
}

impl<F: Fn() -> i64> JwFetchBudget<F> {
    pub fn new(now: F) -> Self {
        Self {
            now,
            capture_id: None,
            remaining: 0,
            running_since: None,
        }
    }

    pub fn capture_id(&self) -> Option<&str> {
        self.capture_id.as_deref()
    }

    /// begin(:13-18): require(timeoutMs > 0) 崩溃语义保留。
    pub fn begin(&mut self, id: &str, timeout_ms: i64) {
        assert!(timeout_ms > 0, "require(timeoutMs > 0)");
        self.capture_id = Some(id.to_owned());
        self.remaining = timeout_ms;
        self.running_since = Some((self.now)());
    }

    /// remainingMs(:20-23): id 不匹配或不在跑 → None; 双侧钳 0。
    pub fn remaining_ms(&self, id: &str) -> Option<i64> {
        if self.capture_id.as_deref() != Some(id) {
            return None;
        }
        let since = self.running_since?;
        let elapsed = ((self.now)() - since).max(0);
        Some((self.remaining - elapsed).max(0))
    }

    /// setWaiting(:25-33): 暂停折算剩余并停表; 恢复重起表; 重复调用 no-op。
    pub fn set_waiting(&mut self, id: &str, waiting: bool) {
        if self.capture_id.as_deref() != Some(id) {
            return;
        }
        if waiting && self.running_since.is_some() {
            self.remaining = self.remaining_ms(id).unwrap_or(self.remaining);
            self.running_since = None;
        } else if !waiting && self.running_since.is_none() {
            self.running_since = Some((self.now)());
        }
    }

    /// complete(:35-39): 匹配 id 才 cancel 并报 true。
    pub fn complete(&mut self, id: &str) -> bool {
        if self.capture_id.as_deref() != Some(id) {
            return false;
        }
        self.cancel();
        true
    }

    /// cancel(:41-45): 全清。
    pub fn cancel(&mut self) {
        self.capture_id = None;
        self.running_since = None;
        self.remaining = 0;
    }
}

/// scopeJwFetchScript(:48-62) 字节级直译。模板 trimIndent 后行首无缩进,
/// 内层缩进按基线原文; script.replace 全量替换; quote 消费 orgjson 单点。
pub fn scope_jw_fetch_script(script: &str, capture_id: &str) -> String {
    let quoted = sleepy_jw::orgjson::android_quote(capture_id);
    let replaced = script.replace("window.__sleepyBridge", "__sleepyCaptureBridge");
    format!(
        "(function(__sleepyNativeBridge){{\n  \
var __sleepyCaptureBridge = {{onWiseduResult:function(json){{\n    \
var payload;\n    \
try {{ payload = JSON.parse(json); }}\n    \
catch(e) {{ payload = {{ok:false,err:'教务响应格式无效'}}; }}\n    \
if (!payload || typeof payload !== 'object' || Array.isArray(payload)) {{\n      \
payload = {{ok:false,err:'教务响应格式无效'}};\n    \
}}\n    \
payload.captureId = {quoted};\n    \
__sleepyNativeBridge.onWiseduResult(JSON.stringify(payload));\n  \
}}}};\n  \
{replaced}\n\
}})(window.__sleepyBridge);"
    )
}
