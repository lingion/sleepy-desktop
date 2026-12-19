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
fn run_scene_subprocess(scene_test: &str, marker: &str) {
    let exe = std::env::current_exe().expect("current_exe (test binary)");
    let data_dir = SmokeDataDir::create();
    let out = std::process::Command::new(exe)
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
        .output()
        .expect("spawn smoke scene child");
    drop(data_dir);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    println!("[smoke-child stdout]\n{stdout}");
    if !stderr.is_empty() {
        println!("[smoke-child stderr]\n{stderr}");
    }
    assert!(
        out.status.success(),
        "smoke scene child {scene_test} failed: {}\n{stdout}\n{stderr}",
        out.status
    );
    assert!(
        stdout.contains(marker),
        "smoke scene child missing marker {marker}\n{stdout}"
    );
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
