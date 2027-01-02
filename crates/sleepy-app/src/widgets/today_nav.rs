//! TodayDateNavCore.kt / TodayDateNavStore.kt / TodayWidget.kt 导航常量(b356e2349)直译。
//! 每实例独立 (selectedEpochDay, anchorEpochDay); anchor==today → 导航态显示 selected,
//! anchor 过期/未来 → 回今天; shift 过期重基准 + 钳 ±92 天。
//! raw prefs map 进出; 桌面存储门面共享同一 core, 写路径互斥由 store 锁串行化。

use std::collections::BTreeMap;
use std::sync::Mutex;

use chrono::NaiveDate;
use sleepy_core::wakeup::compat::grammar::java_parse_int;

/// PREFS_NAME(TodayDateNavCore.kt:19)。
pub const PREFS_NAME: &str = "widget_today_nav";
/// KEY_SEL_PREFIX(:22)。
pub const KEY_SEL_PREFIX: &str = "today_nav_sel_";
/// KEY_ANCHOR_PREFIX(:25)。
pub const KEY_ANCHOR_PREFIX: &str = "today_nav_anchor_";
/// MAX_ABS_OFFSET_DAYS(:28), 约一学期浏览范围。
pub const MAX_ABS_OFFSET_DAYS: i64 = 92;

/// Entry(TodayDateNavCore.kt:30)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub selected_epoch_day: i64,
    pub anchor_epoch_day: i64,
}

/// keySel(:32)。
pub fn key_sel(widget_id: i32) -> String {
    format!("{KEY_SEL_PREFIX}{widget_id}")
}

/// keyAnchor(:33)。
pub fn key_anchor(widget_id: i32) -> String {
    format!("{KEY_ANCHOR_PREFIX}{widget_id}")
}

/// SharedPreferences.all 原貌的值类型(parseAll 只认 Long)。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum PrefValue {
    Long(i64),
    Int(i32),
    String(String),
    Bool(bool),
}

/// parseAll(:41-62): 只认自家前缀 + 数字 id + Long 值; sel/anchor 双 key 齐备才算合法 entry。
pub fn parse_all(raw: &BTreeMap<String, PrefValue>) -> BTreeMap<i32, Entry> {
    let mut sel_tmp: BTreeMap<i32, i64> = BTreeMap::new();
    let mut anchor_tmp: BTreeMap<i32, i64> = BTreeMap::new();
    for (k, v) in raw {
        let PrefValue::Long(v) = v else { continue };
        if let Some(rest) = k.strip_prefix(KEY_SEL_PREFIX) {
            if let Some(id) = java_parse_int(rest) {
                sel_tmp.insert(id, *v);
            }
        } else if let Some(rest) = k.strip_prefix(KEY_ANCHOR_PREFIX) {
            if let Some(id) = java_parse_int(rest) {
                anchor_tmp.insert(id, *v);
            }
        }
    }
    let mut out = BTreeMap::new();
    for (id, sel) in sel_tmp {
        let Some(anchor) = anchor_tmp.get(&id) else {
            continue;
        };
        out.insert(
            id,
            Entry {
                selected_epoch_day: sel,
                anchor_epoch_day: *anchor,
            },
        );
    }
    out
}

/// resolveTargetEpochDay(:69-70): 锚点有效 → selected; 否则 today。
pub fn resolve_target_epoch_day(entry: Option<&Entry>, today_epoch_day: i64) -> i64 {
    match entry {
        Some(e) if e.anchor_epoch_day == today_epoch_day => e.selected_epoch_day,
        _ => today_epoch_day,
    }
}

/// shift(:77-81): 过期 entry 视为无状态以 today 为基准; 偏移钳 ±92; 锚点刷新为 today。
pub fn shift(entry: Option<&Entry>, today_epoch_day: i64, delta_days: i64) -> Entry {
    let base = resolve_target_epoch_day(entry, today_epoch_day);
    let target =
        (base - today_epoch_day + delta_days).clamp(-MAX_ABS_OFFSET_DAYS, MAX_ABS_OFFSET_DAYS);
    Entry {
        selected_epoch_day: today_epoch_day + target,
        anchor_epoch_day: today_epoch_day,
    }
}

/// write(:84-87): 双 key 落盘。
pub fn write(raw: &mut BTreeMap<String, i64>, widget_id: i32, entry: Entry) {
    raw.insert(key_sel(widget_id), entry.selected_epoch_day);
    raw.insert(key_anchor(widget_id), entry.anchor_epoch_day);
}

/// read(:90-94): sel 或 anchor 缺失 → None。
pub fn read(raw: &BTreeMap<String, i64>, widget_id: i32) -> Option<Entry> {
    let sel = *raw.get(&key_sel(widget_id))?;
    let anchor = *raw.get(&key_anchor(widget_id))?;
    Some(Entry {
        selected_epoch_day: sel,
        anchor_epoch_day: anchor,
    })
}

/// delete(:97-100): 只删自己的两条 key(实例隔离)。
pub fn delete(raw: &mut BTreeMap<String, i64>, widget_id: i32) {
    raw.remove(&key_sel(widget_id));
    raw.remove(&key_anchor(widget_id));
}

/// LocalDate.toEpochDay / ofEpochDay 互转(以 1970-01-01 为零点)。
fn to_epoch_day(date: NaiveDate) -> i64 {
    (date - unix_epoch()).num_days()
}

fn unix_epoch() -> NaiveDate {
    NaiveDate::from_ymd_opt(1970, 1, 1).expect("常量日期")
}

fn of_epoch_day(epoch: i64) -> NaiveDate {
    unix_epoch() + chrono::Duration::days(epoch)
}

/// TodayDateNavStore 桌面内存门面: raw map 在结构体内, 写路径过锁(双 tap 不丢推进)。
/// 平台持久化接线时由宿主在写后落盘 raw map, core 语义不变。
#[derive(Debug, Default)]
pub struct NavStore {
    raw: Mutex<BTreeMap<String, i64>>,
}

impl NavStore {
    /// target(:31-35): 无状态 → today。
    pub fn target(&self, widget_id: i32, today: NaiveDate) -> NaiveDate {
        let raw = self.raw.lock().unwrap();
        let entry = read(&raw, widget_id);
        of_epoch_day(resolve_target_epoch_day(
            entry.as_ref(),
            to_epoch_day(today),
        ))
    }

    /// hasNavigation(:38-39): 仅锚点仍属于今天时手动导航覆盖自动最近有课日。
    pub fn has_navigation(&self, widget_id: i32, today: NaiveDate) -> bool {
        let raw = self.raw.lock().unwrap();
        read(&raw, widget_id).is_some_and(|e| e.anchor_epoch_day == to_epoch_day(today))
    }

    /// shift(:42-49): 读改写全在同一把锁内。
    pub fn shift(&self, widget_id: i32, today: NaiveDate, delta_days: i64) {
        let mut raw = self.raw.lock().unwrap();
        let entry = read(&raw, widget_id);
        let new_entry = shift(entry.as_ref(), to_epoch_day(today), delta_days);
        write(&mut raw, widget_id, new_entry);
    }

    /// select(:52-58): 显式选择(最近有课日/今天切换)。
    pub fn select(&self, widget_id: i32, today: NaiveDate, target: NaiveDate) {
        let mut raw = self.raw.lock().unwrap();
        write(
            &mut raw,
            widget_id,
            Entry {
                selected_epoch_day: to_epoch_day(target),
                anchor_epoch_day: to_epoch_day(today),
            },
        );
    }

    /// remove(:61-64): 重置为今天(删双 key)。
    pub fn remove(&self, widget_id: i32) {
        let mut raw = self.raw.lock().unwrap();
        delete(&mut raw, widget_id);
    }
}

/// target 自由函数便捷入口(与 store.target 同语义)。
pub fn target(store: &NavStore, widget_id: i32, today: NaiveDate) -> NaiveDate {
    store.target(widget_id, today)
}

/// ACTION_PREV_DAY(TodayWidget.kt:138)。
pub const ACTION_PREV_DAY: &str = "com.lingion.sleepy.widget.TODAY_NAV_PREV";
/// ACTION_NEXT_DAY(:139)。
pub const ACTION_NEXT_DAY: &str = "com.lingion.sleepy.widget.TODAY_NAV_NEXT";
/// ACTION_RESET_DAY(:140)。
pub const ACTION_RESET_DAY: &str = "com.lingion.sleepy.widget.TODAY_NAV_RESET";

/// navDelta(TodayWidget.kt): prev −1 / next +1 / 其他(含 reset/未知/None)→ None。
pub fn nav_delta(action: Option<&str>) -> Option<i64> {
    match action {
        Some(ACTION_PREV_DAY) => Some(-1),
        Some(ACTION_NEXT_DAY) => Some(1),
        _ => None,
    }
}

/// navRequestCode(:174): widgetId*3 + ordinal, (id, zone) 全空间唯一。
pub fn nav_request_code(widget_id: i32, ordinal: i32) -> i32 {
    widget_id * 3 + ordinal
}

/// resolveCenterButtonTarget(:165-171): 无最近有课日 → None;
/// 已在最近有课日 → 回今天; 否则 → 跳最近有课日。
pub fn resolve_center_button_target(
    current: NaiveDate,
    nearest: Option<NaiveDate>,
    today: NaiveDate,
) -> Option<NaiveDate> {
    match nearest {
        None => None,
        Some(n) if current == n => Some(today),
        Some(n) => Some(n),
    }
}
