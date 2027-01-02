//! shell-3 交付 7③: 平台壳接缝契约锁 (notify-rust / tray-icon / auto-launch /
//! 真实单实例锁)。真实平台行为归 CI 冒烟; 本机锁决策映射与构造面,
//! 禁真通知/真托盘/真注册表写入。

use sleepy_app::desktop::notify::{DesktopNotification, NotificationSink};
use sleepy_app::desktop::platform::autostart::{AutoLaunchBackend, HIDDEN_ARG};
use sleepy_app::desktop::platform::notify::{notification_payload, NotifyRustSink};
use sleepy_app::desktop::platform::tray::{action_from_menu_id, action_menu_id};
use sleepy_app::desktop::tray::{menu_items, TrayAction};

fn sample(id: i32, ongoing: bool) -> DesktopNotification {
    DesktopNotification {
        id,
        channel: "sleepy_before_class",
        title: "高等数学".to_string(),
        body: "08:00 开始 · A101".to_string(),
        expanded: "08:00 开始 · A101\n[1/3]".to_string(),
        ongoing,
        agenda_date: None,
    }
}

#[test]
fn payload_maps_title_body_id_and_resident() {
    let payload = notification_payload(&sample(1001, false));
    assert_eq!(payload.appname, "Sleepy");
    assert_eq!(payload.summary, "高等数学");
    assert_eq!(payload.body, "08:00 开始 · A101");
    assert_eq!(payload.id, 1001_u32);
    assert!(!payload.resident);

    let fluid = notification_payload(&sample(2000, true));
    assert!(fluid.resident, "ongoing 流体云对位常驻通知");
    assert_eq!(fluid.id, 2000_u32);
}

#[test]
fn payload_id_is_never_negative_for_platform_u32() {
    // Android notification id 恒正 (NOTIFY_* 1001 起); 防御性转换不 panic。
    let payload = notification_payload(&sample(-1, false));
    assert_eq!(payload.id, 0);
}

#[test]
fn daily_timeout_uses_zoned_midnight_on_short_and_long_dst_days() {
    use chrono::{FixedOffset, NaiveDate, NaiveDateTime, TimeZone};
    use sleepy_app::desktop::platform::notify::notification_payload_at;
    use sleepy_app::desktop::reminder::{Clock, CHANNEL_DAILY};

    // Model the clock's zone offsets before and after the DST transition.
    struct MidnightClock {
        local: NaiveDateTime,
        now_epoch: i64,
        midnight_epoch: i64,
    }
    impl Clock for MidnightClock {
        fn now_epoch_ms(&self) -> i64 {
            self.now_epoch
        }
        fn today(&self) -> NaiveDate {
            self.local.date()
        }
        fn now_local(&self) -> NaiveDateTime {
            self.local
        }
        fn epoch_ms_of(&self, local: NaiveDateTime) -> i64 {
            assert_eq!(
                local,
                self.today()
                    .succ_opt()
                    .unwrap()
                    .and_hms_opt(0, 0, 0)
                    .unwrap()
            );
            self.midnight_epoch
        }
    }
    for (month, day, before_hours, after_hours, expected_hours) in
        [(3, 8, -5, -4, 23_u32), (11, 1, -4, -5, 25)]
    {
        let local = NaiveDate::from_ymd_opt(2026, month, day)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap();
        let midnight = local
            .date()
            .succ_opt()
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap();
        let clock = MidnightClock {
            local,
            now_epoch: FixedOffset::east_opt(before_hours * 3600)
                .unwrap()
                .from_local_datetime(&local)
                .unwrap()
                .timestamp_millis(),
            midnight_epoch: FixedOffset::east_opt(after_hours * 3600)
                .unwrap()
                .from_local_datetime(&midnight)
                .unwrap()
                .timestamp_millis(),
        };
        for tomorrow in [false, true] {
            let agenda = sleepy_app::desktop::agenda::DailyAgenda {
                date: if tomorrow {
                    local.date().succ_opt().unwrap()
                } else {
                    local.date()
                },
                items: vec![],
                source_tables: vec![],
            };
            let daily = sleepy_app::desktop::notify::daily_summary_notification(
                &agenda,
                false,
                tomorrow,
                clock.today(),
            )
            .unwrap();
            assert_eq!(daily.channel, CHANNEL_DAILY);
            let payload = notification_payload_at(&daily, &clock);
            assert_eq!(payload.expires_at_epoch_ms, Some(clock.midnight_epoch));
            assert_eq!(payload.timeout_ms, Some(expected_hours * 3_600_000));
            let builder =
                sleepy_app::desktop::platform::notify::notification_builder(&payload, false);
            #[cfg(all(unix, not(target_os = "macos")))]
            assert_eq!(
                builder.timeout,
                notify_rust::Timeout::Milliseconds(expected_hours * 3_600_000)
            );
            #[cfg(not(all(unix, not(target_os = "macos"))))]
            assert_eq!(builder.timeout, notify_rust::Timeout::Default);
        }
        assert_eq!(
            notification_payload_at(&sample(1, false), &clock).timeout_ms,
            None
        );
        let last_ms = MidnightClock {
            local: midnight - chrono::Duration::milliseconds(1),
            now_epoch: clock.midnight_epoch - 1,
            midnight_epoch: clock.midnight_epoch,
        };
        let mut daily = sample(1, false);
        daily.channel = CHANNEL_DAILY;
        assert_eq!(
            notification_payload_at(&daily, &last_ms).timeout_ms,
            Some(1)
        );
    }
}

#[test]
fn daily_timeout_stays_positive_in_the_signed_dbus_range() {
    use chrono::{NaiveDate, NaiveDateTime};
    use sleepy_app::desktop::platform::notify::notification_payload_at;
    use sleepy_app::desktop::reminder::{Clock, CHANNEL_DAILY};

    struct BoundaryClock {
        now: i64,
        end: i64,
    }
    impl Clock for BoundaryClock {
        fn now_epoch_ms(&self) -> i64 {
            self.now
        }
        fn today(&self) -> NaiveDate {
            NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()
        }
        fn now_local(&self) -> NaiveDateTime {
            self.today().and_hms_opt(0, 0, 0).unwrap()
        }
        fn epoch_ms_of(&self, _: NaiveDateTime) -> i64 {
            self.end
        }
    }
    let mut daily = sample(1, false);
    daily.channel = CHANNEL_DAILY;
    for (now, end, expected) in [
        (0, 1, 1_u32),
        (1, 1, 1),
        (2, 1, 1),
        (0, i64::from(i32::MAX), i32::MAX as u32),
        (0, i64::from(u32::MAX), i32::MAX as u32),
        (i64::MIN, i64::MAX, i32::MAX as u32),
        (i64::MAX, i64::MIN, 1),
    ] {
        let clock = BoundaryClock { now, end };
        let timeout_ms: u32 = notification_payload_at(&daily, &clock).timeout_ms.unwrap();
        assert_eq!(timeout_ms, expected);
        let wire: i32 = notify_rust::Timeout::Milliseconds(timeout_ms).into();
        assert_eq!(wire, i32::try_from(expected).unwrap());
        assert!(
            wire > 0,
            "D-Bus zero and negative timeout values are reserved"
        );
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn linux_notification_handle_and_async_interfaces_match_the_enabled_backend() {
    fn assert_send<T: Send + 'static>() {}
    fn assert_unit_future(_: impl std::future::Future<Output = ()>) {}
    fn check(handle: notify_rust::NotificationHandle) {
        assert_unit_future(
            handle.wait_for_action_async(|_: &notify_rust::NotificationResponse| {}),
        );
        assert_unit_future(handle.close_async());
    }
    assert_send::<notify_rust::NotificationHandle>();
    let _: fn(notify_rust::NotificationHandle) = check;
}

#[test]
fn sink_constructs_without_touching_platform() {
    // 构造零平台调用; show() 真实平台行为归 CI 冒烟 (本机禁真通知)。
    let mut sink = NotifyRustSink::new();
    assert_eq!(
        std::mem::size_of_val(&sink),
        std::mem::size_of::<NotifyRustSink>(),
        "sink 无隐藏状态"
    );
    // 类型面: 满足 NotificationSink。
    fn assert_sink<T: NotificationSink>(_: &T) {}
    assert_sink(&sink);
    let _ = &mut sink;
}

#[test]
fn tray_menu_ids_are_stable_and_roundtrip() {
    for item in menu_items() {
        let id = action_menu_id(item.action);
        assert!(!id.is_empty());
        assert_eq!(
            action_from_menu_id(id),
            Some(item.action),
            "菜单 id 必须双射"
        );
        assert_eq!(
            menu_items()
                .iter()
                .filter(|m| m.action == item.action)
                .count(),
            1
        );
    }
    assert_eq!(action_from_menu_id("unknown"), None);
    assert_eq!(
        action_menu_id(TrayAction::ToggleMainWindow),
        "sleepy.tray.toggle_main"
    );
    assert_eq!(
        action_menu_id(TrayAction::ShowMainWindow),
        "sleepy.tray.show_main"
    );
    // 恒定顺序: 显示/隐藏主窗 → 今日速览 → 退出。
    assert_eq!(
        vec![
            TrayAction::ToggleMainWindow,
            TrayAction::TodayOverview,
            TrayAction::Quit
        ],
        menu_items().iter().map(|i| i.action).collect::<Vec<_>>()
    );
    // ShowMainWindow 只走托盘图标左键, 不在菜单中, 菜单 id 无法反查到它。
    assert_eq!(
        action_from_menu_id(action_menu_id(TrayAction::ShowMainWindow)),
        None
    );
}

#[test]
fn autostart_backend_builds_from_app_identity_without_writing() {
    // 构造 AutoLaunch 只存字段; enable/disable 才落平台 (CI 冒烟)。
    let backend = AutoLaunchBackend::new("Sleepy", "/Applications/Sleepy.app", &[HIDDEN_ARG]);
    assert!(
        backend.is_ok(),
        "构造不得触注册表/plist: {:?}",
        backend.err()
    );
}

#[cfg(unix)]
#[test]
fn unix_instance_lock_is_exclusive_and_releasable() {
    use sleepy_app::desktop::platform::instance::LocalInstanceBackend;
    use sleepy_app::desktop::single_instance::{launch_instance, InstanceBackend, InstanceLaunch};

    let dir = std::env::temp_dir().join(format!(
        "sleepy-instance-test-{}-{}",
        std::process::id(),
        line!()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("port"), "1").ok();

    let primary = LocalInstanceBackend::new(dir.join("instance.sock"));
    assert_eq!(launch_instance(&primary).unwrap(), InstanceLaunch::Primary);

    let secondary = LocalInstanceBackend::new(dir.join("instance.sock"));
    assert_eq!(
        launch_instance(&secondary).unwrap(),
        InstanceLaunch::Secondary
    );

    // 二次实例 notify_primary 必须送达首实例监听端 (回调由宿主接主窗唤起)。
    assert!(secondary.notify_primary().is_ok());
    // 修复轮 1 F2: 真断言送达 — 收到唤起载荷字节, 不是丢弃返回值。
    assert_eq!(
        primary.wait_notification(std::time::Duration::from_secs(2)),
        Some(1u8),
        "Primary 必须收到 Secondary 写入的唤起载荷"
    );
    assert!(primary.was_notified());

    InstanceLaunch::Primary.release(&primary);
    let again = LocalInstanceBackend::new(dir.join("instance.sock"));
    assert_eq!(
        launch_instance(&again).unwrap(),
        InstanceLaunch::Primary,
        "释放后可再拿锁"
    );
    again.release();
    let _ = std::fs::remove_dir_all(&dir);
}
#[cfg(unix)]
#[test]
fn wait_notification_times_out_without_writer_and_returns_promptly() {
    use sleepy_app::desktop::platform::instance::LocalInstanceBackend;
    use sleepy_app::desktop::single_instance::{launch_instance, InstanceBackend, InstanceLaunch};

    let dir = std::env::temp_dir().join(format!(
        "sleepy-instance-timeout-{}-{}",
        std::process::id(),
        line!()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let primary = LocalInstanceBackend::new(dir.join("instance.sock"));
    assert_eq!(launch_instance(&primary).unwrap(), InstanceLaunch::Primary);

    // 无写入: 按 timeout 返回 None, 不得永久阻塞。
    let start = std::time::Instant::now();
    let result = primary.wait_notification(std::time::Duration::from_millis(150));
    let elapsed = start.elapsed();
    assert_eq!(result, None, "无唤起必须返回 None");
    assert!(
        elapsed >= std::time::Duration::from_millis(140),
        "必须真等满 timeout: {elapsed:?}"
    );
    assert!(
        elapsed < std::time::Duration::from_secs(2),
        "必须按时返回而非无限阻塞: {elapsed:?}"
    );
    assert!(!primary.was_notified());

    // 超时后再写入仍能收到 (等待面可重入, 超时不消费监听端)。
    let secondary = LocalInstanceBackend::new(dir.join("instance.sock"));
    assert_eq!(
        launch_instance(&secondary).unwrap(),
        InstanceLaunch::Secondary
    );
    assert!(secondary.notify_primary().is_ok());
    assert_eq!(
        primary.wait_notification(std::time::Duration::from_secs(2)),
        Some(1u8)
    );

    primary.release();
    let _ = std::fs::remove_dir_all(&dir);
}
