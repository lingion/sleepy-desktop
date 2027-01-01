//! 活体诊断回调只属于发起它的登录宿主和采样代次。正文只进入主动导出包。
use crate::screens::import::diag_dump::DiagnosticSnapshot;

pub const DOM_SNAPSHOT_JS: &str = include_str!("diagnostic_dom.js");

struct Pending {
    token: u64,
    deadline: i64,
    snapshot: DiagnosticSnapshot,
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
        });
        token
    }

    pub fn accept(&mut self, token: u64, raw: &str) -> bool {
        if self.pending.as_ref().is_none_or(|job| job.token != token) {
            return false;
        }
        let Some(root) = callback_json(raw) else {
            return false;
        };
        if !root.is_object() {
            return false;
        }
        let mut job = self.pending.take().expect("token checked");
        job.snapshot.dom_inventory_json = root.get("dom").map(ToString::to_string);
        job.snapshot.storage_json = root.get("storage").map(ToString::to_string);
        job.snapshot.links_json = root.get("links").map(ToString::to_string);
        job.snapshot.network_live_json = root.get("network").map(ToString::to_string);
        self.ready = Some(job.snapshot);
        true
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
