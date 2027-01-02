//! Jw import subsystem. Batch jw-0 ports the shared static layer
//! (JwScriptMask / JwScriptSource / JwScriptJson, the week/period/boundary
//! shared helpers, and the schools.json catalog loader) from Android v1.1.0
//! commit b356e2349 with the Android contract suites as red/green anchors.
//! Parser registry must preserve insertion order (IndexMap, never HashMap) —
//! TYPE_PRIORITY order is behavior.

pub mod bounds;
pub mod calendar;
pub mod catalog;
pub mod clock;
pub mod course;
pub mod diagnostics;
pub mod draft;
pub mod ecupl;
pub mod html;
pub mod jw_capture_router;
pub mod orgjson;
pub mod parity;
pub mod parsers;
pub mod periods;
pub mod pinyin;
pub mod pipeline;
pub mod registry;
pub mod school_cities;
pub mod school_recent;
pub mod school_search;
pub mod school_sections;
pub mod script;
pub mod source_table_name;
pub mod table_candidates;
pub mod week_ranges;
pub mod weeks;

pub const BASELINE: &str = "b356e2349";
