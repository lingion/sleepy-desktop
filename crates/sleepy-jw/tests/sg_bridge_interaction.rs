//! JwSgAssetInteractionTest(b356e2349, 11 方法)逐方法对位。
//!
//! 基线测试直接操作真实 AlertDialog(Robolectric PAUSED looper);
//! 桌面侧无 GUI, 弹窗以纯 CPU 状态对象对位(显示态/输入文本/错误文本/
//! 选中项/按钮可用性), 队列序、attempt、ack、取消、等待回调全部
//! 真断言。平台面差异(真实控件渲染、Looper 投递、Activity 生命周期、
//! WebView 主线程)逐方法归 CI 观察清单(见报告缺口归属表)。
//!
//! 输入面: handleRequest 解析走安卓生产面 org.json(AndroidValue);
//! 断言面: 脚本参数用 JVM org.json(next_value)解析, 与基线测试的
//! testImplementation org.json:json 同面。

use sleepy_jw::orgjson::{android_quote, next_value};
use sleepy_jw::parsers::sg_bridge::eval::RespondValue;
use sleepy_jw::parsers::sg_bridge::interaction::{Kind, SgInteraction};

/// 请求构造: 键序与基线 JSONObject.put 一致(解析面不看键序)。
enum Field {
    Str(String),
    Int(i64),
    Array(Vec<String>),
}

fn s(v: &str) -> Field {
    Field::Str(v.to_string())
}

fn request_json(id: i64, kind: &str, session: &str, fields: &[(&str, Field)]) -> String {
    let mut out = String::from("{");
    let mut parts: Vec<String> = Vec::new();
    parts.push(format!("\"sessionId\":{}", android_quote(session)));
    parts.push(format!("\"requestId\":{id}"));
    parts.push(format!("\"kind\":{}", android_quote(kind)));
    parts.push(format!("\"title\":{}", android_quote(&format!("请求{id}"))));
    for (key, value) in fields {
        let encoded = match value {
            Field::Str(v) => android_quote(v),
            Field::Int(v) => v.to_string(),
            Field::Array(items) => {
                let inner: Vec<String> = items.iter().map(|i| android_quote(i)).collect();
                format!("[{}]", inner.join(","))
            }
        };
        parts.push(format!("{}:{}", android_quote(key), encoded));
    }
    out.push_str(&parts.join(","));
    out.push('}');
    out
}

fn acknowledge_json(id: i64, attempt: i64, accepted: bool, error: &str, session: &str) -> String {
    format!(
        "{{\"sessionId\":{},\"requestId\":{},\"attemptId\":{},\"accepted\":{},\"error\":{}}}",
        android_quote(session),
        id,
        attempt,
        accepted,
        android_quote(error)
    )
}

/// 基线 response(): 取脚本 respond(...) 参数, 包成 JSONArray 再按位取。
fn script_args(script: &str) -> Vec<serde_json::Value> {
    let prefix = "window.SleepySgShim.respond(";
    let suffix = ");";
    assert!(script.starts_with(prefix), "script={script}");
    assert!(script.ends_with(suffix), "script={script}");
    let inner = &script[prefix.len()..script.len() - suffix.len()];
    let array = next_value(&format!("[{inner}]")).expect("脚本参数可被 org.json 解析");
    match array {
        serde_json::Value::Array(items) => items,
        other => panic!("期望数组, 实际 {other:?}"),
    }
}

fn response(host: &SgInteraction, index: usize) -> Vec<serde_json::Value> {
    script_args(&host.scripts()[index])
}

fn last_response(host: &SgInteraction) -> Vec<serde_json::Value> {
    response(host, host.scripts().len() - 1)
}

struct Harness {
    host: SgInteraction,
}

impl Harness {
    fn new() -> Self {
        let mut host = SgInteraction::new();
        host.begin_session("session");
        Self { host }
    }

    fn request(&mut self, id: i64, kind: &str, fields: &[(&str, Field)]) {
        self.request_in("session", id, kind, fields);
    }

    fn request_in(&mut self, session: &str, id: i64, kind: &str, fields: &[(&str, Field)]) {
        let json = request_json(id, kind, session, fields);
        self.host.handle_request(&json);
    }

    fn acknowledge(&mut self, id: i64, attempt: i64, accepted: bool, error: &str) {
        self.acknowledge_in("session", id, attempt, accepted, error);
    }

    fn acknowledge_in(
        &mut self,
        session: &str,
        id: i64,
        attempt: i64,
        accepted: bool,
        error: &str,
    ) {
        let json = acknowledge_json(id, attempt, accepted, error, session);
        self.host.handle_acknowledged(&json);
    }
}

#[test]
fn alert_waits_for_user_and_matching_acknowledgement() {
    let mut h = Harness::new();
    h.request(
        1,
        "alert",
        &[("content", s("导入所选学期？")), ("confirmText", s("开始"))],
    );
    assert!(h.host.dialog_showing(), "请求后必须立即展示");
    assert_eq!(vec![true], h.host.waiting_log());
    assert!(h.host.scripts().is_empty(), "未点击前不得发送任何脚本");
    h.host.click_positive();
    let args = response(&h.host, 0);
    assert_eq!(Some(true), args[3].as_bool());
    assert!(h.host.dialog_showing(), "提交后必须等 ack");
    assert_eq!(vec![true, false], h.host.waiting_log());
    h.acknowledge_in("old", 1, 1, true, "");
    assert!(h.host.dialog_showing(), "外会话 ack 不能关闭弹窗");
    h.acknowledge(1, 2, true, "");
    assert!(h.host.dialog_showing(), "错 attempt 的 ack 不能关闭弹窗");
    h.acknowledge(1, 1, true, "");
    assert!(!h.host.dialog_showing(), "匹配 ack 才消费请求");
}

#[test]
fn prompt_rejects_then_retains_input_and_uses_a_new_attempt() {
    let mut h = Harness::new();
    h.request(
        1,
        "prompt",
        &[
            ("tip", s("起始学年")),
            ("defaultText", s("bad")),
            ("validatorName", s("validateYearInput")),
        ],
    );
    assert_eq!(Some("bad"), h.host.input_text().as_deref());
    h.host.click_positive();
    let args = response(&h.host, 0);
    assert_eq!(Some("bad"), args[3].as_str());
    assert!(!h.host.positive_enabled(), "等待校验时确认键必须禁用");
    h.acknowledge(1, 1, false, "请输入正确学年");
    assert!(h.host.dialog_showing(), "拒绝后弹窗必须保留");
    assert_eq!(Some("bad"), h.host.input_text().as_deref());
    assert_eq!("请输入正确学年", h.host.error_text());
    assert!(h.host.error_visible());
    assert!(h.host.positive_enabled(), "拒绝后必须允许再次提交");
    h.host.set_input_text("2026");
    h.host.click_positive();
    let args = last_response(&h.host);
    assert_eq!(Some(2), args[2].as_i64(), "第二次提交必须递增 attempt");
    assert_eq!(Some("2026"), args[3].as_str());
    h.acknowledge(1, 1, true, "");
    assert!(h.host.dialog_showing(), "旧尝试的 ack 不能关闭新输入");
    h.acknowledge(1, 2, true, "");
    assert!(!h.host.dialog_showing());
    assert_eq!(vec![true, false, true, false], h.host.waiting_log());
    assert!(
        h.host
            .scripts()
            .iter()
            .all(|script| !script.contains("validateYearInput")),
        "host 不执行来源校验函数"
    );
}

#[test]
fn selection_with_negative_default_has_no_checked_item_and_cannot_confirm() {
    let mut h = Harness::new();
    h.request(
        1,
        "singleSelection",
        &[
            ("items", Field::Array(vec!["甲".into(), "乙".into()])),
            ("defaultSelectedIndex", Field::Int(-1)),
        ],
    );
    assert_eq!(-1, h.host.checked_item());
    assert!(!h.host.positive_enabled());
    h.host.click_item(1);
    assert!(h.host.positive_enabled());
    h.host.click_positive();
    let args = response(&h.host, 0);
    assert_eq!(Some(1), args[3].as_i64());
    h.acknowledge(1, 1, true, "");
    assert!(!h.host.dialog_showing());
}

#[test]
fn valid_selection_default_still_waits_and_out_of_bounds_default_does_not_choose_first() {
    let mut h = Harness::new();
    h.request(
        1,
        "singleSelection",
        &[
            ("itemsJsonString", s("[\"甲\",\"乙\"]")),
            ("defaultSelectedIndex", Field::Int(1)),
        ],
    );
    assert_eq!(1, h.host.checked_item());
    assert!(h.host.scripts().is_empty());
    h.host.click_positive();
    h.acknowledge(1, 1, true, "");
    h.request(
        2,
        "singleSelection",
        &[
            ("items", Field::Array(vec!["甲".into(), "乙".into()])),
            ("defaultSelectedIndex", Field::Int(20)),
        ],
    );
    assert_eq!(-1, h.host.checked_item(), "越界默认值不得回退到第一项");
    assert!(!h.host.positive_enabled());
}

#[test]
fn queued_dialogs_keep_arrival_order_and_duplicate_request_does_not_reopen() {
    let mut h = Harness::new();
    h.request(1, "alert", &[]);
    let first = h.host.active_request_id();
    h.request(2, "prompt", &[]);
    h.request(1, "alert", &[]);
    assert_eq!(first, h.host.active_request_id(), "重复请求不得重开弹窗");
    h.host.click_positive();
    h.acknowledge(2, 1, true, "");
    assert_eq!(
        first,
        h.host.active_request_id(),
        "错请求的 ack 不得推进队列"
    );
    h.acknowledge(1, 1, true, "");
    let second = h.host.active_request_id();
    assert_ne!(first, second);
    h.host.click_positive();
    let args = response(&h.host, 1);
    assert_eq!(Some(2), args[1].as_i64(), "队列按到达顺序消费");
    h.acknowledge(2, 1, true, "");
    h.request(1, "alert", &[]);
    assert!(!h.host.dialog_showing());
    assert_eq!(2, h.host.scripts().len());
}

#[test]
fn cancel_button_cancels_whole_queue_with_typed_results_and_notifies_once() {
    let mut h = Harness::new();
    h.request(1, "alert", &[]);
    h.request(2, "prompt", &[]);
    h.request(
        3,
        "singleSelection",
        &[("items", Field::Array(vec!["甲".into()]))],
    );
    h.host.click_negative();
    assert!(!h.host.dialog_showing());
    assert_eq!(3, h.host.scripts().len());
    assert_eq!(Some(false), response(&h.host, 0)[3].as_bool());
    assert!(response(&h.host, 1)[3].is_null());
    assert!(response(&h.host, 2)[3].is_null());
    assert_eq!(vec![true, false], h.host.waiting_log());
    assert_eq!(1, h.host.user_cancellations());
    h.host.dialog_dismiss();
    h.host.cancel_session();
    assert_eq!(1, h.host.user_cancellations(), "外取消不回调用户取消");
    assert_eq!(3, h.host.scripts().len());
}

#[test]
fn back_or_outside_cancellation_returns_null_for_prompt_and_drops_old_acknowledgement() {
    let mut h = Harness::new();
    h.request(1, "prompt", &[]);
    h.host.dialog_cancel();
    assert!(response(&h.host, 0)[3].is_null());
    assert!(!h.host.dialog_showing());
    h.host.begin_session("new");
    h.request_in("new", 1, "alert", &[]);
    let next = h.host.active_request_id();
    assert_eq!(Some(1), next);
    h.acknowledge(1, 1, true, ""); // 旧会话 ack
    assert!(h.host.dialog_showing());
    h.request_in("session", 2, "prompt", &[]);
    h.host.click_positive();
    h.acknowledge_in("new", 1, 1, true, "");
    assert!(!h.host.dialog_showing(), "旧会话请求不能加入新队列");
}

#[test]
fn external_cleanup_sends_cancellation_without_user_callback() {
    let mut h = Harness::new();
    h.request(
        1,
        "singleSelection",
        &[("items", Field::Array(vec!["甲".into()]))],
    );
    h.host.cancel_session();
    assert!(!h.host.dialog_showing());
    assert!(response(&h.host, 0)[3].is_null());
    assert_eq!(0, h.host.user_cancellations());
    assert_eq!(vec![true, false], h.host.waiting_log());
}

#[test]
fn resuming_budget_can_cancel_synchronously_without_sending_a_stale_confirmation() {
    // 基线: onWaitingChanged(false) 同步调用 host.cancelSession(),
    // submit 必须在等待回调返回后重新核对 active 与会话, 不得再发刚才的值。
    fn cancel_on_idle(host: &mut SgInteraction, waiting: bool) {
        if !waiting {
            host.cancel_session();
        }
    }
    let mut host = SgInteraction::with_waiting_hook(cancel_on_idle);
    host.begin_session("session");
    host.handle_request(&request_json(
        1,
        "prompt",
        "session",
        &[("defaultText", s("2026"))],
    ));
    host.click_positive();
    assert!(!host.dialog_showing());
    assert_eq!(1, host.scripts().len(), "过期确认值不得发送");
    let args = response(&host, 0);
    assert!(args[3].is_null(), "取消回放必须是 null");
    assert_eq!(
        Some(2),
        args[2].as_i64(),
        "取消回放 attempt = 提交 attempt + 1"
    );
    assert_eq!(vec![true, false], host.waiting_log());
}

#[test]
fn user_text_and_session_are_encoded_as_values_instead_of_program() {
    let session = "session\"\n);unexpected();//";
    let text = "\"\n</script>);unexpected();//\u{2028}";
    let mut h = Harness::new();
    h.host.begin_session(session);
    h.request_in(session, 1, "prompt", &[("defaultText", s(text))]);
    h.host.click_positive();
    let args = last_response(&h.host);
    assert_eq!(Some(session), args[0].as_str());
    assert_eq!(Some(text), args[3].as_str());
    assert_eq!(4, args.len());
}

#[test]
fn malformed_and_other_session_requests_do_not_open_or_consume_a_dialog() {
    let mut h = Harness::new();
    h.host.handle_request("not-json");
    h.request(1, "unsupported", &[]);
    h.request_in("old", 2, "alert", &[]);
    h.host
        .handle_request("{\"sessionId\":\"session\",\"requestId\":1.5,\"kind\":\"alert\"}");
    assert!(h.host.scripts().is_empty());
    assert!(h.host.waiting_log().is_empty());
    h.request(3, "alert", &[]);
    assert!(h.host.dialog_showing());
    assert_eq!(vec![true], h.host.waiting_log());
}

#[test]
fn respond_encoding_matches_baseline_value_faces() {
    // reply 值编码面: null → "null"; String → JSONObject.quote;
    // Boolean/Int → toString。重复 lock, 防止跨批改动破坏脚本面。
    assert_eq!("null", RespondValue::Null.encode());
    assert_eq!("true", RespondValue::Bool(true).encode());
    assert_eq!("2", RespondValue::Int(2).encode());
    assert_eq!(
        "\"a\\/b\"",
        RespondValue::Text("a/b".into()).encode(),
        "quote '/' 恒转义"
    );
}

#[test]
fn request_kinds_map_to_alert_prompt_selection_exactly() {
    let mut h = Harness::new();
    h.request(1, "alert", &[]);
    assert_eq!(Some(Kind::Alert), h.host.active_kind());
    // cancel_session 清空会话(基线 :78-94), 再请求前必须重开会话。
    h.host.begin_session("session");
    h.request(2, "prompt", &[]);
    assert_eq!(Some(Kind::Prompt), h.host.active_kind());
    h.host.begin_session("session");
    h.request(
        3,
        "selection",
        &[("items", Field::Array(vec!["甲".into()]))],
    );
    assert_eq!(Some(Kind::Selection), h.host.active_kind());
}
#[test]
fn prompt_without_input_control_does_not_submit_like_elvis_return() {
    // 基线 JwSgAssetInteraction.kt :184
    // `current.input?.text?.toString() ?: return`: 无输入控件静默不提交,
    // attempt 不递增、submitting 不置位、无 reply 脚本。
    let mut h = Harness::new();
    h.request(
        1,
        "prompt",
        &[("tip", s("起始学年")), ("defaultText", s("2026"))],
    );
    assert_eq!(Some(Kind::Prompt), h.host.active_kind());
    h.host.detach_input_control();
    assert_eq!(None, h.host.input_text());
    h.host.click_positive();
    assert!(h.host.scripts().is_empty(), "无输入控件必须静默不提交");
    assert!(h.host.positive_enabled(), "submitting 未置位, 确认键仍可用");
    assert_eq!(Some(1), h.host.active_request_id(), "请求仍挂起");
}
