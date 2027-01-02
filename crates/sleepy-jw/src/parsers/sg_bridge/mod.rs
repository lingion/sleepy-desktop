//! JwSgAssetBridge.kt(拾光 sg_asset JS 桥)1:1 移植。
//!
//! 基线: android-v110-reference b356e2349 `JwSgAssetBridge.kt` 全文 295 行,
//! 权威合同 `task-sg-bridge-brief.md`; 运行时面 org.json 语义取安卓
//! API 35(android-all-instrumented-15)字节码 + 双 oracle 实测, 与
//! 桌面仓既有 JVM 口径单点(jvm org.json 20260814)并存互不影响。
//!
//! 类型边界(裁决 2026-12-13): 本模块消费 crate::orgjson::AndroidValue,
//! 不消费 serde_json::Value; 跨型转换只经显式函数, 禁静默混用。

pub mod embedded_assets;
pub mod eval;
pub mod interaction;
pub(crate) mod java_dtoa;
mod shim_js;

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use indexmap::IndexMap;
use unicode_normalization::UnicodeNormalization;

use crate::orgjson::{android_object, AndroidValue};

/// `SchoolEntry`(基线 :27-31): sgName / jsPath / importUrl / adapterId /
/// adapterName / category / schoolId=""; 同 jsPath 不同 importUrl 不去重。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchoolEntry {
    pub sg_name: String,
    pub js_asset_path: String,
    pub import_url: String,
    pub adapter_id: String,
    pub adapter_name: String,
    pub category: String,
    pub school_id: String,
}

/// 基线 :40 `Normalizer.normalize(name.trim(), NFKC)`。
/// 顺序: 先 Kotlin trim(Char.isWhitespace|isSpaceChar), 后 NFKC;
/// 反序在 U+00A8 等分解出空白字符的入参上分叉(测试锁定)。
pub fn nfk(name: &str) -> String {
    crate::parsers::common::trim(name).nfkc().collect()
}

/// 基线 :85 `JSONObject.quote(sessionId)`: 安卓生产面
/// (org.json JSONStringer.string): '/' 恒转义, U+2028/2029 原样。
pub fn quote(s: &str) -> String {
    crate::orgjson::android_quote(s)
}

/// 基线 :36-37 restoreChoice: savedId 空取唯一候选, 否则按 adapterId
/// 精确回选; 候选数 != 1 一律 null(不回退到"第一个")。
pub fn restore_choice<'a>(entries: &'a [SchoolEntry], saved_id: &str) -> Option<&'a SchoolEntry> {
    if saved_id.is_empty() {
        if entries.len() == 1 {
            Some(&entries[0])
        } else {
            None
        }
    } else {
        let hits: Vec<&SchoolEntry> = entries
            .iter()
            .filter(|e| e.adapter_id == saved_id)
            .collect();
        if hits.len() == 1 {
            Some(hits[0])
        } else {
            None
        }
    }
}

/// jw-sg-asset 第 4 步(桌面): 候选适配器初始决策(纯函数, 不依赖 UI/
/// WebView/宿主会话态)。对位 `JwWebViewLoginScreen.kt`:
/// - :178-179 `sgAdapterChoice` 初值 = `restoreChoice(sgAdapters,
///   initialSgAdapterId)`(桌面无已存偏好, `saved_id` 恒空, 同
///   `initialSgAdapterId=""` 初态);
/// - :862-864 `JwWebView` 的 `url` 计算: 候选为空走 `school.url`;
///   候选非空时取 `sgAdapterChoice?.importUrl ?: "about:blank"`;
/// - :882-884 `onWebViewCreated`: 候选非空且未选中 → 立即弹
///   `chooseSgAdapter`(候选数恰为 1 时 `restore_choice` 必已选中, 不会
///   触发; 候选数 > 1 才会落到这一分支; 候选数为 0 自然也不会 —— 三者
///   由同一个 `selected.is_none()` 判定统一收口, 不单独分案)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SgAdapterDecision {
    /// 初始已选适配器(候选恰一个时自动选中, 否则 `None`)。
    pub selected: Option<SchoolEntry>,
    /// 登录视图应打开的初始网址。
    pub initial_url: String,
    /// 是否应在视图就绪时立即弹出选择框。
    pub open_dialog: bool,
}

pub fn decide_sg_adapter(candidates: &[SchoolEntry], school_url: &str) -> SgAdapterDecision {
    if candidates.is_empty() {
        return SgAdapterDecision {
            selected: None,
            initial_url: school_url.to_owned(),
            open_dialog: false,
        };
    }
    let selected = restore_choice(candidates, "").cloned();
    let open_dialog = selected.is_none();
    let initial_url = selected
        .as_ref()
        .map(|entry| entry.import_url.clone())
        .unwrap_or_else(|| "about:blank".to_owned());
    SgAdapterDecision {
        selected,
        initial_url,
        open_dialog,
    }
}

/// 基线 :43-62 parseManifest: JSONObject(text).getJSONArray("schools"),
/// 每校 getString("sgName") + optJSONArray("adapters"); 每个 adapter
/// optString("jsPath") isBlank 跳过; 键 = nfk(sgName), 同键追加;
/// 每项 SchoolEntry(name, jsPath, optString importUrl, getString adapterId,
/// optString adapterName, optString category, school.optString("sgId"))。
pub fn parse_manifest(text: &str) -> Option<IndexMap<String, Vec<SchoolEntry>>> {
    let root = android_object(text)?;
    let schools = match android_get(&root, "schools")? {
        AndroidValue::Array(items) => items,
        _ => return None,
    };
    let mut out: IndexMap<String, Vec<SchoolEntry>> = IndexMap::new();
    for school in schools {
        // getJSONObject(i): 非对象抛 JSONException → 整次解析失败。
        let school = match school {
            AndroidValue::Object(entries) => entries,
            _ => return None,
        };
        // getString("sgName"): 缺键或 Java null 抛 → 整次解析失败。
        let name = android_get_string(school, "sgName")?;
        // optJSONArray("adapters") ?: continue(缺键/非数组只跳该校)。
        let adapters = match android_opt(school, "adapters") {
            Some(AndroidValue::Array(items)) => items,
            _ => continue,
        };
        let key = nfk(&name);
        let school_id = android_opt_string(school, "sgId");
        for adapter in adapters {
            // getJSONObject(j): 非对象抛 → 整次解析失败。
            let adapter = match adapter {
                AndroidValue::Object(entries) => entries,
                _ => return None,
            };
            let js_path = android_opt_string(adapter, "jsPath");
            if crate::parsers::common::is_blank(&js_path) {
                continue;
            }
            // getString("adapterId"): 缺键或 Java null 抛 → 整次解析失败。
            let adapter_id = android_get_string(adapter, "adapterId")?;
            out.entry(key.clone()).or_default().push(SchoolEntry {
                sg_name: name.clone(),
                js_asset_path: js_path,
                import_url: android_opt_string(adapter, "importUrl"),
                adapter_id,
                adapter_name: android_opt_string(adapter, "adapterName"),
                category: android_opt_string(adapter, "category"),
                school_id: school_id.clone(),
            });
        }
    }
    Some(out)
}

/// JSONObject.get(key): 缺键 → JSONException; JavaNull 视为 null 值。
fn android_get<'a>(entries: &'a [(String, AndroidValue)], key: &str) -> Option<&'a AndroidValue> {
    entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// JSONObject.opt(key): 缺键 → null; JSONObject.NULL 是哨兵不是 null。
fn android_opt<'a>(entries: &'a [(String, AndroidValue)], key: &str) -> Option<&'a AndroidValue> {
    entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// JSONObject.getString(key): get 非空后 JSON.toString; Java null → 异常。
fn android_get_string(entries: &[(String, AndroidValue)], key: &str) -> Option<String> {
    match android_get(entries, key)? {
        AndroidValue::JavaNull => None,
        v => v.get_string(),
    }
}

/// JSONObject.optString(key): JSON.toString 为 null 时回退 ""。
fn android_opt_string(entries: &[(String, AndroidValue)], key: &str) -> String {
    match android_opt(entries, key) {
        Some(AndroidValue::JavaNull) => String::new(),
        Some(v) => v.opt_string(),
        None => String::new(),
    }
}

/// 基线 :25 MANIFEST_ASSET。
pub const MANIFEST_ASSET: &str = "third_party/shiguang/manifest.json";

/// 基线 :97-294 SG_ASSET_SHIM_JS 逐字节原文(shim_js.rs)。
pub const SG_ASSET_SHIM_JS: &str = shim_js::SG_ASSET_SHIM_JS;

/// manifest_cache 的类型: dataDir 键 → parse_manifest 结果。
type ManifestCache = Mutex<HashMap<String, IndexMap<String, Vec<SchoolEntry>>>>;

/// 基线 :33 manifestCache(ConcurrentHashMap<String, Map<...>>),
/// 键 = context.applicationInfo.dataDir ?: "app"。
fn manifest_cache() -> &'static ManifestCache {
    static CACHE: OnceLock<ManifestCache> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 基线 :64-73 manifest(context): 缓存命中即回; runCatching 读资产 +
/// parseManifest, 失败落 emptyMap; 结果(含空)写缓存。
/// 桌面对位: Context.assets.open(path).readText() → read_asset 回调,
/// dataDir → data_dir 入参。
pub fn manifest(
    data_dir: &str,
    read_asset: &dyn Fn(&str) -> Option<String>,
) -> IndexMap<String, Vec<SchoolEntry>> {
    {
        let cache = manifest_cache().lock().unwrap();
        if let Some(hit) = cache.get(data_dir) {
            return hit.clone();
        }
    }
    let parsed = read_asset(MANIFEST_ASSET)
        .as_deref()
        .and_then(parse_manifest)
        .unwrap_or_default();
    let mut cache = manifest_cache().lock().unwrap();
    cache.insert(data_dir.to_string(), parsed.clone());
    parsed
}

/// 基线 :75-76 entries(context, schoolName) = manifest[nfk(name)] ?: 空。
pub fn entries(
    data_dir: &str,
    school_name: &str,
    read_asset: &dyn Fn(&str) -> Option<String>,
) -> Vec<SchoolEntry> {
    manifest(data_dir, read_asset)
        .get(&nfk(school_name))
        .cloned()
        .unwrap_or_default()
}

/// 基线 :78-87 bridgeJs: selected==null 取唯一候选, 否则在候选里
/// singleOrNull { it == selected }(全字段相等); vendor 读取失败 → null;
/// 成功 = SHIM + "\n;SleepySgShim.install(quote(sessionId));\n" + vendorJs
/// + "\n;SleepySgShim.finish();\n"。
pub fn bridge_js(
    data_dir: &str,
    school_name: &str,
    session_id: &str,
    selected: Option<&SchoolEntry>,
    read_asset: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    let candidates = entries(data_dir, school_name, read_asset);
    let entry = match selected {
        None => {
            if candidates.len() == 1 {
                &candidates[0]
            } else {
                return None;
            }
        }
        Some(sel) => {
            let hits: Vec<&SchoolEntry> = candidates.iter().filter(|e| *e == sel).collect();
            if hits.len() == 1 {
                hits[0]
            } else {
                return None;
            }
        }
    };
    let vendor_js = read_asset(&entry.js_asset_path)?;
    Some(assemble_bridge_js(session_id, &vendor_js))
}

/// 基线 :85-86 的装配式单点(eval.rs 复用):
/// SHIM + "\n;SleepySgShim.install(quote(sessionId));\n" + vendorJs
/// + "\n;SleepySgShim.finish();\n"。
pub(crate) fn assemble_bridge_js(session_id: &str, vendor_js: &str) -> String {
    format!(
        "{}\n;SleepySgShim.install({});\n{}\n;SleepySgShim.finish();\n",
        SG_ASSET_SHIM_JS,
        quote(session_id),
        vendor_js
    )
}

/// 基线 :90-91 hasAsset = entries 非空(dispatch 前置判定)。
pub fn has_asset(
    data_dir: &str,
    school_name: &str,
    read_asset: &dyn Fn(&str) -> Option<String>,
) -> bool {
    !entries(data_dir, school_name, read_asset).is_empty()
}

#[cfg(test)]
mod decide_sg_adapter_tests {
    use super::*;

    fn entry(adapter_id: &str, import_url: &str) -> SchoolEntry {
        SchoolEntry {
            sg_name: "测试大学".to_string(),
            js_asset_path: format!("{adapter_id}.js"),
            import_url: import_url.to_string(),
            adapter_id: adapter_id.to_string(),
            adapter_name: format!("适配器{adapter_id}"),
            category: String::new(),
            school_id: String::new(),
        }
    }

    #[test]
    fn no_candidates_keeps_school_url_and_no_dialog() {
        let decision = decide_sg_adapter(&[], "https://school.example/login");
        assert_eq!(decision.selected, None);
        assert_eq!(decision.initial_url, "https://school.example/login");
        assert!(!decision.open_dialog);
    }

    #[test]
    fn single_candidate_is_auto_selected_and_opens_its_url() {
        let candidates = vec![entry("a1", "https://a1.example/import")];
        let decision = decide_sg_adapter(&candidates, "https://school.example/login");
        assert_eq!(decision.selected, Some(candidates[0].clone()));
        assert_eq!(decision.initial_url, "https://a1.example/import");
        assert!(!decision.open_dialog);
    }

    #[test]
    fn multiple_candidates_open_dialog_on_about_blank() {
        let candidates = vec![
            entry("a1", "https://a1.example/import"),
            entry("a2", "https://a2.example/import"),
        ];
        let decision = decide_sg_adapter(&candidates, "https://school.example/login");
        assert_eq!(decision.selected, None);
        assert_eq!(decision.initial_url, "about:blank");
        assert!(decision.open_dialog);
    }
}
