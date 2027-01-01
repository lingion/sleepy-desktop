//! 总台账 jw-zf-new-script 缺口 4 — `window.__sleepyDiagNetworkRecords`
//! 被动网络记录器。基线对位 (b356e2349
//! `JwWebViewLoginScreen.kt:2787-2826` `DIAGNOSTIC_NETWORK_INSTALL_JS`):
//! 包装 `window.fetch`/`XMLHttpRequest` 记录请求/响应到一个环形数组,
//! `ZF_NEW_FETCH_JS`(jwgl.qdc.edu.cn 等拒绝重放 fetch 的学校)靠读这个
//! 数组拿到页面自身已验证过的真实 XHR 响应, 不发起二次请求。
//!
//! 安卓侧注入时机是 WebView 创建时 `evaluateJavascript` 一次 + 每次
//! `onPageFinished` 再评估一次(页面脚本可能重新覆盖 `fetch`/`XHR`,
//! 需要重新包装)。桌面用 wry `with_initialization_script` 在
//! `document_start` 阶段挂载——语义上早于安卓的"页面加载完成后才注入",
//! 严格满足"注入时机须早于页面脚本"这一要求, 且 wry 对每次导航都会在
//! `document_start` 重新执行该脚本, 不需要额外的 onPageFinished 重注入
//! 分支。该脚本本身也有 `window.__sleepyDiagNetworkInstalled` 幂等门,
//! 与安卓同一常量语义一致: 重复注入不重复包装。
//!
//! 接线点在 `shell.rs::open_login_webview` 的 `WebViewBuilder` 链上, 紧跟
//! `bridge_script::SLEEPY_BRIDGE_INIT_JS` 之后再挂一个
//! `with_initialization_script`, 不涉及 `main.rs`。
//!
//! 本文件只收常量字符串本身, 不含任何会话态/WebView 句柄——与
//! `bridge_script.rs` 同一粒度, 纯数据, 可独立作字符串内容断言。

/// `DIAGNOSTIC_NETWORK_INSTALL_JS` 逐字节移植(b356e2349
/// `JwWebViewLoginScreen.kt:2787-2826`)。只收录记录器本身——安卓侧同一
/// 文件里的 `DIAGNOSTIC_NETWORK_SNAPSHOT_JS`/`DIAGNOSTIC_NETWORK_EXPORT_JS`/
/// `RESOURCE_REPLAY_JS` 是排查包专用的快照/重放脚本, 与 `ZF_NEW_FETCH_JS`
/// 消费的 `window.__sleepyDiagNetworkRecords` 数组无关, 不在本批范围。
pub const DIAG_NETWORK_INSTALL_JS: &str = r#"(function(){
  if (window.__sleepyDiagNetworkInstalled) return;
  window.__sleepyDiagNetworkInstalled = true;
  var rows = window.__sleepyDiagNetworkRecords = [];
  var MAX_ROWS = 500, MAX_BODY = 512 * 1024;
  function trim(v){ v = v == null ? '' : String(v); return v.length > MAX_BODY ? v.slice(0, MAX_BODY) + '\n[truncated]' : v; }
  function headers(h){ var o={}; try { h && h.forEach(function(v,k){o[k]=v;}); } catch(e) {} return o; }
  var documentId=String(Date.now())+'-'+String(Math.random()), sequence=0;
  function post(value){try{window.ipc.postMessage(JSON.stringify({sleepyNetwork:value}));}catch(e){}}
  post({kind:'open',document:documentId});
  function push(x){ x.ts = Date.now(); rows.push(x); if(rows.length > MAX_ROWS) rows.shift(); post({kind:'request',document:documentId,sequence:++sequence,record:x}); }
  function instrument(win){
    try {
      if (!win || win.__sleepyDiagNetworkFramed) return;
      win.__sleepyDiagNetworkFramed = true;
      var nf = win.fetch;
      if (nf) win.fetch = function(input, init){
        var reqUrl = typeof input === 'string' ? input : (input && input.url) || '';
        var method = (init && init.method) || (input && input.method) || 'GET';
        var reqBody = init && init.body != null ? String(init.body) : '';
        var reqHeaders = {};
        try { if (input && input.headers) reqHeaders = headers(input.headers); } catch(e) {}
        try { if (init && init.headers) { var ih = headers(init.headers); for (var hk in ih) reqHeaders[hk]=ih[hk]; } } catch(e) {}
        return nf.apply(this, arguments).then(function(r){
          var x={source:'fetch',url:r.url || reqUrl,finalUrl:r.url || reqUrl,method:String(method).toUpperCase(),requestBody:trim(reqBody),requestHeaders:reqHeaders,status:r.status,ok:r.ok,responseHeaders:headers(r.headers),frame:win===window?'top':'frame'};
          try { x.redirected=!!r.redirected; } catch(e) {}
          return r.clone().text().then(function(b){ x.responseBody=trim(b); push(x); return r; },function(e){x.error=String(e);push(x);return r;});
        }, function(e){ push({source:'fetch',url:reqUrl,method:String(method).toUpperCase(),requestBody:trim(reqBody),status:0,error:String(e),frame:win===window?'top':'frame'}); throw e; });
      };
      var NX = win.XMLHttpRequest;
      if (NX) {
        var open = NX.prototype.open, send = NX.prototype.send, setHeader = NX.prototype.setRequestHeader;
        NX.prototype.open = function(method,url){ this.__sleepyDiag={method:String(method||'GET').toUpperCase(),url:String(url||''),headers:{}}; return open.apply(this,arguments); };
        NX.prototype.setRequestHeader = function(k,v){ if(this.__sleepyDiag) this.__sleepyDiag.headers[k]=String(v); return setHeader.apply(this,arguments); };
        NX.prototype.send = function(body){ var xhr=this, meta=this.__sleepyDiag || {method:'GET',url:''}; meta.requestBody=trim(body == null ? '' : body); function done(){ var x={source:'xhr',url:meta.url,finalUrl:meta.url,method:meta.method,requestBody:meta.requestBody,status:0,requestHeaders:meta.headers,frame:win===window?'top':'frame'}; try{x.status=xhr.status;x.responseHeaders=xhr.getAllResponseHeaders();x.responseBody=trim(typeof xhr.responseText==='string'?xhr.responseText:'');}catch(e){x.error=String(e);} push(x); } this.addEventListener('loadend',done,{once:true}); return send.apply(this,arguments); };
      }
    } catch(e) {}
  }
  instrument(window);
  // 同源 iframe 立即 instrument (XJU PageFrame / HEBZYHJ qz 等 frameset 教务)
  try { for (var i=0;i<window.frames.length;i++) instrument(window.frames[i]); } catch(e) {}
  // 迟加载的子帧 — setInterval 兜底, 适配 history API 重置的 frame
  setInterval(function(){
    try { for (var j=0;j<window.frames.length;j++) instrument(window.frames[j]); } catch(e) {}
  }, 1500);
})();
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_records_array_and_idempotency_gate() {
        assert!(DIAG_NETWORK_INSTALL_JS.contains("window.__sleepyDiagNetworkRecords = []"));
        assert!(DIAG_NETWORK_INSTALL_JS.contains("window.__sleepyDiagNetworkInstalled"));
    }

    #[test]
    fn instruments_both_fetch_and_xhr() {
        assert!(DIAG_NETWORK_INSTALL_JS.contains("win.fetch = function"));
        assert!(DIAG_NETWORK_INSTALL_JS.contains("NX.prototype.send = function"));
    }
}

/// wry 没有 shouldInterceptRequest；这里只记录页面真实 fetch/XHR 的观察结果。
/// 不提供 Mock 或逐请求拦截能力，不把注入监听冒充原生拦截器。
#[derive(Clone)]
pub enum NetworkEvent {
    Open {
        document: String,
    },
    Request {
        document: String,
        sequence: u64,
        record: serde_json::Value,
    },
}

pub fn parse_network_ipc(raw: &str) -> Option<NetworkEvent> {
    let root = super::live_diagnostics::callback_json(raw)?;
    let value = root.get("sleepyNetwork")?;
    let document = value.get("document")?.as_str()?.to_owned();
    if document.is_empty() || document.len() > 200 {
        return None;
    }
    match value.get("kind")?.as_str()? {
        "open" => Some(NetworkEvent::Open { document }),
        "request" => Some(NetworkEvent::Request {
            document,
            sequence: value.get("sequence")?.as_u64()?,
            record: value.get("record")?.clone(),
        }),
        _ => None,
    }
}

#[derive(Default)]
pub struct PassiveNetwork {
    document: Option<String>,
    sequence: u64,
    records: std::collections::VecDeque<serde_json::Value>,
}

impl PassiveNetwork {
    pub fn accept(&mut self, event: NetworkEvent) {
        match event {
            NetworkEvent::Open { document } => {
                self.document = Some(document);
                self.sequence = 0;
            }
            NetworkEvent::Request {
                document,
                sequence,
                record,
            } if self.document.as_deref() == Some(&document) && sequence > self.sequence => {
                self.sequence = sequence;
                self.records.push_back(record);
                while self.records.len() > 500 {
                    self.records.pop_front();
                }
            }
            _ => {}
        }
    }
    pub fn record_navigation(&mut self, url: &str) {
        self.records.push_back(
            serde_json::json!({"method":"OTHER","url":url,"status":-1,"isMainFrame":true}),
        );
        while self.records.len() > 500 {
            self.records.pop_front();
        }
    }
    pub fn navigate(&mut self) {
        self.document = None;
        self.sequence = 0;
    }
    pub fn drain_to<F: Fn() -> i64>(
        &mut self,
        session: &mut crate::screens::import::diag_dump::DiagSession<F>,
    ) {
        use crate::screens::import::diag_dump::{redact_json_secrets, RequestRecord};
        for record in self.records.drain(..) {
            let method = record
                .get("method")
                .and_then(|v| v.as_str())
                .unwrap_or("GET");
            let method = match method {
                "GET" | "POST" | "PUT" | "DELETE" | "HEAD" | "OPTIONS" | "PATCH" => method,
                _ => "OTHER",
            };
            // 请求日志只留 origin；查询、路径、请求头和正文只允许出现在脱敏后的主动导出数据里。
            let origin = record
                .get("url")
                .and_then(|v| v.as_str())
                .and_then(|u| reqwest::Url::parse(u).ok())
                .map(|u| u.origin().ascii_serialization())
                .unwrap_or_else(|| "(unknown origin)".into());
            session.record_request(RequestRecord {
                method: Some(method.into()),
                url: origin,
                status: record
                    .get("status")
                    .and_then(|v| v.as_i64())
                    .and_then(|v| i32::try_from(v).ok())
                    .unwrap_or(-1),
                mime: None,
                request_headers: None,
                response_headers: None,
                is_redirect: record
                    .get("redirected")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                is_main_frame: record
                    .get("isMainFrame")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
            });
            session.record_js_network(&redact_json_secrets(&record.to_string()));
        }
    }
}
