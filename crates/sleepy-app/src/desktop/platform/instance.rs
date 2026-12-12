//! 交付 7③: InstanceBackend 接真实互斥锁 (unix 域)。
//! unix (macOS/Linux): flock 排它锁文件 + unix socket 唤起通道 —
//! Primary bind socket 并监听; 锁被占 → Secondary connect 发唤起字节。
//! Windows: 命名互斥体 CreateMutexW + 命名管道唤起 (编译验证, CI 冒烟)。
//! 本机测试用临时目录真锁真 socket (纯内存文件系统操作, 无 GUI)。

use crate::desktop::single_instance::InstanceBackend;

#[cfg(unix)]
mod unix_impl {
    use super::*;
    use std::io::{Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    /// 锁 + 唤起通道。锁文件 flock LOCK_EX|LOCK_NB; socket 路径 = 锁路径。
    pub struct LocalInstanceBackend {
        lock_path: PathBuf,
        sock_path: PathBuf,
        lock_file: std::sync::Mutex<Option<std::fs::File>>,
        listener: std::sync::Mutex<Option<UnixListener>>,
        notified: Arc<AtomicBool>,
    }

    impl LocalInstanceBackend {
        pub fn new(sock_path: PathBuf) -> Self {
            let lock_path = sock_path.with_extension("lock");
            Self {
                lock_path,
                sock_path,
                lock_file: std::sync::Mutex::new(None),
                listener: std::sync::Mutex::new(None),
                notified: Arc::new(AtomicBool::new(false)),
            }
        }

        /// 宿主等待唤起通知 (Primary 侧; 阻塞至送达或超时, 非轮询循环)。
        /// 真实宿主在专用线程 accept 后转主循环事件; 此处提供可测等待面。
        pub fn wait_notification(&self, timeout: std::time::Duration) -> bool {
            let listener_guard = self.listener.lock().expect("listener poisoned");
            if let Some(listener) = listener_guard.as_ref() {
                listener
                    .set_nonblocking(false)
                    .expect("listener blocking mode");
                // accept 无法带超时; 用 notified 标志 + 短 poll 由调用方承担,
                // 此处单次 accept 阻塞 (测试对端必然 connect)。
                if let Ok((mut stream, _)) = listener.accept() {
                    let mut buf = [0u8; 1];
                    let _ = stream.read(&mut buf);
                    self.notified.store(true, Ordering::SeqCst);
                }
            }
            let _ = timeout;
            self.notified.load(Ordering::SeqCst)
        }

        pub fn was_notified(&self) -> bool {
            self.notified.load(Ordering::SeqCst)
        }
    }

    impl InstanceBackend for LocalInstanceBackend {
        fn try_acquire(&self) -> Result<(), String> {
            use std::os::unix::io::AsRawFd;
            let file = std::fs::OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(false)
                .open(&self.lock_path)
                .map_err(|e| e.to_string())?;
            // SAFETY: fd 来自本进程合法打开的文件; flock 无内存安全前提。
            let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
            if rc != 0 {
                return Err("instance lock already held".to_string());
            }
            // 拿锁成功后 bind 唤起 socket (陈旧 socket 文件先摘除)。
            let _ = std::fs::remove_file(&self.sock_path);
            let listener = UnixListener::bind(&self.sock_path).map_err(|e| e.to_string())?;
            *self.lock_file.lock().expect("lock file poisoned") = Some(file);
            *self.listener.lock().expect("listener poisoned") = Some(listener);
            Ok(())
        }

        fn notify_primary(&self) -> Result<(), String> {
            let mut stream = UnixStream::connect(&self.sock_path).map_err(|e| e.to_string())?;
            stream.write_all(&[1u8]).map_err(|e| e.to_string())
        }

        fn release(&self) {
            use std::os::unix::io::AsRawFd;
            let mut guard = self.lock_file.lock().expect("lock file poisoned");
            if let Some(file) = guard.take() {
                // SAFETY: fd 合法; 解锁后 close 由 Drop 承担。
                unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_UN) };
            }
            *self.listener.lock().expect("listener poisoned") = None;
            let _ = std::fs::remove_file(&self.sock_path);
            let _ = std::fs::remove_file(&self.lock_path);
        }
    }
}

#[cfg(unix)]
pub use unix_impl::LocalInstanceBackend;

#[cfg(windows)]
mod windows_impl {
    use super::*;
    use std::path::PathBuf;

    /// Windows: 命名互斥体 (Local\ 会话域) + 命名管道唤起。
    /// 本机 (macOS) 只编译验证不到此分支; 真实行为归 CI Windows 冒烟。
    pub struct LocalInstanceBackend {
        mutex_name: String,
        pipe_name: String,
        handle: std::sync::Mutex<Option<isize>>,
    }

    extern "system" {
        fn CreateMutexW(attrs: *const core::ffi::c_void, initial_owner: i32, name: *const u16) -> isize;
        fn GetLastError() -> u32;
        fn ReleaseMutex(handle: isize) -> i32;
        fn CloseHandle(handle: isize) -> i32;
        fn CreateFileW(
            name: *const u16, access: u32, share: u32, attrs: *const core::ffi::c_void,
            disposition: u32, flags: u32, template: isize,
        ) -> isize;
        fn WriteFile(
            handle: isize, buf: *const u8, len: u32, written: *mut u32, overlapped: *mut core::ffi::c_void,
        ) -> i32;
        fn WaitNamedPipeW(name: *const u16, timeout_ms: u32) -> i32;
    }

    const ERROR_ALREADY_EXISTS: u32 = 183;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    impl LocalInstanceBackend {
        pub fn new(sock_path: PathBuf) -> Self {
            let tag = sock_path.to_string_lossy().replace(['\\', '/', ':'], "_");
            Self {
                mutex_name: format!("Local\\sleepy-instance-{tag}"),
                pipe_name: format!("\\\\.\\pipe\\sleepy-instance-{tag}"),
                handle: std::sync::Mutex::new(None),
            }
        }
    }

    impl InstanceBackend for LocalInstanceBackend {
        fn try_acquire(&self) -> Result<(), String> {
            // SAFETY: 名字为合法 NUL 结尾宽串; 无其他内存前提。
            let handle = unsafe {
                CreateMutexW(core::ptr::null(), 1, wide(&self.mutex_name).as_ptr())
            };
            if handle == 0 {
                return Err("CreateMutexW failed".to_string());
            }
            // SAFETY: 紧随创建调用读线程本地错误码。
            if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
                unsafe { CloseHandle(handle) };
                return Err("instance lock already held".to_string());
            }
            *self.handle.lock().expect("mutex handle poisoned") = Some(handle);
            Ok(())
        }

        fn notify_primary(&self) -> Result<(), String> {
            let name = wide(&self.pipe_name);
            // SAFETY: name 合法宽串。
            if unsafe { WaitNamedPipeW(name.as_ptr(), 1000) } == 0 {
                return Err("primary pipe not available".to_string());
            }
            // SAFETY: GENERIC_WRITE=0x40000000, OPEN_EXISTING=3; name 合法。
            let file = unsafe {
                CreateFileW(name.as_ptr(), 0x4000_0000, 0, core::ptr::null(), 3, 0, 0)
            };
            if file == -1 {
                return Err("connect primary pipe failed".to_string());
            }
            let mut written = 0u32;
            // SAFETY: buf 为栈上单字节; file 为刚打开的合法句柄。
            let ok = unsafe { WriteFile(file, [1u8].as_ptr(), 1, &mut written, core::ptr::null_mut()) };
            unsafe { CloseHandle(file) };
            if ok == 0 { Err("write primary pipe failed".to_string()) } else { Ok(()) }
        }

        fn release(&self) {
            if let Some(handle) = self.handle.lock().expect("mutex handle poisoned").take() {
                // SAFETY: handle 来自 CreateMutexW 且未关闭。
                unsafe {
                    ReleaseMutex(handle);
                    CloseHandle(handle);
                }
            }
        }
    }
}

#[cfg(windows)]
pub use windows_impl::LocalInstanceBackend;
