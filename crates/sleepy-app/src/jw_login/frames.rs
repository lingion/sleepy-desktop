//! 多帧捕获决策 — frame 树重建 / 锚点扫描 / 候选排序 / 就绪重试 (纯函数)。
//! 基线 b356e2349 JwWebViewFrameCapture.kt 全文对位:
//! - :18-35 FrameCaptureStatus 八态。
//! - :37-59 FrameCaptureResult / :61-115 FrameSnapshot(List).fromJson 容错。
//! - :127-132 ANCHORS / :143-176 findAnchors (含 qz/THU/CF/URP 结构锚)。
//! - :250-318 logout 帧搜索 / skipped / 候选排序。
//! - :328-459 selectBestFrame 决策序 (硬指纹 > 登录指纹 > 声明协议解析 >
//!   自动解析 > 锚点候选 > UCAS 双指纹 > 跨域 > WRONG_PAGE)。
//! - :489-536 RenderReadinessChecker。
//! - JwWebViewLoginScreen.kt:2634-2674 CAPTURE_FRAMES_JS_TEMPLATE (逐字) /
//!   :2946-2970 captureOnce (THU 替换 + "(8);" 深度) / :2973-2999 captureWithRetry。
//!   解析器接缝 FrameParsers: 安卓直调 JwParserRegistry 等, 桌面注册表归 jw-1 批,
//!   收口后 shell 接线批注入真实实现; 本批契约 fake 锁决策序。

use std::collections::HashSet;
use std::sync::OnceLock;

use fancy_regex::Regex;
use scraper::{Html, Selector};
use serde_json::{Map, Value};
use sleepy_core::wakeup::compat::orgjson;
use sleepy_jw::script::json as script_json;

use crate::jw_login::config::uri_host;
use crate::jw_login::detect::{has_logout_redirect, looks_like_login_page};

/// 抓取结果八态 (基线 :18-35)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameCaptureStatus {
    /// 命中含锚点 frame 且(喂 parser 后)课程数 > 0
    Ok,
    /// 命中含锚点 frame 但 0 门课 — 容器在, 真无课/学期选错
    EmptySemester,
    /// 所有可达 frame 均无锚点且无登录指纹
    WrongPage,
    /// 存在跨域 frame 且其余 frame 均无锚点
    CrossDomainIframeBlocked,
    /// 延迟渲染容器存在但内容未填充, 重试 3 次仍空
    ContainerEmptyAfterDelay,
    /// 任意可达 frame 命中登录页指纹 — 会话过期
    SessionExpired,
    /// iframe src 仍 about:blank/空且 body 空壳, 重试耗尽
    IframeNavPending,
    /// JS 回传解析失败等兜底
    Unknown,
}

/// 基线 FrameCaptureResult (:37-59)。selected_frame_path=None 即 Kotlin null。
#[derive(Clone, PartialEq, Eq)]
pub struct FrameCaptureResult {
    pub selected_frame_path: Option<Vec<String>>,
    pub html: String,
    pub matched_anchors: Vec<String>,
    pub course_count: usize,
    pub status: FrameCaptureStatus,
    pub blocked_frames: Vec<String>,
    pub retry_count: usize,
    pub max_depth_reached: usize,
    pub skipped_frames: Vec<String>,
    pub diagnostic_hint: String,
    /// (路径名 join "_", outerHTML) — 排查包 1-dom/ 全帧落盘。
    pub all_frames: Vec<(String, String)>,
}

impl std::fmt::Debug for FrameCaptureResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameCaptureResult")
            .field("status", &self.status)
            .field("course_count", &self.course_count)
            .field("frame_count", &self.all_frames.len())
            .finish_non_exhaustive()
    }
}

impl FrameCaptureResult {
    fn bare(status: FrameCaptureStatus, hint: &str) -> Self {
        Self {
            selected_frame_path: None,
            html: String::new(),
            matched_anchors: Vec::new(),
            course_count: 0,
            status,
            blocked_frames: Vec::new(),
            retry_count: 0,
            max_depth_reached: 0,
            skipped_frames: Vec::new(),
            diagnostic_hint: hint.to_string(),
            all_frames: Vec::new(),
        }
    }
}

/// 基线 FrameSnapshot (:61-73)。None = Kotlin null。
#[derive(Clone, PartialEq, Eq)]
pub struct FrameSnapshot {
    pub frame_name: Option<String>,
    pub frame_src: Option<String>,
    pub depth: usize,
    pub parent_path: Vec<String>,
    pub outer_html: Option<String>,
    pub blocked_domain: Option<String>,
}

impl std::fmt::Debug for FrameSnapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameSnapshot")
            .field("depth", &self.depth)
            .field("reachable", &self.outer_html.is_some())
            .finish_non_exhaustive()
    }
}

impl FrameSnapshot {
    /// 选中路径 = parentPath + (frameName ?: "") (:263 等)。
    fn selected_path(&self) -> Vec<String> {
        let mut p = self.parent_path.clone();
        p.push(self.frame_name.clone().unwrap_or_default());
        p
    }

    /// allFrames 路径名 (frameName ?: "(top)") join "_" (:270-272)。
    fn all_frames_key(&self) -> String {
        let mut p = self.parent_path.clone();
        p.push(
            self.frame_name
                .clone()
                .unwrap_or_else(|| "(top)".to_string()),
        );
        p.join("_")
    }
}

/// 基线 FrameSnapshotList (:75-115)。
#[derive(Clone, PartialEq, Eq, Default)]
pub struct FrameSnapshotList {
    pub url: String,
    pub declared_max_depth: usize,
    pub frames: Vec<FrameSnapshot>,
}

impl std::fmt::Debug for FrameSnapshotList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameSnapshotList")
            .field("frame_count", &self.frames.len())
            .field("max_depth", &self.declared_max_depth)
            .finish_non_exhaustive()
    }
}

/// org.json optString(key, "") 安卓 API35 生产面: 缺失 → "";
/// 显式 JSON null → NULL.toString()="null"(JVM 测试面才回 "");
/// 字符串原文, 其余 toString(容器保插入序, vts-fold)。CAPTURE_FRAMES_JS
/// 跨域 frame 的 name/src/html=null 经此成 "null" 文本, html="null" 视为可达 frame。
fn opt_string(map: &Map<String, Value>, order: &orgjson::KeyOrder, key: &str) -> String {
    orgjson::opt_string_ordered(map, order, key)
}

/// org.json optInt(key, 0): 数字取整, 字符串尝试解析, 其余 0。
/// 帧深度非负; 负数/异常形态在安卓侧不会由 CAPTURE_FRAMES_JS 产生, 归 0。
fn opt_depth(map: &Map<String, Value>, key: &str) -> usize {
    match map.get(key) {
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0).max(0) as usize,
        Some(Value::String(s)) => s.trim().parse::<i64>().unwrap_or(0).max(0) as usize,
        _ => 0,
    }
}

fn if_blank_none(s: String) -> Option<String> {
    if s.trim().is_empty() {
        None
    } else {
        Some(s)
    }
}

impl FrameSnapshotList {
    /// 基线 fromJson (:87-113): 空白/解析异常 → ("",0,[]); ok=false 不抛;
    /// frames 缺失 → 空; 某元素非对象跳过; html/blocked 空串归 None;
    /// path 元素 getString (数字 Double.toString, 容器 toString 保插入序)。
    pub fn from_json(json: &str) -> Self {
        if json.trim().is_empty() {
            return Self::default();
        }
        // 基线 JSONObject(json): 安卓 API35 构造词法(拒对象尾逗号/NaN/Inf,
        // 尾部垃圾容忍), LinkedHashMap 插入序; 字符串化走 core orgjson 安卓面
        // 单点(vts-fold: 原 jw JVM strict_value + serde 序列化面双向偏差收口)。
        let Some((obj, order)) = orgjson::android_object_construct(json) else {
            return Self::default();
        };
        let url = opt_string(&obj, &order, "url");
        let depth = opt_depth(&obj, "depth");
        let mut frames = Vec::new();
        if let Some(Value::Array(arr)) = obj.get("frames") {
            let frame_orders = order
                .child(&["frames"])
                .map(|o| o.array_items())
                .unwrap_or(&[]);
            for (index, item) in arr.iter().enumerate() {
                let Value::Object(f) = item else { continue };
                let f_order = frame_orders.get(index).unwrap_or(&orgjson::KeyOrder::Leaf);
                let path_order = f_order
                    .child(&["path"])
                    .map(|o| o.array_items())
                    .unwrap_or(&[]);
                let parent_path = match f.get("path") {
                    Some(Value::Array(path)) => path
                        .iter()
                        .enumerate()
                        .map(|(pi, v)| match v {
                            Value::String(s) => s.clone(),
                            other => orgjson::ordered_value_to_string(
                                other,
                                path_order.get(pi).unwrap_or(&orgjson::KeyOrder::Leaf),
                            ),
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                frames.push(FrameSnapshot {
                    frame_name: if_blank_none(opt_string(f, f_order, "name")),
                    frame_src: if_blank_none(opt_string(f, f_order, "src")),
                    depth: opt_depth(f, "depth"),
                    parent_path,
                    outer_html: if_blank_none(opt_string(f, f_order, "html")),
                    blocked_domain: if_blank_none(opt_string(f, f_order, "blocked")),
                });
            }
        }
        Self {
            url,
            declared_max_depth: depth,
            frames,
        }
    }
}

/// 锚点集 (基线 :127-132, 顺序逐字 — 测试断言依赖稳定序)。
pub const ANCHORS: [&str; 19] = [
    "Table1",
    "blacktab",
    "kbtable",
    "kbgrid_table_0",
    "kblist_table",
    "kbList",
    "kbxx",
    "timetable",
    "_dgdata",
    "pageRpt",
    "mytable",
    "reportArea",
    "xkinfo",
    "kbDiv",
    "sample-table-1",
    "manualArrangeCourseTable",
    "Table6",
    "table_tb",
    "kbgrid_table",
];

/// THU 网格脚本指纹 (基线 :135)。
const THU_SCRIPT_ANCHOR: &str = "thu-setInitValue-course-grid";

fn thu_grid_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"getElementById\('a[1-6]_[1-7]'\)\.innerHTML\s*\+=\s*strHTML").unwrap()
    })
}

/// 基线 isThuCoursePage (:137-141): 完整脚本指纹, containsMatchIn 子串语义。
fn is_thu_course_page(html: &str) -> bool {
    html.contains("function setInitValue()")
        && html.contains("Event.observe")
        && (html.contains("class='mainHref'") || html.contains("class='blue_red_none'"))
        && thu_grid_regex().is_match(html).unwrap_or(false)
}

/// 基线 anchorNeedle (:143-149): "_" 前缀锚 = 引号内尾部子串; 其余 id=/class= 全值。
fn anchor_needles(anchor: &str) -> Vec<String> {
    if anchor.starts_with('_') {
        vec![format!("{anchor}\""), format!("{anchor}'")]
    } else {
        vec![
            format!("id=\"{anchor}\""),
            format!("id='{anchor}'"),
            format!("class=\"{anchor}\""),
            format!("class='{anchor}'"),
        ]
    }
}

fn old_qz_id_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"id=["'][1-5]-[1-7]-2["']"#).unwrap())
}

/// JwQzModernHtml.features (JwQzModernHtml.kt:7-16, 逐位对位)。
fn qz_modern_features(doc: &Html) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(sel) =
        Selector::parse("td[name=kbDataTd] li.qz-toolitiplists .qz-tooltipContent-title")
    {
        if doc.select(&sel).next().is_some() {
            out.push("qz-2024-tooltip".to_string());
        }
    }
    let header_text: String = Selector::parse(".el-table__header")
        .ok()
        .and_then(|sel| doc.select(&sel).next())
        .map(|el| el.text().collect::<String>())
        .unwrap_or_default();
    let day_re = Regex::new("星期[一二三四五六日天]").unwrap();
    let days: HashSet<String> = day_re
        .find_iter(&header_text)
        .filter_map(|m| m.ok())
        .map(|m| m.as_str().replace('天', "日"))
        .collect();
    let centered = Selector::parse(".el-table__body .cell[style]")
        .map(|sel| {
            doc.select(&sel).any(|el| {
                el.value()
                    .attr("style")
                    .unwrap_or("")
                    .replace(' ', "")
                    .contains("text-align:center")
            })
        })
        .unwrap_or(false);
    if days.len() == 7 && centered {
        out.push("qz-2017-element-table".to_string());
    }
    out
}

/// CF 课程行结构谓词 (JwChengFangParser.courseData 的锚点判定部分):
/// ① 源含 kcmc/xq/jcdm2/zcs 四关键词 且 任一 JSON 数组字面量含四字段齐全的行;
/// ② 否则源含 kbxx 且存在 binding 尾段 == "kbxx" 的空数组 (既定空学期信号)。
/// 字面量识别走 sleepy-jw script::json (jw-0 已锁 JwScriptJson 契约)。
fn cf_has_course_data(html: &str) -> bool {
    const KEYS: [&str; 4] = ["kcmc", "xq", "jcdm2", "zcs"];
    if KEYS.iter().all(|k| html.contains(k)) {
        let found = script_json::find(html, |literal| {
            let Value::Array(arr) = &literal.value else {
                return false;
            };
            arr.iter().any(|row| {
                let Value::Object(obj) = row else {
                    return false;
                };
                KEYS.iter().all(|k| obj.contains_key(*k))
            })
        });
        if found.is_some() {
            return true;
        }
    }
    if html.contains("kbxx") {
        let found = script_json::find(html, |literal| {
            let binding_tail = literal
                .binding
                .as_deref()
                .and_then(|b| b.rsplit('.').next())
                .unwrap_or("");
            binding_tail == "kbxx" && matches!(&literal.value, Value::Array(arr) if arr.is_empty())
        });
        return found.is_some();
    }
    false
}

/// URP flat 数组结构谓词 (JwNewUrpSuperParser.kt:109-114):
/// 任一 JSON 数组字面量的 courseRows (对象直取, 二维数组展开一层) 中
/// 存在含 kcm 且 id 对象含 skzc 的行。空周次位图仍是合法结构 (空学期)。
fn urp_has_flat_array_schema(html: &str) -> bool {
    script_json::find(html, |literal| {
        let Value::Array(arr) = &literal.value else {
            return false;
        };
        course_rows(arr).any(|row| {
            row.contains_key("kcm")
                && matches!(row.get("id"), Some(Value::Object(id)) if id.contains_key("skzc"))
        })
    })
    .is_some()
}

fn course_rows(arr: &[Value]) -> impl Iterator<Item = &Map<String, Value>> {
    arr.iter().flat_map(|item| match item {
        Value::Object(obj) => vec![obj].into_iter(),
        Value::Array(inner) => inner
            .iter()
            .filter_map(|v| v.as_object())
            .collect::<Vec<_>>()
            .into_iter(),
        _ => Vec::new().into_iter(),
    })
}

/// 解析器注入接缝。安卓侧 findAnchors/selectBestFrame 直调 registry;
/// 桌面 registry 由 jw-1 批落位后, shell 接线批实现本 trait。
/// supports 可直接用 sleepy_jw::catalog::supports (jw-0 已收口)。
pub trait FrameParsers {
    /// JwOldQzSuperParser(html).generateCourseList().isNotEmpty()
    fn old_qz_super_has_courses(&self, html: &str) -> bool;
    /// JwParserRegistry.parserFor(ty, html).generateCourseList().size
    fn declared_course_count(&self, ty: &str, html: &str) -> usize;
    /// JwParserRegistry.selectBest(html).first.size
    fn best_course_count(&self, html: &str) -> usize;
}

/// 扫锚点 (基线 findAnchors :152-176): ANCHORS 原序命中子集 +
/// qz 现代/老结构锚 + THU 脚本锚 + CF 结构锚 (先过登录页否决) + URP flat 锚。
/// 匹配语义: outerHTML 小写化后 id="/class=" 属性子串, 不做裸子串。
pub fn find_anchors(html: &str, parsers: &dyn FrameParsers) -> Vec<String> {
    if html.is_empty() {
        return Vec::new();
    }
    let lower = html.to_lowercase();
    let mut anchors: Vec<String> = ANCHORS
        .iter()
        .filter(|anchor| {
            anchor_needles(anchor)
                .iter()
                .any(|needle| lower.contains(&needle.to_lowercase()))
        })
        .map(|s| s.to_string())
        .collect();
    if lower.contains("qz-tooltipcontent") || lower.contains("el-table__body") {
        let doc = Html::parse_document(html);
        anchors.extend(qz_modern_features(&doc));
    }
    if (lower.contains("id=\"kb\"")
        || lower.contains("id='kb'")
        || old_qz_id_regex().is_match(&lower).unwrap_or(false))
        && parsers.old_qz_super_has_courses(html)
    {
        anchors.push("old-qz-structural".to_string());
    }
    if is_thu_course_page(html) {
        anchors.push(THU_SCRIPT_ANCHOR.to_string());
    }
    if !looks_like_login_page(html) && cf_has_course_data(html) {
        anchors.push("cf-course-schema".to_string());
    }
    if html.contains("\"skzc\"") && html.contains("\"kcm\"") && urp_has_flat_array_schema(html) {
        anchors.push("new-urp-array".to_string());
    }
    anchors
}

/// 跨域 frame 列表 (基线 :179-191): "frameName@domain";
/// frameName 缺省用 src 尾段 (takeLastWhile != '/'), 再缺省 "unknown";
/// domain = URI(src).host, 解析失败取 src 前 80 字符。
pub fn find_blocked_frames(snapshots: &FrameSnapshotList) -> Vec<String> {
    snapshots
        .frames
        .iter()
        .filter_map(|f| {
            let domain = f.blocked_domain.as_deref()?;
            let name = f
                .frame_name
                .clone()
                .or_else(|| {
                    f.frame_src.as_deref().map(|src| {
                        let trimmed = src.trim();
                        trimmed.rsplit('/').next().unwrap_or("").to_string()
                    })
                })
                .unwrap_or_else(|| "unknown".to_string());
            Some(format!("{name}@{}", short_domain(domain)))
        })
        .collect()
}

/// URI(src).host ?: src.take(80) (基线 :187-191)。
/// java.net.URI 对无 scheme 的相对串 host=null → 走 take(80) 分支;
/// http/https 之外 scheme 的 host 仍可解析 (URI 通用语法)。
fn short_domain(src: &str) -> String {
    if let Some(host) = uri_host(src) {
        return host;
    }
    // 非 http(s) 但带 authority 的 URI (如 custom://host/path) 也取 host。
    if let Some((_, rest)) = src.split_once("://") {
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = &rest[..end];
        if !authority.is_empty() && !authority.contains('@') {
            let host = authority
                .rsplit_once(':')
                .map(|(h, _)| h)
                .unwrap_or(authority);
            if !host.is_empty() {
                return host.to_lowercase();
            }
        }
    }
    src.chars().take(80).collect()
}

/// 可达 frame 判定 (基线 :259 等): outerHTML != null 且 depth <= maxDepth。
fn reachable(snapshots: &FrameSnapshotList, max_depth: usize) -> Vec<&FrameSnapshot> {
    snapshots
        .frames
        .iter()
        .filter(|f| f.outer_html.is_some() && f.depth <= max_depth)
        .collect()
}

/// 硬指纹 logout-redirect 帧搜索 (基线 :250-255): 最深可达命中帧;
/// maxByOrNull 平局取后者 (DOM 顺序靠后的同深帧)。
fn find_logout_redirect_frame(
    snapshots: &FrameSnapshotList,
    max_depth: usize,
) -> Option<&FrameSnapshot> {
    reachable(snapshots, max_depth)
        .into_iter()
        .filter(|f| has_logout_redirect(f.outer_html.as_deref().unwrap_or("")))
        .fold(None, |acc: Option<&FrameSnapshot>, f| match acc {
            Some(prev) if prev.depth > f.depth => acc,
            _ => Some(f),
        })
}

/// 登录指纹帧 (基线 sessionExpiredResult :258-274): 最深可达登录帧。
fn session_expired_frame(
    snapshots: &FrameSnapshotList,
    max_depth: usize,
) -> Option<&FrameSnapshot> {
    reachable(snapshots, max_depth)
        .into_iter()
        .filter(|f| looks_like_login_page(f.outer_html.as_deref().unwrap_or("")))
        .fold(None, |acc: Option<&FrameSnapshot>, f| match acc {
            Some(prev) if prev.depth > f.depth => acc,
            _ => Some(f),
        })
}

/// 候选 (基线 :276-280): 帧 + 命中锚点 + DOM 序。
#[derive(Debug, Clone)]
pub struct Candidate<'a> {
    pub snapshot: &'a FrameSnapshot,
    pub anchors: Vec<String>,
    pub order: usize,
}

/// 候选排序 (基线 :307-318): 锚点数降序 → 深度降序 → DOM 顺序升序,
/// 只保留有锚点的可达帧。maxDepth 默认 8。
pub fn ranked_candidates<'a>(
    snapshots: &'a FrameSnapshotList,
    max_depth: usize,
    parsers: &dyn FrameParsers,
) -> Vec<Candidate<'a>> {
    let mut candidates: Vec<Candidate<'a>> = snapshots
        .frames
        .iter()
        .enumerate()
        .filter(|(_, f)| f.outer_html.is_some() && f.depth <= max_depth)
        .map(|(i, f)| Candidate {
            snapshot: f,
            anchors: find_anchors(f.outer_html.as_deref().unwrap_or(""), parsers),
            order: i,
        })
        .filter(|c| !c.anchors.is_empty())
        .collect();
    candidates.sort_by(|a, b| {
        b.anchors
            .len()
            .cmp(&a.anchors.len())
            .then(b.snapshot.depth.cmp(&a.snapshot.depth))
            .then(a.order.cmp(&b.order))
    });
    candidates
}

/// skippedFrames (基线 :286-304): 可达且无锚点、且不是任一候选的祖先(按
/// parentPath 名字对应)或本身的 frame 名。
fn compute_skipped(
    snapshots: &FrameSnapshotList,
    max_depth: usize,
    candidates: &[Candidate<'_>],
    parsers: &dyn FrameParsers,
) -> Vec<String> {
    let mut ancestor_names: HashSet<&str> = HashSet::new();
    let mut candidate_ptrs: HashSet<*const FrameSnapshot> = HashSet::new();
    for c in candidates {
        for name in &c.snapshot.parent_path {
            ancestor_names.insert(name.as_str());
        }
        candidate_ptrs.insert(c.snapshot as *const FrameSnapshot);
    }
    snapshots
        .frames
        .iter()
        .filter(|f| f.outer_html.is_some() && f.depth <= max_depth)
        .filter(|f| find_anchors(f.outer_html.as_deref().unwrap_or(""), parsers).is_empty())
        .filter(|f| {
            let is_ancestor = f
                .frame_name
                .as_deref()
                .map(|n| ancestor_names.contains(n))
                .unwrap_or(false);
            !is_ancestor && !candidate_ptrs.contains(&(*f as *const FrameSnapshot))
        })
        .filter_map(|f| f.frame_name.clone())
        .collect()
}

/// 选择规则 (基线 selectBestFrame :328-459, 优先级自上而下):
/// ① 可达 = outerHTML != null 且 depth <= maxDepth (默认 8)。
/// ② 硬指纹 logout-redirect 单条先判 → SESSION_EXPIRED (先于锚点)。
/// ③ 任一可达 frame 命中登录指纹 → SESSION_EXPIRED (拒绝缓存课表)。
/// ④ 声明协议已注册 → 深度降序逐帧喂注册解析器, 课程数>0 即 OK;
///    未声明 → 锚点候选 + 无锚点可达帧 (深度降序) 喂 selectBest 探针。
/// ⑤ 锚点候选第一名 → OK (courseCount=0, 空学期由就绪检查处理)。
/// ⑥ UCAS personSchedule 双指纹 (<title>个人课表</title> + /course/coursetime/)。
/// ⑦ 有跨域 frame → CROSS_DOMAIN_IFRAME_BLOCKED, 否则 WRONG_PAGE。
pub fn select_best_frame(
    snapshots: &FrameSnapshotList,
    max_depth: usize,
    declared_type: Option<&str>,
    parsers: &dyn FrameParsers,
) -> FrameCaptureResult {
    let blocked = find_blocked_frames(snapshots);
    let reach = reachable(snapshots, max_depth);
    let max_depth_reached = snapshots.frames.iter().map(|f| f.depth).max().unwrap_or(0);
    let all_frames: Vec<(String, String)> = reach
        .iter()
        .map(|f| (f.all_frames_key(), f.outer_html.clone().unwrap_or_default()))
        .collect();

    if let Some(logout) = find_logout_redirect_frame(snapshots, max_depth) {
        return FrameCaptureResult {
            selected_frame_path: Some(logout.selected_path()),
            html: logout.outer_html.clone().unwrap_or_default(),
            matched_anchors: Vec::new(),
            course_count: 0,
            status: FrameCaptureStatus::SessionExpired,
            blocked_frames: blocked,
            retry_count: 0,
            max_depth_reached,
            skipped_frames: Vec::new(),
            diagnostic_hint: format!(
                "检测到登录页/会话过期特征({} 含 logout.aspx 跳转脚本)，请重新登录后再点「导入此页」",
                logout.frame_name.as_deref().unwrap_or("(top)")
            ),
            all_frames,
        };
    }
    if let Some(login) = session_expired_frame(snapshots, max_depth) {
        return FrameCaptureResult {
            selected_frame_path: Some(login.selected_path()),
            html: login.outer_html.clone().unwrap_or_default(),
            matched_anchors: Vec::new(),
            course_count: 0,
            status: FrameCaptureStatus::SessionExpired,
            blocked_frames: blocked,
            retry_count: 0,
            max_depth_reached,
            skipped_frames: Vec::new(),
            diagnostic_hint: format!(
                "检测到登录页/会话过期特征(frame={})，请重新登录后再点「导入此页」",
                login.frame_name.as_deref().unwrap_or("(top)")
            ),
            all_frames,
        };
    }

    if sleepy_jw::catalog::supports(declared_type) {
        let ty = declared_type.unwrap();
        let mut by_depth: Vec<&&FrameSnapshot> = reach.iter().collect();
        // sortedByDescending 稳定: 同深保持 DOM 序。
        by_depth.sort_by_key(|frame| std::cmp::Reverse(frame.depth));
        for frame in by_depth {
            let html = frame.outer_html.as_deref().unwrap_or("");
            let count = parsers.declared_course_count(ty, html);
            if count > 0 {
                let mut anchors = vec![format!("declared-{ty}")];
                anchors.extend(find_anchors(html, parsers));
                return FrameCaptureResult {
                    selected_frame_path: Some(frame.selected_path()),
                    html: html.to_string(),
                    matched_anchors: anchors,
                    course_count: count,
                    status: FrameCaptureStatus::Ok,
                    blocked_frames: blocked,
                    retry_count: 0,
                    max_depth_reached,
                    skipped_frames: Vec::new(),
                    diagnostic_hint: String::new(),
                    all_frames,
                };
            }
        }
    } else if declared_type.map(|t| t.trim().is_empty()).unwrap_or(true) {
        let candidates = ranked_candidates(snapshots, max_depth, parsers);
        if let Some((candidate, count)) =
            probe_course_frames(snapshots, max_depth, &candidates, parsers)
        {
            let mut with_best = candidates.clone();
            with_best.push(candidate.clone());
            return FrameCaptureResult {
                selected_frame_path: Some(candidate.snapshot.selected_path()),
                html: candidate.snapshot.outer_html.clone().unwrap_or_default(),
                matched_anchors: candidate.anchors.clone(),
                course_count: count,
                status: FrameCaptureStatus::Ok,
                blocked_frames: blocked,
                retry_count: 0,
                max_depth_reached,
                skipped_frames: compute_skipped(snapshots, max_depth, &with_best, parsers),
                diagnostic_hint: String::new(),
                all_frames,
            };
        }
    }

    let candidates = ranked_candidates(snapshots, max_depth, parsers);
    let skipped = compute_skipped(snapshots, max_depth, &candidates, parsers);
    if let Some(best) = candidates.first() {
        return FrameCaptureResult {
            selected_frame_path: Some(best.snapshot.selected_path()),
            html: best.snapshot.outer_html.clone().unwrap_or_default(),
            matched_anchors: best.anchors.clone(),
            course_count: 0,
            status: FrameCaptureStatus::Ok,
            blocked_frames: blocked,
            retry_count: 0,
            max_depth_reached,
            skipped_frames: skipped,
            diagnostic_hint: String::new(),
            all_frames,
        };
    }

    // UCAS personSchedule 双指纹 (基线 :411-430), 最深可达命中帧。
    let ucas = reach
        .iter()
        .filter(|f| {
            let lower = f.outer_html.as_deref().unwrap_or("").to_lowercase();
            lower.contains("<title>个人课表</title>") && lower.contains("/course/coursetime/")
        })
        .fold(None, |acc: Option<&&FrameSnapshot>, f| match acc {
            Some(prev) if prev.depth > f.depth => acc,
            _ => Some(f),
        });
    if let Some(ucas) = ucas {
        return FrameCaptureResult {
            selected_frame_path: Some(ucas.selected_path()),
            html: ucas.outer_html.clone().unwrap_or_default(),
            matched_anchors: vec!["ucas-personSchedule".to_string()],
            course_count: 0,
            status: FrameCaptureStatus::Ok,
            blocked_frames: blocked,
            retry_count: 0,
            max_depth_reached,
            skipped_frames: skipped,
            diagnostic_hint: String::new(),
            all_frames,
        };
    }

    if !blocked.is_empty() {
        return FrameCaptureResult {
            selected_frame_path: None,
            html: String::new(),
            matched_anchors: Vec::new(),
            course_count: 0,
            status: FrameCaptureStatus::CrossDomainIframeBlocked,
            blocked_frames: blocked.clone(),
            retry_count: 0,
            max_depth_reached,
            skipped_frames: skipped,
            diagnostic_hint: blocked.join("、"),
            all_frames,
        };
    }
    let first = reach.first();
    FrameCaptureResult {
        selected_frame_path: first.map(|f| f.selected_path()),
        html: first.and_then(|f| f.outer_html.clone()).unwrap_or_default(),
        matched_anchors: Vec::new(),
        course_count: 0,
        status: FrameCaptureStatus::WrongPage,
        blocked_frames: blocked,
        retry_count: 0,
        max_depth_reached,
        skipped_frames: skipped,
        diagnostic_hint: if reach.is_empty() {
            "页面无可读 frame".to_string()
        } else {
            "当前页面未检测到课表容器".to_string()
        },
        all_frames,
    }
}

/// 自动通路探针 (基线 probeCourseFrames :461-486): 锚点候选 (排序序) +
/// 其余无锚点可达帧 (深度降序, DOM 序稳定), 逐帧喂 selectBest, 课程数最多者胜。
fn probe_course_frames<'a>(
    snapshots: &'a FrameSnapshotList,
    max_depth: usize,
    candidates: &[Candidate<'a>],
    parsers: &dyn FrameParsers,
) -> Option<(Candidate<'a>, usize)> {
    let mut extra: Vec<Candidate<'a>> = snapshots
        .frames
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            f.outer_html.is_some()
                && f.depth <= max_depth
                && !candidates.iter().any(|c| std::ptr::eq(c.snapshot, *f))
        })
        .map(|(i, f)| Candidate {
            snapshot: f,
            anchors: vec!["parsed-course-data".to_string()],
            order: i,
        })
        .collect();
    extra.sort_by_key(|c| std::cmp::Reverse(c.snapshot.depth));
    let mut best: Option<(Candidate<'a>, usize)> = None;
    for c in candidates.iter().cloned().chain(extra) {
        let count = parsers.best_course_count(c.snapshot.outer_html.as_deref().unwrap_or(""));
        if count > best.as_ref().map(|(_, n)| *n).unwrap_or(0) {
            best = Some((c, count));
        }
    }
    best
}

/// 延迟渲染容器锚 (基线 :491-493, 顺序逐字)。
pub const DELAYED_CONTAINER_ANCHORS: [&str; 7] = [
    "Table1Wrap",
    "kbgrid_table_0",
    "kblist_table",
    "kbcontent",
    "timetable_con",
    "el-table__body",
    "kbDataTd",
];

/// 就绪三态 (基线 :495)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Readiness {
    Ready,
    Delay,
    GiveUp,
}

/// 结果级就绪检查 (基线 :497-503): 会话过期或已有课程 → 不再重试;
/// retryCount>=3 → 放弃; 空壳先判, 其余进 HTML 级检查。
pub fn check_result(result: &FrameCaptureResult, retry_count: usize) -> Readiness {
    if result.status == FrameCaptureStatus::SessionExpired
        || (result.status == FrameCaptureStatus::Ok && result.course_count > 0)
    {
        return Readiness::Ready;
    }
    if retry_count >= 3 {
        return Readiness::GiveUp;
    }
    if check_blank_shell(&result.html) {
        return Readiness::Delay;
    }
    check_html(&result.html, retry_count)
}

/// HTML 级就绪检查 (基线 :509-522): 延迟容器 + loading 文案/空网格/空列表 → DELAY。
pub fn check_html(html: &str, retry_count: usize) -> Readiness {
    if retry_count >= 3 {
        return Readiness::GiveUp;
    }
    if html.trim().is_empty() {
        return Readiness::Delay;
    }
    let lower = html.to_lowercase();
    let has_delayed = DELAYED_CONTAINER_ANCHORS
        .iter()
        .any(|a| lower.contains(&a.to_lowercase()));
    if has_delayed {
        let loading_text = lower.contains("加载中")
            || lower.contains("loading")
            || lower.contains("数据加载")
            || lower.contains("暂无数据");
        let grid_empty = lower.contains("kbgrid_table_0") && !lower.contains("kbcontent");
        let list_empty = lower.contains("kblist_table") && !lower.contains(".title ");
        if loading_text || grid_empty || list_empty {
            return Readiness::Delay;
        }
    }
    Readiness::Ready
}

/// 空 iframe 壳判定 (基线 :528-535): 去空白后长度 < 60 且 (含 "<html" 或 "<body")
/// 且不含 "<table"/"<div"/"<form"。
pub fn check_blank_shell(html: &str) -> bool {
    static WS: OnceLock<Regex> = OnceLock::new();
    let re = WS.get_or_init(|| Regex::new(r"\s").unwrap());
    let stripped = re.replace_all(html, "");
    if stripped.len() >= 60 {
        return false;
    }
    let lower = html.to_lowercase();
    if !(lower.contains("<html") || lower.contains("<body")) {
        return false;
    }
    if lower.contains("<table") || lower.contains("<div") || lower.contains("<form") {
        return false;
    }
    true
}

/// T7 抓取 JS (基线 JwWebViewLoginScreen.kt:2634-2674, 逐字)。
/// Kotlin raw string 内 " 无转义, Rust raw string 同文。
/// 契约: {ok:true, url, depth, frames:[{name,src,depth,path,html,blocked}]},
/// 顶层名 "(top)", DFS frame+iframe, 跨域记 blocked。
pub const CAPTURE_FRAMES_JS_TEMPLATE: &str = r#"
(function(maxDepth){
  function snap(win, name, src, depth, path){
    var html = null, blocked = '';
    try { html = win.document.documentElement.outerHTML; }
    catch(e) {
      try { blocked = win.location.hostname || ''; } catch(_) { blocked = ''; }
      if (!blocked) { blocked = String(src || 'unknown'); }
    }
    return {name:(name===undefined||name==='')?null:name,
            src:(src===undefined||src==='')?null:src,
            depth:depth, path:path.slice(), html:html, blocked:blocked};
  }
  function walk(win, depth, path, out){
    if (depth > maxDepth) return;
    var d; try { d = win.document; } catch(e) { return; }
    if (depth === 0) { out.push(snap(win, '(top)', win.location.href, 0, [])); }
    var tags = ['frame','iframe'];
    for (var t = 0; t < tags.length; t++) {
      var els; try { els = d.getElementsByTagName(tags[t]); } catch(e) { els = []; }
      for (var i = 0; i < els.length; i++) {
        var el = els[i];
        var nm = el.name || el.id || (tags[t] + '_' + i);
        var p = path.concat([nm]);
        var cw = null;
        try { cw = el.contentWindow; } catch(e) { cw = null; }
        if (!cw) {
          out.push({name:nm, src:el.src||null, depth:depth+1, path:p, html:null,
                    blocked: el.src ? String(el.src) : 'no-contentWindow'});
          continue;
        }
        out.push(snap(cw, nm, el.src, depth+1, p));
        walk(cw, depth+1, p, out);
      }
    }
  }
  var out = [];
  walk(window, 0, [], out);
  return JSON.stringify({ok:true, url:location.href, depth:maxDepth, frames:out});
})
"#;

/// THU 学期快照 JS (JwThuSemesterCapture.kt:13-30)。额外把 select 的实时值
/// 写到克隆节点的 value，供 Rust 学期读取器使用；不修改活体 DOM。
pub const THU_LIVE_HTML_JS: &str = r#"
(function() {
  var doc = win.document;
  var root = doc.documentElement.cloneNode(true);
  var live = doc.querySelectorAll('[name=p_xnxq]');
  var saved = root.querySelectorAll('[name=p_xnxq]');
  for (var i = 0; i < live.length; i++) {
    if (!saved[i]) throw new Error('semester snapshot mismatch');
    saved[i].setAttribute('value', String(live[i].value || ''));
    if (String(live[i].tagName).toLowerCase() === 'select') {
      for (var j = 0; j < live[i].options.length; j++) {
        if (live[i].options[j].selected) saved[i].options[j].setAttribute('selected', 'selected');
        else saved[i].options[j].removeAttribute('selected');
      }
    } else saved[i].setAttribute('value', String(live[i].value || ''));
  }
  return root.outerHTML;
})()
"#;

/// 抓取深度实参 (基线 :2950 "(8);")。
pub const CAPTURE_MAX_DEPTH: usize = 8;

/// captureOnce 的注入 JS (基线 :2947-2950): THU 时把模板中的 outerHTML
/// 读取表达式换成学期快照 IIFE, 其余协议原样, 末尾统一拼 "(8);"。
pub fn capture_script(declared_type: Option<&str>) -> String {
    let template = if declared_type == Some("thu") {
        CAPTURE_FRAMES_JS_TEMPLATE
            .replace("win.document.documentElement.outerHTML", THU_LIVE_HTML_JS)
    } else {
        CAPTURE_FRAMES_JS_TEMPLATE.to_string()
    };
    format!("{template}({CAPTURE_MAX_DEPTH});")
}

/// captureOnce 回调解包 (基线 :2952-2970): null/空/"null" → WRONG_PAGE;
/// 以引号开头 → org.json JSONTokener.nextValue 解一层字符串; 再 from_json。
/// 返回 None = 无响应 (调用方按基线构造 WRONG_PAGE "WebView 未返回响应")。
pub fn unwrap_capture_response(raw: Option<&str>) -> Option<FrameSnapshotList> {
    let raw = raw?;
    if raw.is_empty() || raw == "null" {
        return None;
    }
    let unquoted = if raw.starts_with('"') {
        orgjson::next_string(raw).unwrap_or_else(|| raw.to_string())
    } else {
        raw.to_string()
    };
    Some(FrameSnapshotList::from_json(&unquoted))
}

/// captureWithRetry 重试间隔 (基线 :2981, 1500ms)。
pub const CAPTURE_RETRY_INTERVAL_MS: u64 = 1500;

/// captureWithRetry 单轮决策 (基线 :2975-2997): READY → 原样回调;
/// DELAY → 1500ms 后重试 retry_count+1; GIVE_UP → 升格状态与文案。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetryAction {
    Done(FrameCaptureResult),
    RetryAfterMs(u64),
}

pub fn capture_with_retry_step(result: &FrameCaptureResult, retry_count: usize) -> RetryAction {
    match check_result(result, retry_count) {
        Readiness::Ready => RetryAction::Done(result.clone()),
        Readiness::Delay => RetryAction::RetryAfterMs(CAPTURE_RETRY_INTERVAL_MS),
        Readiness::GiveUp => {
            let blank = result.html.trim().is_empty();
            let (status, hint) = if result.status == FrameCaptureStatus::SessionExpired {
                (
                    FrameCaptureStatus::SessionExpired,
                    result.diagnostic_hint.clone(),
                )
            } else if blank || check_blank_shell(&result.html) {
                (
                    FrameCaptureStatus::IframeNavPending,
                    if blank {
                        format!("课表框架尚未开始加载(重试 {retry_count} 次), 请等页面完全显示课表后再点导入")
                    } else {
                        format!("课表容器存在但内容未填充(重试 {retry_count} 次), 请等待页面完全加载后再点导入")
                    },
                )
            } else {
                (
                    FrameCaptureStatus::ContainerEmptyAfterDelay,
                    format!("课表容器存在但内容未填充(重试 {retry_count} 次), 请等待页面完全加载后再点导入"),
                )
            };
            let mut out = result.clone();
            out.status = status;
            out.retry_count = retry_count;
            out.diagnostic_hint = hint;
            RetryAction::Done(out)
        }
    }
}

/// captureOnce 无响应结果 (基线 :2952-2956)。
pub fn webview_no_response_result() -> FrameCaptureResult {
    FrameCaptureResult::bare(FrameCaptureStatus::WrongPage, "WebView 未返回响应")
}

/// captureOnce 解析异常结果 (基线 :2965-2968)。
pub fn capture_parse_error_result(message: &str) -> FrameCaptureResult {
    FrameCaptureResult::bare(
        FrameCaptureStatus::Unknown,
        &format!("解析抓取结果失败: {message}"),
    )
}
