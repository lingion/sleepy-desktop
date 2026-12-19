//! WidgetScrollCore / WidgetCompactWindowCore / WidgetResizeCore / WidgetBindingCore /
//! WidgetConfigureCore + WidgetEditCore(b356e2349)纯逻辑直译。
//! 与安卓同模式: raw prefs map 进出, 零平台依赖; Android SharedPreferences 门面
//! 由宿主壳层(widgets-2)对接, 本层只锁键名空间/往返/迁移语义。
//!
//! 迁移语义(scroll/compact 同构): 本实例从未显式设置 → 继承旧全局值(老用户
//! 升级行为不变); 一旦拨动即写显式值, 与旧全局彻底脱钩。

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// WidgetScrollCore(per-widget 滚动开关)。
pub mod scroll {
    use std::collections::HashMap;

    pub const PREFS_NAME: &str = "widget_scroll_prefs";

    pub fn key(widget_id: i32) -> String {
        format!("scroll_{widget_id}")
    }

    /// 显式值; None = 从未设置(调用方按迁移语义回退旧全局)。
    pub fn read(raw: &HashMap<String, bool>, widget_id: i32) -> Option<bool> {
        raw.get(&key(widget_id)).copied()
    }

    pub fn write(raw: &mut HashMap<String, bool>, widget_id: i32, enabled: bool) {
        raw.insert(key(widget_id), enabled);
    }

    pub fn delete(raw: &mut HashMap<String, bool>, widget_id: i32) {
        raw.remove(&key(widget_id));
    }

    /// 生效值 = 显式值 ?: 旧全局(出厂默认 false = FIXED)。
    pub fn resolve(explicit: Option<bool>, legacy_global: bool) -> bool {
        explicit.unwrap_or(legacy_global)
    }
}

/// WidgetCompactWindowCore(per-widget 三天窗口档位, 今日居首开关)。
pub mod compact_window {
    use std::collections::HashMap;

    pub const PREFS_NAME: &str = "widget_compact_window_prefs";

    pub fn key(widget_id: i32) -> String {
        format!("compact_today_first_{widget_id}")
    }

    pub fn read(raw: &HashMap<String, bool>, widget_id: i32) -> Option<bool> {
        raw.get(&key(widget_id)).copied()
    }

    pub fn write(raw: &mut HashMap<String, bool>, widget_id: i32, today_first: bool) {
        raw.insert(key(widget_id), today_first);
    }

    pub fn delete(raw: &mut HashMap<String, bool>, widget_id: i32) {
        raw.remove(&key(widget_id));
    }

    /// 生效值 = 显式值 ?: 旧全局(出厂默认 true = 今日居第一位)。
    pub fn resolve(explicit: Option<bool>, legacy_global: bool) -> bool {
        explicit.unwrap_or(legacy_global)
    }

    /// WidgetEditCompactWindowSection.appliesTo: 三天窗口档位只属于
    /// WeekList「· 小」与 WeekView「· 小」两个 receiver 的编辑页。
    pub fn applies_to(receiver_name: Option<&str>) -> bool {
        matches!(
            receiver_name,
            Some("WeekListSmallWidgetReceiver") | Some("WeekViewSmallWidgetReceiver")
        )
    }
}

/// WidgetResizeCore(resize/导航推送世代号)。
/// 机制: 每个 push 触发点开渲染前 bump 并持有快照; commit 前校验世代没变,
/// 变了 = 渲染期间落了更新的触发 → 本结果作废, 由新触发的任务提交。
/// ConcurrentHashMap<Int, AtomicLong> → Mutex<HashMap<i32, Arc<AtomicI64>>>:
/// bump 在锁内取/建计数器后释放锁再自增, 并发冒烟(8 线程各 50 次)不丢计数。
pub mod resize {
    use super::{Arc, AtomicI64, HashMap, Mutex, OnceLock, Ordering};

    fn gens() -> &'static Mutex<HashMap<i32, Arc<AtomicI64>>> {
        static GENS: OnceLock<Mutex<HashMap<i32, Arc<AtomicI64>>>> = OnceLock::new();
        GENS.get_or_init(|| Mutex::new(HashMap::new()))
    }

    fn counter(id: i32) -> Arc<AtomicI64> {
        let mut map = gens().lock().unwrap();
        Arc::clone(map.entry(id).or_insert_with(|| Arc::new(AtomicI64::new(0))))
    }

    /// bump 并返回快照值。
    pub fn bump(id: i32) -> i64 {
        counter(id).fetch_add(1, Ordering::SeqCst) + 1
    }

    /// 当前世代号(无记录 → 0)。
    pub fn current(id: i32) -> i64 {
        counter(id).load(Ordering::SeqCst)
    }

    /// 世代已变 = 本结果 stale, 结果作废不得提交。
    pub fn is_stale(id: i32, expected_gen: i64) -> bool {
        current(id) != expected_gen
    }

    /// 实例删除时清理, 防跨实例 id 复用后误判 stale。
    pub fn remove(id: i32) {
        gens().lock().unwrap().remove(&id);
    }
}

/// WidgetBindingCore(widget id → 课表 id 绑定存储纯逻辑)。
pub mod binding {
    use std::collections::HashMap;

    pub const KEY_PREFIX: &str = "app_widget_";
    pub const PREFS_NAME: &str = "widget_bindings";

    pub fn key(widget_id: i32) -> String {
        format!("{KEY_PREFIX}{widget_id}")
    }

    /// Kotlin removePrefix 怪癖照搬: 键不带前缀时原样返回, 纯数字外部键
    /// (如 "42")仍会 toIntOrNull 成功漏进 by-id 视图 — 缺陷保留。
    pub fn parse_all(raw: &HashMap<String, i64>) -> HashMap<i32, i64> {
        let mut out = HashMap::new();
        for (k, v) in raw {
            let stripped = k.strip_prefix(KEY_PREFIX).unwrap_or(k.as_str());
            if let Some(id) = sleepy_core::wakeup::compat::grammar::java_parse_int(stripped) {
                out.insert(id, *v);
            }
        }
        out
    }

    pub fn read(raw: &HashMap<String, i64>, widget_id: i32) -> Option<i64> {
        raw.get(&key(widget_id)).copied()
    }

    pub fn write(raw: &mut HashMap<String, i64>, widget_id: i32, table_id: i64) {
        raw.insert(key(widget_id), table_id);
    }

    pub fn delete(raw: &mut HashMap<String, i64>, widget_id: i32) {
        raw.remove(&key(widget_id));
    }
}

/// WidgetConfigureCore(首添两路决策)。
pub mod configure {
    /// 首添哨兵: 稳定 0 契约(编辑页把它译回跟随默认, 绝不当 id 0 显式绑定)。
    pub const FIRST_ADD_BINDING: i64 = 0;

    /// 无记录 → 首添(自动完成); 哨兵或真实绑定 → 已存在, 进编辑页。
    pub fn is_first_add(existing_binding: Option<i64>) -> bool {
        existing_binding.is_none()
    }
}

/// WidgetEditCore(编辑页纯逻辑)。
pub mod edit {
    /// displayBinding: 哨兵 0 与缺失都算「跟随全局默认」→ None; 仅正值算显式绑定。
    pub fn display_binding(raw: Option<i64>) -> Option<i64> {
        raw.filter(|v| *v > 0)
    }

    /// filterAvailableTables(WidgetEditCore.kt:26-30): 只留有课的表,
    /// 保输入序; countCourses 每表恰调一次(注入闭包, 不引入协程)。
    pub fn filter_available_tables(all: &[i64], count_courses: impl Fn(i64) -> i32) -> Vec<i64> {
        all.iter()
            .copied()
            .filter(|id| count_courses(*id) > 0)
            .collect()
    }
}
