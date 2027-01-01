//! 活体诊断回调只属于发起它的登录宿主和采样代次。正文只进入主动导出包。
use crate::screens::import::diag_dump::DiagnosticSnapshot;

pub const DOM_SNAPSHOT_JS: &str = include_str!("diagnostic_dom.js");

struct Pending {
    token: u64,
    deadline: i64,
    snapshot: DiagnosticSnapshot,
    waiting_dom: bool,
    waiting_replay: bool,
}

#[derive(Default)]
pub struct LiveDiagnostics {
    generation: u64,
    pending: Option<Pending>,
    ready: Option<DiagnosticSnapshot>,
}

impl LiveDiagnostics {
    pub fn begin(&mut self, snapshot: DiagnosticSnapshot, now: i64) -> u64 {
        self.cancel();
        let token = self.generation;
        self.pending = Some(Pending {
            token,
            deadline: now.saturating_add(2_000),
            snapshot,
            waiting_dom: true,
            waiting_replay: false,
        });
        token
    }

    pub fn accept(&mut self, token: u64, raw: &str) -> bool {
        if self
            .pending
            .as_ref()
            .is_none_or(|job| job.token != token || !job.waiting_dom)
        {
            return false;
        }
        let Some(root) = callback_json(raw) else {
            return false;
        };
        if !root.is_object() {
            return false;
        }
        let job = self.pending.as_mut().expect("token checked");
        job.snapshot.dom_inventory_json = root.get("dom").map(ToString::to_string);
        job.snapshot.storage_json = root.get("storage").map(ToString::to_string);
        job.snapshot.links_json = root.get("links").map(ToString::to_string);
        if job.snapshot.resource_replay_json.is_none() {
            job.snapshot.network_live_json = root.get("network").map(ToString::to_string);
        }
        job.waiting_dom = false;
        self.complete_if_ready();
        true
    }

    pub fn begin_export(&mut self, snapshot: DiagnosticSnapshot, now: i64) -> u64 {
        let token = self.begin(snapshot, now);
        if let Some(job) = self.pending.as_mut() {
            job.waiting_replay = true;
            job.deadline = now.saturating_add(48_000);
        }
        token
    }

    pub fn accept_replay(&mut self, token: u64, network: &str, resources: &str) -> bool {
        let Some(job) = self
            .pending
            .as_mut()
            .filter(|job| job.token == token && job.waiting_replay)
        else {
            return false;
        };
        let Some(network) = callback_json(network).filter(|value| value.is_object()) else {
            return false;
        };
        let Some(resources) = callback_json(resources).filter(|value| value.is_array()) else {
            return false;
        };
        job.snapshot.network_live_json = Some(network.to_string());
        job.snapshot.resource_replay_json = Some(resources.to_string());
        job.waiting_replay = false;
        self.complete_if_ready();
        true
    }

    fn complete_if_ready(&mut self) {
        if self
            .pending
            .as_ref()
            .is_some_and(|job| !job.waiting_dom && !job.waiting_replay)
        {
            self.ready = self.pending.take().map(|job| job.snapshot);
        }
    }

    pub fn tick(&mut self, now: i64) {
        if self.pending.as_ref().is_some_and(|job| now >= job.deadline) {
            self.ready = self.pending.take().map(|job| job.snapshot);
        }
    }

    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }
    pub fn has_snapshot(&self) -> bool {
        self.is_pending() || self.ready.is_some()
    }
    pub fn take_ready(&mut self) -> Option<DiagnosticSnapshot> {
        self.ready.take()
    }
    pub fn cancel(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.pending = None;
        self.ready = None;
    }
}

pub fn callback_json(raw: &str) -> Option<serde_json::Value> {
    if raw.len() > 4 * 1024 * 1024 {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    match value {
        serde_json::Value::String(text) => serde_json::from_str(&text).ok(),
        serde_json::Value::Null => None,
        other => Some(other),
    }
}

/// 回调令牌由宿主生成并闭包捕获，不读取页面提供的任意回调目标。
pub fn replay_script(session: &str, token: u64) -> String {
    include_str!("diagnostic_replay.js")
        .replace(
            "__SESSION__",
            &serde_json::to_string(session).expect("session JSON"),
        )
        .replace("__TOKEN__", &token.to_string())
}

pub const CANCEL_REPLAY_JS: &str =
    "window.__sleepyDiagnosticCancel && window.__sleepyDiagnosticCancel();";

#[derive(Clone, serde::Deserialize)]
pub struct ReplayResult {
    pub session: String,
    pub token: u64,
    pub network: String,
    pub resources: String,
}

pub fn parse_replay_ipc(raw: &str) -> Option<ReplayResult> {
    let root = callback_json(raw)?;
    serde_json::from_value(root.get("sleepyDiagnostic")?.clone()).ok()
}
