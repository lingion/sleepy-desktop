//! 交付 7②: AlarmPort 真实定时器 (对位 AlarmManager.setExactAndAllowWhileIdle
//! 的单发语义; requestCode 同码 set 原地覆盖, cancel 撤账 — 与 desktop-1
//! FakeAlarmPort 契约一致)。决策核心 AlarmRegistry 纯内存可测;
//! TimerAlarmPort 每槽一条 sleep-until 线程: 醒来按代号验证再触发,
//! 覆盖/撤销后旧线程静默退出; 未到点 (墙钟回拨/休眠跳变) 重排续睡,
//! take_due 落空不退出循环 (修复轮 1 F1: 闹钟不得静默丢失)。
//! 进程内定时器, 进程退出即失 (安卓闹钟系统级持久 — 桌面重启由启动
//! resync 重排, 缺口记报告)。真实平台行为归 CI 冒烟。

use crate::desktop::reminder::{AlarmExtras, AlarmPort};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// 槽位: 代号 + 触发 epoch + extras。
#[derive(Debug, Clone)]
struct Slot {
    generation: u64,
    epoch_ms: i64,
    extras: AlarmExtras,
}

/// 闹钟账本决策核心 (纯内存, FakeAlarmPort 同语义)。
#[derive(Debug, Default)]
pub struct AlarmRegistry {
    slots: HashMap<i32, Slot>,
    next_generation: u64,
}

impl AlarmRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// 同码 set 原地覆盖: 换代并作废旧定时器, 返回新代号。
    pub fn set_exact(&mut self, request_code: i32, epoch_ms: i64, extras: &AlarmExtras) -> u64 {
        self.next_generation += 1;
        let generation = self.next_generation;
        self.slots.insert(
            request_code,
            Slot {
                generation,
                epoch_ms,
                extras: extras.clone(),
            },
        );
        generation
    }

    /// 撤账; 返回是否真有槽被撤 (幂等)。
    pub fn cancel(&mut self, request_code: i32) -> bool {
        self.slots.remove(&request_code).is_some()
    }

    /// 到点消费: 代号相符且 now >= epoch 才弹出 extras (单次触发语义)。
    pub fn take_due(
        &mut self,
        request_code: i32,
        generation: u64,
        now_ms: i64,
    ) -> Option<AlarmExtras> {
        let slot = self.slots.get(&request_code)?;
        if slot.generation != generation || now_ms < slot.epoch_ms {
            return None;
        }
        self.slots.remove(&request_code).map(|s| s.extras)
    }

    /// 槽位快照 (代号, 触发 epoch); 无槽 None。调度决策注入用。
    pub fn peek(&self, request_code: i32) -> Option<(u64, i64)> {
        self.slots
            .get(&request_code)
            .map(|s| (s.generation, s.epoch_ms))
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }
}

type FireCallback = Arc<dyn Fn(i32, AlarmExtras) + Send + Sync + 'static>;

/// 调度线程醒来后的决策 (修复轮 1 F1: 落空不得静默退出)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeDecision {
    /// 到点: 尝试触发。
    Fire,
    /// 未到点 (含墙钟回拨): 重排休眠毫秒数, 循环存活。
    Sleep(u64),
    /// 撤账或换代: 线程退出 (仅此两种退出路径)。
    Exit,
}

/// 醒来决策纯函数 (注入 now/slot 快照, 假时钟可测回拨与休眠跳变)。
pub fn wake_decision(now_ms: i64, slot: Option<(u64, i64)>, generation: u64) -> WakeDecision {
    match slot {
        None => WakeDecision::Exit,
        Some((g, _)) if g != generation => WakeDecision::Exit,
        Some((_, epoch_ms)) if now_ms >= epoch_ms => WakeDecision::Fire,
        Some((_, epoch_ms)) => WakeDecision::Sleep((epoch_ms - now_ms).max(1) as u64),
    }
}

/// 真实定时器 AlarmPort: 每槽一条 sleep-until 线程, 醒来循环重判:
/// Fire→take_due 落空 (墙钟回拨) 回环重排 Sleep; 仅撤账/换代退出。
/// 线程休眠期间系统休眠时本进程定时器挂起, 恢复后晚醒补触发
/// (now>=epoch 必 Fire, 跳变不丢); 真实休眠行为归 CI 冒烟。
/// on_fire 在定时器线程回调 (宿主转发到主循环/通知层, 线程亲和由宿主承担)。
pub struct TimerAlarmPort {
    registry: Arc<Mutex<AlarmRegistry>>,
    on_fire: FireCallback,
}

impl TimerAlarmPort {
    pub fn new(on_fire: impl Fn(i32, AlarmExtras) + Send + Sync + 'static) -> Self {
        Self {
            registry: Arc::new(Mutex::new(AlarmRegistry::new())),
            on_fire: Arc::new(on_fire),
        }
    }
}

impl AlarmPort for TimerAlarmPort {
    fn set_exact(&mut self, request_code: i32, epoch_ms: i64, extras: &AlarmExtras) {
        let generation = {
            let mut reg = self.registry.lock().expect("alarm registry poisoned");
            reg.set_exact(request_code, epoch_ms, extras)
        };
        let registry = Arc::clone(&self.registry);
        let on_fire = Arc::clone(&self.on_fire);
        std::thread::spawn(move || {
            // sleep-until 循环: 每觉醒来重判, 未到点重排 (墙钟回拨/跳变),
            // 落空不退出; 仅撤账/换代退出 (修复轮 1 F1)。
            let mut sleep_ms = {
                let now = chrono::Local::now().timestamp_millis();
                (epoch_ms - now).max(0) as u64
            };
            loop {
                if sleep_ms > 0 {
                    std::thread::sleep(std::time::Duration::from_millis(sleep_ms));
                }
                let fired = {
                    let mut reg = registry.lock().expect("alarm registry poisoned");
                    let now = chrono::Local::now().timestamp_millis();
                    match wake_decision(now, reg.peek(request_code), generation) {
                        WakeDecision::Exit => break,
                        WakeDecision::Sleep(ms) => {
                            sleep_ms = ms;
                            continue;
                        }
                        WakeDecision::Fire => reg.take_due(request_code, generation, now),
                    }
                };
                match fired {
                    Some(extras) => {
                        on_fire(request_code, extras);
                        break; // 单次触发完成
                    }
                    // Fire 判定与 take_due 之间墙钟回拨: 落空回环重判,
                    // 槽仍在账上, 下一轮 Sleep 重排, 闹钟不丢。
                    None => sleep_ms = 0,
                }
            }
        });
    }

    fn cancel(&mut self, request_code: i32) {
        let mut reg = self.registry.lock().expect("alarm registry poisoned");
        reg.cancel(request_code);
    }
}
