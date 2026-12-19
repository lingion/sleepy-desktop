//! 交付 2: back 双击退出的时间源 — 开机起点单调毫秒。
//! 对位 android.os.SystemClock.elapsedRealtime() (含深睡时间):
//! - Linux: clock_gettime(CLOCK_BOOTTIME) (含 suspend, 对位 elapsedRealtime);
//! - Windows: GetTickCount64 (开机起点毫秒, 含睡眠);
//! - macOS: mach_absolute_time × timebase (发布目标是 Windows/Linux,
//!   macOS 本机只编译验证; mach_absolute_time 在 Apple 平台休眠期间停走,
//!   与 elapsedRealtime 有休眠语义差异, 已在报告记明, 不影响本机编译验证)。
//!   禁进程起点时钟: back.rs last_back_at_ms 初值 0 的基线缺陷在进程起点
//!   时钟下会让启动 2 秒内主页首击直接 Exit (见模块契约测试判别用例)。

use std::cell::Cell;

/// 开机起点单调毫秒时钟接缝 (测试注入假时钟)。
pub trait BootClock {
    fn now_ms(&self) -> u64;
}

/// 测试假时钟: 只随注入推进, 不读真实时间。
pub struct FakeBootClock {
    now: Cell<u64>,
}

impl FakeBootClock {
    pub fn new(start_ms: u64) -> Self {
        Self {
            now: Cell::new(start_ms),
        }
    }

    pub fn advance(&self, delta_ms: u64) {
        self.now.set(self.now.get().saturating_add(delta_ms));
    }

    pub fn set(&self, ms: u64) {
        self.now.set(ms);
    }
}

impl BootClock for FakeBootClock {
    fn now_ms(&self) -> u64 {
        self.now.get()
    }
}

/// 生产时钟: 平台开机起点单调毫秒。
pub struct SystemBootClock;

impl BootClock for SystemBootClock {
    #[cfg(target_os = "linux")]
    fn now_ms(&self) -> u64 {
        let mut ts = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: ts 是本函数栈上合法可写 timespec; CLOCK_BOOTTIME 恒有效。
        let rc = unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut ts) };
        assert_eq!(rc, 0, "clock_gettime(CLOCK_BOOTTIME) failed");
        (ts.tv_sec as u64)
            .saturating_mul(1000)
            .saturating_add(ts.tv_nsec as u64 / 1_000_000)
    }

    #[cfg(target_os = "windows")]
    fn now_ms(&self) -> u64 {
        // GetTickCount64: 系统启动以来的毫秒数 (含睡眠), u64 不回绕。
        extern "system" {
            fn GetTickCount64() -> u64;
        }
        // SAFETY: 无参系统调用, 无可变状态。
        unsafe { GetTickCount64() }
    }

    #[cfg(target_os = "macos")]
    fn now_ms(&self) -> u64 {
        extern "C" {
            fn mach_absolute_time() -> u64;
            fn mach_timebase_info(info: *mut MachTimebaseInfo) -> i32;
        }
        #[repr(C)]
        struct MachTimebaseInfo {
            numer: u32,
            denom: u32,
        }
        let mut info = MachTimebaseInfo { numer: 0, denom: 0 };
        // SAFETY: info 为栈上合法可写结构; 两调用无前置条件。
        let (ticks, rc) = unsafe { (mach_absolute_time(), mach_timebase_info(&mut info)) };
        assert_eq!(rc, 0, "mach_timebase_info failed");
        assert!(info.denom > 0, "mach timebase denom must be positive");
        // ticks × numer / denom = 纳秒; u128 中间量防溢出。
        let nanos = ticks as u128 * info.numer as u128 / info.denom as u128;
        (nanos / 1_000_000) as u64
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    fn now_ms(&self) -> u64 {
        compile_error!("SystemBootClock 未适配该平台 (发布目标 Windows/Linux)")
    }
}
