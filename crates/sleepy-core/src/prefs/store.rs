//! PrefsStore 抽象 + JsonFilePrefs 落盘实现 + AppPrefs 类型化访问层 (core-2)。
//! 安卓源: com/lingion/sleepy/util/AppPrefs.kt (基线 b356e2349)。
//! 桌面映射 (控制器裁决): 每个 SharedPreferences 文件 = 一个 JSON 文档,
//! 内容 = 该文件 entries 的类型信封 (与备份 codec 同构, 备份互通零转换)。
//! 落盘路径由 app 层注入 (JsonFilePrefs::open), core 不定路径。

use super::codec::{PrefType, PrefValue};
use super::grid_text::{clamp_period_header_scale, GridCardTextSpec, GridTextSpec};
use super::holiday::{
    decode_overrides, decode_transfers, encode_overrides, encode_transfers,
    with_target_exclusivity, HolidayRange, HolidayTransferEntry,
};
use super::keys::*;
use chrono::NaiveDate;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

/// 单文件键值存储抽象。
///
/// 语义单点 (对齐 Android SharedPreferencesImpl): typed 读取键缺失→默认值;
/// 键存在但类型不符→panic (消息含 ClassCastException 与实际类型) — 带默认值的
/// getString/getInt/getLong/getFloat/getBoolean/getStringSet 在基线同样抛, 默认值不得吞类型损坏。
/// 唯一例外是基线显式安全 cast 的读取点 (AppPrefs.kt:191 `all[KEY_DARK] as? Boolean`),
/// 由 get_bool_lenient 单独承担。
pub trait PrefsStore {
    fn contains(&self, key: &str) -> bool;
    fn all(&self) -> IndexMap<String, PrefValue>;
    fn entries_mut(&mut self) -> &mut IndexMap<String, PrefValue>;
    fn get_bool(&self, key: &str, default: bool) -> bool;
    fn get_int(&self, key: &str, default: i32) -> i32;
    fn get_long(&self, key: &str, default: i64) -> i64;
    fn get_float(&self, key: &str, default: f32) -> f32;
    fn get_string(&self, key: &str, default: &str) -> String;
    /// getString(key, null) 对位: 键缺失→None; 类型不符同样 panic (与 get_string 同一语义单点)。
    fn get_string_opt(&self, key: &str) -> Option<String>;
    fn get_string_set(&self, key: &str, default: &[&str]) -> Vec<String>;
    /// 安全 cast 读取 (`as? Boolean`) 对位: 键缺失或类型不符→None, 不抛。
    /// 只服务基线显式安全 cast 的读取点, 不得用于普通 typed getter。
    fn get_bool_lenient(&self, key: &str) -> Option<bool>;
    fn put_bool(&mut self, key: &str, value: bool);
    fn put_int(&mut self, key: &str, value: i32);
    fn put_long(&mut self, key: &str, value: i64);
    fn put_float(&mut self, key: &str, value: f32);
    fn put_string(&mut self, key: &str, value: &str);
    fn put_string_set(&mut self, key: &str, values: &[&str]);
    fn remove(&mut self, key: &str);
    fn clear(&mut self);
}

/// 文件文档形态: 与备份 PrefsFileSnapshot 同构。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct FileDoc {
    #[serde(default)]
    entries: IndexMap<String, PrefValue>,
}

/// 每文件一个 JSON 文档的 PrefsStore 实现。
#[derive(Debug, Clone)]
pub struct JsonFilePrefs {
    entries: IndexMap<String, PrefValue>,
    path: Option<PathBuf>,
    /// 自上次成功写入(或打开)以来是否发生过可能改动内容的操作。
    /// put_*/remove/clear/entries_mut 置位; persist/persist_if_changed 成功后清位。
    /// 只是挡在序列化之前的便宜哨兵, 真正"是否改变"由 persist_if_changed 内的
    /// 内容比较兜底, 两者都不做校验会把 mutable borrow 误判为改动——可接受,
    /// 因为 entries_mut 的调用点本就意味着调用方打算写。
    dirty: Cell<bool>,
    /// 上次成功写入磁盘(或打开时读到)的序列化文本, 用于 persist_if_changed
    /// 的内容比较; None 表示文件当时不存在或还从未写过。
    last_text: RefCell<Option<String>>,
}

impl JsonFilePrefs {
    /// 纯内存实例 (测试/未注入路径时用)。
    pub fn in_memory() -> Self {
        Self {
            entries: IndexMap::new(),
            path: None,
            dirty: Cell::new(false),
            last_text: RefCell::new(None),
        }
    }

    /// 打开 (或创建空) 一个 JSON 文档。未知字段容忍; 文件不存在 = 空文档;
    /// 文档损坏 = 回空继续可用 (对齐 SharedPreferences 损坏容错, 与 decodeDefaultTopMap
    /// 坏 JSON→空同哲学); 仅真实 IO 错误 (权限等) 返回 Err。
    pub fn open(path: impl AsRef<Path>) -> std::io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        let (entries, last_text) = match std::fs::read_to_string(&path) {
            Ok(text) => {
                let entries = serde_json::from_str::<FileDoc>(&text)
                    .map(|doc| doc.entries)
                    .unwrap_or_default();
                (entries, Some(text))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (IndexMap::new(), None),
            Err(e) => return Err(e),
        };
        Ok(Self {
            entries,
            path: Some(path),
            dirty: Cell::new(false),
            last_text: RefCell::new(last_text),
        })
    }

    /// 重读磁盘内容, 丢弃内存态、dirty 标记与内容基线
    /// (备份恢复链在同一主文件路径外部改写后的对齐点: 外部写已经落盘,
    /// 这里只是让本实例追上去, 避免随后一次"无改动"的 persist_if_changed
    /// 误把陈旧内存态判成"没变"而放过, 也避免后续一次真实改动的落盘
    /// 从陈旧基线算起把刚恢复的内容覆盖掉)。纯内存实例为空操作。
    pub fn reload(&mut self) -> std::io::Result<()> {
        let Some(path) = self.path.clone() else {
            return Ok(());
        };
        let reopened = Self::open(path)?;
        self.entries = reopened.entries;
        self.dirty.set(false);
        *self.last_text.borrow_mut() = reopened.last_text.into_inner();
        Ok(())
    }

    /// 是否存在尚未写盘的改动 (帧末调用前的便宜哨兵, 零序列化)。
    pub fn has_pending_changes(&self) -> bool {
        self.dirty.get()
    }

    fn serialize(&self) -> std::io::Result<String> {
        let doc = FileDoc {
            entries: self.entries.clone(),
        };
        serde_json::to_string(&doc).map_err(std::io::Error::other)
    }

    /// 先写同目录临时文件再原子改名替换, 中途崩溃不留半个文件。
    fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir)?;
        }
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("prefs.json");
        let tmp_path = dir.join(format!(".{file_name}.tmp-{}", std::process::id()));
        std::fs::write(&tmp_path, text)?;
        std::fs::rename(&tmp_path, path)?;
        Ok(())
    }

    /// 显式落盘 (对齐 SharedPreferences apply/commit 的持久化点; 纯内存实例为空操作)。
    /// 无条件写 (走 write_atomic 同一条路径), 成功后清 dirty 并刷新内容基线;
    /// 写失败保留 dirty, 下次 persist/persist_if_changed 仍会重试。
    pub fn persist(&self) -> std::io::Result<()> {
        let Some(path) = self.path.as_ref() else {
            return Ok(());
        };
        let text = self.serialize()?;
        Self::write_atomic(path, &text)?;
        self.dirty.set(false);
        *self.last_text.borrow_mut() = Some(text);
        Ok(())
    }

    /// 有改动才写: dirty 为假时零序列化直接返回; dirty 为真时序列化后再与
    /// 上次写入/打开时的内容比较, 字节相同同样不动磁盘(只清 dirty)。
    /// 写失败保留 dirty 与旧内容基线, 下次再试。
    pub fn persist_if_changed(&self) -> std::io::Result<()> {
        let Some(path) = self.path.as_ref() else {
            return Ok(());
        };
        if !self.dirty.get() {
            return Ok(());
        }
        let text = self.serialize()?;
        if self.last_text.borrow().as_deref() == Some(text.as_str()) {
            self.dirty.set(false);
            return Ok(());
        }
        Self::write_atomic(path, &text)?;
        self.dirty.set(false);
        *self.last_text.borrow_mut() = Some(text);
        Ok(())
    }

    /// 类型判别单点: 键缺失→None; 类型不符→panic(ClassCastException); 命中→Some。
    fn cast_or_panic(&self, key: &str, kind: PrefType) -> Option<&PrefValue> {
        match self.entries.get(key) {
            None => None,
            Some(v) if v.kind == kind => Some(v),
            Some(v) => panic!(
                "ClassCastException: pref {key:?} holds {:?}, expected {:?}",
                v.kind, kind
            ),
        }
    }

    fn typed(&self, key: &str, kind: PrefType) -> Option<&PrefValue> {
        self.entries.get(key).filter(|v| v.kind == kind)
    }
}

impl PrefsStore for JsonFilePrefs {
    fn contains(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    fn all(&self) -> IndexMap<String, PrefValue> {
        self.entries.clone()
    }

    fn entries_mut(&mut self) -> &mut IndexMap<String, PrefValue> {
        // 直接拿裸 map 可变借用的调用点本就是为了改内容(迁移/恢复链等),
        // 保守置脏: 多一次 persist_if_changed 的内容比较代价很小,
        // 但漏置脏会让改动悄悄不落盘。
        self.dirty.set(true);
        &mut self.entries
    }

    fn get_bool(&self, key: &str, default: bool) -> bool {
        self.cast_or_panic(key, PrefType::BOOL)
            .map(|v| v.bool)
            .unwrap_or(default)
    }

    fn get_int(&self, key: &str, default: i32) -> i32 {
        self.cast_or_panic(key, PrefType::INT)
            .map(|v| v.number as i32)
            .unwrap_or(default)
    }

    fn get_long(&self, key: &str, default: i64) -> i64 {
        self.cast_or_panic(key, PrefType::LONG)
            .map(|v| v.number)
            .unwrap_or(default)
    }

    fn get_float(&self, key: &str, default: f32) -> f32 {
        self.cast_or_panic(key, PrefType::FLOAT)
            .map(|v| v.float)
            .unwrap_or(default)
    }

    fn get_string(&self, key: &str, default: &str) -> String {
        self.cast_or_panic(key, PrefType::STRING)
            .map(|v| v.string.clone())
            .unwrap_or_else(|| default.to_string())
    }

    fn get_string_opt(&self, key: &str) -> Option<String> {
        self.cast_or_panic(key, PrefType::STRING)
            .map(|v| v.string.clone())
    }

    fn get_string_set(&self, key: &str, default: &[&str]) -> Vec<String> {
        self.cast_or_panic(key, PrefType::STRING_SET)
            .map(|v| v.string_set.clone())
            .unwrap_or_else(|| default.iter().map(|s| s.to_string()).collect())
    }

    fn get_bool_lenient(&self, key: &str) -> Option<bool> {
        self.typed(key, PrefType::BOOL).map(|v| v.bool)
    }

    fn put_bool(&mut self, key: &str, value: bool) {
        self.dirty.set(true);
        self.entries.insert(key.to_string(), PrefValue::bool(value));
    }

    fn put_int(&mut self, key: &str, value: i32) {
        self.dirty.set(true);
        self.entries.insert(key.to_string(), PrefValue::int(value));
    }

    fn put_long(&mut self, key: &str, value: i64) {
        self.dirty.set(true);
        self.entries.insert(key.to_string(), PrefValue::long(value));
    }

    fn put_float(&mut self, key: &str, value: f32) {
        self.dirty.set(true);
        self.entries
            .insert(key.to_string(), PrefValue::float(value));
    }

    fn put_string(&mut self, key: &str, value: &str) {
        self.dirty.set(true);
        self.entries
            .insert(key.to_string(), PrefValue::string(value));
    }

    fn put_string_set(&mut self, key: &str, values: &[&str]) {
        self.dirty.set(true);
        self.entries.insert(
            key.to_string(),
            PrefValue::string_set(values.iter().copied()),
        );
    }

    fn remove(&mut self, key: &str) {
        self.dirty.set(true);
        self.entries.shift_remove(key);
    }

    fn clear(&mut self) {
        self.dirty.set(true);
        self.entries.clear();
    }
}

/// 应用材质选择 — 与配色/明暗/底栏几何互相独立。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiStyle {
    Classic,
    LiquidGlass,
}

impl UiStyle {
    pub fn key(self) -> &'static str {
        match self {
            UiStyle::Classic => DOCK_THEME_CLASSIC,
            UiStyle::LiquidGlass => DOCK_THEME_LIQUID_GLASS,
        }
    }

    pub fn from_key(key: Option<&str>) -> Self {
        match key {
            Some(DOCK_THEME_LIQUID_GLASS) => UiStyle::LiquidGlass,
            _ => UiStyle::Classic,
        }
    }
}

/// changeBus 等价实现 (回调注册式): replay=1 + extraBufferCapacity=16 + DROP_OLDEST。
/// 每订阅者一条有界队列 (上限 16, 满则丢最旧), 新订阅者立即收到最近一次变更键。
/// 安卓 MutableSharedFlow 无订阅者时不缓冲, 只留 replay — 此处 last 同语义。
const CHANGE_BUFFER_CAPACITY: usize = 16;

#[derive(Default)]
struct ChangeBus {
    last: Option<String>,
    subscribers: Vec<Arc<Mutex<VecDeque<String>>>>,
}

impl ChangeBus {
    fn emit(&mut self, key: &str) {
        self.last = Some(key.to_string());
        for queue in &self.subscribers {
            let mut q = queue.lock().expect("change bus queue poisoned");
            if q.len() >= CHANGE_BUFFER_CAPACITY {
                q.pop_front();
            }
            q.push_back(key.to_string());
        }
    }

    fn subscribe(&mut self) -> ChangeSubscription {
        let queue = Arc::new(Mutex::new(VecDeque::new()));
        if let Some(last) = &self.last {
            queue
                .lock()
                .expect("change bus queue poisoned")
                .push_back(last.clone());
        }
        self.subscribers.push(Arc::clone(&queue));
        ChangeSubscription { queue }
    }
}

/// 变更订阅句柄。try_recv 先吐 replay (最近一次变更键), 再吐后续广播; 空则 Err(Empty)。
pub struct ChangeSubscription {
    queue: Arc<Mutex<VecDeque<String>>>,
}

impl ChangeSubscription {
    pub fn try_recv(&self) -> Result<String, mpsc::TryRecvError> {
        self.queue
            .lock()
            .expect("change bus queue poisoned")
            .pop_front()
            .ok_or(mpsc::TryRecvError::Empty)
    }
}

/// 六内存高速缓存 (零反序列化与穿透开销), 写后更新, clear 测试钩子整体失效。
#[derive(Default)]
struct MemoryCaches {
    visible_days: Option<BTreeSet<i32>>,
    holiday_ranges: Option<Vec<HolidayRange>>,
    holiday_transfers: HashMap<i64, Vec<HolidayTransferEntry>>,
    recent_jw_school_keys: Option<Vec<String>>,
    grid_sub_info: Option<String>,
    holiday_style: Option<String>,
}

/// AppPrefs 桌面等价: 单文件 (sleepy_prefs) 类型化访问 + 派生读取 + 缓存 + changeBus。
/// 泛型 S 由 app 层注入 (桌面 = JsonFilePrefs::open(注入路径))。
pub struct AppPrefs<S: PrefsStore> {
    store: S,
    caches: MemoryCaches,
    conflict_default_top: IndexMap<String, i64>,
    bus: ChangeBus,
}

impl AppPrefs<JsonFilePrefs> {
    /// 重读磁盘并刷新六个缓存与冲突默认层，不广播变更。
    pub fn reload_from_disk(&mut self) -> std::io::Result<()> {
        self.store.reload()?;
        self.caches = MemoryCaches::default();
        self.prime_conflict_default_top();
        Ok(())
    }
}

impl<S: PrefsStore> AppPrefs<S> {
    pub fn new(store: S) -> Self {
        let mut prefs = Self {
            store,
            caches: MemoryCaches::default(),
            conflict_default_top: IndexMap::new(),
            bus: ChangeBus::default(),
        };
        // 与安卓 conflictDefaultTopFlow 一样，先装载磁盘快照再交给详情与网格。
        // prime 只读，不广播变更，也不把缺失或损坏的内容写回原文件。
        prefs.prime_conflict_default_top();
        prefs
    }

    pub fn store(&self) -> &S {
        &self.store
    }

    pub fn store_mut(&mut self) -> &mut S {
        &mut self.store
    }

    /// 对齐 clearMemoryCachesForTesting: 六缓存整体失效 (conflictDefaultTop 内存真相源不在此列)。
    pub fn clear_memory_caches_for_testing(&mut self) {
        self.caches = MemoryCaches::default();
    }

    /// 新订阅者立即收到最近一次变更键 (replay=1)。
    pub fn subscribe_changes(&mut self) -> ChangeSubscription {
        self.bus.subscribe()
    }

    fn emit(&mut self, key: &str) {
        self.bus.emit(key);
    }

    // ===== 主题 =====

    pub fn get_theme_mode(&self) -> String {
        self.store.get_string(KEY_THEME_MODE, THEME_MODE_SYSTEM)
    }

    pub fn set_theme_mode(&mut self, mode: &str) {
        assert!(
            mode == THEME_MODE_LIGHT || mode == THEME_MODE_DARK || mode == THEME_MODE_SYSTEM,
            "invalid theme mode"
        );
        self.store.put_string(KEY_THEME_MODE, mode);
    }

    /// 实际是否深色: dark→true, light→false, system→is_system_dark。
    /// 向后兼容: 无新三态时旧 boolean KEY_DARK 生效。
    pub fn is_dark_mode(&self, is_system_dark: bool) -> bool {
        if !self.store.contains(KEY_THEME_MODE) {
            // 基线 :191 all[KEY_DARK] as? Boolean — 安全 cast, 类型不符落三态路径不抛
            if let Some(legacy) = self.store.get_bool_lenient(KEY_DARK) {
                return legacy;
            }
        }
        match self.get_theme_mode().as_str() {
            THEME_MODE_DARK => true,
            THEME_MODE_LIGHT => false,
            _ => is_system_dark,
        }
    }

    pub fn get_theme_key(&self) -> String {
        self.store.get_string(KEY_THEME, THEME_KEY_DEFAULT)
    }

    pub fn set_theme_key(&mut self, key: &str) {
        self.store.put_string(KEY_THEME, key);
    }

    // ===== 提醒 =====

    pub fn is_reminder_enabled(&self) -> bool {
        self.store.get_bool(KEY_REMINDER, false)
    }

    pub fn set_reminder_enabled(&mut self, v: bool) {
        self.store.put_bool(KEY_REMINDER, v);
    }

    pub fn is_daily_reminder_enabled(&self) -> bool {
        self.store.get_bool(KEY_DAILY_ENABLED, true)
    }

    pub fn set_daily_reminder_enabled(&mut self, v: bool) {
        self.store.put_bool(KEY_DAILY_ENABLED, v);
    }

    pub fn get_daily_reminder_time(&self) -> String {
        self.store.get_string(KEY_DAILY_TIME, "07:00")
    }

    pub fn set_daily_reminder_time(&mut self, time: &str) {
        self.store.put_string(KEY_DAILY_TIME, time);
    }

    pub fn is_today_reminder_enabled(&self) -> bool {
        self.store
            .get_bool(KEY_TODAY_REMINDER_ENABLED, DEFAULT_TODAY_REMINDER_ENABLED)
    }

    pub fn set_today_reminder_enabled(&mut self, v: bool) {
        self.store.put_bool(KEY_TODAY_REMINDER_ENABLED, v);
    }

    pub fn is_tomorrow_reminder_enabled(&self) -> bool {
        self.store.get_bool(
            KEY_TOMORROW_REMINDER_ENABLED,
            DEFAULT_TOMORROW_REMINDER_ENABLED,
        )
    }

    pub fn set_tomorrow_reminder_enabled(&mut self, v: bool) {
        self.store.put_bool(KEY_TOMORROW_REMINDER_ENABLED, v);
    }

    pub fn get_tomorrow_reminder_time(&self) -> String {
        self.store
            .get_string(KEY_TOMORROW_REMINDER_TIME, DEFAULT_TOMORROW_REMINDER_TIME)
    }

    pub fn set_tomorrow_reminder_time(&mut self, time: &str) {
        self.store.put_string(KEY_TOMORROW_REMINDER_TIME, time);
    }

    pub fn is_before_class_enabled(&self) -> bool {
        self.store.get_bool(KEY_BEFORE_CLASS_ENABLED, false)
    }

    pub fn set_before_class_enabled(&mut self, v: bool) {
        self.store.put_bool(KEY_BEFORE_CLASS_ENABLED, v);
    }

    pub fn is_class_dnd_enabled(&self) -> bool {
        self.store.get_bool(KEY_CLASS_DND_ENABLED, false)
    }

    pub fn set_class_dnd_enabled(&mut self, v: bool) {
        self.store.put_bool(KEY_CLASS_DND_ENABLED, v);
    }

    pub fn get_before_class_minutes(&self) -> i32 {
        self.store.get_int(KEY_BEFORE_CLASS_MINUTES, 10)
    }

    pub fn set_before_class_minutes(&mut self, minutes: i32) {
        self.store.put_int(KEY_BEFORE_CLASS_MINUTES, minutes);
    }

    pub fn get_undo_depth(&self) -> i32 {
        self.store.get_int(KEY_UNDO_DEPTH, UNDO_DEFAULT_MAX_DEPTH)
    }

    pub fn set_undo_depth(&mut self, v: i32) {
        self.store.put_int(KEY_UNDO_DEPTH, v);
    }

    // ===== 日历导出 =====

    pub fn get_calendar_target_id(&self) -> i64 {
        self.store.get_long(KEY_CALENDAR_TARGET_ID, -1)
    }

    pub fn set_calendar_target_id(&mut self, id: i64) {
        self.store.put_long(KEY_CALENDAR_TARGET_ID, id);
    }

    pub fn get_calendar_import_range(&self) -> String {
        self.store
            .get_string(KEY_CALENDAR_IMPORT_RANGE, "NEXT_WEEK")
    }

    pub fn set_calendar_import_range(&mut self, range: &str) {
        assert!(
            range == "NEXT_WEEK" || range == "NEXT_MONTH" || range == "SEMESTER",
            "invalid calendar import range"
        );
        self.store.put_string(KEY_CALENDAR_IMPORT_RANGE, range);
    }

    pub fn is_calendar_apply_transfers(&self) -> bool {
        self.store.get_bool(KEY_CALENDAR_APPLY_TRANSFERS, true)
    }

    pub fn set_calendar_apply_transfers(&mut self, v: bool) {
        self.store.put_bool(KEY_CALENDAR_APPLY_TRANSFERS, v);
    }

    /// None = 日历事件不带普通提醒 (盘上 -1)。
    pub fn get_calendar_reminder_minutes(&self) -> Option<i32> {
        let v = self.store.get_int(KEY_CALENDAR_REMINDER_MINUTES, 15);
        if v >= 0 {
            Some(v)
        } else {
            None
        }
    }

    pub fn set_calendar_reminder_minutes(&mut self, minutes: Option<i32>) {
        let v = minutes.map(|m| m.clamp(0, 999)).unwrap_or(-1);
        self.store.put_int(KEY_CALENDAR_REMINDER_MINUTES, v);
    }

    pub fn is_calendar_first_alarm_enabled(&self) -> bool {
        self.store.get_bool(KEY_CALENDAR_FIRST_ALARM, false)
    }

    pub fn set_calendar_first_alarm_enabled(&mut self, v: bool) {
        self.store.put_bool(KEY_CALENDAR_FIRST_ALARM, v);
    }

    pub fn get_calendar_first_alarm_minutes(&self) -> i32 {
        self.store
            .get_int(KEY_CALENDAR_FIRST_ALARM_MINUTES, 60)
            .clamp(0, 999)
    }

    pub fn set_calendar_first_alarm_minutes(&mut self, minutes: i32) {
        self.store
            .put_int(KEY_CALENDAR_FIRST_ALARM_MINUTES, minutes.clamp(0, 999));
    }

    // ===== 课前提醒形态 (互斥, legacy 双开关无损迁移) =====

    pub fn get_before_class_mode(&self) -> String {
        if self.store.contains(KEY_BEFORE_CLASS_MODE) {
            return self
                .store
                .get_string(KEY_BEFORE_CLASS_MODE, BEFORE_CLASS_MODE_BANNER);
        }
        if self.store.get_bool(KEY_BEFORE_CLASS_FLUID, false) {
            BEFORE_CLASS_MODE_FLUID.to_string()
        } else {
            BEFORE_CLASS_MODE_BANNER.to_string()
        }
    }

    pub fn set_before_class_mode(&mut self, mode: &str) {
        self.store.put_string(KEY_BEFORE_CLASS_MODE, mode);
    }

    pub fn is_before_class_fluid_enabled(&self) -> bool {
        self.get_before_class_mode() == BEFORE_CLASS_MODE_FLUID
    }

    pub fn is_before_class_banner_enabled(&self) -> bool {
        self.get_before_class_mode() == BEFORE_CLASS_MODE_BANNER
    }

    pub fn get_before_class_fluid_fields(&self) -> BTreeSet<String> {
        self.store
            .get_string(KEY_BEFORE_CLASS_FLUID_FIELDS, "name,time,room,teacher")
            .split(',')
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .collect()
    }

    pub fn get_before_class_fluid_primary(&self) -> String {
        self.store
            .get_string(KEY_BEFORE_CLASS_FLUID_PRIMARY, "room")
    }

    pub fn set_before_class_fluid_primary(&mut self, value: &str) {
        assert!(
            value == "name" || value == "time" || value == "room" || value == "countdown",
            "invalid fluid primary"
        );
        // 只写 PRIMARY, 不覆盖 FIELDS (多选字段集)
        self.store.put_string(KEY_BEFORE_CLASS_FLUID_PRIMARY, value);
    }

    pub fn get_language(&self) -> String {
        self.store.get_string(KEY_LANG, "zh-CN")
    }

    pub fn set_language(&mut self, lang: &str) {
        self.store.put_string(KEY_LANG, lang);
    }

    pub fn get_display_mode(&self) -> String {
        self.store.get_string(KEY_DISPLAY_MODE, "time")
    }

    pub fn set_display_mode(&mut self, mode: &str) {
        self.store.put_string(KEY_DISPLAY_MODE, mode);
    }

    pub fn is_high_refresh(&self) -> bool {
        self.store.get_bool(KEY_HIGH_REFRESH, true)
    }

    pub fn set_high_refresh(&mut self, v: bool) {
        self.store.put_bool(KEY_HIGH_REFRESH, v);
    }

    pub fn is_nav_dock(&self) -> bool {
        self.store.get_bool(KEY_NAV_DOCK, false)
    }

    pub fn set_nav_dock(&mut self, v: bool) {
        self.store.put_bool(KEY_NAV_DOCK, v);
        self.emit(KEY_NAV_DOCK);
    }

    // ===== 应用材质 (ui_style 单一真相源, dock_theme 停写只读迁移) =====

    pub fn get_ui_style(&self) -> UiStyle {
        let key = if self.store.contains(KEY_UI_STYLE) {
            KEY_UI_STYLE
        } else {
            KEY_DOCK_THEME
        };
        // getString(key, null): 类型不符抛 ClassCastException (语义单点), 缺失 null
        UiStyle::from_key(self.store.get_string_opt(key).as_deref())
    }

    pub fn set_ui_style(&mut self, style: UiStyle) {
        self.store.put_string(KEY_UI_STYLE, style.key());
        self.emit(KEY_UI_STYLE);
    }

    /// 兼容 API: 旧调用方读写同一个应用材质选择。
    pub fn get_dock_theme(&self) -> String {
        self.get_ui_style().key().to_string()
    }

    pub fn set_dock_theme(&mut self, theme: &str) {
        assert!(
            theme == DOCK_THEME_CLASSIC || theme == DOCK_THEME_LIQUID_GLASS,
            "invalid dock theme"
        );
        self.set_ui_style(UiStyle::from_key(Some(theme)));
    }

    pub fn get_update_notice_dismissed_version(&self) -> String {
        self.store
            .get_string(KEY_UPDATE_NOTICE_DISMISSED_VERSION, "")
    }

    pub fn set_update_notice_dismissed_version(&mut self, version: &str) {
        self.store
            .put_string(KEY_UPDATE_NOTICE_DISMISSED_VERSION, version);
    }

    // ===== 网格卡片副信息 (缓存) =====

    pub fn get_grid_sub_info(&mut self) -> String {
        if let Some(cached) = &self.caches.grid_sub_info {
            return cached.clone();
        }
        let value = self.store.get_string(KEY_GRID_SUB_INFO, "room");
        self.caches.grid_sub_info = Some(value.clone());
        value
    }

    pub fn set_grid_sub_info(&mut self, value: &str) {
        assert!(
            value == "room" || value == "teacher" || value == "none",
            "invalid grid sub info"
        );
        self.caches.grid_sub_info = Some(value.to_string());
        self.store.put_string(KEY_GRID_SUB_INFO, value);
    }

    // ===== 冲突样式与收窄量 (stack/rail 首读从停写共用键迁移一次) =====

    pub fn get_conflict_style(&self) -> String {
        self.store.get_string(KEY_CONFLICT_STYLE, "rail")
    }

    pub fn set_conflict_style(&mut self, value: &str) {
        assert!(
            value == "stack" || value == "fold" || value == "rail",
            "invalid conflict style"
        );
        self.store.put_string(KEY_CONFLICT_STYLE, value);
    }

    fn migrated_inset(&mut self, key: &str) -> f32 {
        if !self.store.contains(key) {
            let legacy = self
                .store
                .get_float(KEY_CONFLICT_TOP_INSET, CONFLICT_TOP_INSET_DEFAULT);
            self.store.put_float(key, legacy);
        }
        self.store.get_float(key, CONFLICT_TOP_INSET_DEFAULT)
    }

    pub fn get_conflict_stack_inset(&mut self) -> f32 {
        self.migrated_inset(KEY_CONFLICT_STACK_INSET)
    }

    pub fn set_conflict_stack_inset(&mut self, value: f32) {
        assert!(
            (CONFLICT_TOP_INSET_RANGE.0..=CONFLICT_TOP_INSET_RANGE.1).contains(&value),
            "conflict stack inset out of range"
        );
        self.store.put_float(KEY_CONFLICT_STACK_INSET, value);
    }

    pub fn get_conflict_rail_inset(&mut self) -> f32 {
        self.migrated_inset(KEY_CONFLICT_RAIL_INSET)
    }

    pub fn set_conflict_rail_inset(&mut self, value: f32) {
        assert!(
            (CONFLICT_TOP_INSET_RANGE.0..=CONFLICT_TOP_INSET_RANGE.1).contains(&value),
            "conflict rail inset out of range"
        );
        self.store.put_float(KEY_CONFLICT_RAIL_INSET, value);
    }

    pub fn get_conflict_fold_size(&self) -> f32 {
        self.store
            .get_float(KEY_CONFLICT_FOLD_SIZE, CONFLICT_FOLD_SIZE_DEFAULT)
    }

    pub fn set_conflict_fold_size(&mut self, value: f32) {
        assert!(
            (CONFLICT_FOLD_SIZE_RANGE.0..=CONFLICT_FOLD_SIZE_RANGE.1).contains(&value),
            "conflict fold size out of range"
        );
        self.store.put_float(KEY_CONFLICT_FOLD_SIZE, value);
    }

    // ===== 冲突簇默认置顶 (内存真相源 + prime 装载) =====

    pub fn get_conflict_default_top(&self) -> &IndexMap<String, i64> {
        &self.conflict_default_top
    }

    pub fn set_conflict_default_top(&mut self, map: IndexMap<String, i64>) {
        self.conflict_default_top = map.clone();
        let text = serde_json::to_string(&map).expect("map of i64 is serializable");
        self.store.put_string(KEY_CONFLICT_DEFAULT_TOP, &text);
        self.emit(KEY_CONFLICT_DEFAULT_TOP);
    }

    /// 修改单个 clusterKey ("day:startNode:step"); None = 删除该键 (回退系统默认)。
    pub fn put_conflict_default_top(&mut self, cluster_key: &str, layer_rep_id: Option<i64>) {
        let mut current = self.conflict_default_top.clone();
        match layer_rep_id {
            None => {
                current.shift_remove(cluster_key);
            }
            Some(id) => {
                current.insert(cluster_key.to_string(), id);
            }
        }
        self.set_conflict_default_top(current);
    }

    /// 冷启动装载磁盘值进内存真相源, 幂等。
    /// 对位安卓 `decodeDefaultTopMap`: 空串/空白 → 空表; 坏 JSON → 空表;
    /// 否则逐键 `optLong(k, Long.MIN_VALUE)`, 非整数项 (Bool/Null/容器/不可转 String)
    /// 或恰为 Long.MIN_VALUE 的项跳过该键, 数值字符串经 Double.parseDouble 强转保留。
    pub fn prime_conflict_default_top(&mut self) {
        // 恢复缓存时也容忍损坏的类型信封，避免启动时强类型 getter 抛出异常。
        // 只读原值，不改变 PrefsStore 强类型 getter 的既有契约。
        let disk = self
            .store
            .all()
            .get(KEY_CONFLICT_DEFAULT_TOP)
            .filter(|value| value.kind == PrefType::STRING)
            .map(|value| decode_conflict_default_top(&value.string))
            .unwrap_or_default();
        if self.conflict_default_top != disk {
            self.conflict_default_top = disk;
        }
    }

    // ===== 启动默认页 / 视图开关 =====

    pub fn get_start_view(&self) -> String {
        self.store.get_string(KEY_START_VIEW, "cards")
    }

    pub fn set_start_view(&mut self, value: &str) {
        assert!(
            value == "full" || value == "cards" || value == "today",
            "invalid start view"
        );
        self.store.put_string(KEY_START_VIEW, value);
        self.emit(KEY_START_VIEW);
    }

    pub fn is_show_view_switcher(&self) -> bool {
        self.store.get_bool(KEY_SHOW_VIEW_SWITCHER, true)
    }

    pub fn set_show_view_switcher(&mut self, v: bool) {
        self.store.put_bool(KEY_SHOW_VIEW_SWITCHER, v);
        self.emit(KEY_SHOW_VIEW_SWITCHER);
    }

    pub fn is_show_date(&self) -> bool {
        self.store.get_bool(KEY_SHOW_DATE, true)
    }

    pub fn set_show_date(&mut self, v: bool) {
        self.store.put_bool(KEY_SHOW_DATE, v);
    }

    // ===== 可见天 (缓存, 写盘排序) =====

    pub fn get_visible_days(&mut self) -> BTreeSet<i32> {
        if let Some(cached) = &self.caches.visible_days {
            return cached.clone();
        }
        let raw = self.store.get_string(KEY_VISIBLE_DAYS, "1,2,3,4,5,6,7");
        let parsed: BTreeSet<i32> = raw
            .split(',')
            .filter_map(|s| s.trim().parse::<i32>().ok())
            .collect();
        self.caches.visible_days = Some(parsed.clone());
        parsed
    }

    pub fn set_visible_days(&mut self, days: &BTreeSet<i32>) {
        self.caches.visible_days = Some(days.clone());
        let text = days
            .iter()
            .map(i32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        self.store.put_string(KEY_VISIBLE_DAYS, &text);
    }

    pub fn is_compact_window_today_first(&self) -> bool {
        self.store.get_bool(KEY_COMPACT_WINDOW_TODAY_FIRST, true)
    }

    pub fn set_compact_window_today_first(&mut self, v: bool) {
        self.store.put_bool(KEY_COMPACT_WINDOW_TODAY_FIRST, v);
    }

    pub fn is_vert_punct_replace(&self) -> bool {
        self.store.get_bool(KEY_VERT_PUNCT_REPLACE, false)
    }

    pub fn set_vert_punct_replace(&mut self, v: bool) {
        self.store.put_bool(KEY_VERT_PUNCT_REPLACE, v);
    }

    pub fn is_widget_colorless(&self) -> bool {
        self.store.get_bool(KEY_WIDGET_COLORLESS, false)
    }

    pub fn set_widget_colorless(&mut self, v: bool) {
        self.store.put_bool(KEY_WIDGET_COLORLESS, v);
    }

    pub fn is_course_colorless(&self) -> bool {
        self.store.get_bool(KEY_COURSE_COLORLESS, false)
    }

    pub fn set_course_colorless(&mut self, v: bool) {
        self.store.put_bool(KEY_COURSE_COLORLESS, v);
    }

    // ===== 课程配色三档 + 种子色 =====

    pub fn get_course_color_mode(&self) -> i32 {
        self.store
            .get_int(KEY_COURSE_COLOR_MODE, COURSE_COLOR_MODE_CLASSIC)
    }

    pub fn set_course_color_mode(&mut self, v: i32) {
        assert!(
            (COURSE_COLOR_MODE_CLASSIC..=COURSE_COLOR_MODE_CUSTOM).contains(&v),
            "invalid course color mode"
        );
        self.store.put_int(KEY_COURSE_COLOR_MODE, v);
        self.emit(KEY_COURSE_COLOR_MODE);
    }

    pub fn get_course_color_seed_hue(&self) -> f32 {
        self.store
            .get_float(KEY_COURSE_COLOR_SEED_HUE, COURSE_COLOR_SEED_UNSET)
    }

    pub fn set_course_color_seed_hue(&mut self, hue: f32) {
        assert!(
            (0.0..=360.0).contains(&hue) || hue == COURSE_COLOR_SEED_UNSET,
            "invalid seed hue"
        );
        self.store.put_float(KEY_COURSE_COLOR_SEED_HUE, hue);
        self.emit(KEY_COURSE_COLOR_SEED_HUE);
    }

    pub fn is_widget_separator(&self) -> bool {
        self.store.get_bool(KEY_WIDGET_SEPARATOR, true)
    }

    pub fn set_widget_separator(&mut self, v: bool) {
        self.store.put_bool(KEY_WIDGET_SEPARATOR, v);
    }

    // ===== 视图缩放 (issue#8) =====

    pub fn get_grid_scale(&self) -> f32 {
        self.store.get_float(KEY_GRID_SCALE, 1.0).clamp(0.7, 1.3)
    }

    pub fn set_grid_scale(&mut self, v: f32) {
        self.store.put_float(KEY_GRID_SCALE, v.clamp(0.7, 1.3));
        self.emit(KEY_GRID_SCALE);
    }

    pub fn is_grid_auto_hide_empty_evening(&self) -> bool {
        self.store.get_bool(KEY_GRID_AUTO_HIDE_EMPTY_EVENING, false)
    }

    pub fn set_grid_auto_hide_empty_evening(&mut self, v: bool) {
        self.store.put_bool(KEY_GRID_AUTO_HIDE_EMPTY_EVENING, v);
        self.emit(KEY_GRID_AUTO_HIDE_EMPTY_EVENING);
    }

    pub fn is_grid_adaptive_height(&self) -> bool {
        self.store.get_bool(KEY_GRID_ADAPTIVE_HEIGHT, false)
    }

    pub fn set_grid_adaptive_height(&mut self, v: bool) {
        self.store.put_bool(KEY_GRID_ADAPTIVE_HEIGHT, v);
        self.emit(KEY_GRID_ADAPTIVE_HEIGHT);
    }

    pub fn is_grid_pinch_zoom(&self) -> bool {
        self.store
            .get_bool(KEY_GRID_PINCH_ZOOM, DEFAULT_GRID_PINCH_ZOOM)
    }

    pub fn set_grid_pinch_zoom(&mut self, v: bool) {
        self.store.put_bool(KEY_GRID_PINCH_ZOOM, v);
        self.emit(KEY_GRID_PINCH_ZOOM);
    }

    pub fn is_grid_show_separators(&self) -> bool {
        self.store
            .get_bool(KEY_GRID_SHOW_SEPARATORS, DEFAULT_GRID_SHOW_SEPARATORS)
    }

    pub fn set_grid_show_separators(&mut self, v: bool) {
        self.store.put_bool(KEY_GRID_SHOW_SEPARATORS, v);
        self.emit(KEY_GRID_SHOW_SEPARATORS);
    }

    pub fn is_grid_long_break_spacing(&self) -> bool {
        self.store
            .get_bool(KEY_GRID_LONG_BREAK_SPACING, DEFAULT_GRID_LONG_BREAK_SPACING)
    }

    pub fn set_grid_long_break_spacing(&mut self, v: bool) {
        self.store.put_bool(KEY_GRID_LONG_BREAK_SPACING, v);
        self.emit(KEY_GRID_LONG_BREAK_SPACING);
    }

    // ===== 最近有课日 (总开关 + 六场景子开关, 子开关双发射) =====

    pub fn is_nearest_busy_day(&self) -> bool {
        self.store
            .get_bool(KEY_NEAREST_BUSY_DAY, DEFAULT_NEAREST_BUSY_DAY)
    }

    pub fn set_nearest_busy_day(&mut self, v: bool) {
        self.store.put_bool(KEY_NEAREST_BUSY_DAY, v);
        self.emit(KEY_NEAREST_BUSY_DAY);
    }

    pub fn get_nearest_busy_day_trigger_raw(&self) -> String {
        self.store.get_string(
            KEY_NEAREST_BUSY_DAY_TRIGGER,
            NEAREST_BUSY_DAY_TRIGGER_AFTER_CLASSES,
        )
    }

    pub fn is_nearest_busy_day_empty_day_trigger(&self) -> bool {
        self.get_nearest_busy_day_trigger_raw() == NEAREST_BUSY_DAY_TRIGGER_EMPTY_DAY
    }

    pub fn set_nearest_busy_day_trigger(&mut self, mode: &str) {
        let normalized = if mode == NEAREST_BUSY_DAY_TRIGGER_EMPTY_DAY {
            NEAREST_BUSY_DAY_TRIGGER_EMPTY_DAY
        } else {
            NEAREST_BUSY_DAY_TRIGGER_AFTER_CLASSES
        };
        self.store
            .put_string(KEY_NEAREST_BUSY_DAY_TRIGGER, normalized);
        self.emit(KEY_NEAREST_BUSY_DAY_TRIGGER);
        self.emit(KEY_NEAREST_BUSY_DAY);
    }

    pub fn is_nearest_busy_day_schedule(&self) -> bool {
        self.store.get_bool(KEY_NEAREST_BUSY_DAY_SCHEDULE, true)
    }

    pub fn set_nearest_busy_day_schedule(&mut self, v: bool) {
        self.store.put_bool(KEY_NEAREST_BUSY_DAY_SCHEDULE, v);
        self.emit(KEY_NEAREST_BUSY_DAY_SCHEDULE);
        self.emit(KEY_NEAREST_BUSY_DAY);
    }

    pub fn is_nearest_busy_day_today(&self) -> bool {
        self.store.get_bool(KEY_NEAREST_BUSY_DAY_TODAY, true)
    }

    pub fn set_nearest_busy_day_today(&mut self, v: bool) {
        self.store.put_bool(KEY_NEAREST_BUSY_DAY_TODAY, v);
        self.emit(KEY_NEAREST_BUSY_DAY_TODAY);
        self.emit(KEY_NEAREST_BUSY_DAY);
    }

    pub fn is_nearest_busy_day_widget_today(&self) -> bool {
        self.store.get_bool(KEY_NEAREST_BUSY_DAY_WIDGET_TODAY, true)
    }

    pub fn set_nearest_busy_day_widget_today(&mut self, v: bool) {
        self.store.put_bool(KEY_NEAREST_BUSY_DAY_WIDGET_TODAY, v);
        self.emit(KEY_NEAREST_BUSY_DAY_WIDGET_TODAY);
        self.emit(KEY_NEAREST_BUSY_DAY);
    }

    pub fn is_nearest_busy_day_widget_two_day(&self) -> bool {
        self.store
            .get_bool(KEY_NEAREST_BUSY_DAY_WIDGET_TWODAY, true)
    }

    pub fn set_nearest_busy_day_widget_two_day(&mut self, v: bool) {
        self.store.put_bool(KEY_NEAREST_BUSY_DAY_WIDGET_TWODAY, v);
        self.emit(KEY_NEAREST_BUSY_DAY_WIDGET_TWODAY);
        self.emit(KEY_NEAREST_BUSY_DAY);
    }

    pub fn is_nearest_busy_day_widget_week_grid(&self) -> bool {
        self.store
            .get_bool(KEY_NEAREST_BUSY_DAY_WIDGET_WEEKGRID, true)
    }

    pub fn set_nearest_busy_day_widget_week_grid(&mut self, v: bool) {
        self.store.put_bool(KEY_NEAREST_BUSY_DAY_WIDGET_WEEKGRID, v);
        self.emit(KEY_NEAREST_BUSY_DAY_WIDGET_WEEKGRID);
        self.emit(KEY_NEAREST_BUSY_DAY);
    }

    pub fn is_nearest_busy_day_widget_week_list(&self) -> bool {
        self.store
            .get_bool(KEY_NEAREST_BUSY_DAY_WIDGET_WEEKLIST, true)
    }

    pub fn set_nearest_busy_day_widget_week_list(&mut self, v: bool) {
        self.store.put_bool(KEY_NEAREST_BUSY_DAY_WIDGET_WEEKLIST, v);
        self.emit(KEY_NEAREST_BUSY_DAY_WIDGET_WEEKLIST);
        self.emit(KEY_NEAREST_BUSY_DAY);
    }

    pub fn is_nearest_busy_day_enabled_for_schedule(&self) -> bool {
        self.is_nearest_busy_day() && self.is_nearest_busy_day_schedule()
    }

    pub fn is_nearest_busy_day_enabled_for_today(&self) -> bool {
        self.is_nearest_busy_day() && self.is_nearest_busy_day_today()
    }

    pub fn is_nearest_busy_day_enabled_for_widget_today(&self) -> bool {
        self.is_nearest_busy_day() && self.is_nearest_busy_day_widget_today()
    }

    pub fn is_nearest_busy_day_enabled_for_widget_two_day(&self) -> bool {
        self.is_nearest_busy_day() && self.is_nearest_busy_day_widget_two_day()
    }

    pub fn is_nearest_busy_day_enabled_for_widget_week_grid(&self) -> bool {
        self.is_nearest_busy_day() && self.is_nearest_busy_day_widget_week_grid()
    }

    pub fn is_nearest_busy_day_enabled_for_widget_week_list(&self) -> bool {
        self.is_nearest_busy_day() && self.is_nearest_busy_day_widget_week_list()
    }

    pub fn get_grid_evening_start(&self) -> String {
        self.store.get_string(KEY_GRID_EVENING_START, "18:00")
    }

    pub fn set_grid_evening_start(&mut self, v: &str) {
        self.store.put_string(KEY_GRID_EVENING_START, v);
        self.emit(KEY_GRID_EVENING_START);
    }

    pub fn get_grid_row_scale(&self) -> f32 {
        self.store.get_float(KEY_GRID_ROW_SCALE, 1.0)
    }

    pub fn set_grid_row_scale(&mut self, v: f32) {
        self.store.put_float(KEY_GRID_ROW_SCALE, v);
        self.emit(KEY_GRID_ROW_SCALE);
    }

    pub fn get_week_scale(&self) -> f32 {
        self.store.get_float(KEY_WEEK_SCALE, 1.0).clamp(0.7, 1.3)
    }

    pub fn set_week_scale(&mut self, v: f32) {
        self.store.put_float(KEY_WEEK_SCALE, v.clamp(0.7, 1.3));
        self.emit(KEY_WEEK_SCALE);
    }

    pub fn get_grid_corner_ratio(&self) -> f32 {
        self.store
            .get_float(KEY_GRID_CORNER_RATIO, 1.0)
            .clamp(0.0, 2.0)
    }

    pub fn set_grid_corner_ratio(&mut self, v: f32) {
        self.store
            .put_float(KEY_GRID_CORNER_RATIO, v.clamp(0.0, 2.0));
        self.emit(KEY_GRID_CORNER_RATIO);
    }

    // ===== 期次表头 (legacy 三线) =====

    /// 老版本存 horizontal/vertical, 读取时映射回两态, 升级不丢选择。
    pub fn get_period_header_layout(&self) -> String {
        match self
            .store
            .get_string(KEY_PERIOD_HEADER_LAYOUT, "legacy")
            .as_str()
        {
            "three_line" | "vertical" => "three_line".to_string(),
            _ => "legacy".to_string(),
        }
    }

    pub fn set_period_header_layout(&mut self, value: &str) {
        assert!(
            value == "legacy" || value == "three_line",
            "invalid header layout"
        );
        self.store.put_string(KEY_PERIOD_HEADER_LAYOUT, value);
        self.emit(KEY_PERIOD_HEADER_LAYOUT);
    }

    pub fn get_period_header_style(&self) -> String {
        self.store.get_string(KEY_PERIOD_HEADER_STYLE, "arabic")
    }

    pub fn set_period_header_style(&mut self, value: &str) {
        assert!(
            ["arabic", "chinese", "financial", "circled", "roman"].contains(&value),
            "invalid header style"
        );
        self.store.put_string(KEY_PERIOD_HEADER_STYLE, value);
        self.emit(KEY_PERIOD_HEADER_STYLE);
    }

    pub fn get_period_header_hanging(&self) -> f32 {
        self.store
            .get_float(KEY_PERIOD_HEADER_HANGING, 0.0)
            .clamp(-1.0, 1.0)
    }

    pub fn set_period_header_hanging(&mut self, value: f32) {
        self.store
            .put_float(KEY_PERIOD_HEADER_HANGING, value.clamp(-1.0, 1.0));
        self.emit(KEY_PERIOD_HEADER_HANGING);
    }

    pub fn get_period_header_font_scale(&self) -> f32 {
        clamp_period_header_scale(self.store.get_float(KEY_PERIOD_HEADER_FONT_SCALE, 1.0))
    }

    pub fn set_period_header_font_scale(&mut self, value: f32) {
        self.store.put_float(
            KEY_PERIOD_HEADER_FONT_SCALE,
            clamp_period_header_scale(value),
        );
        self.emit(KEY_PERIOD_HEADER_FONT_SCALE);
    }

    pub fn get_period_header_width_scale(&self) -> f32 {
        clamp_period_header_scale(self.store.get_float(KEY_PERIOD_HEADER_WIDTH_SCALE, 1.0))
    }

    pub fn set_period_header_width_scale(&mut self, value: f32) {
        self.store.put_float(
            KEY_PERIOD_HEADER_WIDTH_SCALE,
            clamp_period_header_scale(value),
        );
        self.emit(KEY_PERIOD_HEADER_WIDTH_SCALE);
    }

    pub fn get_grid_card_text(&self) -> GridCardTextSpec {
        let d = GridCardTextSpec::default();
        GridCardTextSpec {
            name: GridTextSpec {
                scale: self.store.get_float(KEY_GRID_NAME_TEXT_SCALE, d.name.scale),
                max_lines: self
                    .store
                    .get_int(KEY_GRID_NAME_MAX_LINES, d.name.max_lines),
                x: self.store.get_float(KEY_GRID_NAME_POS_X, d.name.x),
                y: self.store.get_float(KEY_GRID_NAME_POS_Y, d.name.y),
            },
            sub: GridTextSpec {
                scale: self.store.get_float(KEY_GRID_SUB_TEXT_SCALE, d.sub.scale),
                max_lines: self.store.get_int(KEY_GRID_SUB_MAX_LINES, d.sub.max_lines),
                x: self.store.get_float(KEY_GRID_SUB_POS_X, d.sub.x),
                y: self.store.get_float(KEY_GRID_SUB_POS_Y, d.sub.y),
            },
        }
        .clamped()
    }

    pub fn set_grid_card_text(&mut self, value: &GridCardTextSpec) {
        let v = value.clamped();
        self.store.put_float(KEY_GRID_NAME_TEXT_SCALE, v.name.scale);
        self.store
            .put_int(KEY_GRID_NAME_MAX_LINES, v.name.max_lines);
        self.store.put_float(KEY_GRID_NAME_POS_X, v.name.x);
        self.store.put_float(KEY_GRID_NAME_POS_Y, v.name.y);
        self.store.put_float(KEY_GRID_SUB_TEXT_SCALE, v.sub.scale);
        self.store.put_int(KEY_GRID_SUB_MAX_LINES, v.sub.max_lines);
        self.store.put_float(KEY_GRID_SUB_POS_X, v.sub.x);
        self.store.put_float(KEY_GRID_SUB_POS_Y, v.sub.y);
        self.emit(KEY_GRID_NAME_TEXT_SCALE);
    }

    pub fn is_period_header_show_x(&self) -> bool {
        self.store.get_bool(KEY_PERIOD_HEADER_SHOW_X, false)
    }

    pub fn set_period_header_show_x(&mut self, value: bool) {
        self.store.put_bool(KEY_PERIOD_HEADER_SHOW_X, value);
        self.emit(KEY_PERIOD_HEADER_SHOW_X);
    }

    pub fn is_period_header_hide_time(&self) -> bool {
        self.store.get_bool(KEY_PERIOD_HEADER_HIDE_TIME, false)
    }

    pub fn set_period_header_hide_time(&mut self, value: bool) {
        self.store.put_bool(KEY_PERIOD_HEADER_HIDE_TIME, value);
        self.emit(KEY_PERIOD_HEADER_HIDE_TIME);
    }

    pub fn get_period_header_time_alignment(&self) -> String {
        match self
            .store
            .get_string(KEY_PERIOD_HEADER_TIME_ALIGNMENT, "dash")
            .as_str()
        {
            "center" => "center".to_string(),
            _ => "dash".to_string(),
        }
    }

    pub fn set_period_header_time_alignment(&mut self, value: &str) {
        assert!(
            value == "dash" || value == "center",
            "invalid time alignment"
        );
        self.store
            .put_string(KEY_PERIOD_HEADER_TIME_ALIGNMENT, value);
        self.emit(KEY_PERIOD_HEADER_TIME_ALIGNMENT);
    }

    // ===== 周视图两栏 / 别名 (issue#8 / issue#26) =====

    pub fn is_week_two_column(&self) -> bool {
        self.store.get_bool(KEY_WEEK_TWO_COLUMN, false)
    }

    pub fn set_week_two_column(&mut self, v: bool) {
        self.store.put_bool(KEY_WEEK_TWO_COLUMN, v);
        self.emit(KEY_WEEK_TWO_COLUMN);
    }

    pub fn get_week_two_column_mode(&self) -> String {
        self.store.get_string(KEY_WEEK_TWO_COLUMN_MODE, "days")
    }

    pub fn set_week_two_column_mode(&mut self, v: &str) {
        let normalized = if v == "balance" { "balance" } else { "days" };
        self.store.put_string(KEY_WEEK_TWO_COLUMN_MODE, normalized);
        self.emit(KEY_WEEK_TWO_COLUMN_MODE);
    }

    pub fn is_week_hide_empty_days(&self) -> bool {
        self.store.get_bool(KEY_WEEK_HIDE_EMPTY_DAYS, false)
    }

    pub fn set_week_hide_empty_days(&mut self, v: bool) {
        self.store.put_bool(KEY_WEEK_HIDE_EMPTY_DAYS, v);
        self.emit(KEY_WEEK_HIDE_EMPTY_DAYS);
    }

    pub fn is_week_use_alias(&self) -> bool {
        self.store.get_bool(KEY_WEEK_USE_ALIAS, false)
    }

    pub fn set_week_use_alias(&mut self, v: bool) {
        self.store.put_bool(KEY_WEEK_USE_ALIAS, v);
        self.emit(KEY_WEEK_USE_ALIAS);
    }

    pub fn is_grid_use_alias(&self) -> bool {
        self.store.get_bool(KEY_GRID_USE_ALIAS, false)
    }

    pub fn set_grid_use_alias(&mut self, v: bool) {
        self.store.put_bool(KEY_GRID_USE_ALIAS, v);
        self.emit(KEY_GRID_USE_ALIAS);
    }

    pub fn is_widget_use_alias(&self) -> bool {
        self.store.get_bool(KEY_WIDGET_USE_ALIAS, false)
    }

    pub fn set_widget_use_alias(&mut self, v: bool) {
        self.store.put_bool(KEY_WIDGET_USE_ALIAS, v);
        self.emit(KEY_WIDGET_USE_ALIAS);
    }

    /// 强制滚动只作「从未显式设置过的实例」的迁移默认, 不再写入。
    pub fn is_widget_scroll_enabled(&self) -> bool {
        self.store.get_bool(KEY_WIDGET_SCROLL_ENABLED, false)
    }

    pub fn is_update_check_enabled(&self) -> bool {
        self.store.get_bool(KEY_UPDATE_CHECK_ENABLED, true)
    }

    pub fn set_update_check_enabled(&mut self, v: bool) {
        self.store.put_bool(KEY_UPDATE_CHECK_ENABLED, v);
    }

    // ===== 节假日灰显 / 提醒规则 =====

    pub fn is_holiday_grey_holiday(&self) -> bool {
        self.store.get_bool(KEY_HOLIDAY_GREY_HOLIDAY, true)
    }

    pub fn set_holiday_grey_holiday(&mut self, v: bool) {
        self.store.put_bool(KEY_HOLIDAY_GREY_HOLIDAY, v);
    }

    pub fn is_holiday_grey_weekend(&self) -> bool {
        self.store.get_bool(KEY_HOLIDAY_GREY_WEEKEND, true)
    }

    pub fn set_holiday_grey_weekend(&mut self, v: bool) {
        self.store.put_bool(KEY_HOLIDAY_GREY_WEEKEND, v);
    }

    pub fn get_holiday_style(&mut self) -> String {
        if let Some(cached) = &self.caches.holiday_style {
            return cached.clone();
        }
        let style = self.store.get_string(KEY_HOLIDAY_STYLE, "grey");
        self.caches.holiday_style = Some(style.clone());
        style
    }

    pub fn set_holiday_style(&mut self, style: &str) {
        assert!(
            style == "grey" || style == "strikethrough",
            "invalid holiday style"
        );
        self.caches.holiday_style = Some(style.to_string());
        self.store.put_string(KEY_HOLIDAY_STYLE, style);
    }

    pub fn is_holiday_ignore_workday(&self) -> bool {
        self.store.get_bool(KEY_HOLIDAY_IGNORE_WORKDAY, true)
    }

    pub fn set_holiday_ignore_workday(&mut self, v: bool) {
        self.store.put_bool(KEY_HOLIDAY_IGNORE_WORKDAY, v);
    }

    pub fn is_holiday_reminder_rules_enabled(&self) -> bool {
        self.store
            .get_bool(KEY_HOLIDAY_REMINDER_RULES_ENABLED, false)
    }

    pub fn set_holiday_reminder_rules_enabled(&mut self, v: bool) {
        self.store.put_bool(KEY_HOLIDAY_REMINDER_RULES_ENABLED, v);
    }

    pub fn is_holiday_reminder_public_holiday_enabled(&self) -> bool {
        self.store
            .get_bool(KEY_HOLIDAY_REMINDER_PUBLIC_HOLIDAY, true)
    }

    pub fn set_holiday_reminder_public_holiday_enabled(&mut self, v: bool) {
        self.store.put_bool(KEY_HOLIDAY_REMINDER_PUBLIC_HOLIDAY, v);
    }

    pub fn is_holiday_reminder_transfer_holiday_enabled(&self) -> bool {
        self.store
            .get_bool(KEY_HOLIDAY_REMINDER_TRANSFER_HOLIDAY, true)
    }

    pub fn set_holiday_reminder_transfer_holiday_enabled(&mut self, v: bool) {
        self.store
            .put_bool(KEY_HOLIDAY_REMINDER_TRANSFER_HOLIDAY, v);
    }

    pub fn is_holiday_reminder_makeup_workday_enabled(&self) -> bool {
        self.store
            .get_bool(KEY_HOLIDAY_REMINDER_MAKEUP_WORKDAY, true)
    }

    pub fn set_holiday_reminder_makeup_workday_enabled(&mut self, v: bool) {
        self.store.put_bool(KEY_HOLIDAY_REMINDER_MAKEUP_WORKDAY, v);
    }

    pub fn is_holiday_reminder_ordinary_weekend_enabled(&self) -> bool {
        self.store
            .get_bool(KEY_HOLIDAY_REMINDER_ORDINARY_WEEKEND, true)
    }

    pub fn set_holiday_reminder_ordinary_weekend_enabled(&mut self, v: bool) {
        self.store
            .put_bool(KEY_HOLIDAY_REMINDER_ORDINARY_WEEKEND, v);
    }

    // ===== 节假日用户覆盖段 (缓存) =====

    pub fn get_holiday_ranges(&mut self) -> Vec<HolidayRange> {
        if let Some(cached) = &self.caches.holiday_ranges {
            return cached.clone();
        }
        let raw = self.store.get_string(KEY_HOLIDAY_OVERRIDES, "[]");
        let parsed = decode_overrides(&raw);
        self.caches.holiday_ranges = Some(parsed.clone());
        parsed
    }

    pub fn set_holiday_ranges(&mut self, ranges: Vec<HolidayRange>) {
        self.caches.holiday_ranges = Some(ranges.clone());
        let text = encode_overrides(&ranges);
        self.store.put_string(KEY_HOLIDAY_OVERRIDES, &text);
    }

    // ===== issue#44 调休映射 (按课表隔离的动态键 holiday_transfer_<tableId>, 缓存) =====

    fn transfer_key(table_id: i64) -> String {
        format!("holiday_transfer_{table_id}")
    }

    pub fn get_holiday_transfers(&mut self, table_id: i64) -> Vec<HolidayTransferEntry> {
        if let Some(cached) = self.caches.holiday_transfers.get(&table_id) {
            return cached.clone();
        }
        let raw = self.store.get_string(&Self::transfer_key(table_id), "[]");
        let parsed = decode_transfers(&raw);
        self.caches
            .holiday_transfers
            .insert(table_id, parsed.clone());
        parsed
    }

    pub fn set_holiday_transfers(&mut self, table_id: i64, transfers: Vec<HolidayTransferEntry>) {
        self.caches
            .holiday_transfers
            .insert(table_id, transfers.clone());
        let text = encode_transfers(&transfers);
        self.store.put_string(&Self::transfer_key(table_id), &text);
    }

    /// 设/改某放假日的映射; target_date=None → 清除该放假日 (回到自然星期)。
    /// 互斥 (后选覆盖前选): 写入前移除同 targetDate 或同 sourceDate 的既有条目。
    pub fn update_holiday_transfer(
        &mut self,
        table_id: i64,
        source_date: NaiveDate,
        target_date: Option<NaiveDate>,
        segment_id: &str,
    ) {
        let existing = self.get_holiday_transfers(table_id);
        let next = match target_date {
            None => existing
                .into_iter()
                .filter(|e| e.source_date != source_date)
                .collect(),
            Some(target) => with_target_exclusivity(
                &existing,
                HolidayTransferEntry {
                    source_date,
                    target_date: target,
                    segment_id: segment_id.to_string(),
                },
            ),
        };
        self.set_holiday_transfers(table_id, next);
    }

    /// 删表时清掉该表映射 (键 + 缓存)。
    pub fn clear_holiday_transfers(&mut self, table_id: i64) {
        self.caches.holiday_transfers.remove(&table_id);
        self.store.remove(&Self::transfer_key(table_id));
    }

    // ===== 当前选中课表 =====

    /// 盘上默认 -1; 只有正 ID 视为已选中。
    pub fn get_current_table_id(&self) -> Option<i64> {
        let id = self.store.get_long(KEY_CURRENT_TABLE_ID, -1);
        if id > 0 {
            Some(id)
        } else {
            None
        }
    }

    pub fn set_current_table_id(&mut self, table_id: i64) {
        self.store.put_long(KEY_CURRENT_TABLE_ID, table_id);
    }

    pub fn clear_current_table_id(&mut self) {
        self.store.remove(KEY_CURRENT_TABLE_ID);
    }

    // ===== 教务直连最近导入学校 (缓存 + JSON 数组, 最多 3 个) =====

    pub fn get_recent_jw_school_keys(&mut self) -> Vec<String> {
        if let Some(cached) = &self.caches.recent_jw_school_keys {
            return cached.clone();
        }
        let raw = self.store.get_string(KEY_RECENT_JW_SCHOOLS, "[]");
        let decoded = decode_recent_jw_school_keys(&raw);
        let parsed = recent_jw_sanitize(&decoded, RECENT_JW_MAX_ENTRIES);
        self.caches.recent_jw_school_keys = Some(parsed.clone());
        parsed
    }

    /// 仅在一次教务直连导入真正成功后调用; 空 key 不写盘不打乱既有顺序。
    pub fn record_recent_jw_school(&mut self, stable_key: &str) {
        if stable_key.trim().is_empty() {
            return;
        }
        let current = self.get_recent_jw_school_keys();
        let next = recent_jw_merge(&current, stable_key, RECENT_JW_MAX_ENTRIES);
        self.caches.recent_jw_school_keys = Some(next.clone());
        let text = serde_json::to_string(&next).expect("string list is serializable");
        self.store.put_string(KEY_RECENT_JW_SCHOOLS, &text);
    }
}

/// RecentJwSchools.MAX_ENTRIES
pub const RECENT_JW_MAX_ENTRIES: usize = 3;

/// RecentJwSchools.merge 直译: 新 key 提最前, 去重截断; 空 key 只 sanitize 既有。
fn recent_jw_merge(existing: &[String], imported_key: &str, limit: usize) -> Vec<String> {
    assert!(limit > 0, "recent school limit must be positive");
    if imported_key.trim().is_empty() {
        return recent_jw_sanitize(existing, limit);
    }
    let mut next = vec![imported_key.to_string()];
    for key in existing {
        if key.trim().is_empty() || key == imported_key || next.contains(key) {
            continue;
        }
        next.push(key.clone());
        if next.len() == limit {
            break;
        }
    }
    next.truncate(limit);
    next
}

/// RecentJwSchools.sanitize 直译: 坏数据/重复项/超长列表收敛。
fn recent_jw_sanitize(keys: &[String], limit: usize) -> Vec<String> {
    assert!(limit > 0, "recent school limit must be positive");
    let mut out: Vec<String> = Vec::new();
    for key in keys {
        if key.trim().is_empty() || out.contains(key) {
            continue;
        }
        out.push(key.clone());
        if out.len() == limit {
            break;
        }
    }
    out
}

/// AppPrefs.decodeRecentJwSchoolKeys 直译:
/// 坏 JSON → 空; 每项走 `JSONArray.optString(i, "")` — 非字符串项按
/// `JSON.toString` 强转 (数字 `1` → `"1"`, 布尔 → `"true"`, JSON null →
/// `"null"`, 容器 → 紧凑 JSON 文本), 空串项跳过。
fn decode_recent_jw_school_keys(text: &str) -> Vec<String> {
    // new JSONArray(text): org.json 宽容词法 (单引号/尾逗号/裸值), 词法异常 → 空。
    match crate::wakeup::compat::orgjson::android_array_construct(text) {
        Some((items, _)) => items
            .iter()
            .map(crate::wakeup::compat::orgjson::value_to_string)
            .filter(|s| !s.trim().is_empty())
            .collect(),
        None => Vec::new(),
    }
}

/// 安卓 `decodeDefaultTopMap` 直译 (`AppPrefs.kt:587-600`):
/// 空串/空白 → 空; `new JSONObject(text)` 词法异常 → 空 (逐字对位 catch 分支);
/// 否则逐键 `optLong(k, Long.MIN_VALUE)`, 落 `Long.MIN_VALUE` 的项视为无效跳过,
/// 其余保留插入序。数字按 Number.longValue (Double 向零截断/NaN→0/越界饱和),
/// 数值字符串按 `(long) Double.parseDouble` 强转, Bool/Null/容器走默认 → 跳过。
fn decode_conflict_default_top(text: &str) -> IndexMap<String, i64> {
    if text.trim().is_empty() {
        return IndexMap::new();
    }
    let Some((map, order)) = crate::wakeup::compat::orgjson::android_object_construct(text) else {
        return IndexMap::new();
    };
    // 按 sidecar 记录的插入序遍历 (与 org.json 首插序一致); 空表时 entries 亦为空。
    let mut out: IndexMap<String, i64> = IndexMap::new();
    for (k, _) in order.object_entries() {
        let n = crate::wakeup::compat::orgjson::opt_long(&map, k, i64::MIN);
        if n == i64::MIN {
            continue;
        }
        out.insert(k.clone(), n);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reload_from_disk_refreshes_cached_values_and_conflict_default_top_without_notifications() {
        let path = std::env::temp_dir().join(format!(
            "sleepy-app-prefs-reload-{}.json",
            uuid::Uuid::new_v4()
        ));
        let mut store = JsonFilePrefs::open(&path).unwrap();
        store.put_string(KEY_VISIBLE_DAYS, "1,2");
        store.put_string(KEY_CONFLICT_DEFAULT_TOP, r#"{"1:1:1":11}"#);
        store.persist().unwrap();
        let mut prefs = AppPrefs::new(store);
        assert_eq!(prefs.get_visible_days(), BTreeSet::from([1, 2]));
        assert_eq!(prefs.get_conflict_default_top().get("1:1:1"), Some(&11));
        let changes = prefs.subscribe_changes();

        let mut external = JsonFilePrefs::open(&path).unwrap();
        external.put_string(KEY_VISIBLE_DAYS, "3,5");
        external.put_string(KEY_CONFLICT_DEFAULT_TOP, r#"{"1:1:1":22}"#);
        external.persist().unwrap();
        assert_eq!(prefs.get_visible_days(), BTreeSet::from([1, 2]));
        assert_eq!(prefs.get_conflict_default_top().get("1:1:1"), Some(&11));

        prefs.reload_from_disk().unwrap();
        assert_eq!(prefs.get_visible_days(), BTreeSet::from([3, 5]));
        assert_eq!(prefs.get_conflict_default_top().get("1:1:1"), Some(&22));
        assert_eq!(changes.try_recv(), Err(mpsc::TryRecvError::Empty));
        std::fs::remove_file(path).unwrap();
    }
}
