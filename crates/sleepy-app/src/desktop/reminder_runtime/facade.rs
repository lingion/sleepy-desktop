//! 批次 8①: 门面结构体 (plan_REMINDER_RUNTIME.md 批次 8, 第一步——只写门面,
//! 不接 `main.rs`)。
//!
//! 把批次 1-7 已对位的各部件 (`SchedulerLoop`/`CoursesSource`/
//! `BeforeClassEnv`+`HasPrefs`/`NotificationSink`/`Clock`) 按生产运行一次
//! `tick` 所需的生命周期统一收口到一个结构体里, 不新增任何门控/文案判定
//! (全部转发批次 1-7 已有实现), 不接 `main.rs` (留给门面接线那一步, 另批)。
//!
//! 节流 (`min_tick_interval_ms`): 对位批次 6 模块文档"宿主应以节流计时器
//! (例如每 30-60 秒) 反复调用, 而不是每帧都调用"——`SchedulerLoop::tick`
//! 本身对调用频率不敏感 (幂等, 见该文件模块文档"调用频率本身不影响正确性"),
//! 节流只是为了避免宿主 (GUI 每帧重绘) 真的每帧都做一次
//! `reminder_tables`/`courses_for_day` 之类的数据源查询, 属于调用频率优化,
//! 不影响触发正确性; 门面只按墙钟时间差决定本次是否真正转发给
//! `SchedulerLoop::tick`, 被跳过的那次调用不做任何副作用、原样返回 `None`。
//! `min_tick_interval_ms <= 0` 视为不节流 (每次调用都真正执行)。
//!
//! 重算防抖: `request_recalc` 直接转发 `SchedulerLoop::recalc_due_targets` +
//! `SchedulerLoop::force_resync`, 不新增额外防抖层——这两个方法本身已经是
//! 幂等的 (`scheduler_loop.rs` 模块文档"重新赋值是幂等的"/
//! `resync_before_class` 幂等论证), 重复调用不会产生副作用、也不会多发
//! 通知, 天然免疫"设置页保存时连续多次触发重算"这种场景, 不需要再包一层
//! 计时器去抑制调用次数。重算绕过节流 (显式请求必须立即生效), 不更新
//! 节流基准时刻。
//!
//! 本文件不改 `main.rs`、不改批次 1-7 任何既有文件。

use std::marker::PhantomData;

use sleepy_core::prefs::store::PrefsStore;

use crate::desktop::notify::NotificationSink;
use crate::desktop::platform::notify::NotifyRustSink;
use crate::desktop::reminder::{BeforeClassEnv, Clock, CoursesSource};

use super::scheduler_loop::{HasPrefs, SchedulerLoop, TickReport};

/// 门面结构体: 统一持有调度循环 (`SchedulerLoop`)、课程来源、课前提醒
/// 环境、通知出口、节流状态。批次 1-7 的生产实现
/// (`ProductionBeforeClassEnv`/`ProductionCoursesSource`) 和测试 Fake 都
/// 实现各自的 trait, 均可注入本结构体, 不耦合具体类型; `N` (通知出口) 同样
/// 泛型注入, 不固定成某一平台实现 (生产入口见 [`ReminderRuntime::new_production`])。
pub struct ReminderRuntime<C, Ps, E, S, N>
where
    C: Clock,
    Ps: PrefsStore,
    E: BeforeClassEnv + HasPrefs<Ps>,
    S: CoursesSource,
    N: NotificationSink,
{
    clock: C,
    env: E,
    source: S,
    sink: N,
    loop_: SchedulerLoop,
    min_tick_interval_ms: i64,
    last_tick_epoch_ms: Option<i64>,
    _prefs_store: PhantomData<Ps>,
}

impl<C, Ps, E, S, N> ReminderRuntime<C, Ps, E, S, N>
where
    C: Clock,
    Ps: PrefsStore,
    E: BeforeClassEnv + HasPrefs<Ps>,
    S: CoursesSource,
    N: NotificationSink,
{
    /// 构造并做首次全量排程 (对位 `scheduleAll`, 见 `scheduler_loop.rs`
    /// `tick` 文档"懒初始化"一节): `SchedulerLoop` 刚构造时 `armed = false`,
    /// 下面这次 `tick` 调用会命中 `just_armed` 分支, 无条件做一次
    /// `recalc_due_targets` (武装三条循环闹钟) + `resync_before_class`
    /// (课前精确闹钟全窗口重同步), 与冷启动场景下安卓 `scheduleAll` 同一次
    /// 调用做的两件事逐字对位; 本方法不重复实现, 只是把这次"必然发生的首次
    /// tick"显式收在构造时机, 调用方不需要自己记得"构造后要先调一次 tick"。
    pub fn new(
        clock: C,
        env: E,
        source: S,
        sink: N,
        current_table_id: Option<i64>,
        class_dnd_enabled: bool,
        min_tick_interval_ms: i64,
    ) -> (Self, TickReport) {
        let mut runtime = Self {
            clock,
            env,
            source,
            sink,
            loop_: SchedulerLoop::new(),
            min_tick_interval_ms,
            last_tick_epoch_ms: None,
            _prefs_store: PhantomData,
        };
        let report = runtime.tick_now(current_table_id, class_dnd_enabled);
        (runtime, report)
    }

    /// 带节流的 `tick`: 距离上一次真正执行的 `tick` 不足
    /// `min_tick_interval_ms` 时原样跳过 (不触碰 `SchedulerLoop`/数据源/
    /// 通知出口, 不产生任何副作用), 返回 `None`; 否则真正转发一次
    /// `SchedulerLoop::tick` 并记下本次时刻作为下一次节流判断的基准, 返回
    /// `Some(报告)`。
    pub fn tick(
        &mut self,
        current_table_id: Option<i64>,
        class_dnd_enabled: bool,
    ) -> Option<TickReport> {
        let now = self.clock.now_epoch_ms();
        if let Some(last) = self.last_tick_epoch_ms {
            // 批次 8 整改点 4: 到点 (课前闹钟/每日/明日/00:05 重同步四者
            // 最早的一个已经 <= now) 时无条件执行, 不受 `min_tick_interval_ms`
            // (30 秒) 节流限制——该节流只用来省掉"没有任何到点时仍然每帧
            // 查一遍数据源"这件事的开销, 不应该反过来让一个真正到点的提醒
            // 最多晚发 30 秒。
            let due_reached = self.loop_.next_due_epoch_ms().is_some_and(|due| now >= due);
            if self.min_tick_interval_ms > 0
                && now - last < self.min_tick_interval_ms
                && !due_reached
            {
                return None;
            }
        }
        Some(self.tick_now(current_table_id, class_dnd_enabled))
    }

    fn tick_now(&mut self, current_table_id: Option<i64>, class_dnd_enabled: bool) -> TickReport {
        let report = self.loop_.tick(
            &self.clock,
            &mut self.env,
            &self.source,
            &mut self.sink,
            current_table_id,
            class_dnd_enabled,
        );
        self.last_tick_epoch_ms = Some(self.clock.now_epoch_ms());
        report
    }

    /// 请求重算 (对位 `ReminderRescheduler.request()`, 批次 8 应在课表/
    /// 提醒设置保存路径调用): 直接转发 `SchedulerLoop::recalc_due_targets` +
    /// `SchedulerLoop::force_resync`, 防抖沿用两者本身已有的幂等实现 (见
    /// 文件头), 不新增防抖层。
    pub fn request_recalc(&mut self) {
        self.loop_.recalc_due_targets(&self.clock, &self.env);
        self.loop_
            .force_resync(&self.clock, &mut self.env, &self.source);
    }

    /// 已排课前精确闹钟数量 (测试/诊断用, 透传 `SchedulerLoop`)。
    pub fn pending_before_class_alarms(&self) -> usize {
        self.loop_.pending_before_class_alarms()
    }

    /// 透传 [`SchedulerLoop::next_due_epoch_ms`] (批次 8 整改点 4/5):
    /// 四条链路里最早的下一次到点 epoch, 供门面接线层 (main.rs) 既用来
    /// 在 [`Self::tick`] 里绕开 30 秒节流, 也用来在空闲时安排下一次唤醒
    /// (与 [`super::host::ReminderHost::next_wake_epoch_ms`] 合并取较早者)。
    pub fn next_due_epoch_ms(&self) -> Option<i64> {
        self.loop_.next_due_epoch_ms()
    }

    /// 只读借用内部课程来源 (批次 9: 接线层用它读
    /// `ProductionCoursesSource::holiday_disk_cache_entries` 做取数结果
    /// 回写, 不需要可变借用)。
    pub fn source(&self) -> &S {
        &self.source
    }

    /// 可变借用内部课程来源 (批次 8 接线用: 课表/课程变更后先更新这里的
    /// 快照, 再调 [`Self::request_recalc`])。
    pub fn source_mut(&mut self) -> &mut S {
        &mut self.source
    }

    /// 可变借用内部课前提醒环境 (批次 8 接线用: 设置页保存开关/分钟数后
    /// 先更新这里, 再调 [`Self::request_recalc`])。
    pub fn env_mut(&mut self) -> &mut E {
        &mut self.env
    }
}

impl<C, Ps, E, S> ReminderRuntime<C, Ps, E, S, NotifyRustSink>
where
    C: Clock,
    Ps: PrefsStore,
    E: BeforeClassEnv + HasPrefs<Ps>,
    S: CoursesSource,
{
    /// 生产构造函数: 通知出口接真实平台实现 (`NotifyRustSink`, notify-rust
    /// 落地, 批次 7 已补 `Default`)。其余参数与 [`Self::new`] 一致。
    pub fn new_production(
        clock: C,
        env: E,
        source: S,
        current_table_id: Option<i64>,
        class_dnd_enabled: bool,
        min_tick_interval_ms: i64,
    ) -> (Self, TickReport) {
        Self::new(
            clock,
            env,
            source,
            NotifyRustSink,
            current_table_id,
            class_dnd_enabled,
            min_tick_interval_ms,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::notify::DesktopNotification;
    use chrono::{Datelike, NaiveDate, TimeZone, Utc};
    use sleepy_core::model::{Course, TimeTable};
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
    use std::cell::Cell;
    use std::collections::{BTreeMap, BTreeSet};

    const FIXED_TODAY: (i32, u32, u32) = (2026, 10, 7); // 星期三

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(FIXED_TODAY.0, FIXED_TODAY.1, FIXED_TODAY.2).unwrap()
    }

    fn epoch(date: NaiveDate, h: u32, m: u32) -> i64 {
        Utc.from_utc_datetime(&date.and_hms_opt(h, m, 0).unwrap())
            .timestamp_millis()
    }

    /// 可在测试中间推进 (`set`) 的假时钟, 与 `scheduler_loop.rs` 测试同款
    /// (两处各自独立持有一份, 避免跨文件引入 `#[cfg(test)]` 可见性问题)。
    struct TestClock(Cell<i64>);

    impl TestClock {
        fn new(epoch_ms: i64) -> Self {
            Self(Cell::new(epoch_ms))
        }
        fn set(&self, epoch_ms: i64) {
            self.0.set(epoch_ms);
        }
    }

    impl Clock for TestClock {
        fn now_epoch_ms(&self) -> i64 {
            self.0.get()
        }
        fn today(&self) -> NaiveDate {
            self.now_local().date()
        }
    }

    fn table(id: i64, start_date: NaiveDate, max_week: i32) -> TimeTable {
        TimeTable {
            id,
            name: "t".into(),
            start_date: start_date.format("%Y-%m-%d").to_string(),
            max_week,
            ..TimeTable::default()
        }
    }

    fn course(id: i64, day: i32, start_node: i32) -> Course {
        Course {
            id,
            group_id: format!("g{id}"),
            table_id: 1,
            course_name: format!("课{id}"),
            teacher: "师".into(),
            room: "101".into(),
            day,
            start_node,
            step: 1,
            start_week: 1,
            end_week: 20,
            week_type: 0,
            ..Course::default()
        }
    }

    #[derive(Default)]
    struct FakeSource {
        tables: Vec<TimeTable>,
        by_day: BTreeMap<i32, Vec<Course>>,
    }

    impl CoursesSource for FakeSource {
        fn reminder_tables(&self) -> Vec<TimeTable> {
            self.tables.clone()
        }
        fn courses_for_day(&self, _table_id: i64, day_of_week: i32) -> Vec<Course> {
            self.by_day.get(&day_of_week).cloned().unwrap_or_default()
        }
        fn all_course_ids(&self) -> Vec<i64> {
            self.by_day.values().flatten().map(|c| c.id).collect()
        }
        fn course_date_for_date(&self, _table_id: i64, date: NaiveDate) -> Option<NaiveDate> {
            Some(date)
        }
        fn allows_reminder(&self, _table_id: i64, _date: NaiveDate) -> bool {
            true
        }
    }

    struct Harness {
        prefs: AppPrefs<JsonFilePrefs>,
        ledger: BTreeSet<i32>,
    }

    impl BeforeClassEnv for Harness {
        fn is_before_class_enabled(&self) -> bool {
            self.prefs.is_before_class_enabled()
        }
        fn before_class_minutes(&self) -> i32 {
            self.prefs.get_before_class_minutes()
        }
        fn load_armed_codes(&self) -> BTreeSet<i32> {
            self.ledger.clone()
        }
        fn save_armed_codes(&mut self, codes: BTreeSet<i32>) {
            self.ledger = codes;
        }
    }

    impl HasPrefs<JsonFilePrefs> for Harness {
        fn prefs(&self) -> &AppPrefs<JsonFilePrefs> {
            &self.prefs
        }
    }

    #[derive(Default)]
    struct RecordingSink {
        shown: Vec<DesktopNotification>,
    }

    impl NotificationSink for RecordingSink {
        fn show(&mut self, notification: &DesktopNotification) -> Result<(), String> {
            self.shown.push(notification.clone());
            Ok(())
        }
    }

    fn harness_prefs() -> AppPrefs<JsonFilePrefs> {
        let mut p = AppPrefs::new(JsonFilePrefs::in_memory());
        p.set_reminder_enabled(true);
        // 每日/明日摘要默认开启, 本文件用例只关心课前提醒这一条路径, 关掉
        // 避免 07:00 之后的 tick 意外多弹出一条摘要干扰计数断言 (与
        // `scheduler_loop.rs` 测试同一处理)。
        p.set_daily_reminder_enabled(false);
        p.set_before_class_enabled(true);
        p.set_before_class_minutes(10);
        p
    }

    // ==================== 1) 到点恰好发一条 ====================
    #[test]
    fn fires_exactly_once_at_due_point() {
        let day = today().weekday().number_from_monday() as i32;
        let env = Harness {
            prefs: harness_prefs(),
            ledger: BTreeSet::new(),
        };
        let source = FakeSource {
            tables: vec![table(1, today() - chrono::Duration::days(7), 20)],
            by_day: BTreeMap::from([(day, vec![course(7, day, 1)])]),
        };
        let clock = TestClock::new(epoch(today(), 0, 6));
        let (mut runtime, first) =
            ReminderRuntime::new(clock, env, source, RecordingSink::default(), None, false, 0);
        assert!(first.resynced, "构造时的首次全量排程应该做一次重同步");
        assert_eq!(
            runtime.pending_before_class_alarms(),
            1,
            "首次排程应该武装恰好一个课前闹钟"
        );

        runtime.clock.set(epoch(today(), 9, 0));
        let r = runtime
            .tick(None, false)
            .expect("节流间隔为 0, 应该真正执行");
        assert_eq!(r.before_class_sent.len(), 1, "到点应该恰好发一条课前提醒");
        assert_eq!(runtime.sink.shown.len(), 1);

        // 同一时刻再 tick 一次: 已消费的闹钟不应重复触发 (SchedulerLoop 幂等)。
        let r2 = runtime
            .tick(None, false)
            .expect("节流间隔为 0, 应该真正执行");
        assert!(
            r2.before_class_sent.is_empty(),
            "已触发过的闹钟不应重复发送"
        );
        assert_eq!(runtime.sink.shown.len(), 1);
    }

    // ==================== 2) 重算后旧触发点不再发 ====================
    #[test]
    fn stale_due_point_does_not_fire_after_recalc() {
        let day = today().weekday().number_from_monday() as i32;
        let env = Harness {
            prefs: harness_prefs(),
            ledger: BTreeSet::new(),
        };
        let source = FakeSource {
            tables: vec![table(1, today() - chrono::Duration::days(7), 20)],
            by_day: BTreeMap::from([(day, vec![course(7, day, 1)])]),
        };
        let clock = TestClock::new(epoch(today(), 0, 6));
        let (mut runtime, _first) =
            ReminderRuntime::new(clock, env, source, RecordingSink::default(), None, false, 0);
        assert_eq!(runtime.pending_before_class_alarms(), 1);

        // 课程被移除 (对位设置页/课表保存后触发重算) 后请求重算: 旧的已武装
        // 课前闹钟应该被清空, 不会在原定触发点误发。
        runtime.source_mut().by_day.clear();
        runtime.request_recalc();
        assert_eq!(
            runtime.pending_before_class_alarms(),
            0,
            "重算后旧的课前闹钟应该被清空"
        );

        runtime.clock.set(epoch(today(), 9, 0));
        let r = runtime
            .tick(None, false)
            .expect("节流间隔为 0, 应该真正执行");
        assert!(r.before_class_sent.is_empty(), "重算后旧触发点不应该再发");
        assert!(runtime.sink.shown.is_empty());
    }

    // ==================== 3) 节流: 未到间隔跳过, 超过后真正执行 ====================
    #[test]
    fn throttled_tick_skips_when_called_too_soon() {
        let env = Harness {
            prefs: harness_prefs(),
            ledger: BTreeSet::new(),
        };
        let source = FakeSource::default();
        let clock = TestClock::new(epoch(today(), 8, 0));
        let (mut runtime, _first) = ReminderRuntime::new(
            clock,
            env,
            source,
            RecordingSink::default(),
            None,
            false,
            60_000,
        );

        runtime.clock.set(epoch(today(), 8, 0) + 1_000);
        assert!(
            runtime.tick(None, false).is_none(),
            "未到节流间隔应该跳过, 不真正执行"
        );

        runtime.clock.set(epoch(today(), 8, 0) + 61_000);
        assert!(
            runtime.tick(None, false).is_some(),
            "超过节流间隔后应该真正执行"
        );
    }

    // ==================== 4) 到点早于节流间隔时按时发出 (批次 8 整改点 4) ====================
    #[test]
    fn due_point_bypasses_throttle_before_interval_elapses() {
        let mut p = harness_prefs();
        p.set_daily_reminder_enabled(true);
        p.set_today_reminder_enabled(true);
        p.set_daily_reminder_time("00:01"); // 构造时刻 (00:00) 之后 60 秒到点。
        let env = Harness {
            prefs: p,
            ledger: BTreeSet::new(),
        };
        let source = FakeSource::default();
        let clock = TestClock::new(epoch(today(), 0, 0));
        // 节流间隔取 120 秒, 远大于"到点"的 60 秒, 专门制造"到点已至但还
        // 没过节流间隔"这一组合, 验证到点应该无条件执行、不受节流限制。
        let (mut runtime, first) = ReminderRuntime::new(
            clock,
            env,
            source,
            RecordingSink::default(),
            None,
            false,
            120_000,
        );
        assert!(first.resynced);

        // 还没到点 (过了 1 秒, 远小于 60 秒到点/120 秒节流), 应该原样跳过。
        runtime.clock.set(epoch(today(), 0, 0) + 1_000);
        assert!(
            runtime.tick(None, false).is_none(),
            "未到点且未过节流间隔, 应该跳过"
        );

        // 到点 (00:01, 相对构造时刻只过了 60 秒, 还远没到 120 秒节流间隔),
        // 不该被节流拦住, 必须真正执行并发出今日摘要。
        runtime.clock.set(epoch(today(), 0, 1));
        let due = runtime.tick(None, false);
        assert!(
            due.is_some(),
            "到点时刻早于节流间隔时也应该按时执行, 不受 min_tick_interval_ms 限制"
        );
        assert!(due.unwrap().daily_sent, "到点应该真正发出今日摘要");
        assert_eq!(runtime.sink.shown.len(), 1);
    }
}
