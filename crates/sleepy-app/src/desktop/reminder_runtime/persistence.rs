//! 已排闹钟账本落盘 (plan_REMINDER_RUNTIME.md 批次 7, 第 271 行起)。
//! 对位安卓出处: `AndroidBeforeClassEnv.loadArmedCodes`/`saveArmedCodes` 底层的
//! SharedPreferences 文件 `sleepy_alarm_ledger`、键 `before_class_armed_codes`
//! (widget/notification/CourseNotificationScheduler.kt:501-509, 基线
//! b356e2349f2faa35fb760a9d76a66e573ba207dc)。
//!
//! 哪些状态要存 (任务点名"先写清楚哪些状态要存, 再实现"):
//! - 只存 `BeforeClassEnv::load_armed_codes`/`save_armed_codes` 这一份课前闹钟
//!   requestCode 集合, 与安卓逐字同构, 不额外发明"已发送记录"/"下次触发 epoch"
//!   等状态。理由: `resync_before_class`/`collect_table_slots`
//!   (desktop/reminder.rs:321-328, 对位 CourseNotificationScheduler.kt:325
//!   `if (epoch <= nowEpoch) return@forEach // 已过触发点(或恰好到点, 由当日接收器
//!   兜底)`) 本身已经把"重同步时发现已经过去的课前槽位"直接丢弃、不补发——这正是
//!   安卓对课前精确闹钟过期触发的处理方式 (丢弃不补发; `setExactAndAllowWhileIdle`
//!   那种"设备醒来后补一条"的语义只用于每日/明日摘要与 00:05 重同步闹钟自身,
//!   不适用于课前精确闹钟的窗口收集, 已在 scheduler_loop.rs 批次 6 文档记录)。
//!   本文件不重新发明第二套"是否已发送"的账本去做同一件事, 否则会出现两条判定
//!   路径互相打架的风险, 也会比安卓多做。
//! - 桌面与安卓的差别 (任务点名第 2 项): 安卓的 `PendingIntent`/`AlarmManager`
//!   由操作系统进程外保管, 应用进程被杀后已排的闹钟仍然存在 (只有设备重启才会
//!   清空, 届时 `BootReceiver` 重新调一次 `scheduleAll`); 桌面 `PollingAlarmPort`
//!   (scheduler_loop.rs) 把"下一次触发 epoch + extras"整个放进程内存, 进程一退出
//!   就彻底没有了——这等价于安卓"设备被重启"那一种情况, 不是"进程被杀"那一种。
//!   所以桌面每次启动都必须等价于安卓 `BootReceiver` 冷启动那条路径: 无条件先跑
//!   一次 `resync_before_class` 全窗口重同步 (scheduler_loop.rs 懒初始化首次 tick
//!   已经这么做, 批次 6 文档已记录), 由 `collect_table_slots` 的
//!   `epoch <= now_epoch` 判断自然决定"今天还没到点的课前提醒重新排上
//!   (epoch > now_epoch, 收进 desired)"与"已经过去的不补发 (epoch <= now_epoch,
//!   跳过, 对位"错过的按安卓处理"要求)"。本文件的落盘账本不参与这个判定, 只负责
//!   让 `resync_before_class` 开头读到的 `previous` 在进程重启后仍然是重启前
//!   最后一次落盘的值, 这样"课表/设置没变但课程已经不在未来窗口内"的旧 code 在
//!   重启后第一次 resync 时仍然会被正确 `cancel` 一次 (对位安卓同一行为; 桌面
//!   `PollingAlarmPort.cancel` 对一个内存里本来就不存在的 code 是空操作, 不
//!   cancel 也不会错, 但保持与安卓同构、不矮化落盘内容)。
//! - 跨天后旧记录清理: `resync_before_class` 每次都用 `desired_codes` (本次窗口
//!   内真正收集到的 code) 整体覆盖落盘 (:282 `env.save_armed_codes(ledger.clone())`
//!   对位 :281 `env.saveArmedCodes(desired.keys.toSet())`), 不是把新 code 并入旧
//!   集合——跨天后不再出现在未来 7 天窗口内的旧 code 自然在下一次 resync 时被
//!   整体替换掉, 不需要本文件单独写一套"按日期过期清理"的逻辑, 否则就是比安卓
//!   多做一层安卓没有的自主清理决策。
//!
//! 落盘格式: 独立 JSON 文件 (不是 `AppPrefs`/`sleepy_prefs.json` 里的一个键; 与
//! 安卓同一决策, 注释见 CourseNotificationScheduler.kt:501-502 "闹钟是本机状态,
//! 不能跟 sleepy_prefs.xml 一起被云备份/换机迁移带走"), 位置沿用仓库既有
//! `platform::data_dir::DataPaths` 数据根目录 (`DataPaths::alarm_ledger()`, 与
//! `sleepy_prefs.json`/`sleepy_webdav.json` 同级)。键名 [`KEY_ARMED`] 直接取安卓
//! 常量字面值, 只是信封换成 JSON 文档 (对位 `JsonFilePrefs` 的落盘风格, 不是
//! SharedPreferences XML)。写入用"临时文件 + 同目录原子改名" (`std::fs::rename`
//! 同文件系统内是原子操作), 不会出现"写到一半进程被杀, 文件只剩半截"的损坏窗口;
//! 读取时文件缺失、内容不是合法 JSON、或字段形状不对, 一律按空集处理、不
//! panic、不向上抛错 (对齐 `JsonFilePrefs::open` 同一容错哲学, 也对位安卓
//! `SharedPreferences` 对单个文件损坏的处理同样是重置为空, 不会让应用崩启动)。

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

/// 安卓 `LEDGER_FILE` 字面值 (:501-502); 桌面文件名见
/// [`crate::desktop::platform::data_dir::ALARM_LEDGER_FILE`], 此处不重复定义
/// 常量、避免两处字面值分叉, 直接引用。
pub use crate::desktop::platform::data_dir::ALARM_LEDGER_FILE as LEDGER_FILE;
/// 安卓 `KEY_ARMED` 字面值 (:509)。
pub const KEY_ARMED: &str = "before_class_armed_codes";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct LedgerDoc {
    #[serde(default, rename = "before_class_armed_codes")]
    before_class_armed_codes: Vec<i32>,
}

/// 已排闹钟账本的一个落盘文件实例; 路径由调用方注入 (生产取
/// `DataPaths::alarm_ledger()`, 取不到数据根目录时降级 [`Self::in_memory`],
/// 与库/主偏好/WebDAV 三个落盘文档同一降级策略, 测试同样可以直接取临时路径)。
/// 纯内存降级 (`path` 为空) 时仍然保留一份进程内 `memory` 副本做真正的同实例
/// 读写回环——这不是半吊子落盘, 只是同一个 `FileArmedCodesLedger` 实例自己的
/// 一次 `save` 之后紧跟的 `load` 必须读到刚存的值 (对位安卓
/// `SharedPreferences.edit().apply()` 的内存先行可见语义, `apply()` 异步落盘前
/// 立刻可从同一个 `SharedPreferences` 对象读回), 只是跨进程/跨实例不保留
/// (等价于没有取得数据根目录时"这次启动的状态不落盘, 退出后就没了"的既有
/// 降级哲学, 与库/主偏好/WebDAV 三个文档同一个决策)。
#[derive(Debug, Clone)]
pub struct FileArmedCodesLedger {
    path: Option<PathBuf>,
    memory: Arc<Mutex<BTreeSet<i32>>>,
}

impl FileArmedCodesLedger {
    /// 落到真实文件路径。
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self {
            path: Some(path.into()),
            memory: Arc::new(Mutex::new(BTreeSet::new())),
        }
    }

    /// 纯内存 (未取得数据根目录时的降级路径); 同实例内 `save`/`load` 仍然
    /// 真实回环 (见本结构体文档), 跨实例/跨进程不保留。
    pub fn in_memory() -> Self {
        Self {
            path: None,
            memory: Arc::new(Mutex::new(BTreeSet::new())),
        }
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// 有真实路径: 文件缺失/损坏/形状不对都回空集, 不 panic、不向上抛错 (见
    /// 本文件头落盘格式一节)。纯内存实例: 回同实例上一次 `save` 的值 (首次
    /// 为空集)。
    pub fn load(&self) -> BTreeSet<i32> {
        let Some(path) = &self.path else {
            return self
                .memory
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
        };
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(_) => return BTreeSet::new(),
        };
        serde_json::from_str::<LedgerDoc>(&text)
            .map(|doc| doc.before_class_armed_codes.into_iter().collect())
            .unwrap_or_default()
    }

    /// 临时文件 + 同目录原子改名落盘; 纯内存实例只写回本实例的 `memory`
    /// (不触碰文件系统)。调用方
    /// (`ProductionBeforeClassEnv::save_armed_codes`) 按 `BeforeClassEnv` trait
    /// 不允许失败的签名, 吞掉真实 IO 错误 (权限等) 而不是让业务线程 panic, 与
    /// 安卓 `SharedPreferences.edit().apply()` 异步落盘失败不影响调用方这一点
    /// 同构 (`apply()` 本身不把错误报给调用方)。
    pub fn save(&self, codes: &BTreeSet<i32>) -> io::Result<()> {
        let Some(path) = &self.path else {
            *self.memory.lock().unwrap_or_else(|p| p.into_inner()) = codes.clone();
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let doc = LedgerDoc {
            before_class_armed_codes: codes.iter().copied().collect(),
        };
        let text = serde_json::to_string(&doc).map_err(io::Error::other)?;
        let tmp_path = tmp_sibling(path);
        let result =
            std::fs::write(&tmp_path, text).and_then(|()| std::fs::rename(&tmp_path, path));
        if result.is_err() {
            // 失败时不留半截临时文件 (写入失败本身通常不会创建文件, 但改名失败时
            // 临时文件已写出, 清掉避免数据目录里堆积垃圾; 清理本身失败忽略,
            // 不掩盖原始错误)。
            let _ = std::fs::remove_file(&tmp_path);
        }
        result
    }
}

/// 同目录临时文件名: 原文件名加进程 id + 单调计数后缀, 避免同进程内并发写互相
/// 覆盖、也避免两个独立运行时实例模拟重启的单测在同一目录里互相踩到。
fn tmp_sibling(path: &Path) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| LEDGER_FILE.to_string());
    path.with_file_name(format!("{file_name}.tmp-{}-{seq}", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tempdir() -> PathBuf {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let seq = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let base = std::env::temp_dir().join(format!(
            "sleepy-alarm-ledger-test-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            seq
        ));
        // Windows 系统时钟粒度约 100ns, 同进程并行测试可能撞名; create_dir
        // (非 create_dir_all) 撞名时直接报错, 而不是悄悄共用已存在的目录。
        std::fs::create_dir(&base).unwrap();
        base
    }

    #[test]
    fn missing_file_loads_empty() {
        let dir = tempdir();
        let ledger = FileArmedCodesLedger::at(dir.join(LEDGER_FILE));
        assert!(ledger.load().is_empty());
    }

    #[test]
    fn round_trips_through_real_file() {
        let dir = tempdir();
        let ledger = FileArmedCodesLedger::at(dir.join(LEDGER_FILE));
        let codes: BTreeSet<i32> = [100_007_001, 100_007_002].into_iter().collect();
        ledger.save(&codes).unwrap();
        assert_eq!(ledger.load(), codes);

        // 幂等覆盖, 不是并集 (对位安卓 saveArmedCodes 整集合替换语义)。
        let smaller: BTreeSet<i32> = [100_007_002].into_iter().collect();
        ledger.save(&smaller).unwrap();
        assert_eq!(ledger.load(), smaller);
    }

    #[test]
    fn corrupt_file_loads_empty_not_panicking() {
        let dir = tempdir();
        let path = dir.join(LEDGER_FILE);
        std::fs::write(&path, b"{ not json").unwrap();
        let ledger = FileArmedCodesLedger::at(path);
        assert!(ledger.load().is_empty());
    }

    #[test]
    fn wrong_shape_json_loads_empty_not_panicking() {
        let dir = tempdir();
        let path = dir.join(LEDGER_FILE);
        std::fs::write(&path, b"[1,2,3]").unwrap();
        let ledger = FileArmedCodesLedger::at(path);
        assert!(ledger.load().is_empty());
    }

    #[test]
    fn in_memory_instance_round_trips_within_itself_but_not_across_new_instances() {
        let ledger = FileArmedCodesLedger::in_memory();
        assert!(ledger.load().is_empty());
        ledger.save(&[1].into_iter().collect()).unwrap();
        assert_eq!(
            ledger.load(),
            [1].into_iter().collect(),
            "同一个纯内存实例内, save 之后紧跟的 load 必须读到刚存的值"
        );

        // 新建的另一个纯内存实例 (对位真正的「重启」) 不共享状态, 从空集开始。
        let fresh = FileArmedCodesLedger::in_memory();
        assert!(fresh.load().is_empty());
    }

    #[test]
    fn save_leaves_no_stray_tmp_file_behind() {
        let dir = tempdir();
        let path = dir.join(LEDGER_FILE);
        let ledger = FileArmedCodesLedger::at(path.clone());
        ledger.save(&[1].into_iter().collect()).unwrap();
        let siblings: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name())
            .collect();
        assert_eq!(siblings, vec![path.file_name().unwrap().to_owned()]);
    }
}
