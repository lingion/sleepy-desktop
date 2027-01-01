//! 批次 6: Tick 驱动器 (plan_REMINDER_RUNTIME.md 批次 6, 第 259 行起)。
//!
//! 对位安卓出处 (基线 b356e2349f2faa35fb760a9d76a66e573ba207dc,
//! widget/notification/CourseNotificationScheduler.kt):
//! - 每日/明日循环闹钟 scheduleDaily/scheduleTomorrowReminder/scheduleDailyAlarm
//!   (:188-213): 目标时刻 <= 当前时刻 (含相等) 即顺延次日, 已在
//!   `desktop::reminder::ReminderSchedule::compute`/`next_recurring` 逐字对位。
//! - 00:05 全窗口重同步 scheduleBeforeClassDaily (:230-241): 严格晚于 00:05
//!   才顺延次日, 已在 `ReminderSchedule::compute`/`next_resync` 对位。
//! - 课前精确闹钟到点分发 BeforeClassNotifyReceiver.handle (:763-841): 门控
//!   聚合已在批次 5 `reminder_runtime::dispatch::dispatch` 对位, 本批只负责
//!   "到点"这一判断本身, 不重复门控/文案。
//!
//! 重要实现约束 (与"每次都重算"的朴素想法不同, 写在这里避免后来者踩坑):
//! `ReminderSchedule::compute`/`next_recurring`/`next_resync` 算的是"严格意义上
//! 的下一次触发时刻"——一旦 `now` 的时钟分量已经 >= 目标时刻, 算出来的结果就已经
//! 顺延到明天。如果 `tick` 每次调用都直接拿"现在重新算一遍的 due"去跟 `now` 比较
//! `now >= due`, 那么"该来的那一次"永远不会被现场捕获到——因为凡是 `now` 真正
//! 到达或越过目标时刻的那一刻, 重算出的 `due` 已经自动变成了明天 (due > now),
//! 比较结果恒为假。这在宿主按"每 30-60 秒轮询"这种粗粒度调用, 或者测试里从
//! 23:59 一步跳到 00:06 (两次 tick 之间没有任何一次 `now` 恰好落在 00:05 那一
//! 毫秒) 的场景下会导致触发点被完全跳过、永远不触发。
//!
//! 因此本文件采用"武装 (arm) 一次下一触发 epoch, 之后只跟这个缓存值比较,
//! 触发后才重新武装下一轮"的模式 (与安卓 `AlarmManager` 设一次、到点触发、
//! 系统按 `INTERVAL_DAY` 自动续下一轮的行为同构): `recalc_due_targets` 负责
//! "按当前 Clock/AppPrefs 重新武装三条循环闹钟的下一触发 epoch", 只在三个
//! 时机被调用——构造后首次 `tick` (懒初始化, 对位安卓冷启动"注册但不立即
//! 排程"这一步"武装下一轮"动作; 但 `tick` 在这同一次懒初始化里还会额外
//! 无条件跑一次 `resync_before_class` (对位 `CourseNotificationScheduler.
//! kt` :117-145 `scheduleAll` 紧跟 `scheduleBeforeClassDaily` 之后、不看
//! 任何 due 比较就调一次 `resyncBeforeClassLocked` 这一独立动作), 否则
//! 应用在 00:05 之后的任意时刻启动, 当天剩余课程会因为"下一次武装的 due
//! 已经顺延到明天"而完全排不上课前闹钟, 比安卓少一层能力。真正的"设置页
//! 保存后显式重算"仍然留给批次 8 调 `recalc_due_targets`/`force_resync`)、调用方显式请求
//! 重算 (对位 `ReminderRescheduler.request()`, 批次 8 在课表/设置保存路径挂)、
//! 以及 `tick` 内部某条循环闹钟触发之后用于重新武装该循环的下一轮。`tick`
//! 本身的每次调用只读取缓存的 due 值跟 `now` 比较, 不会在中间平白重算。
//!
//! 过期/错过触发点的处理 (任务点名第 2 项):
//! - 课前提醒: `resync_before_class` 的 `collect_table_slots`
//!   (reminder.rs, 对位 CourseNotificationScheduler.kt:321
//!   `if (epoch <= nowEpoch) return@forEach // 已过触发点`) 本身已经把算出来
//!   已经过去的课前槽位直接丢弃、不排闹钟——安卓对"重同步时发现已经过去的
//!   课前提醒"是丢弃不补发, 本文件不改变这一行为。已经武装 (`set_exact` 过)
//!   的课前闹钟本身用 [`PollingAlarmPort`] 记在内存里, 不管 `tick` 调用间隔
//!   多长、是否越过了触发点, 下一次 `tick` 一定会在 `drain_due` 里发现它
//!   `epoch_ms <= now_epoch_ms` 而触发且只触发一次 (单次消费, 触发后从账本
//!   移除), 不会因为错过原定触发那一刻而被丢弃, 也不会因为中途多次该触发
//!   未被触发而重复触发多次。
//! - 每日/明日摘要、00:05 重同步: 安卓 `setAndAllowWhileIdle`/
//!   `setExactAndAllowWhileIdle` (:188/:193) 语义是"错过了也会在设备醒来后
//!   尽快触发一次, 不是丢弃", 且只会补一次 (不会为错过的多个周期补发多条)。
//!   本文件用"武装好的 due 缓存 + 触发后才重新武装"对位同一行为: 不论
//!   `tick` 两次调用之间 `now` 跨越了多久 (哪怕跨了好几天), 只要缓存的
//!   `due` 还没触发过, 一旦 `now >= due` 就触发恰好一次; 触发后立即重新
//!   武装下一轮 (此时 `now` 已经过了原 `due`, 重新计算自然顺延到下一个
//!   周期), 不会因为中途被跳过的多次 `tick` 调用而补发多条。
//! - 时钟回拨/跨天/时区变化不得重复发送: 触发后缓存的 `due` 已经前移到
//!   "下一轮" (严格大于触发时的 `now`); 若之后墙钟被回拨到更早的时间,
//!   回拨后的 `now` 必然小于这个已经前移的 `due`, 比较 `now >= due` 为假,
//!   不会重发。若回拨跨越了日期边界导致 `clock.today()` 看起来"退回"到
//!   更早的一天, 只要缓存的 `due` 本身没变 (本文件从不在两次武装之间
//!   重新计算 due), 判断逻辑不受影响, 同样不会重发。
//!
//! 批五免打扰复核结论 (任务点名第 4 项, 批次 7 已落地修正, 见下方补记):
//! 已核实安卓 `ClassDndScheduler`
//! (:210-229) 的上课免打扰走的是系统
//! `NotificationManager.setInterruptionFilter(INTERRUPTION_FILTER_PRIORITY)`,
//! 这是"静音/降级"语义 (通知仍会进入通知栏, 只是非 priority 通道不响铃/
//! 不弹出横幅), 不是"整条通知丢弃"语义; 这个结论与现有 `desktop::dnd`/
//! `desktop::notify::suppress_notification`/`reminder_runtime::dispatch`
//! 文件头 (批次 1/5 已写) 的"对位差异"完全一致——那些文件已经在批次 1/5
//! 明确记录了"桌面没有系统 INTERRUPTION_FILTER 钩子, 只能整体不发自身
//! 通知, 这是比安卓少一层能力, 不是比安卓多做"的结论, 并非本批次新发现。
//! `NotificationSink` trait (`desktop::notify::NotificationSink`) 当前只有
//! `show`, 没有"静音展示"能力, 本批次只新增 `scheduler_loop.rs`、不修改
//! `notify.rs`/`dnd.rs`/`dispatch.rs` 等批次 1-5 文件, 故沿用既有 suppress
//! 行为 (连堂课时第二节课的提醒会被整体静默, 而不是静音展示), 与批次 1/5
//! 文档一致, 不在本批重新发明或扩大改动面。
//! 批次 7 补记: 上述"比安卓少一层能力"的结论已被修正——真正核实后发现这是
//! "比安卓多拦了一层" (安卓是静音展示, 批次 1/5 原实现是整条丢弃), 批次 7
//! 给 `NotificationSink` 加了 `show_muted` 默认方法并在 `dispatch.rs`/
//! `platform::notify::NotifyRustSink` 落地, 改正为静音展示; 本文件 (批次 6)
//! 不直接调用 `dispatch`/`sink`, 无需改动, 结论更新记在此处避免误导后来者。
//!
//! "首节闹钟"核查结论 (任务点名第 5 项): 安卓源码中未找到"首节闹钟"这个
//! 术语对应的独立闹钟类型; 课前提醒本身不区分"今天第一节"与"普通一节",
//! `before_class_notification` (批次 1/5) 对每门课一视同仁。与此含义最
//! 接近的是 `ensureActiveFluidCloud`/`reconcileActiveFluidCloud`
//! (CourseNotificationScheduler.kt:598-653 一带): 这是"应用回前台/启动/
//! 数据变更时, 按当前时刻是否落在任一课的 [classStart-minutes, classStart]
//! 窗口内来状态驱动地确保流体云在显示"的兜底机制, 用来覆盖"闹钟那一秒被
//! 错过、或用户恰好在窗口内才打开应用"的场景, 是与一次性课前闹钟分发完全
//! 独立的第二条路径。批次 5 `dispatch.rs` 没有覆盖这条路径 (只覆盖了闹钟
//! 到点分发), 本批次 (只新增 tick 驱动, 复用批一至五已有函数、不新增门控)
//! 同样不覆盖——这是一个真实缺口, 记录在此, 留给后续批次 (建议落在批次 8
//! 主程序接线前, 作为批次 5 的增补或单独一批) 补齐, 不在本批次自行发明
//! 实现。
//!
//! 设计: 本文件只提供"每次被宿主 (未来批次 8 的 GUI 主循环) 调用一次
//! `tick(now)`, 用当前时间与内部状态比较, 决定要不要跑 resync / 要不要发
//! 哪些通知"的轮询式驱动器, 不依赖操作系统闹钟/后台线程 (与
//! `desktop::platform::alarm::TimerAlarmPort` 的线程+回调式设计是两种
//! 实现路径, 服务同一个 `AlarmPort` trait; 该文件已经存在且更早交付, 但
//! 对位的是单发闹钟本身的线程化落地, 不是"宿主每帧/每次轮询"这种驱动
//! 方式——本文件需要能在没有任何操作系统线程的情况下, 单靠反复调用 `tick`
//! 就能检测"课前闹钟到点了", 所以内置一个轻量的 [`PollingAlarmPort`], 只
//! 在内存里记录"代号 -> (触发 epoch, extras)", 由 `tick` 自己 `drain_due`
//! 消费, 不新起线程、不碰 `TimerAlarmPort`/`platform/alarm.rs`。生产环境
//! 到底接哪一种 `AlarmPort` 实现留给批次 8 决定, 本批次只保证两种都满足
//! 现有 `AlarmPort` trait、都能被 `resync_before_class` 正确驱动。
//!
//! 不改 `main.rs`; 不做持久化 (批次 7); 不接主程序 (批次 8)。

use std::collections::BTreeMap;

use chrono::NaiveDate;
use sleepy_core::prefs::store::{AppPrefs, PrefsStore};

use super::super::agenda::{
    build_daily_agenda, build_daily_schedule_summary, notification_source_labels, DailyTableCourses,
};
use super::super::notify::{NotificationSink, UNKNOWN_TABLE};
use super::super::reminder::{
    courses_on, resync_before_class, AlarmExtras, AlarmPort, BeforeClassEnv, Clock, CoursesSource,
    ReminderSchedule,
};
use super::dispatch::{dispatch, DispatchTrigger};
use super::dnd_runtime::should_suppress_now;

/// 辅助 trait: 让 `tick`/`recalc_due_targets` 能从同一个 `BeforeClassEnv`
/// 生产实现里借到它内部持有的 `AppPrefs`, 不需要调用方额外单独传一份、
/// 跟 `&mut env` 产生别名冲突——`tick` 同时需要"读 `AppPrefs`"(算触发时刻/
/// 门控/文案) 和"写 `BeforeClassEnv`"(`resync_before_class` 落账本), 若这
/// 两者是调用方分别传入的两个独立引用、底层又指向同一个 `AppPrefs`, 会
/// 在调用处触发借用冲突 (`&mut env` 与 `&env.prefs` 同时活跃)。统一只接收
/// `env: &mut E`, 需要读 `AppPrefs` 时通过本 trait 现借现还 (`env.prefs()`
/// 产生的共享借用在那条语句结束后就释放, 不会跨到下一次需要 `&mut env`
/// 的调用), 调用方因此只需要传一个 `&mut env`。
/// `ProductionBeforeClassEnv` (批次 3) 已有同名 `.prefs()` 方法, 这里只是
/// 把它提升成 trait 方法, 不改动 `alarm_port.rs` 本身。
pub trait HasPrefs<S: PrefsStore> {
    fn prefs(&self) -> &AppPrefs<S>;
}

impl<S: PrefsStore> HasPrefs<S> for super::alarm_port::ProductionBeforeClassEnv<S> {
    fn prefs(&self) -> &AppPrefs<S> {
        super::alarm_port::ProductionBeforeClassEnv::prefs(self)
    }
}

/// `AlarmPort` 的轮询式实现: 只在内存记账, 不起线程/不睡眠, 由 [`SchedulerLoop::tick`]
/// 每次调用时自己比较 `now_epoch_ms` 消费到点的槽位。与 `platform::alarm::TimerAlarmPort`
/// (线程+回调, 对位 `AlarmManager` 单发语义) 是服务同一个 `AlarmPort` trait 的另一种
/// 实现, 适配"没有系统闹钟, 只能靠宿主反复调用 tick"的运行方式 (模块文档已展开说明)。
#[derive(Debug, Default)]
pub struct PollingAlarmPort {
    slots: BTreeMap<i32, (i64, AlarmExtras)>,
}

impl PollingAlarmPort {
    pub fn new() -> Self {
        Self::default()
    }

    /// 取出所有 `epoch_ms <= now_epoch_ms` 的槽位并从账上移除 (单次触发语义,
    /// 对位 `AlarmManager` 单发闹钟触发后由系统自动撤销, 不重复触发)。
    pub fn drain_due(&mut self, now_epoch_ms: i64) -> Vec<(i32, AlarmExtras)> {
        let due: Vec<i32> = self
            .slots
            .iter()
            .filter(|(_, (epoch, _))| *epoch <= now_epoch_ms)
            .map(|(rc, _)| *rc)
            .collect();
        due.into_iter()
            .filter_map(|rc| self.slots.remove(&rc).map(|(_, extras)| (rc, extras)))
            .collect()
    }

    pub fn pending_len(&self) -> usize {
        self.slots.len()
    }

    /// 所有在途课前精确闹钟槽位里最早的到点 epoch (供
    /// [`SchedulerLoop::next_due_epoch_ms`] 汇总四条链路最早的一个,
    /// 批次 8 整改点 4: 提醒最多晚 30 秒的节流不该挡住一个本该立即
    /// 触发的精确到点)。没有任何在途闹钟时返回 `None`。
    pub fn earliest_epoch_ms(&self) -> Option<i64> {
        self.slots.values().map(|(epoch, _)| *epoch).min()
    }
}

impl AlarmPort for PollingAlarmPort {
    fn set_exact(&mut self, request_code: i32, epoch_ms: i64, extras: &AlarmExtras) {
        self.slots.insert(request_code, (epoch_ms, extras.clone()));
    }

    fn cancel(&mut self, request_code: i32) {
        self.slots.remove(&request_code);
    }
}

/// 一次 `tick` 调用做了什么 (测试断言用)。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TickReport {
    /// 本次是否跑了一次 00:05 全窗口重同步。
    pub resynced: bool,
    /// 本次是否真正调用了 `sink.show` 发出了今日摘要。
    pub daily_sent: bool,
    /// 本次是否真正调用了 `sink.show` 发出了明日摘要。
    pub tomorrow_sent: bool,
    /// 本次到点触发、且真正调用了 `sink.show` 的课前提醒 request_code 列表。
    pub before_class_sent: Vec<i32>,
    /// 本次到点触发、但因门控 (含免打扰) 被静默的课前提醒 request_code 列表。
    pub before_class_suppressed: Vec<i32>,
}

/// Tick 驱动器: 持有轮询式 `AlarmPort` 与三条循环闹钟各自"已武装的下一触发
/// epoch"缓存, 不持有 `Clock`/`CoursesSource`/`AppPrefs`——这些每次 `tick`/
/// `recalc_due_targets` 调用时由调用方注入。
#[derive(Debug, Default)]
pub struct SchedulerLoop {
    alarm: PollingAlarmPort,
    armed: bool,
    resync_due_epoch_ms: Option<i64>,
    daily_due_epoch_ms: Option<i64>,
    tomorrow_due_epoch_ms: Option<i64>,
}

impl SchedulerLoop {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pending_before_class_alarms(&self) -> usize {
        self.alarm.pending_len()
    }

    /// 四条链路 (课前精确闹钟最早一个、每日摘要、明日摘要、00:05 重同步)
    /// 里最早的下一次到点 epoch, 取四者最小值 (批次 8 整改点 4: 门面
    /// `tick` 节流不应拖延一个本该立即执行的到点; `recalc_due_targets`
    /// 从未调用过时三条循环闹钟均为 `None`, 尚未排过课前闹钟时该项也是
    /// `None`, 全部缺失时本方法返回 `None`, 调用方应退回纯 30 秒节流)。
    pub fn next_due_epoch_ms(&self) -> Option<i64> {
        [
            self.resync_due_epoch_ms,
            self.daily_due_epoch_ms,
            self.tomorrow_due_epoch_ms,
            self.alarm.earliest_epoch_ms(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// 重新武装三条循环闹钟各自的下一触发 epoch (模块文档"重要实现约束"一节)。
    /// 对位安卓 `ReminderRescheduler.request()`/设置页各改动点直接调用
    /// `scheduleDaily`/`scheduleTomorrowReminder`/`scheduleBeforeClassDaily`:
    /// 批次 8 应在课表/提醒设置保存路径上调用本方法。
    pub fn recalc_due_targets<C: Clock, Ps: PrefsStore, E: HasPrefs<Ps>>(
        &mut self,
        clock: &C,
        env: &E,
    ) {
        let schedule = ReminderSchedule::compute(clock, env.prefs());
        self.resync_due_epoch_ms = schedule.resync_next_epoch_ms;
        self.daily_due_epoch_ms = schedule.daily_next_epoch_ms;
        self.tomorrow_due_epoch_ms = schedule.tomorrow_next_epoch_ms;
        self.armed = true;
    }

    /// 对位 `ReminderRescheduler.request()` 的"未来 7 天课前精确闹钟"那条链路
    /// (与循环闹钟 `recalc_due_targets` 各自独立, 安卓源码本身也是分开排的)。
    /// 与常规 00:05 重同步共用同一个幂等函数 `resync_before_class`, 调用本方法
    /// 不影响 00:05 那次定期触发的武装状态, 两者互不冲突。
    pub fn force_resync<C: Clock, E: BeforeClassEnv, S: CoursesSource>(
        &mut self,
        clock: &C,
        env: &mut E,
        source: &S,
    ) {
        resync_before_class(clock, env, source, &mut self.alarm);
    }

    /// 驱动一次检查。宿主 (批次 8) 应以节流计时器 (例如每 30-60 秒) 反复调用,
    /// 而不是每帧都调用; 调用频率本身不影响正确性 (见模块文档的幂等论证)。
    ///
    /// `current_table_id` 对位首页当前选中课表 (`before_class_notification`
    /// 流体云严格跟随当前课表的门控输入); `class_dnd_enabled` 对位
    /// `AppPrefs::is_class_dnd_enabled`, 由调用方传入。
    #[allow(clippy::too_many_arguments)]
    pub fn tick<C: Clock, Ps: PrefsStore, E: BeforeClassEnv + HasPrefs<Ps>, S: CoursesSource>(
        &mut self,
        clock: &C,
        env: &mut E,
        source: &S,
        sink: &mut dyn NotificationSink,
        current_table_id: Option<i64>,
        class_dnd_enabled: bool,
    ) -> TickReport {
        // 懒初始化: 对位安卓 scheduleAll (:117-145) 在 scheduleBeforeClassDaily
        // (武装下一次 00:05 循环闹钟) 之后、无条件紧跟着调一次
        // resyncBeforeClassLocked (:145) —— 这个立即重同步与"武装下一轮"是
        // scheduleAll 同一次调用里的两个独立动作, 不是"等到下一次 00:05 到点
        // 才做"。本文件没有操作系统闹钟回调, scheduleAll 这唯一一次调用点
        // 对位的就是"从未武装过"时的第一次 `tick` (真正的首次调度留给批次 8
        // 在应用启动处显式调一次, 但无论谁第一次调用, 效果等同于冷启动跑了
        // 一次 scheduleAll, 必须同时做"武装"与"立即重同步"两件事, 否则课前
        // 闹钟在应用刚启动后、下一次 00:05 到来之前的这段时间里完全排不上)。
        let just_armed = !self.armed;
        if just_armed {
            self.recalc_due_targets(clock, env);
        }

        let now_epoch = clock.now_epoch_ms();
        let mut report = TickReport::default();
        let mut any_fired = false;

        // ---- 00:05 全窗口重同步 (scheduleBeforeClassDaily :230-241) ----
        if just_armed {
            // 对位 scheduleAll 紧跟 scheduleBeforeClassDaily 之后的那次无条件
            // resyncBeforeClassLocked, 与下面按 due 比较触发的周期性重同步是
            // 两条独立路径, 不能用同一个 due 比较来判断 (届时 due 必然已经
            // 顺延到未来, 永远不会立刻满足 now_epoch >= due)。
            resync_before_class(clock, env, source, &mut self.alarm);
            report.resynced = true;
            any_fired = true;
        } else if let Some(due) = self.resync_due_epoch_ms {
            if now_epoch >= due {
                resync_before_class(clock, env, source, &mut self.alarm);
                report.resynced = true;
                any_fired = true;
            }
        }

        // 门控/文案统一在本次 tick 内按同一个 DND 快照判定 (批五 dispatch.rs
        // 文档: Daily/BeforeClass 两类触发统一补一次 suppress_notification);
        // 放在 resync 之后算, 这样本次 resync 新排的课前闹钟 (理论上 epoch
        // 必然在未来, 不会在同一 tick 里立刻到点) 不影响这次 DND 判定。
        let dnd_suppressed = should_suppress_now(clock, source, class_dnd_enabled);

        // ---- 课前精确闹钟到点分发 (BeforeClassNotifyReceiver.handle :763-841) ----
        for (rc, extras) in self.alarm.drain_due(now_epoch) {
            let reminder_tables = source.reminder_tables();
            let owner = reminder_tables.iter().find(|t| t.id == extras.table_id);
            let fallback_date = clock.today();
            let reminder_date = NaiveDate::parse_from_str(&extras.reminder_date, "%Y-%m-%d")
                .unwrap_or(fallback_date);
            let allow_reminder = source.allows_reminder(extras.table_id, reminder_date);
            let unknown_table = crate::render::strings::resolve_string_locale(
                UNKNOWN_TABLE,
                &env.prefs().get_language(),
            );
            let source_labels = notification_source_labels(&reminder_tables, &unknown_table);
            let source_label = source_labels.get(&extras.table_id).map(|s| s.as_str());
            let trigger = DispatchTrigger::BeforeClass {
                extras: &extras,
                owner,
                current_table_id,
                allow_reminder,
                source_label,
                fallback_date,
            };
            match dispatch(sink, env.prefs(), &trigger, dnd_suppressed) {
                Ok(true) => report.before_class_sent.push(rc),
                Ok(false) => report.before_class_suppressed.push(rc),
                Err(_) => report.before_class_suppressed.push(rc),
            }
        }

        // ---- 每日摘要 (DailyNotifyReceiver :590-606) ----
        if let Some(due) = self.daily_due_epoch_ms {
            if now_epoch >= due {
                let today = clock.today();
                if fire_daily_summary(source, env.prefs(), sink, today, false, dnd_suppressed) {
                    report.daily_sent = true;
                }
                any_fired = true;
            }
        }

        // ---- 明日预览 (TomorrowNotifyReceiver :609-625) ----
        if let Some(due) = self.tomorrow_due_epoch_ms {
            if now_epoch >= due {
                let today = clock.today();
                let tomorrow = today + chrono::Duration::days(1);
                if fire_daily_summary(source, env.prefs(), sink, tomorrow, true, dnd_suppressed) {
                    report.tomorrow_sent = true;
                }
                any_fired = true;
            }
        }

        // 任一循环闹钟触发后立即重新武装下一轮 (此时 now 已经过了原 due,
        // 重新计算自然顺延到下一个周期, 不会在原地重复触发)。未触发的那
        // 两条循环闹钟重算结果与之前相同 (目标仍在未来、now/prefs 均未变),
        // 重新赋值是幂等的。
        if any_fired {
            self.recalc_due_targets(clock, env);
        }

        report
    }
}

/// 组装某一天的 `DailyAgenda` 并走 `dispatch` 门控/文案 (sendScheduleSummary
/// :627-703 + DailyAgendaLoader.kt:24 抑制语义)。`enabled_table_count`/
/// `active_table_count` 复用 `CoursesSource::allows_reminder` (节假日策略
/// 判定) 作为"该表这一天是否算活跃"的口径, 与 trait 文档 (reminder.rs
/// `allows_reminder` 注释) 一致, 本文件未新增判定路径。
fn fire_daily_summary<S: CoursesSource, Ps: PrefsStore>(
    source: &S,
    prefs: &AppPrefs<Ps>,
    sink: &mut dyn NotificationSink,
    date: NaiveDate,
    is_tomorrow: bool,
    dnd_suppressed: bool,
) -> bool {
    let reminder_tables = source.reminder_tables();
    let enabled_table_count = reminder_tables.len();
    let active_table_count = reminder_tables
        .iter()
        .filter(|t| source.allows_reminder(t.id, date))
        .count();
    let table_courses: Vec<DailyTableCourses> = reminder_tables
        .iter()
        .filter(|t| source.allows_reminder(t.id, date))
        .map(|t| DailyTableCourses {
            table: t.clone(),
            courses: courses_on(source, t, date),
        })
        .collect();
    let summary = build_daily_schedule_summary(&table_courses);
    let agenda = build_daily_agenda(date, &summary, &reminder_tables);
    let notification_date = date - chrono::Duration::days(if is_tomorrow { 1 } else { 0 });
    let trigger = DispatchTrigger::Daily {
        is_tomorrow,
        agenda: &agenda,
        enabled_table_count,
        active_table_count,
        notification_date,
    };
    matches!(dispatch(sink, prefs, &trigger, dnd_suppressed), Ok(true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Datelike, TimeZone, Utc};
    use sleepy_core::model::{Course, TimeTable};
    use sleepy_core::prefs::store::JsonFilePrefs;
    use std::cell::Cell;
    use std::collections::{BTreeMap as Map, BTreeSet};

    // 与 desktop_reminder_contract.rs / dnd_runtime.rs 测试同锚, 便于交叉核对。
    const FIXED_TODAY: (i32, u32, u32) = (2026, 10, 7); // 星期三

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(FIXED_TODAY.0, FIXED_TODAY.1, FIXED_TODAY.2).unwrap()
    }

    fn epoch(date: NaiveDate, h: u32, m: u32) -> i64 {
        Utc.from_utc_datetime(&date.and_hms_opt(h, m, 0).unwrap())
            .timestamp_millis()
    }

    /// 可在测试中间推进 (`set`) 的假时钟, `today()` 随注入 epoch (UTC) 派生,
    /// 与 `platform::clock::LocalClock`/trait 默认 `now_local` 同一口径。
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

    #[derive(Default)]
    struct NoopSink {
        shown: Vec<crate::desktop::notify::DesktopNotification>,
        /// 批次 7: 经 `show_muted` 落地的通知单独记一份, 便于断言"连堂/DND
        /// 期间第 2 节是静音展示, 不是整条丢弃"。
        muted_shown: Vec<crate::desktop::notify::DesktopNotification>,
    }

    impl NotificationSink for NoopSink {
        fn show(
            &mut self,
            notification: &crate::desktop::notify::DesktopNotification,
        ) -> Result<(), String> {
            self.shown.push(notification.clone());
            Ok(())
        }

        fn show_muted(
            &mut self,
            notification: &crate::desktop::notify::DesktopNotification,
        ) -> Result<(), String> {
            self.muted_shown.push(notification.clone());
            Ok(())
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
        by_day: Map<i32, Vec<Course>>,
        /// 节假日策略放行 (allows_reminder) 的黑名单日期; 不在集合内一律放行。
        denied_dates: BTreeSet<NaiveDate>,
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
        fn allows_reminder(&self, _table_id: i64, date: NaiveDate) -> bool {
            !self.denied_dates.contains(&date)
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

    fn harness_prefs() -> AppPrefs<JsonFilePrefs> {
        let mut p = AppPrefs::new(JsonFilePrefs::in_memory());
        p.set_reminder_enabled(true);
        // 每日/明日摘要开关默认值 (AppPrefs::is_daily_reminder_enabled) 是
        // `true`, 本文件绝大多数用例只关心课前提醒这一条路径, 为避免默认
        // 开启的每日摘要在用例推进到 07:00 (默认每日提醒时刻) 之后的任何
        // 一次 tick 里意外多弹出一条摘要、干扰 `sink.shown.len()` 之类的
        // 计数断言, 这里统一关掉, 需要测每日/明日路径的用例自己显式
        // `set_daily_reminder_enabled(true)` 打开 (已有
        // `settings_change_takes_effect_after_explicit_recalc` 这么做)。
        p.set_daily_reminder_enabled(false);
        p
    }

    #[test]
    fn daily_scheduler_keeps_target_date_when_building_today_and_tomorrow_actions() {
        let mut prefs = harness_prefs();
        prefs.set_daily_reminder_enabled(true);
        prefs.set_today_reminder_enabled(true);
        prefs.set_tomorrow_reminder_enabled(true);
        let source = FakeSource {
            tables: vec![],
            by_day: Map::new(),
            denied_dates: BTreeSet::new(),
        };
        let target = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
        for tomorrow in [false, true] {
            let mut sink = NoopSink::default();
            assert!(fire_daily_summary(
                &source, &prefs, &mut sink, target, tomorrow, false
            ));
            assert_eq!(sink.shown.len(), 1);
            assert_eq!(sink.shown[0].agenda_date, Some(target));
        }
    }

    // ==================== 1) 23:59 → 00:06 恰好一次重同步 ====================
    #[test]
    fn resync_fires_exactly_once_crossing_midnight_0005() {
        let mut p = harness_prefs();
        p.set_before_class_enabled(true);
        p.set_before_class_minutes(10);
        let mut env = Harness {
            prefs: p,
            ledger: BTreeSet::new(),
        };
        let src = FakeSource {
            tables: vec![table(1, today() - chrono::Duration::days(7), 20)],
            by_day: Map::new(),
            denied_dates: BTreeSet::new(),
        };
        let mut sink = NoopSink::default();
        let mut loop_ = SchedulerLoop::new();

        // 先在远早于 00:05 的时刻跑一次热身 tick, 把"从未武装过"时 scheduleAll
        // 式的那次无条件立即重同步 (见 `tick` 文档) 消耗掉, 不让它和下面要
        // 单独测的"跨 00:05 边界周期性重同步"这条路径混在一起判断同一个
        // `resynced` 字段 (两者是模块文档里明确写的两条独立触发路径)。
        let clock = TestClock::new(epoch(today(), 20, 0));
        loop_.tick(&clock, &mut env, &src, &mut sink, None, false);

        clock.set(epoch(today(), 23, 59));
        let r1 = loop_.tick(&clock, &mut env, &src, &mut sink, None, false);
        assert!(!r1.resynced, "23:59 还没到次日 00:05, 不该重同步");

        clock.set(epoch(today() + chrono::Duration::days(1), 0, 6));
        let r2 = loop_.tick(&clock, &mut env, &src, &mut sink, None, false);
        assert!(
            r2.resynced,
            "跨过 00:05 后下一次 tick 应该触发恰好一次重同步"
        );
    }

    // ==================== 2) 同一时刻重复调用幂等 ====================
    #[test]
    fn repeated_tick_at_same_instant_does_not_refire() {
        let mut p = harness_prefs();
        p.set_before_class_enabled(true);
        p.set_before_class_minutes(10);
        let mut env = Harness {
            prefs: p,
            ledger: BTreeSet::new(),
        };
        let src = FakeSource {
            tables: vec![table(1, today() - chrono::Duration::days(7), 20)],
            by_day: Map::new(),
            denied_dates: BTreeSet::new(),
        };
        let mut sink = NoopSink::default();
        let mut loop_ = SchedulerLoop::new();

        let clock = TestClock::new(epoch(today(), 0, 6));
        let r1 = loop_.tick(&clock, &mut env, &src, &mut sink, None, false);
        assert!(r1.resynced);
        for _ in 0..3 {
            let r = loop_.tick(&clock, &mut env, &src, &mut sink, None, false);
            assert!(!r.resynced, "同一时刻重复调用不得重复触发重同步");
        }
    }

    // ==================== 3) 课前窗口到点发出一次 ====================
    #[test]
    fn before_class_window_fires_notification_exactly_once() {
        let mut p = harness_prefs();
        p.set_before_class_enabled(true);
        p.set_before_class_minutes(10);
        let mut env = Harness {
            prefs: p,
            ledger: BTreeSet::new(),
        };
        let day = today().weekday().number_from_monday() as i32;
        let src = FakeSource {
            tables: vec![table(1, today() - chrono::Duration::days(7), 20)],
            by_day: Map::from([(day, vec![course(7, day, 1)])]),
            denied_dates: BTreeSet::new(),
        };
        let mut sink = NoopSink::default();
        let mut loop_ = SchedulerLoop::new();

        let clock = TestClock::new(epoch(today(), 0, 6));
        let r0 = loop_.tick(&clock, &mut env, &src, &mut sink, None, false);
        assert!(r0.resynced);
        assert_eq!(loop_.pending_before_class_alarms(), 1);

        clock.set(epoch(today(), 7, 50));
        let r1 = loop_.tick(&clock, &mut env, &src, &mut sink, None, false);
        assert_eq!(
            r1.before_class_sent,
            vec![crate::desktop::reminder::RC_BEFORE_CLASS_BASE + 7]
        );
        assert_eq!(loop_.pending_before_class_alarms(), 0);

        let r2 = loop_.tick(&clock, &mut env, &src, &mut sink, None, false);
        assert!(r2.before_class_sent.is_empty());
        assert_eq!(sink.shown.len(), 1, "一节课只应该真正弹出一条课前通知");
    }

    // ==================== 4) 睡眠跨过触发点 ====================
    #[test]
    fn sleep_past_due_point_still_fires_once_on_next_tick() {
        let mut p = harness_prefs();
        p.set_before_class_enabled(true);
        p.set_before_class_minutes(10);
        let mut env = Harness {
            prefs: p,
            ledger: BTreeSet::new(),
        };
        let day = today().weekday().number_from_monday() as i32;
        let src = FakeSource {
            tables: vec![table(1, today() - chrono::Duration::days(7), 20)],
            by_day: Map::from([(day, vec![course(7, day, 1)])]),
            denied_dates: BTreeSet::new(),
        };
        let mut sink = NoopSink::default();
        let mut loop_ = SchedulerLoop::new();

        let clock = TestClock::new(epoch(today(), 0, 6));
        loop_.tick(&clock, &mut env, &src, &mut sink, None, false);
        assert_eq!(loop_.pending_before_class_alarms(), 1);

        clock.set(epoch(today(), 9, 0));
        let r = loop_.tick(&clock, &mut env, &src, &mut sink, None, false);
        assert_eq!(
            r.before_class_sent.len(),
            1,
            "睡眠跨过触发点后下一次 tick 应该补发恰好一次, 不丢失"
        );
        assert_eq!(sink.shown.len(), 1);
    }

    // ==================== 5) 时钟回拨 ====================
    #[test]
    fn clock_rollback_does_not_resend() {
        let mut p = harness_prefs();
        p.set_before_class_enabled(true);
        p.set_before_class_minutes(10);
        let mut env = Harness {
            prefs: p,
            ledger: BTreeSet::new(),
        };
        let src = FakeSource {
            tables: vec![table(1, today() - chrono::Duration::days(7), 20)],
            by_day: Map::new(),
            denied_dates: BTreeSet::new(),
        };
        let mut sink = NoopSink::default();
        let mut loop_ = SchedulerLoop::new();

        let clock = TestClock::new(epoch(today(), 0, 6));
        let r1 = loop_.tick(&clock, &mut env, &src, &mut sink, None, false);
        assert!(r1.resynced);

        clock.set(epoch(today(), 0, 1));
        let r2 = loop_.tick(&clock, &mut env, &src, &mut sink, None, false);
        assert!(!r2.resynced, "回拨到已触发过的 due 之前不应重发");

        clock.set(epoch(today(), 12, 0));
        let r3 = loop_.tick(&clock, &mut env, &src, &mut sink, None, false);
        assert!(
            !r3.resynced,
            "下一轮武装目标是明天 00:05, 今天任何时刻都不该重发"
        );
    }

    // ==================== 6) 设置变更后重算 ====================
    #[test]
    fn settings_change_takes_effect_after_explicit_recalc() {
        let mut p = harness_prefs();
        p.set_daily_reminder_enabled(true);
        p.set_today_reminder_enabled(true);
        p.set_daily_reminder_time("08:00");
        let mut env = Harness {
            prefs: p,
            ledger: BTreeSet::new(),
        };
        let clock = TestClock::new(epoch(today(), 7, 0));
        let mut loop_ = SchedulerLoop::new();
        loop_.recalc_due_targets(&clock, &env);
        assert_eq!(
            loop_.daily_due_epoch_ms,
            Some(epoch(today(), 8, 0)),
            "初始设置: 今日 08:00"
        );

        env.prefs.set_daily_reminder_time("06:30");
        loop_.recalc_due_targets(&clock, &env);
        assert_eq!(
            loop_.daily_due_epoch_ms,
            Some(epoch(today() + chrono::Duration::days(1), 6, 30)),
            "显式请求重算后应立即按新设置重新武装, 不必等旧 08:00 先触发一次"
        );
    }

    // ==================== 7) 连堂课免打扰 (批次 7 改为静音展示, 见下方注记) ====================
    #[test]
    fn back_to_back_classes_mute_next_before_class_notification() {
        let mut p = harness_prefs();
        p.set_before_class_enabled(true);
        // 第 2 节课前提醒窗口特意设大 (50 分钟), 让它落在第 1 节的上课区间
        // [08:00, 08:45) 内部 (第 2 节 08:55 起, 08:55-50min=08:05); 若按
        // 常规 10 分钟, 08:45 恰是第 1 节的 (半开区间) 结束点, 不落在区间内,
        // 测不出"连堂抑制"这个场景, 所以这条测试单独用更大的分钟数。
        p.set_before_class_minutes(50);
        p.set_class_dnd_enabled(true);
        let mut env = Harness {
            prefs: p,
            ledger: BTreeSet::new(),
        };
        let day = today().weekday().number_from_monday() as i32;
        let src = FakeSource {
            tables: vec![table(1, today() - chrono::Duration::days(7), 20)],
            by_day: Map::from([(day, vec![course(7, day, 1), course(8, day, 2)])]),
            denied_dates: BTreeSet::new(),
        };
        let mut sink = NoopSink::default();
        let mut loop_ = SchedulerLoop::new();

        let clock = TestClock::new(epoch(today(), 0, 6));
        loop_.tick(&clock, &mut env, &src, &mut sink, None, true);
        assert_eq!(loop_.pending_before_class_alarms(), 2);

        // 第 1 节 (08:00 起) 的课前提醒先到点 (08:00-50min=07:10), 此刻不在
        // 任何上课区间内, 应正常发出; 单独一次 tick 消费掉它, 避免跟第 2 节
        // 的到点混在同一次 `drain_due` 里, 干扰断言。
        clock.set(epoch(today(), 7, 15));
        let r0 = loop_.tick(&clock, &mut env, &src, &mut sink, None, true);
        assert_eq!(
            r0.before_class_sent,
            vec![crate::desktop::reminder::RC_BEFORE_CLASS_BASE + 7]
        );

        // 第 2 节 (08:55 起) 的课前提醒到点时刻: 08:55 - 50min = 08:05,
        // 此刻仍落在第 1 节 [08:00, 08:45) 内 —— 此断言依赖 `TimeTable`
        // 默认节次表 (DEFAULT_TIME_JSON) 节 1 = 08:00-08:45、节 2 = 08:55-09:40,
        // 与 `desktop_reminder_contract.rs` 的既有用例同一口径。
        clock.set(epoch(today(), 8, 5));
        let r = loop_.tick(&clock, &mut env, &src, &mut sink, None, true);
        assert!(
            !r.before_class_sent.is_empty() || !r.before_class_suppressed.is_empty(),
            "到点应该有一次判定 (发送或抑制)"
        );
        // 批次 7 核实并改正: 安卓免打扰不整条丢弃通知, 只是不响铃
        // (ClassDndScheduler.applyDnd :210-229, 两个渠道都没有 setBypassDnd,
        // CourseNotificationScheduler.kt:79-92); `dispatch` 现在对 DND 期间
        // 的通知改调 `sink.show_muted` 而不是整体返回 `None`, 所以
        // `before_class_sent` (对位 `dispatch` 返回 `Ok(true)`) 包含第 2 节,
        // `before_class_suppressed` 为空——"抑制"这个结果分支现在只对应
        // 业务门控拦截, 不再对应 DND。
        assert!(
            r.before_class_suppressed.is_empty(),
            "DND 不再是「业务门控拦截」分支, 第 2 节不应落进 before_class_suppressed"
        );
        assert_eq!(
            r.before_class_sent,
            vec![crate::desktop::reminder::RC_BEFORE_CLASS_BASE + 8]
        );
        assert_eq!(
            sink.shown.len(),
            1,
            "只有第 1 节经正常 show 落地 (不在任何上课区间内, 没有 DND)"
        );
        assert_eq!(
            sink.muted_shown.len(),
            1,
            "第 2 节经 show_muted 静音展示, 不是整条丢弃"
        );
    }
}
