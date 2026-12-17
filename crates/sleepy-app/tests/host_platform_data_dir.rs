//! 数据目录修复契约。
//!
//! 解析是纯函数: 覆盖变量、每用户本地数据目录与可执行文件路径全部注入, 不读也不改
//! 进程环境。夹具路径一律由 std::env::temp_dir 派生, 在 Windows、Linux、macOS 上都是
//! 绝对路径; 只有 ensure_root 与 prepare 的用例在临时目录下真实建目录, 结束即清理。
//! 各平台的每用户目录约定由 dirs::data_local_dir 提供, 按平台各锁一条,
//! 只读进程环境, 在对应平台上运行 (本机 macOS, CI 的 Linux 与 Windows)。
//! 单实例基准路径按平台取: unix 跟数据根目录走, 没有根目录
//! 时为空; Windows 保持固定名。

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use sleepy_app::desktop::platform::data_dir::{
    instance_base_path, resolve_data_root, DataDirInputs, DataPaths, PrepareError, APP_DIR_NAME,
    DATA_DIR_ENV, INSTANCE_SOCK_FILE,
};

/// 夹具: 临时目录下的绝对路径 (只拼路径, 不建目录)。
fn fixture(name: &str) -> PathBuf {
    std::env::temp_dir()
        .join("sleepy-data-dir-fixture")
        .join(name)
}

/// 夹具: 本用例专用的真实临时目录 (按进程号与用例名区分), 离开作用域即清理,
/// 断言失败时也不留残留。
struct Scratch(PathBuf);

impl Scratch {
    fn new(case: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sleepy-data-dir-{}-{case}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

#[test]
fn user_data_dir_gets_the_app_subdirectory() {
    let inputs = DataDirInputs {
        override_dir: None,
        user_data_dir: Some(fixture("local")),
        exe_path: Some(fixture("bin").join("sleepy-desktop")),
    };
    assert_eq!(
        resolve_data_root(&inputs),
        Some(fixture("local").join(APP_DIR_NAME))
    );
}

#[test]
fn absolute_override_replaces_the_root_without_subdirectory() {
    let inputs = DataDirInputs {
        override_dir: Some(fixture("override").into_os_string()),
        user_data_dir: Some(fixture("local")),
        exe_path: Some(fixture("bin").join("sleepy-desktop")),
    };
    assert_eq!(resolve_data_root(&inputs), Some(fixture("override")));
}

#[test]
fn relative_override_is_ignored() {
    let inputs = DataDirInputs {
        override_dir: Some(OsString::from("relative-data")),
        user_data_dir: Some(fixture("local")),
        exe_path: None,
    };
    assert_eq!(
        resolve_data_root(&inputs),
        Some(fixture("local").join(APP_DIR_NAME))
    );
}

#[test]
fn empty_override_is_ignored() {
    let inputs = DataDirInputs {
        override_dir: Some(OsString::new()),
        user_data_dir: Some(fixture("local")),
        exe_path: None,
    };
    assert_eq!(
        resolve_data_root(&inputs),
        Some(fixture("local").join(APP_DIR_NAME))
    );
}

#[test]
fn missing_user_data_dir_falls_back_to_the_executable_directory() {
    let inputs = DataDirInputs {
        override_dir: None,
        user_data_dir: None,
        exe_path: Some(fixture("bin").join("sleepy-desktop")),
    };
    assert_eq!(resolve_data_root(&inputs), Some(fixture("bin")));
}

#[test]
fn relative_user_data_dir_is_skipped_for_the_executable_directory() {
    let inputs = DataDirInputs {
        override_dir: None,
        user_data_dir: Some(PathBuf::from("relative-local")),
        exe_path: Some(fixture("bin").join("sleepy-desktop")),
    };
    assert_eq!(resolve_data_root(&inputs), Some(fixture("bin")));
}

#[test]
fn relative_candidates_never_become_the_root() {
    let inputs = DataDirInputs {
        override_dir: Some(OsString::from("relative-data")),
        user_data_dir: Some(PathBuf::from("relative-local")),
        exe_path: Some(PathBuf::from("sleepy-desktop")),
    };
    assert_eq!(resolve_data_root(&inputs), None);
}

#[test]
fn nothing_available_resolves_to_none_not_the_working_directory() {
    assert_eq!(resolve_data_root(&DataDirInputs::default()), None);
}

#[test]
fn every_resolved_root_is_absolute() {
    let overrides = [
        None,
        Some(OsString::new()),
        Some(OsString::from("relative-data")),
        Some(fixture("override").into_os_string()),
    ];
    let user_dirs = [
        None,
        Some(PathBuf::from("relative-local")),
        Some(fixture("local")),
    ];
    let exe_paths = [
        None,
        Some(PathBuf::from("sleepy-desktop")),
        Some(fixture("bin").join("sleepy-desktop")),
    ];
    let mut resolved = 0;
    for override_dir in &overrides {
        for user_data_dir in &user_dirs {
            for exe_path in &exe_paths {
                let inputs = DataDirInputs {
                    override_dir: override_dir.clone(),
                    user_data_dir: user_data_dir.clone(),
                    exe_path: exe_path.clone(),
                };
                if let Some(root) = resolve_data_root(&inputs) {
                    assert!(root.is_absolute(), "{inputs:?} 解析出了相对路径 {root:?}");
                    resolved += 1;
                }
            }
        }
    }
    // 36 组输入里, 覆盖不可用 3 种乘每用户目录不可用 2 种乘可执行文件不可用 2 种,
    // 共 12 组三路全空, 解析为空; 其余 24 组都必须解析出绝对路径。
    assert_eq!(resolved, 24);
}

#[test]
fn data_files_sit_directly_under_the_root_with_baseline_names() {
    let root = fixture("root");
    let paths = DataPaths::at(root.clone()).expect("绝对路径可以作根目录");
    assert_eq!(paths.root(), root.as_path());
    assert_eq!(paths.db(), root.join("sleepy.db"));
    assert_eq!(paths.prefs(), root.join("sleepy_prefs.json"));
    assert_eq!(paths.webdav_prefs(), root.join("sleepy_webdav.json"));
    assert_eq!(paths.instance_sock(), root.join("sleepy_instance.sock"));
}

#[test]
fn data_paths_refuse_a_relative_root() {
    assert_eq!(DataPaths::at("relative-root"), None);
}

#[test]
fn resolve_and_at_agree_on_the_same_root() {
    let inputs = DataDirInputs {
        override_dir: Some(fixture("override").into_os_string()),
        ..DataDirInputs::default()
    };
    assert_eq!(
        DataPaths::resolve(&inputs),
        DataPaths::at(fixture("override"))
    );
}

#[test]
fn ensure_root_creates_missing_nested_directories_idempotently() {
    let scratch = Scratch::new("ensure");
    let root = scratch.0.join("nested").join(APP_DIR_NAME);
    let paths = DataPaths::at(root.clone()).expect("绝对路径");
    paths.ensure_root().expect("首次建目录");
    assert!(root.is_dir(), "ensure_root 之后根目录必须存在");
    paths.ensure_root().expect("目录已存在时再建仍然成功");
}

#[test]
fn ensure_root_reports_failure_so_callers_can_fall_back_to_memory() {
    let scratch = Scratch::new("blocked");
    std::fs::create_dir_all(&scratch.0).expect("临时目录");
    let blocker = scratch.0.join("plain-file");
    std::fs::write(&blocker, b"x").expect("占位文件");
    let paths = DataPaths::at(blocker.join("data")).expect("绝对路径");
    assert!(
        paths.ensure_root().is_err(),
        "父路径是普通文件时建目录必须返回错误, 由调用方回落内存"
    );
}

#[test]
fn prepare_creates_the_root_and_returns_its_paths() {
    let scratch = Scratch::new("prepare");
    let root = scratch.0.join("nested").join(APP_DIR_NAME);
    let inputs = DataDirInputs {
        override_dir: Some(root.clone().into_os_string()),
        user_data_dir: None,
        exe_path: None,
    };
    let paths = DataPaths::prepare(&inputs).expect("根目录能解析且能建出时不为空");
    assert_eq!(paths.root(), root.as_path());
    assert!(root.is_dir(), "prepare 之后根目录必须已经建出");
}

/// 根目录能解析而建目录失败时, 偏好与库走同一条内存路; 错误带着建不出的根目录路径与
/// 原始的 io 错误往上传, 不在 prepare 里被吞掉。
#[test]
fn prepare_reports_the_root_and_error_when_the_root_cannot_be_created() {
    let scratch = Scratch::new("prepare-blocked");
    std::fs::create_dir_all(&scratch.0).expect("临时目录");
    let blocker = scratch.0.join("plain-file");
    std::fs::write(&blocker, b"x").expect("占位文件");
    let root = blocker.join("data");
    let expected_kind = std::fs::create_dir_all(&root)
        .expect_err("前提: 父路径是普通文件时建目录失败")
        .kind();
    let inputs = DataDirInputs {
        override_dir: Some(root.clone().into_os_string()),
        user_data_dir: None,
        exe_path: None,
    };
    assert!(DataPaths::resolve(&inputs).is_some(), "前提: 根目录能解析");
    let err =
        DataPaths::prepare(&inputs).expect_err("建目录失败时必须返回错误, 由调用方整体回落内存");
    assert!(
        matches!(&err, PrepareError::CreateRoot { root: r, error } if r == &root && error.kind() == expected_kind),
        "错误必须带上建不出的根目录 {root:?} 与原始 io 错误 ({expected_kind:?}), 实得 {err:?}"
    );
}

#[test]
fn prepare_reports_unresolved_when_nothing_resolves() {
    let err =
        DataPaths::prepare(&DataDirInputs::default()).expect_err("三路都不可用时必须返回错误");
    assert!(matches!(err, PrepareError::Unresolved), "实得 {err:?}");
}

/// 降级为只在内存时写一行原因: 建目录失败时含数据根路径与 io 错误原文。这里把输出接到
/// 缓冲区上检查内容; 生产入口 prepare_from_process 接的是 stderr。
#[test]
fn prepare_reporting_writes_the_root_and_error_when_falling_back_to_memory() {
    let scratch = Scratch::new("report-blocked");
    std::fs::create_dir_all(&scratch.0).expect("临时目录");
    let blocker = scratch.0.join("plain-file");
    std::fs::write(&blocker, b"x").expect("占位文件");
    let root = blocker.join("data");
    let expected_error = std::fs::create_dir_all(&root)
        .expect_err("前提: 父路径是普通文件时建目录失败")
        .to_string();
    let inputs = DataDirInputs {
        override_dir: Some(root.clone().into_os_string()),
        user_data_dir: None,
        exe_path: None,
    };
    let mut out = Vec::new();
    assert_eq!(
        DataPaths::prepare_reporting(&inputs, &mut out),
        None,
        "建目录失败时为空, 数据整体回落内存"
    );
    let text = String::from_utf8(out).expect("提示是 utf-8 文本");
    assert_eq!(text.lines().count(), 1, "降级时只写一行: {text:?}");
    assert!(
        text.contains(&root.display().to_string()),
        "必须写出数据根路径 {root:?}: {text:?}"
    );
    assert!(
        text.contains(&expected_error),
        "必须写出 io 错误原文 {expected_error:?}: {text:?}"
    );
}

#[test]
fn prepare_reporting_says_why_when_nothing_resolves() {
    let mut out = Vec::new();
    assert_eq!(
        DataPaths::prepare_reporting(&DataDirInputs::default(), &mut out),
        None
    );
    let text = String::from_utf8(out).expect("提示是 utf-8 文本");
    assert_eq!(text.lines().count(), 1, "降级时只写一行: {text:?}");
    assert!(
        text.contains(&PrepareError::Unresolved.to_string()),
        "必须写出解析不到的原因: {text:?}"
    );
}

#[test]
fn prepare_reporting_is_silent_when_the_root_is_ready() {
    let scratch = Scratch::new("report-ready");
    let root = scratch.0.join(APP_DIR_NAME);
    let inputs = DataDirInputs {
        override_dir: Some(root.clone().into_os_string()),
        user_data_dir: None,
        exe_path: None,
    };
    let mut out = Vec::new();
    let paths = DataPaths::prepare_reporting(&inputs, &mut out).expect("根目录能建出时不为空");
    assert_eq!(paths.root(), root.as_path());
    assert!(
        out.is_empty(),
        "正常启动不写提示: {:?}",
        String::from_utf8_lossy(&out)
    );
}

/// unix: 锁文件与唤起 socket 是真实落盘的文件, 基准路径跟数据
/// 根目录走, 就在根目录正下方, 是绝对路径。
#[cfg(unix)]
#[test]
fn instance_base_path_follows_the_data_root_on_unix() {
    let root = fixture("root");
    let paths = DataPaths::at(root.clone()).expect("绝对路径可以作根目录");
    let base = instance_base_path(Some(&paths)).expect("有数据根目录时必有基准路径");
    assert_eq!(base, root.join(INSTANCE_SOCK_FILE));
    assert!(base.is_absolute(), "{base:?} 不是绝对路径");
}

/// unix: 没有数据根目录时为空, 调用方不做单实例、走降级直启,
/// 绝不退到相对工作目录的固定名。
#[cfg(unix)]
#[test]
fn instance_base_path_is_none_without_a_data_root_on_unix() {
    assert_eq!(instance_base_path(None), None);
}

/// Windows: 互斥体与命名管道不落盘, 名字由固定的相对字符串
/// 派生, 与工作目录和数据根目录都无关, 保持原样。
#[cfg(windows)]
#[test]
fn instance_base_path_keeps_the_fixed_name_on_windows() {
    let paths = DataPaths::at(fixture("root")).expect("绝对路径可以作根目录");
    let fixed = Some(PathBuf::from(INSTANCE_SOCK_FILE));
    assert_eq!(instance_base_path(Some(&paths)), fixed);
    assert_eq!(instance_base_path(None), fixed);
}

#[test]
fn override_variable_name_is_the_smoke_seam() {
    assert_eq!(DATA_DIR_ENV, "SLEEPY_DATA_DIR");
}

#[test]
fn app_directory_name_is_the_packaging_identifier() {
    let root = repo_root();
    let control =
        std::fs::read_to_string(root.join("packaging/linux/deb/control")).expect("deb control");
    assert!(
        control
            .lines()
            .any(|line| line == format!("Package: {APP_DIR_NAME}")),
        "deb 包名必须与数据目录子目录名一致"
    );
    let desktop = std::fs::read_to_string(root.join("packaging/linux/sleepy-desktop.desktop"))
        .expect("desktop file");
    assert!(
        desktop
            .lines()
            .any(|line| line == format!("StartupWMClass={APP_DIR_NAME}")),
        "desktop 条目的 StartupWMClass 必须与数据目录子目录名一致"
    );
}

#[test]
fn production_resolution_uses_the_user_data_dir_not_the_crate_or_working_directory() {
    let paths = DataPaths::from_process().expect("本机与 CI 都取得到每用户目录或可执行文件目录");
    assert!(
        paths.root().is_absolute(),
        "{:?} 不是绝对路径",
        paths.root()
    );
    // 覆盖变量只有是绝对路径时才生效; 空串与相对路径按规则被忽略, 生产解析仍走
    // 默认分支, 下面三项断言照常执行。只有覆盖真正生效时, 才改为核对根目录就是覆盖值本身。
    let effective_override = std::env::var_os(DATA_DIR_ENV)
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute());
    if let Some(dir) = effective_override {
        assert_eq!(
            paths.root(),
            dir.as_path(),
            "覆盖变量生效时直接作根目录, 不加子目录"
        );
        return;
    }
    assert!(
        paths.root().ends_with(APP_DIR_NAME),
        "覆盖变量未生效时生产默认走每用户目录分支: {:?}",
        paths.root()
    );
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    assert!(
        !paths.root().starts_with(crate_dir),
        "{:?} 落进了 crate 目录",
        paths.root()
    );
    let cwd = std::env::current_dir().expect("工作目录");
    assert_ne!(paths.root(), cwd.as_path(), "数据根目录不得是工作目录");
}

/// macOS 的每用户本地数据目录: ~/Library/Application Support。
#[cfg(target_os = "macos")]
#[test]
fn macos_user_data_dir_is_application_support() {
    let home = dirs::home_dir().expect("home");
    assert_eq!(
        DataDirInputs::from_process().user_data_dir,
        Some(home.join("Library").join("Application Support"))
    );
}

/// Linux 的每用户本地数据目录: $XDG_DATA_HOME 为绝对路径时取它, 否则 ~/.local/share。
#[cfg(target_os = "linux")]
#[test]
fn linux_user_data_dir_is_xdg_data_home_or_local_share() {
    let expected = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| dirs::home_dir().map(|home| home.join(".local").join("share")));
    assert_eq!(DataDirInputs::from_process().user_data_dir, expected);
}

/// Windows 的每用户本地数据目录: %LOCALAPPDATA% (已知文件夹 LocalAppData)。两侧规范化后比较,
/// 避免短文件名与大小写写法不同造成误报。
#[cfg(windows)]
#[test]
fn windows_user_data_dir_is_local_app_data() {
    let actual = DataDirInputs::from_process()
        .user_data_dir
        .expect("LocalAppData 已知文件夹");
    let expected = PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA"));
    assert_eq!(
        std::fs::canonicalize(actual).expect("规范化已知文件夹路径"),
        std::fs::canonicalize(expected).expect("规范化 LOCALAPPDATA")
    );
}
