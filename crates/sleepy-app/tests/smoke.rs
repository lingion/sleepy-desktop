//! desktop-2 CI-only GUI 冒烟 (brief 交付 5 + 控制器增补 2)。
//! cargo test -p sleepy-app --test smoke -- --ignored
//!
//! 本机 (Hackintosh GuC 固件缺陷) 禁跑任何 GUI/GPU/软件渲染路径,
//! 全部用例 #[ignore], 只在 CI xvfb+llvmpipe (Linux) / windows-latest 执行。
//! 冒烟 = 窗口创建→首帧→退出码 0; 观察项只记日志不判失败
//! (shell-3/desktop-1 移交清单, 真实行为归 CI 观察 + verify-3 收口)。
//!
//! 渲染入口未收口记档: 首帧用最小 egui 面板 (真实 eframe/wgpu 通路);
//! 金像截屏走 golden_harness; 玻璃管线真实帧归渲染批收口。

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

// CI 修复批 U1 (run 49547577116 Windows 三红之两红):
// winit Windows 要求主线程建 EventLoop, 而 libtest 每测试一线程
// (--test-threads=1 也是具名工作线程, 实测 thread::current().name =
// Some("<test>")); 且 winit EVENT_LOOP_CREATED 是进程级 AtomicBool,
// 同进程第二个 EventLoop 必 RecreationAttempt。修法 = 子进程隔离:
// 每个真实窗口/EventLoop 在独立子进程创建 (spawn 自身 test 二进制
// --exact 单场景), 父测试断言子进程退出码 0 + stdout 完成标记;
// 场景体内原有断言全部保留在子进程执行, 语义不减弱。
// 场景体带 SLEEPY_SMOKE_SCENE_CHILD 环境闸: CI 全量 --ignored 跑到
// 场景体时 (无标记) 直接跳过, 真实 GUI 只在父测试 spawn 的子进程执行,
// 保证任何进程内至多一个 EventLoop (Linux gtk_coexist 同理受益)。
const CHILD_ENV: &str = "SLEEPY_SMOKE_SCENE_CHILD";

/// 数据目录修复: 冒烟子进程的数据根目录守卫。每次 spawn 建一个临时目录 (按进程号与
/// 序号区分, 名字保持短, 照顾 unix socket 路径长度上限), 经 SLEEPY_DATA_DIR 注入, 不落
/// 用户真实数据目录, 也不落工作目录。守卫离开作用域即删除目录, spawn 失败触发 panic
/// 展开时同样清理, 不留残留。
struct SmokeDataDir(std::path::PathBuf);

impl SmokeDataDir {
    fn create() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("sleepy-smoke-data-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create smoke data dir");
        Self(dir)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for SmokeDataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 守卫正常离开作用域后目录即被删除。纯文件系统用例, 不建窗口, 不 #[ignore]。
#[test]
fn smoke_data_dir_guard_removes_the_directory_when_dropped() {
    let guard = SmokeDataDir::create();
    let dir = guard.path().to_path_buf();
    assert!(dir.is_dir(), "守卫创建后 {dir:?} 应存在");
    drop(guard);
    assert!(!dir.exists(), "守卫释放后 {dir:?} 仍残留");
}

/// spawn 失败触发 panic 时, 展开过程中守卫照样删除目录。
/// 纯文件系统用例, 不建窗口, 不 #[ignore]。
#[test]
fn smoke_data_dir_guard_removes_the_directory_when_the_spawn_panics() {
    let mut created = None;
    let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let guard = SmokeDataDir::create();
        created = Some(guard.path().to_path_buf());
        panic!("模拟 spawn smoke scene child 失败");
    }));
    assert!(unwound.is_err(), "闭包应以 panic 结束");
    let dir = created.expect("守卫已建出目录");
    assert!(!dir.exists(), "panic 展开后 {dir:?} 仍残留");
}

/// 父测试侧: spawn 自身 test 二进制执行单场景, 断言退出码与完成标记。
///
/// 子进程挂死兜底 (G12 根因修复): 旧实现用 `Command::output()`, 它内部
/// `wait_with_output` 先 `waitpid` 等子进程退出, 再把 stdout/stderr 两根
/// 管道读到 EOF 才返回。Linux GTK 共存场景 (smoke_scene_gtk_coexist) 在
/// `gtk::init()` 时经 D-Bus 触发无障碍总线自启动 at-spi2-registryd (日志
/// 落子进程 stderr 的最后一行即其打印的 "SpiRegistry daemon is running");
/// 该注册表守护进程是脱离本测试管控的独立 D-Bus 服务, 常驻不退出, 若它的
/// 启动链 (dbus-daemon --fork 等) 未显式关闭继承来的 stdout/stderr 写端,
/// 就会和本测试子进程共享同一对管道的写端。本测试子进程即使已经真正跑完
/// (成功或 30s 墙钟断言 panic 退出) 并被 `waitpid` 收掉, 只要 registryd
/// 还活着占着管道写端不放, 读端就永远等不到 EOF, `output()` 便永久阻塞,
/// 父测试表现为挂死且没有任何新增日志(因为 `output()` 要等读完才会把已缓
/// 冲的输出交出来)。
/// 修法: 不再用 `output()`/`wait_with_output()` 做一次性等待, 改为 spawn
/// 后立即起两根独立线程各自把 stdout/stderr 持续 `read_to_end` 进共享缓冲区
/// (纯标准库, 不引入新依赖); 父线程只轮询 `try_wait()` 判断"本测试子进程"
/// 是否已退出, 不等待管道 EOF。一旦 `try_wait()` 拿到退出状态, 或等满
/// `SCENE_SUBPROCESS_TIMEOUT` 仍未退出, 立刻用当时缓冲区里已经读到的内容
/// 收尾: 前者正常走原有成功/失败断言, 后者 kill 掉子进程并把已读到的全部
/// 输出原样打印后以清楚信息判失败。读线程本身不 join (即使被 registryd
/// 吊着的管道真读不到 EOF, 也只是让那根读线程继续挂在后台, 不阻塞父测试
/// 继续跑其余用例或整个测试二进制退出)。
const SCENE_SUBPROCESS_TIMEOUT: Duration = Duration::from_secs(120);

/// 取证诊断 (fix/gtk-exit-hang 批): 子进程超时未退出时, 在 kill 之前把
/// 它每个线程的 `/proc/<pid>/task/*/{comm,wchan,status}` 读出来, 若容器内
/// 有 gdb 则额外 `gdb -p <pid> -batch -ex "thread apply all bt"` 抓一次
/// 全部线程的真实调用栈。只读取/附加, 不发信号、不改子进程状态 (gdb
/// -batch 结束时默认 detach, 不残留附加)。gdb 调用本身包一层 `timeout`,
/// 附加或读取卡住时最多等 `GDB_DIAG_TIMEOUT` 就放弃, 不会把诊断本身拖成
/// 新的挂死源; `timeout` 不存在时如实记一行, 不假装抓到了栈。返回诊断
/// 文本而不直接打印, 调用方负责打印(保证仍然出现在作业日志里)并可供
/// 单测断言内容。非 Linux 平台上没有 `/proc`, 直接跳过 (当前只有
/// smoke_gtk_coexist 场景会卡, 该场景本身就是 `#[cfg(target_os = "linux")]`)。
#[cfg(target_os = "linux")]
const GDB_DIAG_TIMEOUT_SECS: &str = "10";

#[cfg(target_os = "linux")]
fn dump_hung_child_diagnostics(pid: u32) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "[smoke-diag] child pid={pid} did not exit within {SCENE_SUBPROCESS_TIMEOUT:?}, dumping thread state before kill\n"
    ));
    let task_dir = format!("/proc/{pid}/task");
    match std::fs::read_dir(&task_dir) {
        Ok(entries) => {
            for entry in entries.flatten() {
                let tid = entry.file_name();
                let tid_str = tid.to_string_lossy().into_owned();
                let base = entry.path();
                let comm = std::fs::read_to_string(base.join("comm"))
                    .unwrap_or_else(|e| format!("<comm read failed: {e}>"));
                let wchan = std::fs::read_to_string(base.join("wchan"))
                    .unwrap_or_else(|e| format!("<wchan read failed: {e}>"));
                let status = std::fs::read_to_string(base.join("status"))
                    .unwrap_or_else(|e| format!("<status read failed: {e}>"));
                let state_line = status
                    .lines()
                    .find(|l| l.starts_with("State:"))
                    .unwrap_or("State: <unknown>");
                out.push_str(&format!(
                    "[smoke-diag] tid={tid_str} comm={} wchan={} {state_line}\n",
                    comm.trim(),
                    wchan.trim()
                ));
            }
        }
        Err(e) => out.push_str(&format!("[smoke-diag] cannot read {task_dir}: {e}\n")),
    }

    // gdb 本身包一层 `timeout`, 防止附加/读取卡住把诊断这一步也拖成挂死。
    match std::process::Command::new("timeout")
        .args([
            GDB_DIAG_TIMEOUT_SECS,
            "gdb",
            "-p",
            &pid.to_string(),
            "-batch",
            "-ex",
            "set pagination off",
            "-ex",
            "thread apply all bt",
        ])
        .stdin(std::process::Stdio::null())
        .output()
    {
        Ok(output) => {
            let note = if output.status.code() == Some(124) {
                " (timeout 命令判定 10s 内未结束, 已强制终止 gdb, 以下为超时前的部分输出)"
            } else {
                ""
            };
            out.push_str(&format!(
                "[smoke-diag] gdb thread apply all bt (exit={:?}){note}:\n{}\n{}\n",
                output.status.code(),
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr),
            ));
        }
        Err(e) => out.push_str(&format!(
            "[smoke-diag] `timeout {GDB_DIAG_TIMEOUT_SECS} gdb ...` unavailable/failed to run: {e}\n"
        )),
    }
    out
}

#[cfg(not(target_os = "linux"))]
fn dump_hung_child_diagnostics(pid: u32) -> String {
    format!("[smoke-diag] non-linux platform, skipping /proc + gdb dump for pid={pid}\n")
}

/// 把子进程 stdout/stderr 持续读进共享缓冲区的读线程柄: 调用方只在需要
/// 汇报时才 `snapshot()`, 不等待线程本身结束(线程可能因为 registryd 等
/// 独立存活的孙进程占着管道写端而永远读不到 EOF)。
struct PipeReader {
    buf: Arc<Mutex<Vec<u8>>>,
}

impl PipeReader {
    fn spawn<R: std::io::Read + Send + 'static>(mut pipe: R) -> Self {
        let buf = Arc::new(Mutex::new(Vec::new()));
        let buf2 = buf.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            loop {
                match pipe.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => buf2
                        .lock()
                        .expect("pipe reader buf lock")
                        .extend_from_slice(&chunk[..n]),
                    Err(_) => break,
                }
            }
        });
        Self { buf }
    }

    fn snapshot(&self) -> Vec<u8> {
        self.buf.lock().expect("pipe reader buf lock").clone()
    }
}

/// 子进程等待的两种结局。`run_scene_subprocess` 与下面的诊断自检单测
/// 共用同一个 `wait_child_with_diag`, 保证诊断真的跑在被测的那一条超时
/// 分支里, 不是另起一套逻辑去臆测诊断"应该"长什么样。
enum WaitOutcome {
    Exited(std::process::ExitStatus, String, String),
    TimedOut(String, String, String),
}

/// 轮询 `try_wait` 直到子进程退出或等满 `timeout`; 后者则抓诊断、kill 并
/// `wait` 回收子进程 (不残留僵尸), 诊断文本随结局一起返回, 不在这里打印
/// (调用方决定怎么打印/是否打印, 单测则直接断言文本内容)。
fn wait_child_with_diag(
    mut child: std::process::Child,
    timeout: Duration,
    stdout_reader: &PipeReader,
    stderr_reader: &PipeReader,
) -> WaitOutcome {
    let start = Instant::now();
    let status = loop {
        match child.try_wait().expect("try_wait child") {
            Some(status) => break Some(status),
            None => {
                if start.elapsed() >= timeout {
                    break None;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    };
    match status {
        Some(status) => {
            let stdout = String::from_utf8_lossy(&stdout_reader.snapshot()).into_owned();
            let stderr = String::from_utf8_lossy(&stderr_reader.snapshot()).into_owned();
            WaitOutcome::Exited(status, stdout, stderr)
        }
        None => {
            let diag = dump_hung_child_diagnostics(child.id());
            let _ = child.kill();
            let _ = child.wait();
            let stdout = String::from_utf8_lossy(&stdout_reader.snapshot()).into_owned();
            let stderr = String::from_utf8_lossy(&stderr_reader.snapshot()).into_owned();
            WaitOutcome::TimedOut(diag, stdout, stderr)
        }
    }
}

fn run_scene_subprocess(scene_test: &str, marker: &str) {
    let exe = std::env::current_exe().expect("current_exe (test binary)");
    let data_dir = SmokeDataDir::create();
    let mut child = std::process::Command::new(exe)
        .args([
            scene_test,
            "--exact",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD_ENV, scene_test)
        .env(
            sleepy_app::desktop::platform::data_dir::DATA_DIR_ENV,
            data_dir.path(),
        )
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn smoke scene child");
    let stdout_pipe = child.stdout.take().expect("child stdout piped");
    let stderr_pipe = child.stderr.take().expect("child stderr piped");
    let stdout_reader = PipeReader::spawn(stdout_pipe);
    let stderr_reader = PipeReader::spawn(stderr_pipe);

    let outcome = wait_child_with_diag(
        child,
        SCENE_SUBPROCESS_TIMEOUT,
        &stdout_reader,
        &stderr_reader,
    );
    drop(data_dir);

    let (status, stdout, stderr) = match outcome {
        WaitOutcome::TimedOut(diag, stdout, stderr) => {
            // 超时: 子进程仍未退出(可能卡在 GTK/D-Bus/无障碍总线调用上)。
            // 诊断文本(线程 /proc 状态 + 若 gdb 可用的调用栈)已在
            // wait_child_with_diag 里于 kill 之前抓好, 这里打印出来保证
            // 出现在作业日志里; kill+wait 回收也已做完, 不残留僵尸。
            println!("{diag}");
            println!("[smoke-child stdout]\n{stdout}");
            if !stderr.is_empty() {
                println!("[smoke-child stderr]\n{stderr}");
            }
            panic!(
                "smoke scene child {scene_test} timed out after {:?} and was killed (likely stuck \
                 past the point above; captured output before kill follows)\n{stdout}\n{stderr}",
                SCENE_SUBPROCESS_TIMEOUT
            );
        }
        WaitOutcome::Exited(status, stdout, stderr) => (status, stdout, stderr),
    };
    println!("[smoke-child stdout]\n{stdout}");
    if !stderr.is_empty() {
        println!("[smoke-child stderr]\n{stderr}");
    }
    assert!(
        status.success(),
        "smoke scene child {scene_test} failed: {}\n{stdout}\n{stderr}",
        status
    );
    assert!(
        stdout.contains(marker),
        "smoke scene child missing marker {marker}\n{stdout}"
    );
}

/// `PipeReader` 单测: 持续读完一根已关闭(EOF)的管道替身, 不丢字节。
/// 纯内存 `Read`, 不涉及真实子进程/GUI, 不 #[ignore]。
#[test]
fn pipe_reader_reads_all_bytes_until_eof() {
    let cursor = std::io::Cursor::new(b"hello smoke child\n".to_vec());
    let reader = PipeReader::spawn(cursor);
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut snapshot = reader.snapshot();
    while snapshot.len() < b"hello smoke child\n".len() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
        snapshot = reader.snapshot();
    }
    assert_eq!(snapshot, b"hello smoke child\n");
}

/// 模拟"管道写端被孙进程吊着不关"的场景: `SlowThenStuckReader` 先吐出
/// 固定字节, 随后永久阻塞在 `read()` 里不返回 EOF 也不返回错误。验证
/// `snapshot()` 在读线程卡死期间仍能拿到卡死前已经读到的部分, 不随读
/// 线程一起被拖死 (对位 run_scene_subprocess 超时分支的实际依赖)。
struct SlowThenStuckReader {
    remaining: std::io::Cursor<Vec<u8>>,
    emitted_all: bool,
}

impl std::io::Read for SlowThenStuckReader {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if !self.emitted_all {
            let n = std::io::Read::read(&mut self.remaining, out)?;
            if n == 0 {
                self.emitted_all = true;
            } else {
                return Ok(n);
            }
        }
        // 之后的每次 read 都无限期阻塞, 模拟孙进程占着管道写端不放,
        // 永远等不到下一个字节也等不到 EOF。
        loop {
            std::thread::sleep(Duration::from_secs(3600));
        }
    }
}

#[test]
fn pipe_reader_snapshot_does_not_block_on_a_stuck_pipe() {
    let payload = b"[smoke-scene-ok] before the grandchild wedges the pipe open\n".to_vec();
    let reader = PipeReader::spawn(SlowThenStuckReader {
        remaining: std::io::Cursor::new(payload.clone()),
        emitted_all: false,
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut snapshot = reader.snapshot();
    while snapshot.len() < payload.len() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
        snapshot = reader.snapshot();
    }
    // 读线程此刻已经卡进内部的无限 sleep 循环(模拟管道写端永不关闭),
    // 但主线程的 snapshot() 本身必须立即返回, 不随之卡死。
    let before_extra_wait = Instant::now();
    let snapshot_again = reader.snapshot();
    assert!(
        before_extra_wait.elapsed() < Duration::from_secs(1),
        "snapshot() 不应该等卡死的读线程"
    );
    assert_eq!(snapshot, payload);
    assert_eq!(snapshot_again, payload);
}

/// 冒烟窗口统一 NativeOptions: Windows/Linux 下经 eframe 0.38
/// NativeOptions.event_loop_builder 钩子调对应平台 trait 的
/// with_any_thread(true), 允许 libtest 工作线程建 EventLoop
/// (子进程内仍只有一个 loop; Linux 根因与 X11/Wayland 双 trait 说明见函数体注释)。
fn smoke_native_options() -> eframe::NativeOptions {
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([420.0, 800.0]),
        ..Default::default()
    };
    #[cfg(windows)]
    {
        options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::windows::EventLoopBuilderExtWindows;
            builder.with_any_thread(true);
        }));
    }
    // 修复轮 2 (cc37055 轮 CI 实证, /tmp/ci_run2_failed.log): Linux 后端同款
    // 主线程闸 — winit-0.30.13 platform_impl/linux/mod.rs:725 对非主线程建
    // EventLoop 直接 panic, any_thread 钩子先前只做了 Windows cfg, Linux
    // 子进程场景体仍在 libtest 工作线程建 loop。X11/Wayland 两 trait 的
    // with_any_thread 写同一个 platform_specific.any_thread 字段
    // (x11.rs:133 / wayland.rs:72), CI xvfb 走 X11, Wayland 分支一并置位
    // 保证后端选择不敏感。winit x11/wayland feature 由 egui-winit 经
    // accesskit_winit 链在 linux target 统一启用 (cargo tree -e features 实证)。
    #[cfg(target_os = "linux")]
    {
        options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::wayland::EventLoopBuilderExtWayland;
            use winit::platform::x11::EventLoopBuilderExtX11;
            EventLoopBuilderExtX11::with_any_thread(builder, true);
            EventLoopBuilderExtWayland::with_any_thread(builder, true);
        }));
    }
    options
}

/// 首帧计数; 第二帧发 ViewportCommand::Close (对位 main.rs:76 退出通路)。
/// 首帧只 request_repaint 保证至少一帧真实上屏后再关。
struct FirstFrameApp {
    frames: Arc<AtomicU32>,
    label: &'static str,
}

impl eframe::App for FirstFrameApp {
    // eframe 0.38 App trait 换代: ui(&mut Ui, &mut Frame), 非旧 update(ctx)。
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.label(self.label);
        let ctx = ui.ctx().clone();
        let n = self.frames.fetch_add(1, Ordering::SeqCst);
        if n >= 1 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            ctx.request_repaint();
        }
    }
}

#[test]
#[ignore = "CI only: 窗口创建→首帧→退出码 0 (子进程隔离); 本机 Hackintosh 禁跑 GUI"]
fn smoke_window_first_frame_exit_zero() {
    run_scene_subprocess(
        "smoke_scene_window_first_frame",
        "[smoke-scene-ok] window_first_frame",
    );
}

/// 子进程场景体: 原 smoke_window_first_frame_exit_zero 全部断言原样保留。
#[test]
#[ignore = "CI only: 子进程场景体, 由父测试 spawn 执行"]
fn smoke_scene_window_first_frame() {
    if std::env::var_os(CHILD_ENV).is_none() {
        println!("[smoke-scene-skip] window_first_frame (仅子进程执行)");
        return;
    }
    let frames = Arc::new(AtomicU32::new(0));
    let options = smoke_native_options();
    let frames2 = frames.clone();
    let result = eframe::run_native(
        "sleepy-smoke",
        options,
        Box::new(move |_cc| {
            Ok(Box::new(FirstFrameApp {
                frames: frames2,
                label: "sleepy smoke: first frame",
            }))
        }),
    );
    assert!(result.is_ok(), "eframe run_native failed: {result:?}");
    assert!(
        frames.load(Ordering::SeqCst) >= 1,
        "first frame never rendered"
    );
    println!("[smoke-scene-ok] window_first_frame");
}

// wry Linux GTK 共存冒烟 (jw-2 遗留 P0, 修复批 B2 单元 G12):
// wry 0.58 build_gtk 需 gtk 直依赖已入 [target.'cfg(target_os = "linux")'.dev-dependencies];
// Linux xvfb + WebKitGTK 实物验证两事件循环共存(eframe/winit 主窗存活期 GTK 泵循环)。
// 判据: gtk::init 成功 → eframe 主窗首帧 → 建独立 gtk::Window + build_gtk(about:blank)
// → evaluate_script 写 document.title 后回读一致 → 每帧 main_iteration_do(false) 泵
// GTK 循环 → 关 webview 窗后主窗再渲一帧 → 退出码 0。
// 观察项(增补 2): wry 进度/console/SSL 错误回调无对位(jw-2 声明缺口), 记日志不判失败。
#[test]
#[ignore = "CI only: Linux GTK 共存冒烟 (子进程隔离, xvfb+WebKitGTK), 本机禁跑 GUI"]
#[cfg(target_os = "linux")]
fn smoke_gtk_coexist() {
    run_scene_subprocess("smoke_scene_gtk_coexist", "[smoke-scene-ok] gtk_coexist");
}

/// 子进程场景体: 原 smoke_gtk_coexist 全部判据原样保留。
/// winit EVENT_LOOP_CREATED 进程级一次闸, 与其余窗口场景同进程必
/// RecreationAttempt, 故同样走父 spawn 子进程隔离。
#[test]
#[ignore = "CI only: 子进程场景体, 由父测试 spawn 执行"]
#[cfg(target_os = "linux")]
fn smoke_scene_gtk_coexist() {
    if std::env::var_os(CHILD_ENV).is_none() {
        println!("[smoke-scene-skip] gtk_coexist (仅子进程执行)");
        return;
    }
    use gtk::prelude::*;
    use std::sync::Mutex;
    // CI 修复批 U2 (run 49547577116 E0599): build_gtk 是 wry 0.58
    // WebViewBuilderExtUnix 扩展 trait 方法, 必须显式 use 入作用域
    // (wry Cargo.toml linux target gtk 依赖已默认启用, gtk 0.19 同锁)。
    use wry::WebViewBuilderExtUnix;

    #[derive(Default)]
    struct GtkProbe {
        window: Option<gtk::Window>,
        webview: Option<wry::WebView>,
        title: Arc<Mutex<Option<String>>>,
        frames: Arc<AtomicU32>,
        // 修复轮 3 (run4 CI 实证): about:blank 加载完成旗, 由 wry
        // on_page_load_handler(PageLoadEvent::Finished) 置位。
        page_loaded: Arc<AtomicU32>,
        started: Option<std::time::Instant>,
        script_sent: bool,
        read_sent: bool,
        webview_closed: bool,
    }

    impl GtkProbe {
        fn pump(&mut self) {
            // 非阻塞泵 GTK 主循环(基线脚本判据 4: 两循环互不饿死)。
            // main_iteration_do 返回是否处理过事件; 返回值不参与判定。
            let _ = gtk::main_iteration_do(false);
        }
    }

    impl eframe::App for GtkProbe {
        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            let ctx = ui.ctx().clone();
            let n = self.frames.fetch_add(1, Ordering::SeqCst);
            if n == 0 {
                self.started = Some(std::time::Instant::now());
                // 判据 1: GTK 初始化成功(WebKit2GTK 4.1 运行时在位)。
                gtk::init().expect("gtk::init failed (WebKit2GTK 4.1 missing?)");
                let window = gtk::Window::new(gtk::WindowType::Toplevel);
                window.set_default_size(320, 240);
                window.show_all();
                // 判据 3: 独立 gtk::Window + build_gtk, 加载 about:blank。
                // 修复轮 3 根因 (run4 CI: 600 帧约 2.6s 跑完 title 槽恒 None):
                // 旧实现 n>=2 即 evaluate_script, about:blank 尚未加载完,
                // WebKit 在旧上下文执行/回调丢弃。改用 wry 0.58.2
                // with_on_page_load_handler (lib.rs:1453), Finished 事件
                // (lib.rs:2649) 置旗后才发脚本, 禁 sleep。
                let page_loaded = self.page_loaded.clone();
                let webview = wry::WebViewBuilder::new()
                    .with_url("about:blank")
                    .with_on_page_load_handler(move |event, url| {
                        if matches!(event, wry::PageLoadEvent::Finished) {
                            println!("[smoke-observe] page load finished: {url}");
                            page_loaded.store(1, Ordering::SeqCst);
                        }
                    })
                    .build_gtk(&window)
                    .expect("wry build_gtk failed");
                self.window = Some(window);
                self.webview = Some(webview);
                self.script_sent = true;
            }
            self.pump();
            // 修复轮 3: 加载完成才发脚本 (页面旗由 GTK 泵循环送达的
            // on_page_load_handler 置位); n>=2 保留原最早发脚本帧位。
            if n >= 2 && !self.read_sent && self.page_loaded.load(Ordering::SeqCst) == 1 {
                // 判据 3: 写 document.title 后回读一致 (回调结果是 JSON
                // 序列化字符串, 带引号, contains 断言兼容 Ok 形态)。
                if let Some(webview) = &self.webview {
                    let title = self.title.clone();
                    webview
                        .evaluate_script_with_callback(
                            "document.title = 'sleepy-gtk-coexist'; document.title",
                            move |result| {
                                if let Ok(mut slot) = title.lock() {
                                    *slot = Some(result);
                                }
                            },
                        )
                        .expect("evaluate_script_with_callback failed");
                }
                self.read_sent = true;
            }
            if self.read_sent && !self.webview_closed {
                if let Ok(slot) = self.title.lock() {
                    if let Some(value) = slot.as_ref() {
                        println!("[smoke-observe] webview title readback: {value}");
                        assert!(
                            value.contains("sleepy-gtk-coexist"),
                            "document.title readback mismatch: {value}"
                        );
                        // 判据 5: 关 webview 窗后主窗仍正常渲染一帧再退出。
                        if let Some(window) = self.window.take() {
                            window.close();
                        }
                        self.webview = None;
                        self.webview_closed = true;
                    }
                }
            }
            if n >= 4 && self.webview_closed {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint();
            }
            // 修复轮 3 兜底改墙钟: run4 CI 高帧率下 600 帧仅约 2.6s,
            // WebKit 加载/JS 回调墙钟不够。30s 墙钟为主时限, 帧数上限
            // 放大到 60000 (约 100 分钟@10fps, 纯防挂死兜底, 墙钟先到)。
            let elapsed = self.started.map(|t| t.elapsed()).unwrap_or_default();
            assert!(
                elapsed < std::time::Duration::from_secs(30),
                "GTK coexist smoke timed out (30s wall clock without completion, \
                 page_loaded={}, read_sent={}, frames={n})",
                self.page_loaded.load(Ordering::SeqCst),
                self.read_sent,
            );
            assert!(
                n < 60_000,
                "GTK coexist smoke frame cap hit (60000 frames, hang guard)"
            );
        }
    }

    let options = smoke_native_options();
    let result = eframe::run_native(
        "sleepy-smoke-gtk",
        options,
        Box::new(|_cc| Ok(Box::new(GtkProbe::default()))),
    );
    assert!(result.is_ok(), "eframe run_native failed: {result:?}");
    println!("[smoke-scene-ok] gtk_coexist");
    // fix/smoke-gtk-exit: 成功标记打印后在子进程路径(CHILD_ENV 存在,
    // 已在函数开头提前返回排除非子进程路径)直接 flush+exit(0), 跳过
    // 测试线程后续的线程局部析构。现象(非本次修复根因): 场景判据全部
    // 通过、已打印成功标记后进程不退出, 线程快照显示主线程与测试线程
    // 停在 futex_do_wait, 同时 WebKit 的 ReceiveQueue/VBlankMonitor/
    // WebsiteDataStore 等线程仍活着, 卡在测试函数返回之后的线程收尾,
    // 不在场景逻辑里; gdb 因作业容器无 ptrace 权限(ptrace: Inappropriate
    // ioctl for device)抓不到调用栈, 根因尚未定位。此处只是绕过收尾
    // 阶段, 不是修复根因。断言全部已在上面完成, 任何断言失败都会在
    // 到达这里之前以 panic 结束子进程(非零退出码), 不受此 exit 影响。
    use std::io::Write;
    let _ = std::io::stdout().flush();
    std::process::exit(0);
}

// fix/jw-login-linux 线上冒烟: 正式的 shell::open_login_webview(wry
// webkitgtk 子窗口)在真实 eframe 主窗存活期建窗、加载 about:blank、用
// 正式的纯函数 host_wiring::egui_rect_to_webview_bounds 换算一次区域
// 并 set_bounds, 回读 bounds() 断言宽高都大于 200(wry 0.58.2 默认
// 200x200 左上角, 回读到的值必须明显大于默认值, 才说明是本次下发的
// 区域生效而不是停留在默认值)。只验证"区域下发真的生效", 不验证
// 页面内容/可见性(上一批 fix/jw-login-webview 已覆盖, 本批未改那部分
// 逻辑)。子进程隔离 + 完成标记后直接 exit(0), 写法与 smoke_gtk_coexist
// 一致(避免本文件已知的收尾阶段偶发卡死)。
#[test]
#[ignore = "CI only: Linux 教务登录网页建窗+区域回读冒烟 (子进程隔离, xvfb+WebKitGTK), 本机禁跑 GUI"]
#[cfg(target_os = "linux")]
fn smoke_jw_login_webview_linux_bounds() {
    run_scene_subprocess(
        "smoke_scene_jw_login_webview_linux_bounds",
        "[smoke-scene-ok] jw_login_webview_linux_bounds",
    );
}

/// 子进程场景体: Linux 教务登录网页建窗+区域回读。
#[test]
#[ignore = "CI only: 子进程场景体, 由父测试 spawn 执行"]
#[cfg(target_os = "linux")]
fn smoke_scene_jw_login_webview_linux_bounds() {
    if std::env::var_os(CHILD_ENV).is_none() {
        println!("[smoke-scene-skip] jw_login_webview_linux_bounds (仅子进程执行)");
        return;
    }
    use sleepy_app::jw_login::cookie_bridge::ReqwestCookieJar;
    use sleepy_app::jw_login::host_wiring::egui_rect_to_webview_bounds;
    use sleepy_app::jw_login::runtime::{NavigationUrlState, ThreadViewportTimer};
    use sleepy_app::jw_login::shell::{open_login_webview, LoginShellConfig, SepProtocolState};

    #[derive(Default)]
    struct Probe {
        frames: u32,
        context: Option<wry::WebContext>,
        webview: Option<wry::WebView>,
        // 审查条目 15: 原来的单阶段 `bounds_ok` 只下发一次原点 400x300
        // 单倍缩放矩形, 即使布局算错、或网页全程保持隐藏也能通过
        // (阈值只排除默认 200x200, 不证明布局/显隐正确)。改成两阶段
        // 推进: 0 = 还没下发任何区域, 1 = 已下发第一次(非零位置、单倍
        // 缩放)区域并校验可见性调用, 2 = 已下发第二次(不同位置/尺寸/
        // 缩放)区域并校验回读随之改变——两次区域各自的期望值都用
        // `egui_rect_to_webview_bounds` 这同一个生产纯函数现算, 不是
        // 另起一套独立算法再去比对巧合相等。
        stage: u8,
        started: Option<Instant>,
    }

    impl Probe {
        fn pump_gtk(&mut self) {
            // 与生产 main.rs 同款非阻塞泵(单帧设上限), 场景体自己
            // 同样需要推进 GTK 主循环, 否则建窗/区域下发可能收不到
            // 平台层回执。
            const MAX_GTK_ITERATIONS_PER_FRAME: u32 = 64;
            for _ in 0..MAX_GTK_ITERATIONS_PER_FRAME {
                if !gtk::events_pending() {
                    break;
                }
                gtk::main_iteration_do(false);
            }
        }
    }

    impl eframe::App for Probe {
        fn ui(&mut self, _ui: &mut egui::Ui, frame: &mut eframe::Frame) {
            let ctx = _ui.ctx().clone();
            if self.frames == 0 {
                self.started = Some(Instant::now());
                gtk::init().expect("gtk::init failed (WebKit2GTK 4.1 missing?)");
                let mut context = wry::WebContext::new(None);
                let config = LoginShellConfig {
                    url: "about:blank".to_string(),
                    desktop_ua: false,
                    recreate_key: 0,
                    declared_type: None,
                };
                let events = Arc::new(Mutex::new(Vec::new()));
                let (commands_tx, _commands_rx) = std::sync::mpsc::channel();
                let timer: Arc<dyn sleepy_app::jw_login::runtime::ViewportTimer + Send + Sync> =
                    Arc::new(ThreadViewportTimer);
                let sep_jar: Arc<Mutex<dyn sleepy_app::jw_login::cookies::CookieJar + Send>> =
                    Arc::new(Mutex::new(ReqwestCookieJar::new(Arc::new(
                        reqwest::cookie::Jar::default(),
                    ))));
                let navigation = Arc::new(Mutex::new(NavigationUrlState::new("about:blank")));
                let generation = Arc::new(AtomicU32::new(0));
                let mut sep_protocol_registered = false;
                let sep_current_identifier: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
                let webview = open_login_webview(
                    frame,
                    &mut context,
                    &config,
                    events,
                    commands_tx,
                    timer,
                    sep_jar,
                    navigation,
                    generation,
                    SepProtocolState {
                        registered: &mut sep_protocol_registered,
                        current_identifier: sep_current_identifier,
                    },
                )
                .expect("open_login_webview failed");
                self.context = Some(context);
                self.webview = Some(webview);
            }
            self.pump_gtk();
            // 审查条目 15: 第一阶段——非零位置、单倍缩放, 下发后立即校验
            // 回读的位置与尺寸都精确等于 `egui_rect_to_webview_bounds`
            // 现算的期望值(不是只排除默认 200x200 的宽松阈值), 再显式
            // 调用 `set_visible(true)`——对位生产 `LoginHost::sync_
            // webview_visibility` 在"区域已下发 且 无遮挡弹窗"时会做的
            // 同一次平台调用(本场景体没有那些弹窗状态, 条件恒真)。
            // wry 0.58.2 没有可见性回读 API(`bounds()`有、无对应的
            // `is_visible()`), 因此只能断言这次平台调用本身成功
            // (`Ok(())`), 无法在本测试内部核实网页是否真的画在屏幕上
            // ——这部分留给 CI 人工/截图核验, 不在这里写一个恒为真的
            // 断言冒充"确认可见"。
            if self.stage == 0 {
                if let Some(webview) = &self.webview {
                    let rect =
                        egui::Rect::from_min_size(egui::pos2(37.0, 51.0), egui::vec2(400.0, 300.0));
                    if let Some(bounds) = egui_rect_to_webview_bounds(rect, 1.0) {
                        webview.set_bounds(bounds).expect("set_bounds failed");
                        let readback = webview.bounds().expect("bounds() failed");
                        let pos: wry::dpi::PhysicalPosition<i32> =
                            readback.position.to_physical(1.0);
                        let size: wry::dpi::PhysicalSize<u32> = readback.size.to_physical(1.0);
                        println!(
                            "[smoke-observe] stage0 readback pos=({},{}) size={}x{}",
                            pos.x, pos.y, size.width, size.height
                        );
                        assert_eq!(
                            (pos.x, pos.y),
                            (37, 51),
                            "第一次下发的非零位置必须原样回读, 不能停在原点"
                        );
                        assert_eq!(
                            (size.width, size.height),
                            (400, 300),
                            "第一次下发的尺寸必须原样回读"
                        );
                        webview.set_visible(true).expect("set_visible(true) failed");
                        self.stage = 1;
                    }
                }
            } else if self.stage == 1 {
                // 审查条目 15: 第二阶段——换一个不同的位置/尺寸/缩放再
                // 下发一次(对位"两次改尺寸"), 证明回读确实跟着新一次
                // 下发改变, 不是第一次下发后就卡死不变的旧值残留。
                if let Some(webview) = &self.webview {
                    let rect =
                        egui::Rect::from_min_size(egui::pos2(12.0, 8.0), egui::vec2(650.0, 480.0));
                    let pixels_per_point = 2.0;
                    if let Some(bounds) = egui_rect_to_webview_bounds(rect, pixels_per_point) {
                        webview.set_bounds(bounds).expect("set_bounds failed");
                        let readback = webview.bounds().expect("bounds() failed");
                        let pos: wry::dpi::PhysicalPosition<i32> =
                            readback.position.to_physical(1.0);
                        let size: wry::dpi::PhysicalSize<u32> = readback.size.to_physical(1.0);
                        println!(
                            "[smoke-observe] stage1 readback pos=({},{}) size={}x{}",
                            pos.x, pos.y, size.width, size.height
                        );
                        assert_eq!(
                            (pos.x, pos.y),
                            (24, 16),
                            "第二次下发换了位置和缩放, 回读必须跟着变成新值(12,8)×2.0, 不是沿用第一次的(37,51)"
                        );
                        assert_eq!(
                            (size.width, size.height),
                            (1300, 960),
                            "第二次下发换了尺寸和缩放, 回读必须跟着变成新值(650,480)×2.0, 不是沿用第一次的400x300"
                        );
                        webview
                            .set_visible(false)
                            .expect("set_visible(false) failed");
                        self.stage = 2;
                    }
                }
            }
            if self.stage == 2 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint();
            }
            let elapsed = self.started.map(|t| t.elapsed()).unwrap_or_default();
            assert!(
                elapsed < Duration::from_secs(30),
                "jw login webview bounds smoke timed out (30s wall clock, stage={})",
                self.stage
            );
            self.frames += 1;
        }
    }

    let options = smoke_native_options();
    let result = eframe::run_native(
        "sleepy-smoke-jw-login-linux",
        options,
        Box::new(|_cc| Ok(Box::new(Probe::default()))),
    );
    assert!(result.is_ok(), "eframe run_native failed: {result:?}");
    println!("[smoke-scene-ok] jw_login_webview_linux_bounds");
    // fix/smoke-gtk-exit 同款收尾绕过(见 smoke_scene_gtk_coexist 注释):
    // 断言全部已在上面完成, 这里只是跳过已知可能卡住的线程收尾阶段。
    use std::io::Write as _;
    let _ = std::io::stdout().flush();
    std::process::exit(0);
}

// fix/jw-login-linux 线上冒烟(Windows 对照项): 同一套正式入口在
// Windows(WebView2)上做同样的建窗+区域回读检查, 不涉及 GTK 泵循环
// (WebView2 消息随 winit 事件循环本身推进)。
#[test]
#[ignore = "CI only: Windows 教务登录网页建窗+区域回读冒烟 (子进程隔离), 本机禁跑 GUI"]
#[cfg(target_os = "windows")]
fn smoke_jw_login_webview_windows_bounds() {
    run_scene_subprocess(
        "smoke_scene_jw_login_webview_windows_bounds",
        "[smoke-scene-ok] jw_login_webview_windows_bounds",
    );
}

/// 子进程场景体: Windows 教务登录网页建窗+区域回读。
#[test]
#[ignore = "CI only: 子进程场景体, 由父测试 spawn 执行"]
#[cfg(target_os = "windows")]
fn smoke_scene_jw_login_webview_windows_bounds() {
    if std::env::var_os(CHILD_ENV).is_none() {
        println!("[smoke-scene-skip] jw_login_webview_windows_bounds (仅子进程执行)");
        return;
    }
    use sleepy_app::jw_login::cookie_bridge::ReqwestCookieJar;
    use sleepy_app::jw_login::host_wiring::egui_rect_to_webview_bounds;
    use sleepy_app::jw_login::runtime::{NavigationUrlState, ThreadViewportTimer};
    use sleepy_app::jw_login::shell::{open_login_webview, LoginShellConfig, SepProtocolState};

    #[derive(Default)]
    struct Probe {
        frames: u32,
        context: Option<wry::WebContext>,
        webview: Option<wry::WebView>,
        // 审查条目 15: 与 Linux 场景体同款两阶段推进, 理由见那边的
        // 字段注释——两次区域各自的期望值都用 `egui_rect_to_webview_
        // bounds` 这同一个生产纯函数现算。
        stage: u8,
        started: Option<Instant>,
    }

    impl eframe::App for Probe {
        fn ui(&mut self, _ui: &mut egui::Ui, frame: &mut eframe::Frame) {
            let ctx = _ui.ctx().clone();
            if self.frames == 0 {
                self.started = Some(Instant::now());
                let mut context = wry::WebContext::new(None);
                let config = LoginShellConfig {
                    url: "about:blank".to_string(),
                    desktop_ua: false,
                    recreate_key: 0,
                    declared_type: None,
                };
                let events = Arc::new(Mutex::new(Vec::new()));
                let (commands_tx, _commands_rx) = std::sync::mpsc::channel();
                let timer: Arc<dyn sleepy_app::jw_login::runtime::ViewportTimer + Send + Sync> =
                    Arc::new(ThreadViewportTimer);
                let sep_jar: Arc<Mutex<dyn sleepy_app::jw_login::cookies::CookieJar + Send>> =
                    Arc::new(Mutex::new(ReqwestCookieJar::new(Arc::new(
                        reqwest::cookie::Jar::default(),
                    ))));
                let navigation = Arc::new(Mutex::new(NavigationUrlState::new("about:blank")));
                let generation = Arc::new(AtomicU32::new(0));
                let mut sep_protocol_registered = false;
                let sep_current_identifier: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
                let webview = open_login_webview(
                    frame,
                    &mut context,
                    &config,
                    events,
                    commands_tx,
                    timer,
                    sep_jar,
                    navigation,
                    generation,
                    SepProtocolState {
                        registered: &mut sep_protocol_registered,
                        current_identifier: sep_current_identifier,
                    },
                )
                .expect("open_login_webview failed");
                self.context = Some(context);
                self.webview = Some(webview);
            }
            // 审查条目 15: 两阶段推进, 理由与 Linux 场景体同款(见那边的
            // 注释)——Windows WebView2 的区域/显隐调用不经 GTK 泵循环,
            // 随 winit 事件循环本身推进, 这里不需要额外的 pump 步骤。
            if self.stage == 0 {
                if let Some(webview) = &self.webview {
                    let rect =
                        egui::Rect::from_min_size(egui::pos2(37.0, 51.0), egui::vec2(400.0, 300.0));
                    if let Some(bounds) = egui_rect_to_webview_bounds(rect, 1.0) {
                        webview.set_bounds(bounds).expect("set_bounds failed");
                        let readback = webview.bounds().expect("bounds() failed");
                        let pos: wry::dpi::PhysicalPosition<i32> =
                            readback.position.to_physical(1.0);
                        let size: wry::dpi::PhysicalSize<u32> = readback.size.to_physical(1.0);
                        println!(
                            "[smoke-observe] stage0 readback pos=({},{}) size={}x{}",
                            pos.x, pos.y, size.width, size.height
                        );
                        assert_eq!(
                            (pos.x, pos.y),
                            (37, 51),
                            "第一次下发的非零位置必须原样回读, 不能停在原点"
                        );
                        assert_eq!(
                            (size.width, size.height),
                            (400, 300),
                            "第一次下发的尺寸必须原样回读"
                        );
                        webview.set_visible(true).expect("set_visible(true) failed");
                        self.stage = 1;
                    }
                }
            } else if self.stage == 1 {
                if let Some(webview) = &self.webview {
                    let rect =
                        egui::Rect::from_min_size(egui::pos2(12.0, 8.0), egui::vec2(650.0, 480.0));
                    let pixels_per_point = 2.0;
                    if let Some(bounds) = egui_rect_to_webview_bounds(rect, pixels_per_point) {
                        webview.set_bounds(bounds).expect("set_bounds failed");
                        let readback = webview.bounds().expect("bounds() failed");
                        let pos: wry::dpi::PhysicalPosition<i32> =
                            readback.position.to_physical(1.0);
                        let size: wry::dpi::PhysicalSize<u32> = readback.size.to_physical(1.0);
                        println!(
                            "[smoke-observe] stage1 readback pos=({},{}) size={}x{}",
                            pos.x, pos.y, size.width, size.height
                        );
                        assert_eq!(
                            (pos.x, pos.y),
                            (24, 16),
                            "第二次下发换了位置和缩放, 回读必须跟着变成新值(12,8)×2.0, 不是沿用第一次的(37,51)"
                        );
                        assert_eq!(
                            (size.width, size.height),
                            (1300, 960),
                            "第二次下发换了尺寸和缩放, 回读必须跟着变成新值(650,480)×2.0, 不是沿用第一次的400x300"
                        );
                        webview
                            .set_visible(false)
                            .expect("set_visible(false) failed");
                        self.stage = 2;
                    }
                }
            }
            if self.stage == 2 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint();
            }
            let elapsed = self.started.map(|t| t.elapsed()).unwrap_or_default();
            assert!(
                elapsed < Duration::from_secs(30),
                "jw login webview bounds smoke timed out (30s wall clock, stage={})",
                self.stage
            );
            self.frames += 1;
        }
    }

    let options = smoke_native_options();
    let result = eframe::run_native(
        "sleepy-smoke-jw-login-windows",
        options,
        Box::new(|_cc| Ok(Box::new(Probe::default()))),
    );
    assert!(result.is_ok(), "eframe run_native failed: {result:?}");
    println!("[smoke-scene-ok] jw_login_webview_windows_bounds");
    // 同款收尾绕过, 预防 WebView2/wry 线程收尾阶段偶发卡死(未在此
    // repo 实证, 与 Linux GTK 同款风险按保守处理)。
    use std::io::Write as _;
    let _ = std::io::stdout().flush();
    std::process::exit(0);
}

#[test]
#[ignore = "CI only: Windows 互斥/命名管道真实行为观察 (instance.rs:218-255)"]
#[cfg(target_os = "windows")]
fn smoke_windows_single_instance_pipe_behavior() {
    // 观察项 (增补 2): 陈旧 GetLastError / 取消后 Disconnect 竞态。
    // 真锁真管道: Primary acquire → Secondary notify → wait_notification
    // 收到载荷 → 超时路径可重入 → release。全部纯 IPC, 无 GUI。
    use sleepy_app::desktop::platform::instance::LocalInstanceBackend;
    use sleepy_app::desktop::single_instance::{launch_instance, InstanceBackend, InstanceLaunch};
    use std::time::Duration;

    let dir = std::env::temp_dir().join(format!("sleepy-smoke-instance-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let sock = dir.join("instance.sock");
    let primary = LocalInstanceBackend::new(sock.clone());
    let secondary = LocalInstanceBackend::new(sock.clone());
    assert_eq!(launch_instance(&primary).unwrap(), InstanceLaunch::Primary);
    assert_eq!(
        launch_instance(&secondary).unwrap(),
        InstanceLaunch::Secondary
    );
    let payload = primary.wait_notification(Duration::from_secs(5));
    assert_eq!(payload, Some(1u8), "wake payload lost through named pipe");
    // 超时路径: 无二次唤起, 应在 timeout 附近返回 None 且管道可重入。
    let t0 = std::time::Instant::now();
    let again = primary.wait_notification(Duration::from_millis(300));
    let elapsed = t0.elapsed();
    assert_eq!(again, None);
    assert!(
        elapsed >= Duration::from_millis(250),
        "timeout returned too early: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(3),
        "timeout blocked too long: {elapsed:?}"
    );
    // 取消后再唤起: 观察 Disconnect 竞态是否吞掉下一次通知。
    assert_eq!(
        launch_instance(&secondary).unwrap(),
        InstanceLaunch::Secondary
    );
    let payload2 = primary.wait_notification(Duration::from_secs(5));
    println!("[smoke-observe] post-cancel re-wake payload: {payload2:?}");
    assert_eq!(
        payload2,
        Some(1u8),
        "re-wake after cancel lost (Disconnect race)"
    );
    primary.release();
    let _ = std::fs::remove_dir_all(&dir);
}

/// CI 修复批 U1 契约锁 (控制器裁决 2026-12-15): 先 notify 后 wait 仍收到
/// payload。Secondary 的 Connect+Write+Close 全部完成后 Primary 才开始
/// wait_notification, ConnectNamedPipe 返回 FALSE+232/233 — 已写入内核
/// 缓冲的唤醒字节不得丢弃 (unix accept backlog 同语义)。纯 IPC 无 GUI,
/// 不 #[ignore]: fmt-clippy-test Windows 轨 cargo test --workspace 直接
/// 执行, CI 实证为绿证 (本机 macOS 不编译此分支)。
#[test]
#[cfg(target_os = "windows")]
fn notify_before_wait_still_delivers_wake_payload() {
    use sleepy_app::desktop::platform::instance::LocalInstanceBackend;
    use sleepy_app::desktop::single_instance::{launch_instance, InstanceBackend, InstanceLaunch};
    use std::time::Duration;

    let dir = std::env::temp_dir().join(format!("sleepy-contract-instance-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let sock = dir.join("instance.sock");
    let primary = LocalInstanceBackend::new(sock.clone());
    let secondary = LocalInstanceBackend::new(sock.clone());
    assert_eq!(launch_instance(&primary).unwrap(), InstanceLaunch::Primary);
    // 关键时序: notify (Connect+WriteFile+CloseHandle) 全部完成后才 wait。
    assert_eq!(
        launch_instance(&secondary).unwrap(),
        InstanceLaunch::Secondary
    );
    let payload = primary.wait_notification(Duration::from_secs(5));
    assert_eq!(
        payload,
        Some(1u8),
        "notify-before-wait wake payload lost (ConnectNamedPipe 232/233 早退丢弃)"
    );
    primary.release();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "CI only: unix 对端不写时读超时观察 (instance.rs:63 无读超时遗留)"]
#[cfg(unix)]
fn smoke_unix_peer_silent_read_timeout_observation() {
    // 观察项 (增补 2): unix wait_notification 的 stream.read 无读超时 —
    // 对端 connect 后不写字节时是否永久阻塞。本用例连上但不写,
    // 用子线程 + 通道超时观察; 阻塞即记观察 (不判失败, 归 shell-3 修复裁决)。
    use sleepy_app::desktop::platform::instance::LocalInstanceBackend;
    use sleepy_app::desktop::single_instance::InstanceBackend;
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    let dir = std::env::temp_dir().join(format!("sleepy-smoke-silent-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let sock = dir.join("instance.sock");
    let primary = LocalInstanceBackend::new(sock.clone());
    primary.try_acquire().unwrap();
    let silent = UnixStream::connect(&sock).unwrap(); // connect 后不写
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        let out = primary.wait_notification(Duration::from_millis(500));
        let _ = tx.send(out);
        primary
    });
    let observation = match rx.recv_timeout(Duration::from_secs(3)) {
        Ok(v) => format!("returned {v:?} within guard window"),
        Err(_) => "BLOCKED: stream.read has no read timeout (instance.rs:63)".to_string(),
    };
    println!("[smoke-observe] unix silent peer: {observation}");
    drop(silent); // 断开对端解除可能的阻塞
    let primary = handle.join().expect("observer thread");
    primary.release();
    let _ = std::fs::remove_dir_all(&dir);
    // 观察项语义: 只记录不判失败; 阻塞结论进 CI 日志供控制器裁决。
}

#[test]
#[ignore = "CI only: notify-rust/tray-icon/auto-launch 真实效果观察 (增补 2)"]
fn smoke_desktop_surfaces_observation() {
    // 观察项 (增补 2): NotificationSink expanded 展开区无 XDG 对位;
    // notify-rust/tray-icon/auto-launch 真实效果。CI 无真实桌面会话时
    // 预期降级/报错, 全部记观察不判失败 (真实效果归真机 verify 批)。
    match notify_rust::Notification::new()
        .summary("sleepy smoke")
        .body("desktop surface observation")
        .show()
    {
        Ok(_) => println!("[smoke-observe] notify-rust: sent"),
        Err(e) => println!("[smoke-observe] notify-rust failed: {e}"),
    }
    match tray_icon::TrayIconBuilder::new()
        .with_tooltip("sleepy smoke")
        .build()
    {
        Ok(_) => println!("[smoke-observe] tray-icon: built"),
        Err(e) => println!("[smoke-observe] tray-icon failed: {e}"),
    }
    println!(
        "[smoke-observe] NotificationSink expanded 展开区: XDG 无对位, 记台账 (desktop-1 移交)"
    );
    println!("[smoke-observe] AlarmPort 真实休眠/墙钟回拨: CI 无法模拟休眠, 归真机 verify 批");
    // auto-launch 写注册表/desktop file 属系统状态变更, CI 冒烟只做
    // is_enabled 只读查询, 不写自启项。
    match auto_launch::AutoLaunchBuilder::new()
        .set_app_name("sleepy-desktop-smoke")
        .set_app_path("/usr/bin/true")
        .build()
    {
        Ok(al) => match al.is_enabled() {
            Ok(v) => println!("[smoke-observe] auto-launch is_enabled: {v}"),
            Err(e) => println!("[smoke-observe] auto-launch query failed: {e}"),
        },
        Err(e) => println!("[smoke-observe] auto-launch build failed: {e}"),
    }
}

// D5 小窗视口首帧冒烟 (修复批 B2 单元 9): 主窗首帧后立即创建独立子视口,
// 子视口内按生产分发绘制 Today 小窗一帧, 再关子视口/主窗。判据 = 两视口
// 都至少真实渲染一帧且 eframe 退出码 0。本机禁开窗口, CI only。
#[test]
#[ignore = "CI only: 悬浮小窗子视口首帧 (子进程隔离); 本机 Hackintosh 禁跑"]
fn smoke_float_widget_viewport_first_frame() {
    run_scene_subprocess(
        "smoke_scene_float_widget_viewport",
        "[smoke-scene-ok] float_widget_viewport",
    );
}

/// 子进程场景体: 原 smoke_float_widget_viewport_first_frame 全部断言原样保留。
#[test]
#[ignore = "CI only: 子进程场景体, 由父测试 spawn 执行"]
fn smoke_scene_float_widget_viewport() {
    if std::env::var_os(CHILD_ENV).is_none() {
        println!("[smoke-scene-skip] float_widget_viewport (仅子进程执行)");
        return;
    }
    struct FloatViewportProbe {
        frames: Arc<AtomicU32>,
        child_frames: Arc<AtomicU32>,
        child_created: bool,
    }

    impl eframe::App for FloatViewportProbe {
        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            let ctx = ui.ctx().clone();
            let n = self.frames.fetch_add(1, Ordering::SeqCst);
            if n == 0 {
                let request = sleepy_app::screens::widgets::create::CreateRequest {
                    receiver_name: "TodayWidgetReceiver",
                    width_dp: 300.0,
                    height_dp: 250.0,
                    borderless: true,
                    settings:
                        sleepy_app::screens::widgets::settings::DesktopWidgetSettings::default(),
                    binding_table_id: None,
                };
                let viewport_id = sleepy_app::host::float_shell::widget_viewport_id(1);
                let builder = sleepy_app::host::float_runtime::viewport_builder(
                    &request,
                    ctx.pixels_per_point(),
                    sleepy_app::desktop::window_memory::WindowGeometry::default(),
                );
                let child_frames = self.child_frames.clone();
                let dark = ctx.global_style().visuals.dark_mode;
                let scheme = sleepy_app::theme::palette::light_scheme();
                let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
                let tj = sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned();
                let today_data = sleepy_app::widgets::models::WidgetData::new(
                    today,
                    Vec::new(),
                    tj.clone(),
                    false,
                );
                let days: Vec<sleepy_app::widgets::models::DayData> = Vec::new();
                let week = sleepy_app::widgets::models::WeekData::new(days.clone(), false);
                let two_day = sleepy_app::widgets::models::TwoDayData::new(days, false);
                let _ = dark;
                ctx.show_viewport_immediate(viewport_id, builder, |vui, _class| {
                    let c = child_frames.fetch_add(1, Ordering::SeqCst);
                    if c == 0 {
                        vui.ctx().request_repaint_of(viewport_id);
                    } else {
                        vui.ctx()
                            .send_viewport_cmd_to(viewport_id, egui::ViewportCommand::Close);
                    }
                    egui::CentralPanel::default().show(vui, |vui| {
                        sleepy_app::host::float_runtime::paint_widget_form(
                            vui,
                            &scheme,
                            &sleepy_core::prefs::store::JsonFilePrefs::in_memory(),
                            sleepy_app::widgets::forms::WidgetFamily::Today,
                            &today_data,
                            &two_day,
                            &week,
                            today,
                            None,
                            vui.available_width(),
                            vui.available_height(),
                            |_| 0xFFE57373,
                        );
                    });
                });
                self.child_created = true;
            }
            if n >= 2 && self.child_created {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint();
            }
        }
    }

    let frames = Arc::new(AtomicU32::new(0));
    let child_frames = Arc::new(AtomicU32::new(0));
    let options = smoke_native_options();
    let frames2 = frames.clone();
    let child2 = child_frames.clone();
    let result = eframe::run_native(
        "sleepy-smoke-float-widget",
        options,
        Box::new(move |_cc| {
            Ok(Box::new(FloatViewportProbe {
                frames: frames2,
                child_frames: child2,
                child_created: false,
            }))
        }),
    );
    assert!(result.is_ok(), "eframe run_native failed: {result:?}");
    assert!(frames.load(Ordering::SeqCst) >= 1, "主窗未渲染首帧");
    assert!(
        child_frames.load(Ordering::SeqCst) >= 1,
        "小窗子视口未渲染首帧(创建通路未接通)"
    );
    println!("[smoke-scene-ok] float_widget_viewport");
}

/// 诊断自检 (fix/gtk-exit-hang 批): 验证 `dump_hung_child_diagnostics` 真的
/// 跑在 `run_scene_subprocess` 那条超时分支里(复用同一个
/// `wait_child_with_diag`, 不是另起一套逻辑去猜诊断"应该"长什么样), 诊断
/// 文本含真实线程信息, 且超时子进程被正确 `kill`+`wait` 回收、不残留僵尸。
/// 用一个故意不在很短超时内退出的普通 `sleep` 子进程代替真正的冒烟场景,
/// 不依赖 GUI/xvfb/wgpu, 非 `#[ignore]`, 本机与 CI 都能跑。
#[cfg(target_os = "linux")]
#[test]
fn hung_child_diagnostic_is_captured_and_child_reaped() {
    let mut child = std::process::Command::new("sleep")
        .arg("30")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn sleep child");
    let pid = child.id();
    let stdout_reader = PipeReader::spawn(child.stdout.take().expect("sleep stdout piped"));
    let stderr_reader = PipeReader::spawn(child.stderr.take().expect("sleep stderr piped"));

    let outcome = wait_child_with_diag(
        child,
        Duration::from_millis(500),
        &stdout_reader,
        &stderr_reader,
    );

    let diag = match outcome {
        WaitOutcome::TimedOut(diag, _, _) => diag,
        WaitOutcome::Exited(status, _, _) => {
            panic!("sleep 30 子进程不该在 500ms 内退出, 但已退出: {status:?}")
        }
    };
    assert!(
        diag.contains("tid=") && diag.contains("comm="),
        "diagnostic text missing per-thread info (tid=/comm=):\n{diag}"
    );

    // wait_child_with_diag 内部已 kill+wait 过子进程(不残留僵尸); 这里再
    // 独立确认一次: /proc/<pid> 应该已经消失(子进程句柄已被消耗, 没法再
    // waitpid 一次, 探测 /proc 是能不依赖该句柄复核回收结果的办法)。
    let proc_path = format!("/proc/{pid}");
    let deadline = Instant::now() + Duration::from_secs(5);
    while std::path::Path::new(&proc_path).exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        !std::path::Path::new(&proc_path).exists(),
        "child pid={pid} still present under /proc after kill+wait (not reaped)"
    );
}

/// 提醒运行时冒烟: 构造 `ReminderRuntime` 并推进一次 `tick`, 只断言不崩溃,
/// 不发真实系统通知 (用本文件自带的记录型测试替身代替 `NotifyRustSink`),
/// 不建窗口/EventLoop, 不加长等待。不碰节假日真实网络: 取数管线类型沿用
/// 生产 `ReqwestHolidayHttp`/`ThreadFetchSpawner`, 但表/课程为空, `tick`
/// 不会走到任何会发起请求的到点分支。
mod reminder_runtime_smoke {
    use chrono::NaiveDate;
    use sleepy_app::desktop::notify::{DesktopNotification, NotificationSink};
    use sleepy_app::desktop::reminder::Clock;
    use sleepy_app::desktop::reminder_runtime::alarm_port::ProductionBeforeClassEnv;
    use sleepy_app::desktop::reminder_runtime::courses_source::ProductionCoursesSource;
    use sleepy_app::desktop::reminder_runtime::facade::ReminderRuntime;
    use sleepy_app::host::holiday_fetch_pipeline::{HolidayFetchPipeline, ThreadFetchSpawner};
    use sleepy_app::host::holiday_network::ReqwestHolidayHttp;
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

    /// 固定墙钟, 不读真实系统时间, 保证用例确定、不依赖运行瞬间。
    struct FixedClock(i64);

    impl Clock for FixedClock {
        fn now_epoch_ms(&self) -> i64 {
            self.0
        }
        fn today(&self) -> NaiveDate {
            self.now_local().date()
        }
    }

    /// 记录型通知出口替身: 只记进内存向量, 不碰真实系统通知 (对位
    /// facade.rs 测试模块内的 `RecordingSink`, 本文件是独立 crate 的集成
    /// 测试, 不能直接复用那个 `cfg(test)` 私有类型, 原样照抄一份)。
    #[derive(Default)]
    struct RecordingSink {
        shown: Vec<DesktopNotification>,
    }

    impl NotificationSink for RecordingSink {
        fn show(&mut self, notification: &DesktopNotification) -> Result<(), String> {
            self.shown.push(notification.clone());
            Ok(())
        }
    }

    #[test]
    fn reminder_runtime_tick_does_not_panic() {
        let today = NaiveDate::from_ymd_opt(2026, 9, 7).unwrap();
        let clock = FixedClock(1_757_206_800_000);
        let env = ProductionBeforeClassEnv::new(AppPrefs::new(JsonFilePrefs::in_memory()));
        let pipeline = HolidayFetchPipeline::new(ReqwestHolidayHttp, ThreadFetchSpawner);
        let source = ProductionCoursesSource::new(
            Vec::new(),
            Vec::new(),
            Vec::new(),
            None,
            today,
            pipeline,
            AppPrefs::new(JsonFilePrefs::in_memory()),
        );

        // `ReminderRuntime::new` 内部已经跑一次首帧 `tick`; 构造本身不崩溃
        // 就先验证了一半。
        let (mut runtime, _first_report) =
            ReminderRuntime::new(clock, env, source, RecordingSink::default(), None, false, 0);

        // 再显式推进一次 tick, 覆盖"宿主接线后反复调用"这条路径。表/课程
        // 为空, 不会命中任何到点分支, 也就不会发起节假日网络请求。
        let _second_report = runtime.tick(None, false);
    }
}
