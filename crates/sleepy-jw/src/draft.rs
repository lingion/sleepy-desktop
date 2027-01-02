//! JwImportDraft.kt(276 行)+ JwSgSourceMetadata.read + ExitDraftState.kt 纯归约器 +
//! JwImportReport + DiagMapper(JwImportActivity.kt:1593-1681 mapForTest 通路)+
//! FrameCaptureStatus 错误映射 + 返回键决策 + 周数/日期确认校验 + 草稿恢复决策 +
//! JwImportViewModel.toCourseEntities + NEU_FETCH_JS 常量。
//! Room/Compose/WebView 副作用留在桌面壳层, 本文件只含纯决策与编解码。

use serde_json::{json, Map, Value};

use crate::catalog::School;
use crate::course::Course;
use crate::orgjson::{strict_object, value_to_string};
use crate::script::grammar::kotlin_trim;

// ---------------------------------------------------------------------------
// org.json opt 语义(草稿 Codec 依赖, 与 serde 默认强类型不同)
// ---------------------------------------------------------------------------

/// Kotlin String.toIntOrNull — core-5 收敛后直接 re-export core 公共单点
/// (真源 = sleepy_core::format::kotlin_to_int, 底层 JDK17 oracle 冻结表,
/// UTF-16 迭代增补平面拒/i32 溢出拒/不 trim), 本地副本与同步义务已删。
pub use sleepy_core::format::kotlin_to_int as kotlin_to_int_or_null;

/// JSONObject.optString(key, fallback) 安卓 API35 生产面: 缺失 → fallback;
/// 显式 JSON null → NULL.toString()="null"(不落 fallback, JVM 测试面才落);
/// 其余 toString。双 oracle 见 audit-optstring-null.md §1。
fn opt_string(map: &Map<String, Value>, key: &str, fallback: &str) -> String {
    match map.get(key) {
        None => fallback.to_string(),
        Some(v) => value_to_string(v),
    }
}

/// JSONObject.optInt(key, fallback): Number 截断取整; 字符串 parseInt; 失败回退。
fn opt_int(map: &Map<String, Value>, key: &str, fallback: i32) -> i32 {
    match map.get(key) {
        Some(Value::Number(n)) => n.as_f64().map(|f| f as i32).unwrap_or(fallback),
        Some(Value::String(s)) => kotlin_to_int_or_null(s).unwrap_or(fallback),
        _ => fallback,
    }
}

/// JSONObject.optDouble(key, fallback)。
fn opt_double(map: &Map<String, Value>, key: &str, fallback: f64) -> f64 {
    match map.get(key) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(fallback),
        Some(Value::String(s)) => s.trim().parse::<f64>().unwrap_or(fallback),
        _ => fallback,
    }
}

/// JSONObject.optBoolean(key, fallback): Boolean 或 "true"/"false"(忽略大小写)。
fn opt_boolean(map: &Map<String, Value>, key: &str, fallback: bool) -> bool {
    match map.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => {
            if s.eq_ignore_ascii_case("true") {
                true
            } else if s.eq_ignore_ascii_case("false") {
                false
            } else {
                fallback
            }
        }
        _ => fallback,
    }
}

fn is_null(map: &Map<String, Value>, key: &str) -> bool {
    matches!(map.get(key), None | Some(Value::Null))
}

fn opt_object<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a Map<String, Value>> {
    match map.get(key) {
        Some(Value::Object(m)) => Some(m),
        _ => None,
    }
}

fn opt_array<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a Vec<Value>> {
    match map.get(key) {
        Some(Value::Array(a)) => Some(a),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// JwImportDraft.kt — 快照模型与 Codec
// ---------------------------------------------------------------------------

/// JwImportDraftPeriod(:43-47)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JwImportDraftPeriod {
    pub node: i32,
    pub start: String,
    pub end: String,
}

/// JwImportDraftPhase(:49-52)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JwImportDraftPhase {
    WebviewLogin,
    ConfigureConfirm,
}

impl JwImportDraftPhase {
    pub fn name(self) -> &'static str {
        match self {
            Self::WebviewLogin => "WEBVIEW_LOGIN",
            Self::ConfigureConfirm => "CONFIGURE_CONFIRM",
        }
    }

    pub fn from_name(raw: &str) -> Option<Self> {
        match raw {
            "WEBVIEW_LOGIN" => Some(Self::WebviewLogin),
            "CONFIGURE_CONFIRM" => Some(Self::ConfigureConfirm),
            _ => None,
        }
    }
}

/// JwImportDraftSnapshot(:13-41)。termWeekText=None 表示旧草稿无编辑器状态。
#[derive(Debug, Clone, PartialEq)]
pub struct JwImportDraftSnapshot {
    pub school: School,
    pub courses: Vec<Course>,
    pub periods: Vec<JwImportDraftPeriod>,
    pub term_start_date: String,
    pub table_name: String,
    pub smart_config_json: String,
    pub phase: JwImportDraftPhase,
    pub term_week_count: i32,
    pub dated_course_origin: String,
    pub import_source_json: String,
    pub selected_sg_adapter_id: String,
    pub term_week_text: Option<String>,
    pub combo_schedule_json: String,
}

impl Default for JwImportDraftSnapshot {
    fn default() -> Self {
        Self {
            school: School::default(),
            courses: Vec::new(),
            periods: Vec::new(),
            term_start_date: String::new(),
            table_name: String::new(),
            smart_config_json: String::new(),
            phase: JwImportDraftPhase::ConfigureConfirm,
            term_week_count: 0,
            dated_course_origin: String::new(),
            import_source_json: String::new(),
            selected_sg_adapter_id: String::new(),
            term_week_text: None,
            combo_schedule_json: String::new(),
        }
    }
}

impl JwImportDraftSnapshot {
    /// requiresSchoolConfirmation(:38-40): 登录草稿重开永不跳过学校准入确认。
    pub fn requires_school_confirmation(&self) -> bool {
        self.phase == JwImportDraftPhase::WebviewLogin
            && (!self.school.can_import() || self.school.is_unverified())
    }
}

/// JwImportDraftCodec(:55-276)。
pub struct JwImportDraftCodec;

impl JwImportDraftCodec {
    pub const SCHEMA_VERSION: i32 = 1;
    const SCHOOL_SOURCE_SCHEMA_VERSION: i32 = 1;

    fn school_to_json(school: &School) -> Value {
        json!({
            "sortKey": school.sort_key,
            "name": school.name,
            "url": school.url,
            "type": school.ty.clone().map(Value::from).unwrap_or(Value::Null),
            "status": school.status,
            "aliases": school.aliases,
            "sortKeyFull": school.sort_key_full,
            "enableFetch": school.enable_fetch,
            "catalogId": school.catalog_id,
        })
    }

    fn school_from_json(map: &Map<String, Value>) -> Option<School> {
        let sort_key = opt_string(map, "sortKey", "");
        let name = opt_string(map, "name", "");
        if kotlin_trim(&name).is_empty() {
            return None;
        }
        let mut aliases = Vec::new();
        if let Some(arr) = opt_array(map, "aliases") {
            for item in arr {
                // JSONArray.optString(index, "") 安卓口径: null 元素 → "null"。
                let alias = value_to_string(item);
                if kotlin_trim(&alias).is_empty() {
                    return None;
                }
                aliases.push(alias);
            }
        }
        let catalog_id = opt_string(map, "catalogId", "");
        if kotlin_trim(&sort_key).is_empty() && !kotlin_trim(&catalog_id).is_empty() {
            return None;
        }
        let ty = if is_null(map, "type") {
            None
        } else {
            let raw = opt_string(map, "type", "");
            if kotlin_trim(&raw).is_empty() {
                None
            } else {
                Some(raw)
            }
        };
        Some(School {
            sort_key,
            name,
            url: opt_string(map, "url", ""),
            ty,
            status: crate::catalog::normalize_status(Some(&opt_string(map, "status", ""))),
            aliases,
            sort_key_full: opt_string(map, "sortKeyFull", ""),
            enable_fetch: opt_boolean(map, "enableFetch", false),
            cities: Vec::new(),
            catalog_id,
        })
    }

    fn course_to_json(course: &Course) -> Value {
        json!({
            "name": course.name,
            "room": course.room,
            "teacher": course.teacher,
            "day": course.day,
            "startNode": course.start_node,
            "endNode": course.end_node,
            "startWeek": course.start_week,
            "endWeek": course.end_week,
            "type": course.course_type,
            "startTime": course.start_time,
            "endTime": course.end_time,
            "credit": course.credit,
            "note": course.note,
        })
    }

    fn course_from_json(map: &Map<String, Value>) -> Option<Course> {
        let course = Course {
            name: opt_string(map, "name", ""),
            room: opt_string(map, "room", ""),
            teacher: opt_string(map, "teacher", ""),
            day: opt_int(map, "day", 0),
            start_node: opt_int(map, "startNode", 0),
            end_node: opt_int(map, "endNode", 0),
            start_week: opt_int(map, "startWeek", 0),
            end_week: opt_int(map, "endWeek", 0),
            course_type: opt_int(map, "type", 0),
            start_time: opt_string(map, "startTime", ""),
            end_time: opt_string(map, "endTime", ""),
            credit: opt_double(map, "credit", 0.0) as f32,
            note: opt_string(map, "note", ""),
        };
        let valid = kotlin_trim(&course.name).is_empty().eq(&false)
            && (1..=7).contains(&course.day)
            && course.start_node >= 1
            && course.end_node >= course.start_node
            && course.start_week >= 1
            && course.end_week >= course.start_week
            && (0..=2).contains(&course.course_type)
            && course.credit.is_finite()
            && ((course.start_time.is_empty() && course.end_time.is_empty())
                || Course::is_valid_time_range(&course.start_time, &course.end_time));
        valid.then_some(course)
    }

    fn period_to_json(period: &JwImportDraftPeriod) -> Value {
        json!({ "node": period.node, "start": period.start, "end": period.end })
    }

    fn period_from_json(map: &Map<String, Value>) -> Option<JwImportDraftPeriod> {
        use std::sync::LazyLock;
        static CLOCK: LazyLock<fancy_regex::Regex> =
            LazyLock::new(|| fancy_regex::Regex::new(r"\A[0-9]{2}:[0-9]{2}\z").expect("clock"));
        let period = JwImportDraftPeriod {
            node: opt_int(map, "node", 0),
            start: opt_string(map, "start", ""),
            end: opt_string(map, "end", ""),
        };
        let valid = period.node >= 1
            && ((kotlin_trim(&period.start).is_empty() && kotlin_trim(&period.end).is_empty())
                || (CLOCK.is_match(&period.start).unwrap_or(false)
                    && CLOCK.is_match(&period.end).unwrap_or(false)
                    && period.start < period.end));
        valid.then_some(period)
    }

    /// toJson(:59-80)。JSONObject 键序无契约(见 jw-0 坑表), 输出为紧凑 JSON。
    pub fn to_json(snapshot: &JwImportDraftSnapshot) -> String {
        let mut root = Map::new();
        root.insert("schemaVersion".into(), json!(Self::SCHEMA_VERSION));
        root.insert("phase".into(), json!(snapshot.phase.name()));
        root.insert("school".into(), Self::school_to_json(&snapshot.school));
        root.insert(
            "courses".into(),
            Value::Array(snapshot.courses.iter().map(Self::course_to_json).collect()),
        );
        root.insert(
            "periods".into(),
            Value::Array(snapshot.periods.iter().map(Self::period_to_json).collect()),
        );
        root.insert("termStartDate".into(), json!(snapshot.term_start_date));
        root.insert("termWeekCount".into(), json!(snapshot.term_week_count));
        if let Some(text) = &snapshot.term_week_text {
            root.insert("termWeekText".into(), json!(text));
        }
        root.insert(
            "datedCourseOrigin".into(),
            json!(snapshot.dated_course_origin),
        );
        root.insert("tableName".into(), json!(snapshot.table_name));
        root.insert("smartConfigJson".into(), json!(snapshot.smart_config_json));
        root.insert(
            "importSourceJson".into(),
            json!(snapshot.import_source_json),
        );
        root.insert(
            "selectedSgAdapterId".into(),
            json!(snapshot.selected_sg_adapter_id),
        );
        root.insert(
            "comboScheduleJson".into(),
            json!(snapshot.combo_schedule_json),
        );
        Value::Object(root).to_string()
    }

    /// fromJson(:83-133): runCatching 语义, 任何非法/不完整外部载荷 → None。
    pub fn from_json(json_text: &str) -> Option<JwImportDraftSnapshot> {
        let root = strict_object(json_text)?;
        if opt_int(&root, "schemaVersion", -1) != Self::SCHEMA_VERSION {
            return None;
        }
        let phase = JwImportDraftPhase::from_name(&opt_string(
            &root,
            "phase",
            JwImportDraftPhase::ConfigureConfirm.name(),
        ))?;
        let school = Self::school_from_json(opt_object(&root, "school")?)?;
        let courses_json = opt_array(&root, "courses")?;
        let periods_json = opt_array(&root, "periods")?;
        let mut courses = Vec::new();
        for item in courses_json {
            let Value::Object(map) = item else {
                return None;
            };
            courses.push(Self::course_from_json(map)?);
        }
        let mut periods = Vec::new();
        for item in periods_json {
            let Value::Object(map) = item else {
                return None;
            };
            periods.push(Self::period_from_json(map)?);
        }
        let term_week_count = if !root.contains_key("termWeekCount") {
            0
        } else {
            let raw = match root.get("termWeekCount") {
                None | Some(Value::Null) => return None,
                Some(v) => value_to_string(v),
            };
            let parsed = kotlin_to_int_or_null(&raw)?;
            if !(0..=366).contains(&parsed) {
                return None;
            }
            parsed
        };
        let term_week_text = if root.contains_key("termWeekText") {
            match root.get("termWeekText") {
                Some(Value::String(s)) => Some(s.clone()),
                _ => return None,
            }
        } else {
            None
        };
        let dated_course_origin = opt_string(&root, "datedCourseOrigin", "");
        if !dated_course_origin.is_empty() {
            let monday = crate::calendar::shsmu::monday(&dated_course_origin)?;
            if monday.format("%Y-%m-%d").to_string() != dated_course_origin {
                return None;
            }
        }
        let import_source_json = opt_string(&root, "importSourceJson", "");
        if !import_source_json.is_empty() && JwSgSourceMetadata::read(&import_source_json).is_none()
        {
            return None;
        }
        Some(JwImportDraftSnapshot {
            school,
            courses,
            periods,
            term_start_date: opt_string(&root, "termStartDate", ""),
            table_name: opt_string(&root, "tableName", ""),
            smart_config_json: opt_string(&root, "smartConfigJson", ""),
            phase,
            term_week_count,
            dated_course_origin,
            import_source_json,
            selected_sg_adapter_id: opt_string(&root, "selectedSgAdapterId", ""),
            term_week_text,
            combo_schedule_json: opt_string(&root, "comboScheduleJson", ""),
        })
    }

    /// toSchoolSourceJson(:136-141)。
    pub fn to_school_source_json(school: &School) -> String {
        json!({
            "schemaVersion": Self::SCHOOL_SOURCE_SCHEMA_VERSION,
            "sourceType": "jw",
            "school": Self::school_to_json(school),
        })
        .to_string()
    }

    fn parse_school_source_json(json_text: &str) -> Option<School> {
        let root = strict_object(json_text)?;
        if opt_int(&root, "schemaVersion", -1) != Self::SCHOOL_SOURCE_SCHEMA_VERSION
            || opt_string(&root, "sourceType", "") != "jw"
        {
            return None;
        }
        let school = Self::school_from_json(opt_object(&root, "school")?)?;
        school.can_import().then_some(school)
    }

    /// schoolFromSourceJson(:144-172): sourceVerified=false 恒 None(verified 闸)。
    pub fn school_from_source_json(
        json_text: &str,
        catalog: &[School],
        source_verified: bool,
    ) -> Option<School> {
        if !source_verified {
            return None;
        }
        let snapshot = Self::parse_school_source_json(json_text)?;
        let matches: Vec<&School> = if !kotlin_trim(&snapshot.catalog_id).is_empty() {
            catalog
                .iter()
                .filter(|s| s.catalog_id == snapshot.catalog_id)
                .collect()
        } else {
            catalog
                .iter()
                .filter(|s| {
                    s.sort_key == snapshot.sort_key
                        && s.name == snapshot.name
                        && s.url == snapshot.url
                        && s.ty == snapshot.ty
                })
                .collect()
        };
        let catalog_match = if matches.len() == 1 {
            let school = matches[0];
            (school.can_import()
                && snapshot.sort_key == school.sort_key
                && snapshot.name == school.name
                && snapshot.ty == school.ty)
                .then(|| school.clone())
        } else {
            None
        };
        if catalog_match.is_some() || !matches.is_empty() {
            return catalog_match;
        }
        if !kotlin_trim(&snapshot.catalog_id).is_empty()
            || !kotlin_trim(&snapshot.sort_key).is_empty()
        {
            return None;
        }
        // 确认导入允许目录外学校: 保留精确 URL 供下次更新; 备份/文件导入永不置 verified。
        (snapshot.can_import() && snapshot.is_supported()).then_some(snapshot)
    }
}

// ---------------------------------------------------------------------------
// JwSgSourceMetadata.kt — read/capture
// ---------------------------------------------------------------------------

/// JwSgSourceMetadata(JwSgSourceMetadata.kt)。
pub struct JwSgSourceMetadata;

impl JwSgSourceMetadata {
    /// read(:22-46): None = 非法, 不发明默认值。
    pub fn read(json_text: &str) -> Option<Map<String, Value>> {
        let root = strict_object(json_text)?;
        // opt("schemaVersion") != 1: 严格数值 1(字符串"1"/浮点 1.0 都不等)。
        match root.get("schemaVersion") {
            Some(Value::Number(n)) if n.as_i64() == Some(1) => {}
            _ => return None,
        }
        let config = opt_object(&root, "config")?;
        if root.contains_key("adapter") {
            let adapter = opt_object(&root, "adapter")?;
            for key in ["schoolId", "adapterId", "name", "category", "importUrl"] {
                if adapter.contains_key(key) && !matches!(adapter.get(key), Some(Value::String(_)))
                {
                    return None;
                }
            }
        }
        if config.contains_key("semesterStartDate") && !is_null(config, "semesterStartDate") {
            let Some(Value::String(date)) = config.get("semesterStartDate") else {
                return None;
            };
            let parsed = crate::calendar::parse_date(Some(date))?;
            if parsed.format("%Y-%m-%d").to_string() != *date {
                return None;
            }
        }
        const MAX_SAFE: i64 = 9_007_199_254_740_991;
        for (key, lo, hi) in [
            ("semesterTotalWeeks", 1i64, 366i64),
            ("firstDayOfWeek", 1, 7),
            ("defaultClassDuration", 1, MAX_SAFE),
            ("defaultBreakDuration", 0, MAX_SAFE),
        ] {
            if config.contains_key(key) {
                let Some(Value::Number(n)) = config.get(key) else {
                    return None;
                };
                let integer = kotlin_to_int64_or_null(&value_to_string(&Value::Number(n.clone())))?;
                if integer < lo || integer > hi {
                    return None;
                }
            }
        }
        Some(root)
    }

    /// capture(:8-20): 非 sg_asset 或非对象开头 → ""。
    pub fn capture(source: &str, ty: Option<&str>) -> Result<String, String> {
        if ty != Some("sg_asset") || !source.trim_start().starts_with('{') {
            return Ok(String::new());
        }
        let root = strict_object(source).ok_or_else(|| "Invalid JSON source".to_string())?;
        if root.get("sleepySgAsset") != Some(&Value::Bool(true)) {
            return Ok(String::new());
        }
        let config = opt_object(&root, "config").ok_or_else(|| "config missing".to_string())?;
        let mut metadata = Map::new();
        metadata.insert("schemaVersion".into(), json!(1));
        metadata.insert("config".into(), Value::Object(config.clone()));
        if root.contains_key("adapter") {
            let adapter =
                opt_object(&root, "adapter").ok_or_else(|| "adapter invalid".to_string())?;
            metadata.insert("adapter".into(), Value::Object(adapter.clone()));
        }
        let text = Value::Object(metadata).to_string();
        if Self::read(&text).is_none() {
            return Err("Invalid source timetable metadata".to_string());
        }
        Ok(text)
    }
}

/// Kotlin String.toLongOrNull(基线消费点 JwSgSourceMetadata.kt:41) —
/// core-5 收敛: 消费 core 公共单点(JDK17 oracle 口径), 本地副本已删。
fn kotlin_to_int64_or_null(raw: &str) -> Option<i64> {
    sleepy_core::format::kotlin_to_long(raw)
}

// ---------------------------------------------------------------------------
// ExitDraftState.kt — 纯归约器(持久化副作用留在调用方)
// ---------------------------------------------------------------------------

/// ExitDraftChoice(:20-24)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitDraftChoice {
    Continue,
    KeepDraft,
    DeleteDraft,
}

/// ExitDraftState(:27-30)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ExitDraftState {
    pub active_import: bool,
    pub confirmation_visible: bool,
}

/// ExitDraftEvent(:32-35)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitDraftEvent {
    RequestExit,
    Choose(ExitDraftChoice),
}

/// ExitDraftOutcome(:37-42)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitDraftOutcome {
    None,
    FinishDirectly,
    KeepDraft,
    DeleteDraft,
}

/// ExitDraftReduction(:44-47)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitDraftReduction {
    pub state: ExitDraftState,
    pub outcome: ExitDraftOutcome,
}

/// reduceExitDraftState(:52-72)。
pub fn reduce_exit_draft_state(state: ExitDraftState, event: ExitDraftEvent) -> ExitDraftReduction {
    match event {
        ExitDraftEvent::RequestExit => {
            if state.active_import {
                ExitDraftReduction {
                    state: ExitDraftState {
                        confirmation_visible: true,
                        ..state
                    },
                    outcome: ExitDraftOutcome::None,
                }
            } else {
                ExitDraftReduction {
                    state: ExitDraftState {
                        confirmation_visible: false,
                        ..state
                    },
                    outcome: ExitDraftOutcome::FinishDirectly,
                }
            }
        }
        ExitDraftEvent::Choose(choice) => {
            let outcome = match choice {
                ExitDraftChoice::Continue => ExitDraftOutcome::None,
                ExitDraftChoice::KeepDraft => ExitDraftOutcome::KeepDraft,
                ExitDraftChoice::DeleteDraft => ExitDraftOutcome::DeleteDraft,
            };
            ExitDraftReduction {
                state: ExitDraftState {
                    confirmation_visible: false,
                    ..state
                },
                outcome,
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 返回键决策(JwImportBackNavigationTest / JwWebViewLoginScreen BackHandler)
// ---------------------------------------------------------------------------

/// Activity 级 stage(JwImportActivity Stage)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportStage {
    SelectSchool,
    WebViewLogin,
    Preview,
    ConfigureConfirm,
}

/// 登录页返回动作(JwWebViewLoginScreen.kt:454-462)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginBackAction {
    /// editingUrl=true → 只关编辑器, 不消费导航。
    CloseUrlEditor,
    /// cancelCapture + webView.goBack。
    CancelCaptureAndGoBack,
    /// cancelCapture + onBack(返回过滤后学校列表, 保留查询文本)。
    CancelCaptureAndExitToSchoolList,
}

/// 登录页 BackHandler 纯决策。
pub fn login_back_action(
    editing_url: bool,
    can_go_back: bool,
    web_view_present: bool,
) -> LoginBackAction {
    if editing_url {
        return LoginBackAction::CloseUrlEditor;
    }
    if web_view_present && can_go_back {
        LoginBackAction::CancelCaptureAndGoBack
    } else {
        LoginBackAction::CancelCaptureAndExitToSchoolList
    }
}

/// Activity 级系统返回决策(JwImportBackNavigationTest 五个场景):
/// 学校列表再返回 → finish; 登录页无 web 历史 → 回过滤后学校列表(保留 query);
/// activeImport 置位且在学校选择页 → 请求退出确认。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityBackAction {
    Finish,
    ReturnToFilteredSchoolList,
    RequestExitConfirmation,
    DelegateToLoginHandler,
}

pub fn activity_back_action(
    stage: ImportStage,
    active_import: bool,
    login: Option<(bool, bool, bool)>,
) -> ActivityBackAction {
    match stage {
        ImportStage::SelectSchool => {
            if active_import {
                ActivityBackAction::RequestExitConfirmation
            } else {
                ActivityBackAction::Finish
            }
        }
        ImportStage::WebViewLogin => {
            if let Some((editing_url, can_go_back, present)) = login {
                match login_back_action(editing_url, can_go_back, present) {
                    LoginBackAction::CancelCaptureAndExitToSchoolList => {
                        ActivityBackAction::ReturnToFilteredSchoolList
                    }
                    _ => ActivityBackAction::DelegateToLoginHandler,
                }
            } else {
                ActivityBackAction::ReturnToFilteredSchoolList
            }
        }
        _ => ActivityBackAction::DelegateToLoginHandler,
    }
}

// ---------------------------------------------------------------------------
// 确认提交校验(JwImportActivity.kt:959-967)
// ---------------------------------------------------------------------------

pub const MSG_INVALID_SEMESTER_WEEKS_FMT: &str = "总周数须在 %d 至 366 之间";
pub const MSG_START_DATE_FORMAT: &str = "日期格式应为YYYY-MM-DD";

/// 周数确认: minimumWeeks = courses.maxOf{endWeek}; toIntOrNull in minimum..366。
pub fn validate_confirmed_weeks(courses: &[Course], term_week_text: &str) -> Result<i32, String> {
    let minimum_weeks = courses.iter().map(|c| c.end_week).max().unwrap_or(0);
    let confirmed = kotlin_to_int_or_null(term_week_text)
        .filter(|w| (minimum_weeks..=366).contains(w))
        .ok_or_else(|| format!("总周数须在 {minimum_weeks} 至 366 之间"))?;
    Ok(confirmed)
}

/// 开学日期确认: java.time.LocalDate.parse 严格 ISO。
pub fn validate_confirmed_start_date(start_date: &str) -> Result<(), String> {
    chrono::NaiveDate::parse_from_str(start_date, "%Y-%m-%d")
        .map(|_| ())
        .map_err(|_| MSG_START_DATE_FORMAT.to_string())
}

// ---------------------------------------------------------------------------
// 草稿恢复决策(JwImportActivity.kt:656-705)
// ---------------------------------------------------------------------------

/// 恢复后的确认页配置(纯决策部分; stage 路由与 UI 状态留在壳层)。
#[derive(Debug, Clone, PartialEq)]
pub struct RestoredDraftConfig {
    pub term_week_text: String,
    pub term_week_count: i32,
    pub table_name: String,
    pub stage: ImportStage,
    pub school_notice: Option<School>,
    pub bind_period_table_id: i64,
    pub active_import: bool,
}

/// termWeekText 回退链: snapshot.termWeekText ?: termWeekCount>0.toString()
/// ?: courses.maxOfOrNull{endWeek}?.toString().orEmpty(); count=text.toIntOrNull()?:0。
/// tableName 空白 → "教务导入 - {school.name}"。
pub fn restore_draft_config(snapshot: &JwImportDraftSnapshot) -> RestoredDraftConfig {
    let term_week_text = snapshot
        .term_week_text
        .clone()
        .or_else(|| (snapshot.term_week_count > 0).then(|| snapshot.term_week_count.to_string()))
        .or_else(|| {
            snapshot
                .courses
                .iter()
                .map(|c| c.end_week)
                .max()
                .map(|w| w.to_string())
        })
        .unwrap_or_default();
    let term_week_count = kotlin_to_int_or_null(&term_week_text).unwrap_or(0);
    let table_name = if kotlin_trim(&snapshot.table_name).is_empty() {
        format!("教务导入 - {}", snapshot.school.name)
    } else {
        snapshot.table_name.clone()
    };
    let (stage, school_notice) = match snapshot.phase {
        JwImportDraftPhase::WebviewLogin => {
            if snapshot.requires_school_confirmation() {
                (ImportStage::SelectSchool, Some(snapshot.school.clone()))
            } else {
                (ImportStage::WebViewLogin, None)
            }
        }
        JwImportDraftPhase::ConfigureConfirm => (ImportStage::ConfigureConfirm, None),
    };
    RestoredDraftConfig {
        term_week_text,
        term_week_count,
        table_name,
        stage,
        school_notice,
        bind_period_table_id: -1,
        active_import: true,
    }
}

/// 更新入口授权闸(JwImportActivity.kt:151-178): 目标表必须 verified,
/// schoolFromSourceJson 命中才授权; 否则关页。
pub fn update_entry_authorization(
    target_verified: bool,
    target_source_json: &str,
    catalog: &[School],
) -> Option<String> {
    if !target_verified {
        return None;
    }
    let school = JwImportDraftCodec::school_from_source_json(target_source_json, catalog, true)?;
    Some(JwImportDraftCodec::to_school_source_json(&school))
}

// ---------------------------------------------------------------------------
// JwImportViewModel.toCourseEntities(:650-681)
// ---------------------------------------------------------------------------

/// JwCourse → CourseEntity 映射(require 语义 → Result)。
pub fn to_course_entities(
    courses: &[Course],
    table_id: i64,
    default_color: &str,
) -> Result<Vec<sleepy_core::model::Course>, String> {
    courses
        .iter()
        .map(|jw| {
            if !((1..=7).contains(&jw.day)
                && jw.start_node >= 1
                && jw.end_node >= jw.start_node
                && jw.start_week >= 1
                && jw.end_week >= jw.start_week
                && (0..=2).contains(&jw.course_type))
            {
                return Err(format!("课程的星期、节次或周次无效：{}", jw.name));
            }
            if !((jw.start_time.is_empty() && jw.end_time.is_empty())
                || Course::is_valid_time_range(&jw.start_time, &jw.end_time))
            {
                return Err(format!("课程起止时间无效：{}", jw.name));
            }
            let step = jw.end_node - jw.start_node + 1;
            let has_actual_time = jw.has_actual_time();
            Ok(sleepy_core::model::Course {
                id: 0,
                group_id: String::new(),
                table_id,
                course_name: if kotlin_trim(&jw.name).is_empty() {
                    "未命名".to_string()
                } else {
                    jw.name.clone()
                },
                teacher: jw.teacher.clone(),
                room: jw.room.clone(),
                day: jw.day,
                start_node: jw.start_node,
                step,
                start_week: jw.start_week,
                end_week: jw.end_week,
                week_type: jw.course_type,
                color: default_color.to_string(),
                own_time: has_actual_time,
                // Android CourseEntity.kt:104 默认 false; 实际钟点不代表边缘节次。
                is_irregular_node: false,
                start_time: jw.start_time.clone(),
                end_time: jw.end_time.clone(),
                credit: jw.credit,
                note: jw.note.clone(),
                ..sleepy_core::model::Course::default()
            })
        })
        .collect()
}

// ---------------------------------------------------------------------------
// FrameCaptureStatus + 错误映射(JwImportErrorMessagesTest 六类)
// ---------------------------------------------------------------------------

/// FrameCaptureStatus(JwWebViewFrameCapture.kt:18-35), 8 值。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameCaptureStatus {
    Ok,
    EmptySemester,
    WrongPage,
    CrossDomainIframeBlocked,
    ContainerEmptyAfterDelay,
    SessionExpired,
    IframeNavPending,
    Unknown,
}

/// 6 类错误状态 → 用户文案; OK/EMPTY_SEMESTER 不路由错误文案(None)。
pub fn frame_capture_error_message(status: FrameCaptureStatus, hint: &str) -> Option<String> {
    match status {
        FrameCaptureStatus::CrossDomainIframeBlocked => Some(format!(
            "检测到跨域内嵌框架，无法读取课表（{hint}）。请在校园网/VPN 环境下直接打开课表页后再试"
        )),
        FrameCaptureStatus::ContainerEmptyAfterDelay => Some(
            "课表区域已找到但内容尚未加载完成，请等待页面完整显示课表后再次点「导入此页」"
                .to_string(),
        ),
        FrameCaptureStatus::IframeNavPending => {
            Some("课表框架尚未开始加载，请等待页面完整显示课表后再点「导入此页」".to_string())
        }
        FrameCaptureStatus::WrongPage => {
            Some("当前页面不是课表页，请先登录并进入「个人课表」页面".to_string())
        }
        FrameCaptureStatus::SessionExpired => {
            Some("登录已过期，请在页面中重新登录后再点「导入此页」".to_string())
        }
        FrameCaptureStatus::Unknown => Some(format!("抓取失败: {hint}")),
        FrameCaptureStatus::Ok | FrameCaptureStatus::EmptySemester => None,
    }
}

// ---------------------------------------------------------------------------
// DiagMapper(JwImportActivity.kt:1593-1681, mapForTest=context null 静态兜底)
// ---------------------------------------------------------------------------

/// JwParseDiagnostics.Category。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagCategory {
    SessionExpired,
    NoTableContainer,
    HeaderNoNode,
    ImageOrEmptyCells,
    EmptySemester,
    WrongProtocol,
    UnknownEmpty,
}

/// JwParseDiagnostics.Result 的映射输入子集。
#[derive(Debug, Clone)]
pub struct DiagResult {
    pub category: DiagCategory,
    pub matched_features: Vec<String>,
}

/// DiagMapper.mapForTest(:1596-1597) → mapImpl(context=null)。
pub fn diag_message(diag: &DiagResult, school: &School) -> String {
    let features = diag
        .matched_features
        .iter()
        .take(5)
        .cloned()
        .collect::<Vec<_>>()
        .join("/");
    let base = match diag.category {
        DiagCategory::SessionExpired => format!(
            "{} 的会话已过期或未登录。请重新登录后停留到「个人课表」页再点抓取", school.name),
        DiagCategory::NoTableContainer => format!(
            "{} 的页面未找到课表容器。可能原因：①抓取时机过早课表未加载；②页面为图片课表或跨域 iframe；③教务系统已升级", school.name),
        DiagCategory::HeaderNoNode => format!(
            "{} 的课表缺少逐节行头。可能为图片课表或组头合并", school.name),
        DiagCategory::ImageOrEmptyCells => format!(
            "{} 的课表单元格为图片，无法识别。请改用文件导入或手动添加课程", school.name),
        DiagCategory::EmptySemester => format!(
            "{} 的页面声明本学期暂无课程。请确认已选对学期", school.name),
        DiagCategory::WrongProtocol => format!(
            "{} 的学校标注协议与实际页面不一致。请反馈开发者", school.name),
        DiagCategory::UnknownEmpty => format!(
            "{} 解析结果为空。诊断特征：{}", school.name, features),
    };
    const CAMPUS_HOSTS: [&str; 24] = [
        "jwgl.lyu.edu.cn",
        "jwxt.lyu.edu.cn",
        "jwxt.neu.edu.cn",
        "newxk.urp.seu.edu.cn",
        "xsjw2018.jw.scut.edu.cn",
        "jxglstu.hfut.edu.cn",
        "zdbk.zju.edu.cn",
        "jw.ustc.edu.cn",
        "jwms.bit.edu.cn",
        "jxzxehallapp.bit.edu.cn",
        "csujwc.its.csu.edu.cn",
        "jwxt.whut.edu.cn",
        "jwxt.scnu.edu.cn",
        "hdjw.hnu.edu.cn",
        "jw.ruc.edu.cn",
        "jw.dhu.edu.cn",
        "jw.ahu.edu.cn",
        "jwxt.cumtb.edu.cn",
        "jwxt.ybu.edu.cn",
        "jwgl.shzu.edu.cn",
        "eams.uestc.edu.cn",
        "eams.sufe.edu.cn",
        "jwglnew.hunnu.edu.cn",
        "aao-eas.nuaa.edu.cn",
    ];
    let school_hint = if CAMPUS_HOSTS.iter().any(|h| school.url.contains(h))
        || school.url == "https://scu.edu.cn/"
        || school.url.contains("jwgl.gzhmu.edu.cn")
    {
        "该校教务系统仅校内可访问。若在校外，请先连接校园网或 VPN 后再试"
    } else if school
        .ty
        .as_deref()
        .map(|t| ["qz", "qz_crazy", "qz_br", "qz_with_node", "qz_old"].contains(&t))
        .unwrap_or(false)
    {
        "若强智教务长时间无法加载，多为会话被踢或校外网络限制，请重新登录或换网络"
    } else {
        ""
    };
    let hint_part = if kotlin_trim(school_hint).is_empty() {
        String::new()
    } else {
        format!("\n\n{school_hint}")
    };
    if diag.category == DiagCategory::UnknownEmpty {
        format!("{base}（{features}）{hint_part}")
    } else {
        format!("{base}{hint_part}")
    }
}

// ---------------------------------------------------------------------------
// JwImportReport.kt + JwProtocol.displayName
// ---------------------------------------------------------------------------

/// JwProtocol.ALL_TYPES(:460-468), 36 项 UI 顺序。
pub const ALL_TYPES: [&str; 36] = [
    "wisedu",
    "cqu",
    "chaoxing",
    "boya_pp",
    "eams5",
    "classic_eams",
    "kust",
    "nuit",
    "pku",
    "bnuz",
    "cf",
    "cf_new",
    "hnust",
    "hniu",
    "seu",
    "zju",
    "ustc",
    "scu",
    "neu",
    "whut",
    "bjtu",
    "yethan",
    "zf",
    "zf_1",
    "urp",
    "urp_new",
    "zf_new",
    "qz",
    "qz_crazy",
    "qz_br",
    "qz_with_node",
    "qz_ieas",
    "qz_app",
    "ucas",
    "qz_old",
    "sg_asset",
];

/// JwProtocol.WAKEUP_COMPAT_TYPES(:471-499), 与 ALL_TYPES 互不重叠。
pub const WAKEUP_COMPAT_TYPES: [&str; 145] = [
    "shuwei_m",
    "xatu_shuwei",
    "sias_shuwei",
    "snut_shuwei",
    "uestc_shuwei",
    "hunnu_shuwei",
    "xsyu_shuwei",
    "nwpu",
    "jmu",
    "shuwei_new",
    "ahnu",
    "hfu",
    "huat",
    "seu_2017",
    "shu2024",
    "tju",
    "hqu",
    "changzhou",
    "sicnu",
    "nuist",
    "sit",
    "sysu",
    "sues",
    "jz_1",
    "jz_x",
    "wist",
    "xmu",
    "swjtu_post",
    "kg_zx",
    "hbut",
    "hnjm",
    "lz",
    "nau",
    "nju",
    "cqupt",
    "xhtd",
    "xytc",
    "cidp",
    "sdpei",
    "shu",
    "jmpt",
    "lngd",
    "vatuu",
    "yzzy",
    "hit",
    "buaa",
    "gxic",
    "gxnu",
    "jxnu",
    "nnutc",
    "shsmu",
    "ygu",
    "xjtu_post",
    "uestc_post",
    "bfa_post",
    "gdbyxy",
    "cupl_post",
    "ysu_post",
    "whu_post",
    "hrbeu_post",
    "shtu_post",
    "ustc_post",
    "xauat_post",
    "zju_post",
    "csv",
    "shuwei_old",
    "jnu",
    "swust",
    "qz_2017",
    "qz_2024",
    "qz_fspt",
    "qz_ustb",
    "zf_cls",
    "jmucy",
    "nuaajc",
    "qmu",
    "javtc",
    "hitsz",
    "sustech",
    "uic",
    "cityu",
    "stu",
    "nfu",
    "fstvc",
    "gdbh",
    "gliet",
    "cnu",
    "login_xbellsoft",
    "cdut",
    "gzhuyjs",
    "dhu",
    "ecjtu",
    "zptc",
    "ctgu",
    "nyist",
    "jxau",
    "ccibe",
    "cppu",
    "shcc",
    "ahmu",
    "gdei",
    "jlu_post",
    "hbmzu",
    "nua",
    "stum",
    "hust",
    "aic",
    "bfa",
    "fdu",
    "ztvtit",
    "ruc",
    "sdu",
    "seig",
    "simc",
    "chaoxing_share",
    "shtu_post_2024",
    "kingosoft",
    "jlict_qz_old",
    "ccut_qz_old",
    "ccsu_qz_old",
    "urp_new_ajax",
    "qz_single_node",
    "qz_njust",
    "qz_wit",
    "qz_ecust",
    "qz_ahut",
    "qz_bjfu",
    "kingo_new",
    "kingo_zx",
    "jz",
    "south_soft",
    "login_chaoxing",
    "shuwei_json",
    "umooc",
    "yl",
    "suda_post",
    "cumtb",
    "xju_post",
    "thu",
    "nwpu_post",
    "new_urp_super",
    "ecupl",
    "ecupl_script",
    "ecupl_super",
    "scau",
];

/// JwProtocol.displayName(:501-680)。表驱动, 未命中回显 type 本身, None → ""。
pub fn protocol_display_name(ty: Option<&str>) -> String {
    const NAMES: &[(&str, &str)] = &[
        ("shuwei_m", "树维教务（shuwei_m）"),
        ("xatu_shuwei", "树维教务（xatu_shuwei）"),
        ("sias_shuwei", "树维教务（sias_shuwei）"),
        ("snut_shuwei", "树维教务（snut_shuwei）"),
        ("uestc_shuwei", "树维教务（uestc_shuwei）"),
        ("hunnu_shuwei", "树维教务（hunnu_shuwei）"),
        ("xsyu_shuwei", "树维教务（xsyu_shuwei）"),
        ("nwpu", "西北工业大学教务"),
        ("jmu", "集美大学教务"),
        ("shuwei_new", "树维新版教务"),
        ("ahnu", "安徽师范大学教务"),
        ("hfu", "HFU教务"),
        ("huat", "湖北汽车工业学院教务"),
        ("seu_2017", "东南大学2017教务"),
        ("shu2024", "上海大学2024教务"),
        ("tju", "同济大学教务"),
        ("hqu", "华侨大学教务"),
        ("changzhou", "常州模板教务"),
        ("sicnu", "四川师范大学教务"),
        ("nuist", "NUIST模板教务"),
        ("sit", "上海应用技术大学教务"),
        ("sysu", "中山大学教务"),
        ("sues", "上海工程技术大学教务"),
        ("jz_1", "金智课程表"),
        ("jz_x", "金智扩展课程表"),
        ("wist", "武汉船舶课程表"),
        ("xmu", "厦门大学教务"),
        ("swjtu_post", "西南交通大学研究生教务"),
        ("kg_zx", "青果正选课程表"),
        ("hbut", "湖北工业大学教务"),
        ("hnjm", "河南经贸职业学院教务"),
        ("lz", "LZ模板教务"),
        ("nau", "南京审计大学教务"),
        ("nju", "南京大学教务"),
        ("cqupt", "重庆邮电大学教务"),
        ("xhtd", "西华通达教务"),
        ("xytc", "襄阳模板教务"),
        ("cidp", "防灾科技学院教务"),
        ("sdpei", "山东体育学院教务"),
        ("shu", "上海大学旧版教务"),
        ("jmpt", "江门职业技术学院教务"),
        ("lngd", "轨道装备教务"),
        ("vatuu", "Vatuu教务"),
        ("yzzy", "永州职业技术学院教务"),
        ("hit", "哈尔滨工业大学教务"),
        ("buaa", "北京航空航天大学教务"),
        ("gxic", "广西工业职业技术学院教务"),
        ("gxnu", "广西师范大学教务"),
        ("jxnu", "江西师范大学教务"),
        ("nnutc", "南京师范大学泰州学院教务"),
        ("shsmu", "上海交通大学医学院教务"),
        ("ygu", "阳光学院教务"),
        ("xjtu_post", "西安交通大学研究生教务"),
        ("uestc_post", "电子科技大学研究生教务"),
        ("bfa_post", "北京电影学院研究生教务"),
        ("gdbyxy", "广东白云学院教务"),
        ("cupl_post", "中国政法大学研究生教务"),
        ("ysu_post", "燕山大学研究生教务"),
        ("whu_post", "武汉大学研究生教务"),
        ("hrbeu_post", "哈尔滨工程大学研究生教务"),
        ("shtu_post", "上海科技大学旧版研究生教务"),
        ("ustc_post", "中国科学技术大学研究生教务"),
        ("xauat_post", "西安建筑科技大学研究生教务"),
        ("zju_post", "浙江大学研究生教务"),
        ("csv", "CSV 课程表"),
        ("shuwei_old", "树维旧版教务"),
        ("jnu", "JNU 旧版教务"),
        ("swust", "西南科技大学教务"),
        ("qz_2017", "强智 2017 课表"),
        ("qz_2024", "强智 2024 课表"),
        ("qz_fspt", "佛山职业技术学院强智教务"),
        ("qz_ustb", "北京科技大学强智教务"),
        ("zf_cls", "正方班级课表"),
        ("jmucy", "集美大学诚毅学院教务"),
        ("nuaajc", "南航金城学院教务"),
        ("qmu", "齐齐哈尔医学院教务"),
        ("javtc", "江西航空职业技术学院教务"),
        ("hitsz", "哈工大深圳教务"),
        ("sustech", "南方科技大学教务"),
        ("uic", "UIC 旧版教务"),
        ("cityu", "CityU 课表"),
        ("stu", "汕头大学旧版教务"),
        ("nfu", "南方学院教务"),
        ("bfa", "北京电影学院教务"),
        ("hust", "华中科技大学教务"),
        ("aic", "AIC 智能校园教务"),
        ("hbmzu", "湖北民族大学教务"),
        ("nua", "南京艺术学院教务"),
        ("stum", "STUM 移动教务"),
        ("ahmu", "AHMU 教务"),
        ("gdei", "广东第二师范学院教务"),
        ("jlu_post", "吉林大学研究生教务"),
        ("ccibe", "CCIBE 教务"),
        ("cppu", "CPPU 教务"),
        ("shcc", "SHCC 教务"),
        ("fstvc", "FSTVC 教务"),
        ("gdbh", "桂电北海教务"),
        ("gliet", "桂电教务"),
        ("cnu", "CNU 教务"),
        ("login_xbellsoft", "Xbellsoft 教务"),
        ("cdut", "成都理工旧版教务"),
        ("gzhuyjs", "广州大学研究生教务"),
        ("dhu", "东华大学旧版教务"),
        ("ecjtu", "华东交通旧版教务"),
        ("zptc", "浙江邮电教务"),
        ("ctgu", "CTGU 旧版教务"),
        ("nyist", "南阳理工学院旧版教务"),
        ("jxau", "江西农业大学旧版教务"),
        ("fdu", "复旦大学教务"),
        ("ztvtit", "浙江交通职业技术学院教务"),
        ("ruc", "中国人民大学教务"),
        ("sdu", "山东大学教务"),
        ("seig", "广州软件学院教务"),
        ("shtu_post_2024", "上海科技大学研究生教务"),
        ("kingosoft", "Kingosoft 周课表"),
        ("jlict_qz_old", "旧版强智教务"),
        ("ccut_qz_old", "旧版强智教务"),
        ("ccsu_qz_old", "旧版强智教务"),
        ("urp_new_ajax", "新版 URP 教务"),
        ("simc", "上海工程技术大学高职教务"),
        ("chaoxing_share", "超星分享课表"),
        ("qz_single_node", "强智教务"),
        ("qz_njust", "强智教务"),
        ("qz_wit", "强智教务"),
        ("qz_ecust", "强智教务"),
        ("qz_ahut", "强智教务"),
        ("qz_bjfu", "强智教务"),
        ("qz", "强智教务"),
        ("qz_old", "强智教务"),
        ("qz_crazy", "强智教务"),
        ("qz_br", "强智教务"),
        ("qz_with_node", "强智教务"),
        ("qz_app", "强智移动教务"),
        ("qz_ieas", "强智教务（iEAS 网络版）"),
        ("ucas", "国科大选课系统"),
        ("bjtu", "北京交通大学"),
        ("yethan", "西南交通大学 (逐专平台)"),
        ("zf", "正方教务"),
        ("zf_1", "正方教务"),
        ("zf_new", "正方教务"),
        ("urp", "URP 教务"),
        ("urp_new", "URP 教务"),
        ("cf", "青果教务"),
        ("cf_new", "青果教务（新版）"),
        ("pku", "北京大学"),
        ("bnuz", "北师珠"),
        ("kingo_new", "新青果/金智教务"),
        ("kingo_zx", "青果教务 (ZX 子变体)"),
        ("jz", "金智教务（WakeUp 兼容）"),
        ("south_soft", "南软研究生教务"),
        ("login_chaoxing", "超星教务（旧版）"),
        ("shuwei_json", "数维教务"),
        ("umooc", "UMOOC 教务"),
        ("yl", "奕联教务"),
        ("suda_post", "苏大教务"),
        ("cumtb", "矿大 EAMS5"),
        ("xju_post", "西交/新疆大学教务"),
        ("ecupl", "华东政法大学 (ECUPL)"),
        ("ecupl_script", "华东政法大学 (ECUPL Script)"),
        ("ecupl_super", "华东政法大学 (ECUPL 调度器)"),
        ("thu", "清华大学 (THU 教务)"),
        ("nwpu_post", "西北工业大学研究生教务"),
        ("scau", "华南农业大学 (SCAU)"),
        ("new_urp_super", "新 URP 教务 (数组变体)"),
        ("wisedu", "金智教务（直连）"),
        ("cqu", "重庆大学门户"),
        ("chaoxing", "超星综合教务"),
        ("boya_pp", "博雅研究生平台"),
        ("hnust", "湖南科大教务"),
        ("hniu", "湖南信息职业技术学院"),
        ("eams5", "合工大教务 (EAMS5)"),
        ("classic_eams", "金智教务（经典 EAMS）"),
        ("kust", "昆明理工大学门户"),
        ("nuit", "广东东软学院教务"),
        ("seu", "东南大学"),
        ("zju", "浙江大学"),
        ("ustc", "中国科学技术大学"),
        ("scu", "四川大学"),
        ("neu", "东北大学"),
        ("whut", "武汉理工大学"),
        ("sg_asset", "拾光适配脚本"),
        ("jw_home", "教务主页"),
        ("login", "特殊登录（v1 暂不支持）"),
        ("help", "如何选择教务类型"),
        ("maintain", "维护中"),
        ("banner", "Ellucian Banner 自助服务（美/加高校）"),
        ("studip", "Stud.IP (德语区高校)"),
    ];
    match ty {
        None => String::new(),
        Some(t) => NAMES
            .iter()
            .find(|(k, _)| *k == t)
            .map(|(_, v)| v.to_string())
            .unwrap_or_else(|| t.to_string()),
    }
}

/// JwProtocol.category(:682-709)。协议大类, WebViewLogin UI 提示文案分类;
/// 表驱动, 未命中与 None 均落 "other"(基线 else 分支)。
pub fn protocol_category(ty: Option<&str>) -> String {
    const CATEGORIES: &[(&str, &str)] = &[
        ("qz_2017", "qz"),
        ("qz_2024", "qz"),
        ("qz_fspt", "qz"),
        ("qz_ustb", "qz"),
        ("zf_cls", "zf"),
        ("simc", "other"),
        ("qz_single_node", "qz"),
        ("qz_njust", "qz"),
        ("qz_wit", "qz"),
        ("qz_ecust", "qz"),
        ("qz_ahut", "qz"),
        ("qz_bjfu", "qz"),
        ("qz", "qz"),
        ("qz_old", "qz"),
        ("qz_crazy", "qz"),
        ("qz_br", "qz"),
        ("qz_with_node", "qz"),
        ("qz_app", "qz"),
        ("qz_ieas", "qz"),
        ("ucas", "other"),
        ("zf", "zf"),
        ("zf_1", "zf"),
        ("zf_new", "zf"),
        ("urp", "urp"),
        ("urp_new", "urp"),
        ("kingo_new", "other"),
        ("kingo_zx", "other"),
        ("jz", "other"),
        ("south_soft", "other"),
        ("login_chaoxing", "other"),
        ("shuwei_json", "other"),
        ("umooc", "other"),
        ("yl", "other"),
        ("suda_post", "other"),
        ("cumtb", "other"),
        ("xju_post", "other"),
        ("thu", "other"),
        ("nwpu_post", "other"),
        ("new_urp_super", "other"),
        ("ecupl", "other"),
        ("ecupl_script", "other"),
        ("ecupl_super", "other"),
        ("scau", "other"),
        ("wisedu", "wisedu"),
        ("cqu", "cqu"),
        ("chaoxing", "chaoxing"),
        ("boya_pp", "other"),
        ("eams5", "eams5"),
        ("classic_eams", "other"),
        ("kust", "other"),
        ("nuit", "other"),
        ("seu", "other"),
        ("zju", "other"),
        ("ustc", "other"),
        ("scu", "other"),
        ("neu", "other"),
        ("whut", "other"),
        ("sg_asset", "other"),
        ("bjtu", "other"),
        ("yethan", "other"),
        ("hnust", "hnust"),
        ("hniu", "hnust"),
        ("cf", "cf"),
        ("cf_new", "cf"),
        ("pku", "other"),
        ("bnuz", "other"),
        ("banner", "other"),
        ("studip", "other"),
    ];
    match ty {
        None => "other".to_string(),
        Some(t) => CATEGORIES
            .iter()
            .find(|(k, _)| *k == t)
            .map(|(_, v)| v.to_string())
            .unwrap_or_else(|| "other".to_string()),
    }
}

/// JwImportReport(JwImportReport.kt)。
pub struct JwImportReport;

impl JwImportReport {
    pub const PASTE_MARKER: &'static str = "[Sleepy导入成功]";
    pub const UNKNOWN: &'static str = "unknown";

    /// build(:26-45)。date 为 ISO yyyy-MM-dd。
    pub fn build(
        school: &School,
        course_count: usize,
        version_name: &str,
        version_code: i32,
        date: chrono::NaiveDate,
    ) -> String {
        let catalog_id = if kotlin_trim(&school.catalog_id).is_empty() {
            Self::UNKNOWN.to_string()
        } else {
            school.catalog_id.clone()
        };
        let protocol = match &school.ty {
            Some(t) => format!("{} ({})", protocol_display_name(Some(t)), t),
            None => format!("{} ({})", Self::UNKNOWN, Self::UNKNOWN),
        };
        let url = if kotlin_trim(&school.url).is_empty() {
            Self::UNKNOWN.to_string()
        } else {
            school.url.clone()
        };
        format!(
            "{}\napp={} ({})\ndate={}\nschool={}\ncatalogId={}\nstatus={}\nprotocol={}\nurl={}\ncourses={}",
            Self::PASTE_MARKER, version_name, version_code, date.format("%Y-%m-%d"),
            school.name, catalog_id, school.status, protocol, url, course_count,
        )
    }
}

// ---------------------------------------------------------------------------
// NEU_FETCH_JS(JwWebViewLoginScreen.kt:1349-1440 常量, 原样字节)
// ---------------------------------------------------------------------------

pub const NEU_FETCH_JS: &str = r#"
(function(){
  function finish(payload) {
    window.__sleepyBridge.onWiseduResult(JSON.stringify(payload));
  }

  function fetchJson(url, options) {
    var request = Object.assign({credentials:'include'}, options || {});
    return fetch(url, request).then(function(response) {
      return response.text().then(function(body) {
        if (!response.ok) throw new Error('请求失败 HTTP ' + response.status + ': ' + url);
        try {
          return JSON.parse(body);
        } catch (e) {
          throw new Error('接口返回不是 JSON: ' + url);
        }
      });
    });
  }

  // 兼容 NEU + byxt.buaa.edu.cn 同协议族 (金智 jwapp homeapp)
  var NEU_HOSTS = ['jwxt.neu.edu.cn', 'byxt.buaa.edu.cn'];

  try {
    var hostname = (location.hostname || '').toLowerCase();
    var isSupportedHost = NEU_HOSTS.indexOf(hostname) >= 0;
    if (!isSupportedHost) {
      finish({ok:false, err:'请先完成登录并进入教务系统 (东北大学 / 北京航空航天大学新本研) 后再点导入'});
      return;
    }

    // BUAA byxt.buaa.edu.cn: campusCode='' 直接 POST, 不取 getMyScheduledCampus
    //   9 仓实锤 (fontlos/buaa-api + BUAASubnet/UBAA + CoolwindHF/buaa2wakeup +
    //   cantBeFoundGroup/OpenBUAA + el-ev/BUAA-ics-gen + Krignd/KAgenda +
    //   Yiki21/iclass_buaa_tui + Lidozs55/BUAAer + Alyssumira/BUAA-Schedule),
    //   该端点在 byxt 未公开/不返回有效 campus 列表。
    var isBuaaByxt = hostname === 'byxt.buaa.edu.cn';

    fetchJson('/jwapp/sys/homeapp/api/home/currentUser.do')
    .then(function(userData) {
      var termCode = userData && userData.datas && userData.datas.welcomeInfo &&
        userData.datas.welcomeInfo.xnxqdm;
      if (!termCode) throw new Error('当前用户信息中没有学期代码，请重新登录后重试');

      if (isBuaaByxt) {
        var bodyBuaa = 'termCode=' + encodeURIComponent(String(termCode)) +
          '&campusCode=&type=term';
        return fetchJson('/jwapp/sys/homeapp/api/home/student/getMyScheduleDetail.do', {
          method:'POST',
          headers:{
            'Content-Type':'application/x-www-form-urlencoded;charset=UTF-8',
            'X-Requested-With':'XMLHttpRequest'
          },
          body:bodyBuaa
        });
      }

      return fetchJson(
        '/jwapp/sys/homeapp/api/home/student/getMyScheduledCampus.do?termCode=' +
        encodeURIComponent(String(termCode))
      ).then(function(campusData) {
        var campuses = campusData && campusData.datas;
        var campusCode = Array.isArray(campuses) && campuses[0] && campuses[0].id;
        if (campusCode === undefined || campusCode === null || campusCode === '') {
          throw new Error('当前学期没有可用校区信息');
        }

        var body = 'termCode=' + encodeURIComponent(String(termCode)) +
          '&campusCode=' + encodeURIComponent(String(campusCode)) + '&type=term';
        return fetchJson('/jwapp/sys/homeapp/api/home/student/getMyScheduleDetail.do', {
          method:'POST',
          headers:{
            'Content-Type':'application/x-www-form-urlencoded;charset=UTF-8',
            'X-Requested-With':'XMLHttpRequest'
          },
          body:body
        });
      });
    })
    .then(function(scheduleData) {
      var arranged = scheduleData && scheduleData.datas && scheduleData.datas.arrangedList;
      if (!Array.isArray(arranged)) throw new Error('课表响应中没有 arrangedList');
      finish({ok:true, data:JSON.stringify(scheduleData)});
    })
    .catch(function(error) {
      finish({ok:false, err:String(error && error.message ? error.message : error)});
    });
  } catch (error) {
    finish({ok:false, err:String(error && error.message ? error.message : error)});
  }
})();
"#;
