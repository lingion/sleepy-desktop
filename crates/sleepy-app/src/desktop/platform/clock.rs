//! 生产 Clock: chrono::Local 本地时区语义 (对位 Android AppClock business
//! zone Asia/Shanghai 的机器本地时区对位)。DST/午夜计算由 chrono Local 承担。
//! 契约锁: LocalClock 注入固定偏移时区, 与生产同一代码路径 (zone 泛型)。

use crate::desktop::reminder::Clock;
use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, TimeZone};

/// 生产时钟: 机器本地时区。
#[derive(Debug, Clone, Copy, Default)]
pub struct ProductionClock;

impl ProductionClock {
    pub fn new() -> Self {
        Self
    }
}

impl Clock for ProductionClock {
    fn now_epoch_ms(&self) -> i64 {
        Local::now().timestamp_millis()
    }

    fn today(&self) -> NaiveDate {
        Local::now().date_naive()
    }

    /// 必须覆写: trait 默认按 UTC 反推, 生产漏覆写三路提醒偏时区。
    fn now_local(&self) -> NaiveDateTime {
        Local::now().naive_local()
    }

    /// 本地 naive → epoch: 本地时区解算 (DST 歧义取最早, 无解回落 None → panic
    /// 与安卓 LocalDateTime.atZone 对不存在时刻自动前移不同, 见报告缺口)。
    fn epoch_ms_of(&self, local: NaiveDateTime) -> i64 {
        local_to_epoch(&Local, local)
    }
}

/// 固定偏移时区时钟 (契约测试注入; epoch 由调用方注入, 不读真实时间)。
/// 与生产共用同一 zone 泛型实现, 保证测的就是生产路径。
#[derive(Debug, Clone, Copy)]
pub struct LocalClock<Tz: TimeZone> {
    zone: Tz,
    now_epoch_ms: i64,
}

impl<Tz: TimeZone> LocalClock<Tz> {
    pub fn new(zone: Tz, now_epoch_ms: i64) -> Self {
        Self { zone, now_epoch_ms }
    }
}

impl<Tz: TimeZone> Clock for LocalClock<Tz> {
    fn now_epoch_ms(&self) -> i64 {
        self.now_epoch_ms
    }

    fn today(&self) -> NaiveDate {
        self.now_local().date()
    }

    fn now_local(&self) -> NaiveDateTime {
        DateTime::from_timestamp_millis(self.now_epoch_ms)
            .expect("injected epoch out of range")
            .with_timezone(&self.zone)
            .naive_local()
    }

    fn epoch_ms_of(&self, local: NaiveDateTime) -> i64 {
        local_to_epoch(&self.zone, local)
    }
}

/// zone 泛型单点: naive local → epoch ms。LocalResult 单值直取;
/// Ambiguous (DST 回拨重播) 取最早 (安卓 atZone 同语义取前偏移);
/// None (DST 前跳空洞) 取下一有效偏移 (安卓 atZone 自动前移对位)。
fn local_to_epoch<Tz: TimeZone>(zone: &Tz, local: NaiveDateTime) -> i64 {
    match zone.from_local_datetime(&local) {
        chrono::LocalResult::Single(dt) => dt.timestamp_millis(),
        chrono::LocalResult::Ambiguous(earliest, _) => earliest.timestamp_millis(),
        chrono::LocalResult::None => {
            // 空洞 (如 02:30 不存在): 每分钟前移直到有效, 上限 180 分钟
            // (DST 跳空最大 2 小时级)。超出为时钟数据异常, panic 不静默。
            for minutes in 1..=180 {
                if let chrono::LocalResult::Single(dt) =
                    zone.from_local_datetime(&(local + chrono::Duration::minutes(minutes)))
                {
                    return dt.timestamp_millis();
                }
            }
            panic!("local datetime never resolves in zone within 180 minutes: {local}")
        }
    }
}
