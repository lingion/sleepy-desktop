//! MigrationPrefsCodec 直译 — SharedPreferences 全量快照 codec。
//!
//! 值带类型信封 (bool/int/long/float/string/string_set): 导入端按信封还原,
//! 不依赖 getString-then-parse 的猜测; 未知键原样保留。
//! 安卓源: app/src/main/java/com/lingion/sleepy/data/migration/MigrationPrefsCodec.kt (基线 b356e2349)。
//!
//! JSON 语义对齐 kotlinx: ignoreUnknownKeys=true (serde 默认忽略未知字段),
//! encodeDefaults=true (所有信封字段全量输出, 不是 omit)。

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

/// 值信封类型。INT 与 LONG 的数值统一走 number (JS 端 number 精度内, iOS 端 Int64)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(clippy::upper_case_acronyms)]
pub enum PrefType {
    BOOL,
    INT,
    LONG,
    FLOAT,
    STRING,
    #[allow(non_camel_case_types)]
    STRING_SET,
}

/// 单个键的类型信封值。字段名与安卓 kotlinx 序列化一致 (`type`/`stringSet`)。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrefValue {
    #[serde(rename = "type")]
    pub kind: PrefType,
    #[serde(default)]
    pub bool: bool,
    /// int 与 long 统一走这里 (JS 端 number 精度内, iOS 端 Int64)。
    #[serde(default)]
    pub number: i64,
    #[serde(default)]
    pub float: f32,
    #[serde(default)]
    pub string: String,
    #[serde(default, rename = "stringSet")]
    pub string_set: Vec<String>,
}

impl PrefValue {
    pub fn bool(v: bool) -> Self {
        Self {
            kind: PrefType::BOOL,
            bool: v,
            number: 0,
            float: 0.0,
            string: String::new(),
            string_set: Vec::new(),
        }
    }

    pub fn int(v: i32) -> Self {
        Self {
            kind: PrefType::INT,
            bool: false,
            number: v as i64,
            float: 0.0,
            string: String::new(),
            string_set: Vec::new(),
        }
    }

    pub fn long(v: i64) -> Self {
        Self {
            kind: PrefType::LONG,
            bool: false,
            number: v,
            float: 0.0,
            string: String::new(),
            string_set: Vec::new(),
        }
    }

    pub fn float(v: f32) -> Self {
        Self {
            kind: PrefType::FLOAT,
            bool: false,
            number: 0,
            float: v,
            string: String::new(),
            string_set: Vec::new(),
        }
    }

    pub fn string(v: impl Into<String>) -> Self {
        Self {
            kind: PrefType::STRING,
            bool: false,
            number: 0,
            float: 0.0,
            string: v.into(),
            string_set: Vec::new(),
        }
    }

    pub fn string_set(v: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            kind: PrefType::STRING_SET,
            bool: false,
            number: 0,
            float: 0.0,
            string: String::new(),
            string_set: v.into_iter().map(Into::into).collect(),
        }
    }
}

/// 单文件快照。LinkedHashMap 保序 → IndexMap。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PrefsFileSnapshot {
    #[serde(default)]
    pub entries: IndexMap<String, PrefValue>,
}

/// 多文件快照。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PrefsSnapshot {
    #[serde(default)]
    pub files: IndexMap<String, PrefsFileSnapshot>,
}

/// 快照 → JSON 文本 (全字段输出, encodeDefaults=true)。
pub fn encode(snapshot: &PrefsSnapshot) -> String {
    serde_json::to_string(snapshot).expect("PrefsSnapshot serialization is infallible")
}

/// JSON 文本 → 快照 (未知字段容忍, ignoreUnknownKeys=true)。
pub fn decode(text: &str) -> Result<PrefsSnapshot, serde_json::Error> {
    serde_json::from_str(text)
}

/// 从存储层原始键值收集全量快照。STRING_SET 收集时按字典序排序;
/// 输入值已是信封 (桌面存储层原生即信封), 其余类型原样保留。
pub fn collect(entries: IndexMap<String, PrefValue>) -> PrefsFileSnapshot {
    let mut out = IndexMap::with_capacity(entries.len());
    for (key, mut value) in entries {
        if value.kind == PrefType::STRING_SET {
            value.string_set.sort();
        }
        out.insert(key, value);
    }
    PrefsFileSnapshot { entries: out }
}

/// 写回存储层原始键值。
/// merge=true 仅覆盖同名键; merge=false 先 clear 再写入 (模块级全量替换)。
/// INT 写回 number 截断到 i32 (照搬 Kotlin number.toInt() 的低 32 位截断语义)。
pub fn apply(
    local: &mut IndexMap<String, PrefValue>,
    snapshot: &PrefsFileSnapshot,
    merge: bool,
) {
    if !merge {
        local.clear();
    }
    for (key, value) in &snapshot.entries {
        let mut value = value.clone();
        if value.kind == PrefType::INT {
            value.number = value.number as i32 as i64;
        }
        local.insert(key.clone(), value);
    }
}

/// 各模块覆盖的 SharedPreferences 文件清单 (debug_import 为调试通道, 永不迁移)。
/// AppPrefs 主文件 + 自定义主题。
pub const PREFERENCES: [&str; 2] = ["sleepy_prefs", "custom_themes"];
pub const WIDGETS: [&str; 4] = [
    "widget_bindings",
    "widget_scroll_prefs",
    "widget_compact_window_prefs",
    "widget_today_nav",
];
/// Android 端当前无独立持久态; 预留给两端未来扩展。
pub const PERSISTED_STATE: [&str; 0] = [];
