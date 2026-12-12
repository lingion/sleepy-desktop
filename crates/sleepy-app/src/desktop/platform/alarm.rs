//! 交付 7②: AlarmPort 真实定时器 (对位 AlarmManager.setExactAndAllowWhileIdle
//! 的单发语义; requestCode 同码 set 原地覆盖, cancel 撤账 — 与 desktop-1
//! FakeAlarmPort 契约一致)。决策核心 AlarmRegistry 纯内存可测;
//! TimerAlarmPort 每槽一条 sleep-until 线程 (单次唤醒不轮询, 禁等待循环),
//! 醒来按代号验证再触发: 覆盖/撤销后旧线程静默退出。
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
            Slot { generation, epoch_ms, extras: extras.clone() },
        );
        generation
    }

    /// 撤账; 返回是否真有槽被撤 (幂等)。
    pub fn cancel(&mut self, request_code: i32) -> bool {
        self.slots.remove(&request_code).is_some()
    }

    /// 到点消费: 代号相符且 now >= epoch 才弹出 extras (单次触发语义)。
    pub fn take_due(&mut self, request_code: i32, generation: u64, now_ms: i64) -> Option<AlarmExtras> {
        let slot = self.slots.get(&request_code)?;
        if slot.generation != generation || now_ms < slot.epoch_ms {
            return None;
        }
        self.slots.remove(&request_code).map(|s| s.extras)
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }
}

type FireCallback = Arc<dyn Fn(i32, AlarmExtras) + Send + Sync + 'static>;

/// 真实定时器 AlarmPort: 每槽一条 sleep-until 线程。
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
            // sleep-until 单发唤醒, 非轮询。
            let now = chrono::Local::now().timestamp_millis();
            if epoch_ms > now {
                std::thread::sleep(std::time::Duration::from_millis((epoch_ms - now) as u64));
            }
            let fired = {
                let mut reg = registry.lock().expect("alarm registry poisoned");
                reg.take_due(request_code, generation, chrono::Local::now().timestamp_millis())
            };
            if let Some(extras) = fired {
                on_fire(request_code, extras);
            }
        });
    }

    fn cancel(&mut self, request_code: i32) {
        let mut reg = self.registry.lock().expect("alarm registry poisoned");
        reg.cancel(request_code);
    }
}
