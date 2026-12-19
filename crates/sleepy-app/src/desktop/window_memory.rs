//! 窗口几何记忆 (桌面新增能力, DESIGN.md:141; 安卓无对位)。
//! 持久化: prefs 动态键 desktop_window_geometry (STRING, JSON 信封),
//! 写入走 core PrefsStore put_string (typed getter 崩溃语义单点不旁路);
//! 读取用 get_string_opt — 键存在但类型不符按 Android getString 语义 panic,
//! 字符串内容损坏 (坏 JSON/非有限数) 回默认, 不崩启动。
//! 恢复: 尺寸钳 [MIN, 工作区], 位置钳进工作区 (拔掉第二屏后窗口仍可达)。
//! 首启默认 = main.rs spike 的 with_inner_size([420.0, 800.0]) (main.rs:20)。

use sleepy_core::prefs::store::{AppPrefs, PrefsStore};

/// prefs 动态键 (桌面新增, 不在安卓 93 键表; 备份 STRING 信封互通)。
pub const KEY_WINDOW_GEOMETRY: &str = "desktop_window_geometry";
/// 首启内窗默认 (main.rs:20)。
pub const DEFAULT_INNER_WIDTH: f32 = 420.0;
pub const DEFAULT_INNER_HEIGHT: f32 = 800.0;
/// 最小内窗尺寸: 保证单栏壳可用 (Compact 类下限内容仍可交互)。
pub const MIN_INNER_WIDTH: f32 = 320.0;
pub const MIN_INNER_HEIGHT: f32 = 480.0;

/// 屏幕工作区 (逻辑像素; 宿主从 monitor work area 注入, 扣任务栏/Dock)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkArea {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// 窗口几何 (逻辑像素)。x/y None = 交给系统居中。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowGeometry {
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub width: f32,
    pub height: f32,
}

impl Default for WindowGeometry {
    fn default() -> Self {
        Self {
            x: None,
            y: None,
            width: DEFAULT_INNER_WIDTH,
            height: DEFAULT_INNER_HEIGHT,
        }
    }
}

/// 冷启动恢复: 无记忆/坏记忆 → 默认; 有记忆 → 钳制到当前工作区。
pub fn restore_geometry<S: PrefsStore>(prefs: &mut AppPrefs<S>, work: WorkArea) -> WindowGeometry {
    let raw = prefs.store().get_string_opt(KEY_WINDOW_GEOMETRY);
    let parsed = raw.as_deref().and_then(decode);
    clamp_to_work_area(parsed.unwrap_or_default(), work)
}

/// 保存到动态键 (显式 persist 由宿主统一落盘)。保存原值不钳 — 换屏后恢复时再钳,
/// 保留用户在原屏上的真实几何。
pub fn save_geometry<S: PrefsStore>(prefs: &mut AppPrefs<S>, geometry: WindowGeometry) {
    let text = encode(geometry);
    prefs.store_mut().put_string(KEY_WINDOW_GEOMETRY, &text);
}

/// 尺寸钳 [MIN, 工作区尺寸]; 位置钳使整窗落在工作区内。
pub fn clamp_to_work_area(g: WindowGeometry, work: WorkArea) -> WindowGeometry {
    let width = finite_or(g.width, DEFAULT_INNER_WIDTH)
        .clamp(MIN_INNER_WIDTH, work.width.max(MIN_INNER_WIDTH));
    let height = finite_or(g.height, DEFAULT_INNER_HEIGHT)
        .clamp(MIN_INNER_HEIGHT, work.height.max(MIN_INNER_HEIGHT));
    let clamp_pos = |v: Option<f32>, origin: f32, extent: f32, size: f32| {
        v.filter(|p| p.is_finite())
            .map(|p| p.clamp(origin, (origin + extent - size).max(origin)))
    };
    WindowGeometry {
        x: clamp_pos(g.x, work.x, work.width, width),
        y: clamp_pos(g.y, work.y, work.height, height),
        width,
        height,
    }
}

fn finite_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        fallback
    }
}

// ── 悬浮小窗每实例几何记忆 (host-runtime 义务 5, 桌面新增) ──
// 与主窗同一编解码/钳制单点, 仅键名空间按实例分列; 创建时尺寸以
// CreateRequest 声明档位为准, 记忆主要供给位置与用户手调后的尺寸。

/// 每实例动态键 (desktop_new, 不在安卓 93 键表)。
pub fn widget_geometry_key(widget_id: i32) -> String {
    format!("desktop_widget_geometry_{widget_id}")
}

/// 小窗几何钳制: 尺寸钳 [1, 工作区](小窗尺寸档位可远小于主窗单栏下限,
/// 禁把 MIN_INNER_* 主窗地板套到小窗); 位置钳整窗落进工作区。
pub fn clamp_widget_to_work_area(g: WindowGeometry, work: WorkArea) -> WindowGeometry {
    let width = finite_or(g.width, DEFAULT_INNER_WIDTH).clamp(1.0, work.width.max(1.0));
    let height = finite_or(g.height, DEFAULT_INNER_HEIGHT).clamp(1.0, work.height.max(1.0));
    let clamp_pos = |v: Option<f32>, origin: f32, extent: f32, size: f32| {
        v.filter(|p| p.is_finite())
            .map(|p| p.clamp(origin, (origin + extent - size).max(origin)))
    };
    WindowGeometry {
        x: clamp_pos(g.x, work.x, work.width, width),
        y: clamp_pos(g.y, work.y, work.height, height),
        width,
        height,
    }
}

/// 实例冷启动恢复: 无记忆/坏记忆 → 默认; 有记忆 → 钳进当前工作区。
pub fn restore_widget_geometry<S: PrefsStore>(
    prefs: &mut AppPrefs<S>,
    widget_id: i32,
    work: WorkArea,
) -> WindowGeometry {
    let raw = prefs
        .store()
        .get_string_opt(&widget_geometry_key(widget_id));
    let parsed = raw.as_deref().and_then(decode);
    clamp_widget_to_work_area(parsed.unwrap_or_default(), work)
}

/// 保存实例几何 (保存原值不钳, 与主窗同哲学)。
pub fn save_widget_geometry<S: PrefsStore>(
    prefs: &mut AppPrefs<S>,
    widget_id: i32,
    geometry: WindowGeometry,
) {
    let text = encode(geometry);
    prefs
        .store_mut()
        .put_string(&widget_geometry_key(widget_id), &text);
}

/// 删除实例时清除几何记忆 (onDeleted 桌面新增清理项)。
pub fn remove_widget_geometry<S: PrefsStore>(prefs: &mut AppPrefs<S>, widget_id: i32) {
    prefs
        .store_mut()
        .entries_mut()
        .shift_remove(&widget_geometry_key(widget_id));
}

fn encode(g: WindowGeometry) -> String {
    let mut obj = serde_json::Map::new();
    if let Some(x) = g.x {
        obj.insert("x".into(), serde_json::json!(x));
    }
    if let Some(y) = g.y {
        obj.insert("y".into(), serde_json::json!(y));
    }
    obj.insert("width".into(), serde_json::json!(g.width));
    obj.insert("height".into(), serde_json::json!(g.height));
    serde_json::Value::Object(obj).to_string()
}

/// 坏 JSON → None; 字段缺失 → 默认; 非有限数 (1e999 → inf) → 整条记忆作废回默认
/// (保守: 半损坏记忆不如干净默认)。
fn decode(raw: &str) -> Option<WindowGeometry> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    let obj = value.as_object()?;
    let num = |key: &str| -> Option<Option<f32>> {
        match obj.get(key) {
            None => Some(None),
            Some(serde_json::Value::Null) => Some(None),
            Some(v) => v
                .as_f64()
                .map(|f| Some(f as f32))
                .filter(|o| o.map(|f| f.is_finite()).unwrap_or(true)),
        }
    };
    let x = num("x")?;
    let y = num("y")?;
    let width = num("width")?.unwrap_or(DEFAULT_INNER_WIDTH);
    let height = num("height")?.unwrap_or(DEFAULT_INNER_HEIGHT);
    if !width.is_finite() || !height.is_finite() {
        return None;
    }
    Some(WindowGeometry {
        x,
        y,
        width,
        height,
    })
}
