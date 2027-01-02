//! 批次 7 账本持久化重启契约 (plan_REMINDER_RUNTIME.md 第 271 行起)。
//! 对位安卓出处: `AndroidBeforeClassEnv.loadArmedCodes`/`saveArmedCodes`
//! (widget/notification/CourseNotificationScheduler.kt:501-509, 基线
//! b356e2349f2faa35fb760a9d76a66e573ba207dc) 持久化到独立 SharedPreferences
//! 文件 `sleepy_alarm_ledger`; 过期触发点处理见 :325
//! `if (epoch <= nowEpoch) return@forEach // 已过触发点(或恰好到点, 由当日接收器
//! 兜底)`。
//!
//! 用两个独立的 [`ProductionBeforeClassEnv`] 实例 (各自新建、只共享同一份落盘
//! 账本文件路径) 模拟"进程退出再启动": 第一个实例对位重启前的旧进程, 第二个
//! 实例对位重启后的新进程, 二者之间不传递任何内存状态, 只能通过磁盘上的账本
//! 文件通信, 与 `PollingAlarmPort` (scheduler_loop.rs) 进程内存状态在真实重启
//! 时清零的事实同构。

use chrono::{NaiveDate, TimeZone, Utc};
use sleepy_app::desktop::reminder::{
    resync_before_class, AlarmExtras, AlarmPort, BeforeClassEnv, CoursesSource,
    RC_BEFORE_CLASS_BASE,
};
use sleepy_app::desktop::reminder_runtime::alarm_port::ProductionBeforeClassEnv;
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const FIXED_TODAY: (i32, u32, u32) = (2026, 10, 7); // 星期三

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(FIXED_TODAY.0, FIXED_TODAY.1, FIXED_TODAY.2).unwrap()
}

fn epoch(date: NaiveDate, h: u32, m: u32) -> i64 {
    Utc.from_utc_datetime(&date.and_hms_opt(h, m, 0).unwrap())
        .timestamp_millis()
}

#[derive(Clone)]
struct FixedClock {
    now: i64,
    today: NaiveDate,
}

impl sleepy_app::desktop::reminder::Clock for FixedClock {
    fn now_epoch_ms(&self) -> i64 {
        self.now
    }
    fn today(&self) -> NaiveDate {
        self.today
    }
}

/// PendingIntent 语义替身: 同 requestCode 重复 set 原地覆盖; cancel 记痕; 另外
/// 记录每个 code 累计被 `set_exact` 的次数, 用于断言"没到点的那门课重启后只被
/// 重新武装一次, 没有被重复触发/重复发送的迹象"。
#[derive(Default)]
struct FakeAlarmPort {
    armed: BTreeMap<i32, i64>,
    set_calls: BTreeMap<i32, usize>,
    cancels: Vec<i32>,
}

impl AlarmPort for FakeAlarmPort {
    fn set_exact(&mut self, request_code: i32, epoch_ms: i64, _extras: &AlarmExtras) {
        self.armed.insert(request_code, epoch_ms);
        *self.set_calls.entry(request_code).or_insert(0) += 1;
    }
    fn cancel(&mut self, request_code: i32) {
        self.cancels.push(request_code);
        self.armed.remove(&request_code);
    }
}

fn table(id: i64) -> TimeTable {
    TimeTable {
        id,
        name: "t".into(),
        start_date: "2026-09-01".to_string(),
        max_week: 20,
        reminder_enabled: true,
        time_json: "[]".to_string(),
        ..TimeTable::default()
    }
}

/// own_time 课程, 绕开作息表节次解析, 与 `dnd_runtime.rs` 既有单测同风格。
fn own_time_course(id: i64, day: i32, start: &str, end: &str) -> Course {
    Course {
        id,
        group_id: format!("g{id}"),
        table_id: 1,
        course_name: format!("课{id}"),
        teacher: "师".into(),
        room: "101".into(),
        day,
        start_node: 1,
        step: 1,
        start_week: 1,
        end_week: 20,
        own_time: true,
        start_time: start.into(),
        end_time: end.into(),
        ..Course::default()
    }
}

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

fn tempdir() -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let base = std::env::temp_dir().join(format!(
        "sleepy-alarm-ledger-restart-test-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        seq
    ));
    // Windows 系统时钟粒度约 100ns, 同进程并行测试可能撞名; create_dir (非
    // create_dir_all) 撞名时直接报错, 而不是悄悄共用已存在的目录。
    std::fs::create_dir(&base).unwrap();
    base
}

fn env_at(path: &Path) -> ProductionBeforeClassEnv<JsonFilePrefs> {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    prefs.set_reminder_enabled(true);
    prefs.set_before_class_enabled(true);
    prefs.set_before_class_minutes(10);
    ProductionBeforeClassEnv::with_ledger_path(prefs, path.to_path_buf())
}

/// 周三两节课: 08:00 (课 1) 与 14:00 (课 2)。
fn two_course_source() -> FakeSource {
    FakeSource {
        tables: vec![table(1)],
        by_day: BTreeMap::from([(
            3,
            vec![
                own_time_course(1, 3, "08:00", "09:40"),
                own_time_course(2, 3, "14:00", "15:40"),
            ],
        )]),
    }
}

fn rc(course_id: i64) -> i32 {
    RC_BEFORE_CLASS_BASE.wrapping_add(course_id as i32)
}

/// 任务点名场景 1/2: 第一个实例在 07:00 (两节课都还没到点) 先 resync 排好两
/// 节课, 用移除 `FakeAlarmPort` 里课 1 的记录模拟"课 1 的课前提醒已经触发
/// 并消费过"; "重启"后第二个实例在 09:55 (课 1 的窗口 07:50 已过, 课 2 的
/// 窗口 13:50 还没到) 再 resync, 断言: 已经发过的课 1 不会被重新排 (对位
/// collect_table_slots :321-328
/// `if (epoch <= nowEpoch) return@forEach` 已过触发点整段跳过, reminder.rs
/// 同一判断在 :321-328), 没到点的课 2 必须被重新排上 (桌面 `PollingAlarmPort`
/// 进程内存清零后, 只能靠重启即重同步这条路径补回来)。
#[test]
fn restart_rearms_future_due_reminder_but_never_the_already_fired_one() {
    let dir = tempdir();
    let ledger_path = dir.join("sleepy_alarm_ledger.json");
    let src = two_course_source();

    // 第一个实例: 07:00 (两节课的课前窗口 07:50/13:50 都还没到) 先排一次,
    // 两节课的闹钟都进了第一个实例自己的 FakeAlarmPort (对位 PollingAlarmPort
    // 进程内存)。
    let mut first = env_at(&ledger_path);
    let mut first_port = FakeAlarmPort::default();
    resync_before_class(
        &FixedClock {
            now: epoch(today(), 7, 0),
            today: today(),
        },
        &mut first,
        &src,
        &mut first_port,
    );
    assert!(first_port.armed.contains_key(&rc(1)));
    assert!(first_port.armed.contains_key(&rc(2)));

    // 课 1 的课前提醒 (09:50 起算的课前窗口已经过去) 已经"到点触发并消费过"——
    // 用 09:55 这个时刻代表"课 1 的课前提醒本该在 09:50 前后响过了"; 不显式
    // 调用 dispatch, 只用 FakeAlarmPort 的 armed 表模拟 PollingAlarmPort 单次
    // 消费后从账本移除 (scheduler_loop.rs drain_due 语义), 验证重点在
    // resync 本身是否会在重启后把它重新排上。
    first_port.armed.remove(&rc(1));
    drop(first);
    drop(first_port);

    // "重启": 全新进程, 全新 FakeAlarmPort (内存清零), 全新 ProductionBeforeClassEnv
    // 实例, 唯一共享的是磁盘上的账本文件路径。当前时刻 09:55: 课 1 的提醒窗口
    // (08:00 - 10 分钟 = 07:50) 早已过去, 课 2 的提醒窗口 (14:00 - 10 分钟 =
    // 13:50) 还远未到。
    let mut second = env_at(&ledger_path);
    let mut second_port = FakeAlarmPort::default();
    resync_before_class(
        &FixedClock {
            now: epoch(today(), 9, 55),
            today: today(),
        },
        &mut second,
        &src,
        &mut second_port,
    );

    assert!(
        !second_port.armed.contains_key(&rc(1)),
        "已经过去触发点的课 1 重启后不得被重新排上 (安卓同一判断丢弃不补发, \
         CourseNotificationScheduler.kt:325)"
    );
    assert_eq!(
        second_port.set_calls.get(&rc(1)).copied().unwrap_or(0),
        0,
        "课 1 在新实例里一次都不应该被 set_exact, 不是「重新排上又立刻撤销」"
    );
    assert!(
        second_port.armed.contains_key(&rc(2)),
        "还没到点的课 2 重启后必须被重新排上, 不能因为进程内存清零就永久丢失"
    );
}

/// 任务点名场景 3: 关机期间错过的 (课前窗口已经过去但从未在任何实例里被
/// set_exact 过, 对位"设备关机一整段时间, 期间课前提醒该触发的时刻已经
/// 过去") 重启后按安卓同一处理方式——直接丢弃, 不补发一条"迟到的"提醒
/// (CourseNotificationScheduler.kt:325 `if (epoch <= nowEpoch) return@forEach`,
/// reminder.rs collect_table_slots 同一判断)。
#[test]
fn missed_while_off_is_dropped_not_backfilled_on_restart() {
    let dir = tempdir();
    let ledger_path = dir.join("sleepy_alarm_ledger.json");
    let src = two_course_source();

    // 全新进程直接在 09:55 启动 (对位"设备/应用在课 1 提醒窗口过去之后才
    // 第一次开机", 账本文件此前从未写过, 不存在), 没有任何旧进程先排过课 1。
    let mut env = env_at(&ledger_path);
    let mut port = FakeAlarmPort::default();
    resync_before_class(
        &FixedClock {
            now: epoch(today(), 9, 55),
            today: today(),
        },
        &mut env,
        &src,
        &mut port,
    );

    assert!(
        !port.armed.contains_key(&rc(1)),
        "错过的课 1 不补发一条迟到的提醒 (对位安卓 :325 丢弃不补发, 不是 \
         setExactAndAllowWhileIdle 那种「醒来后补一条」语义——那种语义只用于每日/\
         明日摘要与 00:05 重同步闹钟自身, 不适用于课前精确闹钟窗口收集)"
    );
    assert!(port.armed.contains_key(&rc(2)), "还没到点的课 2 正常排上");
}

/// 任务点名场景 4: 跨天后, 旧账本里的 code 若已经不在新窗口内, 必须在
/// 重启后第一次 resync 时被整体替换/清理掉, 不是无限累积。
#[test]
fn stale_codes_from_a_previous_day_are_cleaned_up_after_restart() {
    let dir = tempdir();
    let ledger_path = dir.join("sleepy_alarm_ledger.json");

    // 第一个实例: 只有课 1 (08:00), 09:00 排一次, 落盘账本只含 rc(1)。
    let mut first = env_at(&ledger_path);
    let mut first_port = FakeAlarmPort::default();
    let only_course_1 = FakeSource {
        tables: vec![table(1)],
        by_day: BTreeMap::from([(3, vec![own_time_course(1, 3, "08:00", "09:40")])]),
    };
    resync_before_class(
        &FixedClock {
            now: epoch(today(), 7, 0),
            today: today(),
        },
        &mut first,
        &only_course_1,
        &mut first_port,
    );
    assert_eq!(first.load_armed_codes(), [rc(1)].into_iter().collect());
    drop(first);

    // "重启"到第二天: 课 1 已经从课表里删掉 (对位"课表变了"), 课 2 的窗口还
    // 没到。新实例读到的落盘账本仍是昨天的 {rc(1)}, resync 必须把它清掉。
    let tomorrow = today() + chrono::Duration::days(1);
    let mut second = env_at(&ledger_path);
    let mut second_port = FakeAlarmPort::default();
    let only_course_2 = FakeSource {
        tables: vec![table(1)],
        by_day: BTreeMap::from([(4, vec![own_time_course(2, 4, "14:00", "15:40")])]),
    };
    resync_before_class(
        &FixedClock {
            now: epoch(tomorrow, 7, 0),
            today: tomorrow,
        },
        &mut second,
        &only_course_2,
        &mut second_port,
    );

    assert_eq!(
        second.load_armed_codes(),
        [rc(2)].into_iter().collect(),
        "跨天后落盘账本必须整体替换成本次窗口真正收集到的 code, 不保留昨天的旧 code"
    );
}

/// 任务点名场景 5: 账本文件损坏时按空记录处理, 不崩溃, resync 仍能正常完成
/// (等价于「首次启动, 从未排过任何闹钟」)。
#[test]
fn corrupt_ledger_file_is_treated_as_empty_and_does_not_crash_resync() {
    let dir = tempdir();
    let ledger_path = dir.join("sleepy_alarm_ledger.json");
    std::fs::write(&ledger_path, b"{ not json at all").unwrap();

    let mut env = env_at(&ledger_path);
    let mut port = FakeAlarmPort::default();
    let src = two_course_source();
    resync_before_class(
        &FixedClock {
            now: epoch(today(), 7, 0),
            today: today(),
        },
        &mut env,
        &src,
        &mut port,
    );

    assert!(port.armed.contains_key(&rc(1)));
    assert!(port.armed.contains_key(&rc(2)));
    // resync 之后损坏文件已被合法落盘覆盖。
    assert_eq!(env.load_armed_codes(), [rc(1), rc(2)].into_iter().collect());
}
