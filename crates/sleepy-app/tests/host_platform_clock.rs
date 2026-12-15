//! shell-3 交付 7①: 生产 Clock 本地时区契约锁。
//! desktop-1 审查 F3 高危: Clock trait 默认 now_local/today/epoch_ms_of 按
//! UTC 反推, 生产实现漏覆写 → 三路提醒 (daily/tomorrow/resync) 整体偏时区,
//! 且可编译无测试拦。本套注入固定偏移时区锁 epoch↔local 往返与三路 epoch。

use chrono::{NaiveDate, NaiveTime, TimeZone};
use sleepy_app::desktop::platform::clock::{LocalClock, ProductionClock};
use sleepy_app::desktop::reminder::{Clock, ReminderSchedule};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

/// 固定偏移 +8 (Asia/Shanghai 无 DST, 契约用固定偏移可复现)。
fn plus8() -> chrono::FixedOffset {
    chrono::FixedOffset::east_opt(8 * 3600).unwrap()
}

fn clock_at(epoch_ms: i64) -> LocalClock<chrono::FixedOffset> {
    LocalClock::new(plus8(), epoch_ms)
}

#[test]
fn epoch_to_local_uses_injected_zone_not_utc() {
    // 2026-12-12T16:00:00Z = 北京时间 2026-12-13T00:00:00。
    let epoch = chrono::Utc
        .with_ymd_and_hms(2026, 12, 12, 16, 0, 0)
        .unwrap()
        .timestamp_millis();
    let clock = clock_at(epoch);
    assert_eq!(
        clock.now_local(),
        NaiveDate::from_ymd_opt(2026, 12, 13)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap(),
        "UTC 午夜前 8 小时在北京已是次日零点"
    );
    assert_eq!(
        clock.today(),
        NaiveDate::from_ymd_opt(2026, 12, 13).unwrap()
    );
    assert_eq!(clock.now_epoch_ms(), epoch);
}

#[test]
fn local_to_epoch_roundtrips_in_fixed_offset_zone() {
    let local = NaiveDate::from_ymd_opt(2026, 12, 13)
        .unwrap()
        .and_hms_opt(7, 0, 0)
        .unwrap();
    let clock = clock_at(0);
    let epoch = clock.epoch_ms_of(local);
    // 北京 07:00 = UTC 前一日 23:00。
    let utc_expected = chrono::Utc
        .with_ymd_and_hms(2026, 12, 12, 23, 0, 0)
        .unwrap()
        .timestamp_millis();
    assert_eq!(epoch, utc_expected);
    // 往返: epoch → local 必须回原 local。
    let back = chrono::DateTime::from_timestamp_millis(epoch)
        .unwrap()
        .with_timezone(&plus8())
        .naive_local();
    assert_eq!(back, local);
}

#[test]
fn utc_default_trait_would_be_eight_hours_off_discriminator() {
    // 判别用例: 只实现 now_epoch_ms 的 UTC 默认 Clock 在同 epoch 下
    // now_local 偏 8 小时 — 证明覆写契约对漏覆写敏感, 不是恒真。
    struct UtcOnly(i64);
    impl Clock for UtcOnly {
        fn now_epoch_ms(&self) -> i64 {
            self.0
        }
        fn today(&self) -> NaiveDate {
            self.now_local().date()
        }
    }
    let epoch = chrono::Utc
        .with_ymd_and_hms(2026, 12, 12, 16, 0, 0)
        .unwrap()
        .timestamp_millis();
    let utc_only = UtcOnly(epoch);
    let local_clock = clock_at(epoch);
    assert_ne!(utc_only.now_local(), local_clock.now_local());
    assert_ne!(utc_only.today(), local_clock.today(), "跨午夜日界差一天");
    assert_eq!(
        (local_clock.now_local() - utc_only.now_local()).num_hours(),
        8
    );
}

#[test]
fn midnight_boundary_today_follows_local_zone() {
    // 本地 23:59:59.999 → 今天; +1ms 跨午夜 → 明天。
    let before_midnight = plus8()
        .with_ymd_and_hms(2026, 12, 12, 23, 59, 59)
        .unwrap()
        .timestamp_millis()
        + 999;
    let clock = clock_at(before_midnight);
    assert_eq!(
        clock.today(),
        NaiveDate::from_ymd_opt(2026, 12, 12).unwrap()
    );
    let clock_next = clock_at(before_midnight + 1);
    assert_eq!(
        clock_next.today(),
        NaiveDate::from_ymd_opt(2026, 12, 13).unwrap()
    );
}

#[test]
fn reminder_schedule_three_paths_use_local_zone_epochs() {
    // 三路提醒 epoch 全部按本地时区落: 北京 2026-12-13 06:00 (=UTC 12-12 22:00),
    // daily 07:00 未到 → 今天 07:00; tomorrow 22:00 未到 → 今天 22:00;
    // resync 00:05 已过 → 明天 00:05。
    let now_local = NaiveDate::from_ymd_opt(2026, 12, 13)
        .unwrap()
        .and_hms_opt(6, 0, 0)
        .unwrap();
    let epoch = plus8()
        .from_local_datetime(&now_local)
        .unwrap()
        .timestamp_millis();
    let clock = clock_at(epoch);
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    prefs.set_reminder_enabled(true);
    prefs.set_before_class_enabled(true);
    prefs.set_tomorrow_reminder_enabled(true); // 出厂 false, 三路都验需显式开
    let schedule = ReminderSchedule::compute(&clock, &prefs);
    let expect = |h: u32, m: u32, day: u32| {
        plus8()
            .with_ymd_and_hms(2026, 12, day, h, m, 0)
            .unwrap()
            .timestamp_millis()
    };
    assert_eq!(schedule.daily_next_epoch_ms, Some(expect(7, 0, 13)));
    assert_eq!(schedule.tomorrow_next_epoch_ms, Some(expect(22, 0, 13)));
    assert_eq!(schedule.resync_next_epoch_ms, Some(expect(0, 5, 14)));
}

#[test]
fn resync_boundary_equal_target_stays_today_in_local_zone() {
    // desktop-1 已锁缺陷保留: now == 00:05 仍排今天 (isAfter 严格)。
    let local = NaiveDate::from_ymd_opt(2026, 12, 13)
        .unwrap()
        .and_time(NaiveTime::from_hms_opt(0, 5, 0).unwrap());
    let epoch = plus8()
        .from_local_datetime(&local)
        .unwrap()
        .timestamp_millis();
    let clock = clock_at(epoch);
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    prefs.set_reminder_enabled(true);
    prefs.set_before_class_enabled(true);
    let schedule = ReminderSchedule::compute(&clock, &prefs);
    assert_eq!(schedule.resync_next_epoch_ms, Some(epoch));
}

#[test]
fn production_clock_constructs_and_agrees_with_system_zone() {
    // 生产 Clock (chrono::Local) 只验证构造与自洽往返, 不锁机器时区。
    let clock = ProductionClock::new();
    let now = clock.now_local();
    let epoch = clock.epoch_ms_of(now);
    // 秒级截断往返: now_local 含毫秒, epoch_ms_of 保毫秒, 应严格往返。
    assert_eq!(
        clock.epoch_ms_of(clock.now_local()) / 1000,
        clock.now_epoch_ms() / 1000
    );
    let _ = epoch;
    assert_eq!(clock.today(), clock.now_local().date());
}
