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

        /// 宿主等待唤起通知 (Primary 侧)。poll(POLLIN) 带真 timeout:
        /// 送达返回唤起载荷字节 Some(payload); 超时/无监听返回 None,
        /// 绝不永久阻塞 (修复轮 1 F2)。超时不消费监听端, 可重入等待。
        /// 真实宿主在专用线程等待后转主循环事件。
        pub fn wait_notification(&self, timeout: std::time::Duration) -> Option<u8> {
            use std::os::unix::io::AsRawFd;
            let listener_guard = self.listener.lock().expect("listener poisoned");
            let listener = listener_guard.as_ref()?;
            let timeout_ms = timeout.as_millis().min(i32::MAX as u128) as i32;
            let mut pfd = libc::pollfd {
                fd: listener.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: pfd 为本函数栈上合法单元素数组; fd 来自活监听器。
            let ready = unsafe { libc::poll(&mut pfd, 1, timeout_ms) };
            if ready <= 0 || pfd.revents & libc::POLLIN == 0 {
                return None; // 0=超时, <0=错误 (按超时语义返回, 不阻塞)
            }
            listener
                .set_nonblocking(true)
                .expect("listener nonblocking mode");
            let (mut stream, _) = listener.accept().ok()?;
            let mut buf = [0u8; 1];
            let n = stream.read(&mut buf).ok()?;
            if n == 0 {
                return None;
            }
            self.notified.store(true, Ordering::SeqCst);
            Some(buf[0])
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
    /// wait_notification 与 unix 同语义: 送达 Some(payload)/超时 None,
    /// timeout 传 overlapped ReadFile + WaitForSingleObject (修复轮 1 F2)。
    /// Primary 拿锁即建管道服务端; 本机 (macOS) 只编译验证不到此分支,
    /// 真实行为归 CI Windows 冒烟。
    pub struct LocalInstanceBackend {
        mutex_name: String,
        pipe_name: String,
        handle: std::sync::Mutex<Option<isize>>,
        pipe_server: std::sync::Mutex<Option<isize>>,
    }

    #[repr(C)]
    struct Overlapped {
        internal: usize,
        internal_high: usize,
        offset: u32,
        offset_high: u32,
        h_event: isize,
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
        fn CreateNamedPipeW(
            name: *const u16, open_mode: u32, pipe_mode: u32, max_instances: u32,
            out_buf: u32, in_buf: u32, default_timeout_ms: u32, attrs: *const core::ffi::c_void,
        ) -> isize;
        fn ConnectNamedPipe(handle: isize, overlapped: *mut Overlapped) -> i32;
        fn ReadFile(
            handle: isize, buf: *mut u8, len: u32, read: *mut u32, overlapped: *mut Overlapped,
        ) -> i32;
        fn CreateEventW(
            attrs: *const core::ffi::c_void, manual_reset: i32, initial_state: i32, name: *const u16,
        ) -> isize;
        fn WaitForSingleObject(handle: isize, milliseconds: u32) -> u32;
        fn CancelIoEx(handle: isize, overlapped: *mut Overlapped) -> i32;
        fn DisconnectNamedPipe(handle: isize) -> i32;
        fn GetOverlappedResult(
            handle: isize, overlapped: *mut Overlapped, transferred: *mut u32, wait: i32,
        ) -> i32;
    }

    const ERROR_ALREADY_EXISTS: u32 = 183;
    const ERROR_PIPE_CONNECTED: u32 = 535;
    const ERROR_IO_PENDING: u32 = 997;
    const WAIT_OBJECT_0: u32 = 0;
    const INVALID_HANDLE_VALUE: isize = -1;
    const PIPE_ACCESS_DUPLEX: u32 = 3;
    const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
    const PIPE_TYPE_BYTE: u32 = 0;
    const PIPE_WAIT: u32 = 0;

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
                pipe_server: std::sync::Mutex::new(None),
            }
        }

        /// 宿主等待唤起通知 (Primary 侧), 与 unix 同语义:
        /// 送达 Some(payload); 超时/无管道 None, timeout 真生效不永久阻塞。
        /// overlapped ConnectNamedPipe/ReadFile + WaitForSingleObject(timeout)。
        pub fn wait_notification(&self, timeout: std::time::Duration) -> Option<u8> {
            let guard = self.pipe_server.lock().expect("pipe server poisoned");
            let pipe = *guard.as_ref()?;
            let timeout_ms = timeout.as_millis().min(u32::MAX as u128) as u32;
            // SAFETY: 全部句柄来自本结构持有的合法创建调用; overlapped 为栈上零初始化。
            unsafe {
                let event = CreateEventW(core::ptr::null(), 1, 0, core::ptr::null());
                if event == 0 {
                    return None;
                }
                let mut ov = core::mem::zeroed::<Overlapped>();
                ov.h_event = event;
                let connected = ConnectNamedPipe(pipe, &mut ov);
                let err = GetLastError();
                if connected == 0 && err == ERROR_IO_PENDING {
                    if WaitForSingleObject(event, timeout_ms) != WAIT_OBJECT_0 {
                        CancelIoEx(pipe, &mut ov);
                        CloseHandle(event);
                        return None; // 超时: 取消挂起连接, 管道保留可重入
                    }
                } else if connected == 0 && err != ERROR_PIPE_CONNECTED {
                    CloseHandle(event);
                    return None;
                }
                // 已连接: 读唤起载荷, 同 timeout。
                let mut ov_read = core::mem::zeroed::<Overlapped>();
                ov_read.h_event = event;
                let mut buf = [0u8; 1];
                let mut read = 0u32;
                let ok = ReadFile(pipe, buf.as_mut_ptr(), 1, &mut read, &mut ov_read);
                let err = GetLastError();
                let payload = if ok != 0 {
                    Some(buf[0])
                } else if err == ERROR_IO_PENDING {
                    if WaitForSingleObject(event, timeout_ms) != WAIT_OBJECT_0 {
                        CancelIoEx(pipe, &mut ov_read);
                        None
                    } else {
                        let mut transferred = 0u32;
                        if GetOverlappedResult(pipe, &mut ov_read, &mut transferred, 0) != 0 && transferred > 0 {
                            Some(buf[0])
                        } else {
                            None
                        }
                    }
                } else {
                    None
                };
                // 断开本次连接, 管道实例保留供下次唤起。
                DisconnectNamedPipe(pipe);
                CloseHandle(event);
                payload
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
            // 拿锁即建命名管道服务端 (overlapped 字节流), 供 Secondary 唤起。
            // SAFETY: 名字合法宽串; PIPE_ACCESS_DUPLEX|FILE_FLAG_OVERLAPPED。
            let pipe = unsafe {
                CreateNamedPipeW(
                    wide(&self.pipe_name).as_ptr(),
                    PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED,
                    PIPE_TYPE_BYTE | PIPE_WAIT,
                    1,
                    16,
                    16,
                    0,
                    core::ptr::null(),
                )
            };
            if pipe == INVALID_HANDLE_VALUE {
                unsafe { ReleaseMutex(handle); CloseHandle(handle) };
                *self.handle.lock().expect("mutex handle poisoned") = None;
                return Err("CreateNamedPipeW failed".to_string());
            }
            *self.pipe_server.lock().expect("pipe server poisoned") = Some(pipe);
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
            if let Some(pipe) = self.pipe_server.lock().expect("pipe server poisoned").take() {
                // SAFETY: pipe 来自 CreateNamedPipeW 且未关闭。
                unsafe { CloseHandle(pipe) };
            }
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
