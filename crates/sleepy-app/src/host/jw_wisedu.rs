//! host-runtime 义务 11: handleWiseduResult 信封装配 (sg-bridge 宿主面)。
//! 基线(b356e2349) JwWebViewLoginScreen.kt:285-410 逐分支直译:
//! JSONObject 解析失败/periods 元素非对象 → fetch_format_error(:403-409);
//! budget.complete(captureId) 不过门即静默(:288); 过门 cancelSession +
//! sgSessionId=null(:289-290); ok → rawData 不透明字符串(:292),
//! sg_asset+sgConfig 才包 sleepySgAsset 信封(:297-308, 键序固定,
//! adapter 五键 adapterId/schoolId/category/name/importUrl);
//! 空白 data → no_response(:310-316); periods node 缺省 i+1(:320-330);
//! CQU 空 periods → jw_fetch_no_courses snackbar(:333-337);
//! YETHAN termLessonStr 逗号拆段横线拆槽 mapNotNull(:345-379) +
//! termStartDate 兜底 + 13 节标准作息兜底(:385-392, :1454-1468);
//! chaoxing-share URL 改判型 / sg adapter 改 url(:395-400);
//! !ok → fetch_failed %1$s(err.ifBlank{page_not_loaded})(:404-410)。
//! JSONObject.quote/toString/opt 语义消费 sleepy-jw orgjson 单点;
//! Kotlin isBlank/trim 消费 sleepy-core format 单点。

use sleepy_core::format::{kotlin_is_blank, kotlin_trim};
use sleepy_jw::orgjson::{android_object, AndroidValue};
use sleepy_jw::parsers::chaoxing_share::is_share_url;

use crate::host::jw_fetch_runtime::{JwCaptureError, JwFetchRuntime};
use crate::jw_login::frames::FrameCaptureStatus;
use crate::render::strings::resolve_string;

/// 基线 YETHAN_FALLBACK_PERIODS(:1454-1468) 西南交大标准作息 13 节。
const YETHAN_FALLBACK_PERIODS: [(&str, &str); 13] = [
    ("08:00", "08:45"),
    ("08:50", "09:35"),
    ("09:50", "10:35"),
    ("10:40", "11:25"),
    ("11:30", "12:15"),
    ("14:00", "14:45"),
    ("14:50", "15:35"),
    ("15:40", "16:25"),
    ("16:40", "17:25"),
    ("17:30", "18:15"),
    ("19:30", "20:15"),
    ("20:20", "21:05"),
    ("21:10", "21:55"),
];

/// onHtmlCaptured(data, school, periods, startDate) 产物 + snackbar 副作用。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WiseduCapture {
    pub data: String,
    pub school: sleepy_jw::catalog::School,
    pub periods: Vec<(i32, String, String)>,
    pub start_date: String,
    pub snackbars: Vec<String>,
}

/// handleWiseduResult 三分支产物。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WiseduOutcome {
    /// complete 不过门: 静默返回, 预算/会话保留。
    Ignored,
    Captured(WiseduCapture),
    Error(JwCaptureError),
}

fn opt<'a>(obj: &'a [(String, AndroidValue)], key: &str) -> Option<&'a AndroidValue> {
    obj.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// JSONObject.optString(key, ""): 缺键/NULL/JavaNull → ""; 其余 JSON.toString。
fn opt_string(obj: &[(String, AndroidValue)], key: &str) -> String {
    match opt(obj, key) {
        None | Some(AndroidValue::Null) | Some(AndroidValue::JavaNull) => String::new(),
        Some(v) => v.opt_string(),
    }
}

/// JSONObject.optBoolean(key, false): Bool 直取; 字符串 "true"/"false"
/// 忽略大小写; 其余 false。
fn opt_boolean(obj: &[(String, AndroidValue)], key: &str) -> bool {
    match opt(obj, key) {
        Some(AndroidValue::Bool(b)) => *b,
        Some(AndroidValue::Str(u)) => {
            let s = String::from_utf16_lossy(u);
            if s.eq_ignore_ascii_case("true") {
                true
            } else {
                false // "false" 与不可解析都落默认 false
            }
        }
        _ => false,
    }
}

fn opt_object<'a>(obj: &'a [(String, AndroidValue)], key: &str) -> Option<&'a AndroidValue> {
    match opt(obj, key) {
        Some(v @ AndroidValue::Object(_)) => Some(v),
        _ => None,
    }
}

fn opt_array<'a>(obj: &'a [(String, AndroidValue)], key: &str) -> Option<&'a Vec<AndroidValue>> {
    match opt(obj, key) {
        Some(AndroidValue::Array(items)) => Some(items),
        _ => None,
    }
}

/// JSONObject.optInt(key, fallback): 数值截断; 字符串 parseInt; 其余默认。
fn opt_int(obj: &[(String, AndroidValue)], key: &str, fallback: i32) -> i32 {
    match opt(obj, key) {
        Some(AndroidValue::Int(i)) => *i,
        Some(AndroidValue::Long(l)) => *l as i32,
        Some(AndroidValue::Double(d)) => *d as i32,
        Some(AndroidValue::Str(u)) => String::from_utf16_lossy(u)
            .parse::<i32>()
            .unwrap_or(fallback),
        _ => fallback,
    }
}

fn unknown_error(hint: &str) -> WiseduOutcome {
    WiseduOutcome::Error(JwCaptureError::unknown(hint))
}

impl<F: Fn() -> i64 + Clone> JwFetchRuntime<F> {
    /// handleWiseduResult(:285-410)。桥回调原文进, 三分支产物出。
    pub fn handle_wisedu_result(&mut self, json: &str) -> WiseduOutcome {
        let Some(obj) = android_object(json) else {
            return unknown_error(&resolve_string("jw_fetch_format_error"));
        };
        if !self.budget_mut().complete(&opt_string(&obj, "captureId")) {
            return WiseduOutcome::Ignored;
        }
        self.sg_interaction_mut().cancel_session();
        self.clear_sg_session();
        if !opt_boolean(&obj, "ok") {
            let err = opt_string(&obj, "err");
            let err = if kotlin_is_blank(&err) {
                resolve_string("jw_page_not_loaded")
            } else {
                err
            };
            let msg = resolve_string("jw_fetch_failed").replace("%1$s", &err);
            return unknown_error(&msg);
        }
        let raw_data = opt_string(&obj, "data");
        let school_ty = self.school().ty.clone().unwrap_or_default();
        let sg_config = opt_object(&obj, "sgConfig");
        // 信封(:297-308): 仅 sg_asset + 非空白 rawData + sgConfig 三条件齐。
        let data = if !kotlin_is_blank(&raw_data) && school_ty == "sg_asset" {
            if let Some(config) = sg_config {
                let mut entries: Vec<(String, AndroidValue)> = vec![
                    ("sleepySgAsset".to_owned(), AndroidValue::Bool(true)),
                    (
                        "coursesJson".to_owned(),
                        AndroidValue::Str(raw_data.encode_utf16().collect()),
                    ),
                    ("config".to_owned(), config.clone()),
                ];
                if let Some(combo) = opt_object(&obj, "comboSchedule") {
                    entries.push(("comboSchedule".to_owned(), combo.clone()));
                }
                if let Some(adapter) = self.sg_adapter_choice() {
                    let adapter_obj = AndroidValue::Object(vec![
                        (
                            "adapterId".to_owned(),
                            AndroidValue::Str(adapter.adapter_id.encode_utf16().collect()),
                        ),
                        (
                            "schoolId".to_owned(),
                            AndroidValue::Str(adapter.school_id.encode_utf16().collect()),
                        ),
                        (
                            "category".to_owned(),
                            AndroidValue::Str(adapter.category.encode_utf16().collect()),
                        ),
                        (
                            "name".to_owned(),
                            AndroidValue::Str(adapter.adapter_name.encode_utf16().collect()),
                        ),
                        (
                            "importUrl".to_owned(),
                            AndroidValue::Str(adapter.import_url.encode_utf16().collect()),
                        ),
                    ]);
                    entries.push(("adapter".to_owned(), adapter_obj));
                }
                AndroidValue::Object(entries).java_to_string()
            } else {
                raw_data.clone()
            }
        } else {
            raw_data.clone()
        };
        if kotlin_is_blank(&data) {
            return unknown_error(&resolve_string("jw_fetch_failed_no_response"));
        }
        let mut snackbars: Vec<String> = Vec::new();
        // periods(:319-330): getJSONObject 非对象抛 → 外层 catch 格式报错。
        let mut periods: Vec<(i32, String, String)> = Vec::new();
        if let Some(arr) = opt_array(&obj, "periods") {
            for (i, p) in arr.iter().enumerate() {
                let AndroidValue::Object(p) = p else {
                    return unknown_error(&resolve_string("jw_fetch_format_error"));
                };
                periods.push((
                    opt_int(p, "node", i as i32 + 1),
                    opt_string(p, "start"),
                    opt_string(p, "end"),
                ));
            }
        }
        if periods.is_empty() && school_ty == "cqu" {
            snackbars.push(resolve_string("jw_fetch_no_courses"));
        }
        let term_start_date = opt_string(&obj, "startDate");
        let mut term_start = term_start_date.clone();
        if periods.is_empty() && school_ty == "yethan" {
            // YETHAN(:345-392): config.data.termLessonStr 拆槽 + startDate 兜底。
            if let Some(cfg) = opt_object(&obj, "yethanConfig").and_then(|c| match c {
                AndroidValue::Object(entries) => opt_object(entries, "data"),
                _ => None,
            }) {
                if let AndroidValue::Object(cfg_entries) = cfg {
                    let lesson_str = opt_string(cfg_entries, "termLessonStr");
                    if !kotlin_is_blank(&lesson_str) {
                        let slots: Vec<(String, String)> = lesson_str
                            .split(',')
                            .filter_map(|seg| {
                                let p: Vec<&str> = kotlin_trim(seg).split('-').collect();
                                if p.len() == 2 {
                                    Some((
                                        kotlin_trim(p[0]).to_owned(),
                                        kotlin_trim(p[1]).to_owned(),
                                    ))
                                } else {
                                    None
                                }
                            })
                            .collect();
                        periods.extend(
                            slots
                                .into_iter()
                                .enumerate()
                                .map(|(i, (s, e))| (i as i32 + 1, s, e)),
                        );
                    }
                    let cfg_start = opt_string(cfg_entries, "termStartDate");
                    if kotlin_is_blank(&term_start) && !kotlin_is_blank(&cfg_start) {
                        term_start = cfg_start;
                    }
                }
            }
            if periods.is_empty() {
                periods.extend(
                    YETHAN_FALLBACK_PERIODS
                        .iter()
                        .enumerate()
                        .map(|(i, (s, e))| (i as i32 + 1, (*s).to_owned(), (*e).to_owned())),
                );
                snackbars.push(resolve_string("jw_fetch_fallback_periods"));
            }
        }
        let effective_start_date = if kotlin_is_blank(&term_start) {
            term_start_date
        } else {
            term_start
        };
        // capturedSchool(:395-400)。
        let mut captured_school = self.school().clone();
        if opt_string(&obj, "protocol") == "chaoxing_share" && is_share_url(self.current_url()) {
            captured_school.ty = Some("chaoxing_share".to_owned());
        } else if school_ty == "sg_asset" {
            if let Some(adapter) = self.sg_adapter_choice() {
                captured_school.url = adapter.import_url.clone();
            }
        }
        WiseduOutcome::Captured(WiseduCapture {
            data,
            school: captured_school,
            periods,
            start_date: effective_start_date,
            snackbars,
        })
    }
}
