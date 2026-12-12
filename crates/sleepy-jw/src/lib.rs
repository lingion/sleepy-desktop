//! Jw import subsystem. Batch jw-0 ports the shared static layer
//! (JwScriptMask / JwScriptSource / JwScriptJson) with the 104 Android
//! fixtures as red/green anchors. Parser registry must preserve insertion
//! order (IndexMap, never HashMap) — TYPE_PRIORITY order is behavior.

pub const BASELINE: &str = "b356e2349";