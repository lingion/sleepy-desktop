//! `BeforeClassEnv` 生产实现 (对位 `AndroidBeforeClassEnv`,
//! widget/notification/CourseNotificationScheduler.kt:495-514, 基线
//! b356e2349)。
//!
//! Android 该类把开关/分钟数转发到 `AppPrefs.isBeforeClassEnabled`/
//! `getBeforeClassMinutes` (随 `sleepy_prefs.xml` 一起持久化、可被云备份/
//! 换机迁移带走), 但已排闹钟代号账本 (`loadArmedCodes`/`saveArmedCodes`)
//! 故意存进另一个独立文件 `sleepy_alarm_ledger` (:501-502 注释明文: "闹钟是
//! 本机状态, 不能跟 sleepy_prefs.xml 一起被云备份/换机迁移带走")。
//!
//! 桌面落地 (计划批次 3 起草 + 批次 7 补齐持久化):
//! `is_before_class_enabled`/`before_class_minutes` 直接转发现有、已持久化的
//! [`AppPrefs`]。账本两方法本批起改为真正落盘 ([`persistence::FileArmedCodesLedger`],
//! 批次 7, plan_REMINDER_RUNTIME.md 第 271 行起), 落到与 `sleepy_prefs.json` 并列、
//! 独立的 `sleepy_alarm_ledger.json` (与 Android 同一决策: 闹钟是本机状态, 不随
//! 备份/换机带走; 见 `persistence.rs` 文件头"存什么/不存什么"与"桌面与安卓的
//! 差别"两节的完整推导, 本文件不重复)。取不到数据根目录时 (未注入路径/测试)
//! 降级为纯内存 ([`persistence::FileArmedCodesLedger::in_memory`]), 与库/主偏好/
//! WebDAV 三个落盘文档同一降级策略, 不崩启动。

use std::collections::BTreeSet;

use sleepy_core::prefs::store::{AppPrefs, PrefsStore};

use crate::desktop::reminder::BeforeClassEnv;
use crate::desktop::reminder_runtime::persistence::FileArmedCodesLedger;

/// 生产 `BeforeClassEnv`: 开关/分钟数读现有、已持久化的 [`AppPrefs`];
/// 已排闹钟代号账本落盘到独立文件 (见模块文档)。
pub struct ProductionBeforeClassEnv<S: PrefsStore> {
    prefs: AppPrefs<S>,
    ledger: FileArmedCodesLedger,
}

impl<S: PrefsStore> ProductionBeforeClassEnv<S> {
    /// 从既有 [`AppPrefs`] 构造, 账本落到数据根目录下的 `sleepy_alarm_ledger.json`
    /// (生产入口见 [`Self::with_ledger_path`]/[`Self::in_memory_ledger`])。本构造
    /// 保留给已有调用方/测试, 账本按纯内存降级, 等价于旧行为 (对位进程刚启动、
    /// 尚未排过任何闹钟的状态, 与 Android 账本文件首次读取为空集同语义); 生产
    /// 启动路径 (批次 8 接线) 应改用 [`Self::with_ledger_path`] 注入真实数据根目录
    /// 路径, 取得跨进程重启保留账本的能力。
    pub fn new(prefs: AppPrefs<S>) -> Self {
        Self {
            prefs,
            ledger: FileArmedCodesLedger::in_memory(),
        }
    }

    /// 账本落到真实文件路径 (生产入口, 批次 8 接线用
    /// `DataPaths::alarm_ledger()`)。
    pub fn with_ledger_path(
        prefs: AppPrefs<S>,
        ledger_path: impl Into<std::path::PathBuf>,
    ) -> Self {
        Self {
            prefs,
            ledger: FileArmedCodesLedger::at(ledger_path),
        }
    }

    /// 只读取回内部 [`AppPrefs`], 供调用方 (批次 8) 同时读取其余设置字段
    /// (例如 `is_class_dnd_enabled`), 不必重复持有第二份 prefs 实例。
    pub fn prefs(&self) -> &AppPrefs<S> {
        &self.prefs
    }

    /// 可变借用内部 [`AppPrefs`], 供调用方在同一帧写入其它设置字段。
    pub fn prefs_mut(&mut self) -> &mut AppPrefs<S> {
        &mut self.prefs
    }
}

impl<S: PrefsStore> BeforeClassEnv for ProductionBeforeClassEnv<S> {
    fn is_before_class_enabled(&self) -> bool {
        self.prefs.is_before_class_enabled()
    }

    fn before_class_minutes(&self) -> i32 {
        self.prefs.get_before_class_minutes()
    }

    fn load_armed_codes(&self) -> BTreeSet<i32> {
        self.ledger.load()
    }

    fn save_armed_codes(&mut self, codes: BTreeSet<i32>) {
        // `BeforeClassEnv::save_armed_codes` 签名不允许失败 (对位安卓
        // `SharedPreferences.edit().apply()` 同样不把落盘错误报给调用方);
        // 真实 IO 错误 (权限等) 吞掉不 panic, 下次 `load_armed_codes` 会拿到
        // 上一次成功落盘的值 (或文件仍不存在时的空集), `resync_before_class`
        // 本身幂等, 不会因为单次落盘失败而让后续行为出错, 只是少一次
        // "记住这一轮账本"的机会。
        let _ = self.ledger.save(&codes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sleepy_core::prefs::store::JsonFilePrefs;
    use std::path::PathBuf;

    fn env() -> ProductionBeforeClassEnv<JsonFilePrefs> {
        ProductionBeforeClassEnv::new(AppPrefs::new(JsonFilePrefs::in_memory()))
    }

    fn tempdir() -> PathBuf {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let seq = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let base = std::env::temp_dir().join(format!(
            "sleepy-alarm-port-test-{}-{}-{}",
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
    fn forwards_enabled_flag_and_minutes_from_app_prefs() {
        let mut e = env();
        assert!(!e.is_before_class_enabled());
        assert_eq!(e.before_class_minutes(), 10);

        e.prefs_mut().set_before_class_enabled(true);
        e.prefs_mut().set_before_class_minutes(15);
        assert!(e.is_before_class_enabled());
        assert_eq!(e.before_class_minutes(), 15);
    }

    #[test]
    fn armed_codes_round_trip_in_memory_without_ledger_path() {
        let mut e = env();
        assert!(e.load_armed_codes().is_empty());

        let codes: BTreeSet<i32> = [7001, 7002, 7003].into_iter().collect();
        e.save_armed_codes(codes.clone());
        assert_eq!(e.load_armed_codes(), codes);

        // 幂等覆盖: 再次保存更小的集合应完全替换, 不是并集。
        let smaller: BTreeSet<i32> = [7002].into_iter().collect();
        e.save_armed_codes(smaller.clone());
        assert_eq!(e.load_armed_codes(), smaller);
    }

    #[test]
    fn fresh_instance_starts_with_empty_ledger() {
        // 对位 Android 账本文件首次读取为空集 (ledger.getStringSet(..., null)
        // 为 null 时 orEmpty() 落回空集); 桌面新实例 (= 进程刚启动尚未
        // resync) 同样从空集开始。
        let e = env();
        assert!(e.load_armed_codes().is_empty());
    }

    #[test]
    fn armed_codes_persist_to_real_file_with_ledger_path() {
        let dir = tempdir();
        let path = dir.join("sleepy_alarm_ledger.json");
        let mut e = ProductionBeforeClassEnv::with_ledger_path(
            AppPrefs::new(JsonFilePrefs::in_memory()),
            path.clone(),
        );
        let codes: BTreeSet<i32> = [100_007_001, 100_007_002].into_iter().collect();
        e.save_armed_codes(codes.clone());
        assert_eq!(e.load_armed_codes(), codes);
        assert!(path.exists());
    }

    #[test]
    fn restart_across_two_instances_reloads_persisted_armed_codes() {
        // 模拟进程重启: 两个独立的 `ProductionBeforeClassEnv` 实例指向同一账本
        // 文件路径, 第二个实例在第一个实例落盘之后构造 (对位任务点名"两个独立
        // 的运行时实例模拟重启")。
        let dir = tempdir();
        let path = dir.join("sleepy_alarm_ledger.json");

        let mut first = ProductionBeforeClassEnv::with_ledger_path(
            AppPrefs::new(JsonFilePrefs::in_memory()),
            path.clone(),
        );
        let codes: BTreeSet<i32> = [100_007_001, 100_007_002].into_iter().collect();
        first.save_armed_codes(codes.clone());
        drop(first);

        let second = ProductionBeforeClassEnv::with_ledger_path(
            AppPrefs::new(JsonFilePrefs::in_memory()),
            path,
        );
        assert_eq!(
            second.load_armed_codes(),
            codes,
            "第二个实例 (对位重启后的新进程) 必须读到第一个实例落盘的账本"
        );
    }
}
