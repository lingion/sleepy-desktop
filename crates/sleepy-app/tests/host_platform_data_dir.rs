//! 数据目录修复契约。
//!
//! 解析是纯函数: 覆盖变量、每用户本地数据目录与可执行文件路径全部注入, 不读也不改
//! 进程环境。夹具路径一律由 std::env::temp_dir 派生, 在 Windows、Linux、macOS 上都是
//! 绝对路径; 只有 ensure_root 与 prepare 的用例在临时目录下真实建目录, 结束即清理。
//! 各平台的每用户目录约定由 dirs::data_local_dir 提供, 按平台各锁一条,
//! 只读进程环境, 在对应平台上运行 (本机 macOS, CI 的 Linux 与 Windows)。
//! 单实例基准路径按平台取: unix 跟数据根目录走, 没有根目录
//! 时为空; Windows 保持固定名。unix 的 socket 路径超过上限时改用临时目录下的短路径,
//! 锁文件仍在数据根目录; 这几条用例的路径长短都与 TMPDIR 的长度无关。

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use sleepy_app::desktop::platform::data_dir::{
    instance_base_path, resolve_data_root, DataDirInputs, DataPaths, PrepareError, APP_DIR_NAME,
    DATA_DIR_ENV, INSTANCE_SOCK_FILE,
};
#[cfg(unix)]
use sleepy_app::desktop::platform::data_dir::{
    socket_owner_ok, unix_instance_paths, SocketDirInputs, SOCKET_PATH_MAX,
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
    assert_eq!(paths.alarm_ledger(), root.join("sleepy_alarm_ledger.json"));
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

/// unix: 基准路径不超过上限时原样用, 锁文件取同名 .lock, 都在数据根目录, 不写提示。
/// 根目录取 /tmp 下的短路径, 不随 TMPDIR 的长度变; 这一支只拼路径, 不碰文件系统。
#[cfg(unix)]
#[test]
fn instance_paths_keep_a_short_base_in_the_data_root_on_unix() {
    let root = Path::new("/tmp/sleepy-data-dir-short");
    let base = root.join(INSTANCE_SOCK_FILE);
    let env = SocketDirInputs {
        private_dir: Some(PathBuf::from("/run/user/1000")),
        uid: 1000,
    };
    let paths = unix_instance_paths(&base, &env).expect("短基准路径必有结果");
    assert_eq!(paths.sock, base);
    assert_eq!(paths.lock, root.join("sleepy_instance.lock"));
    assert_eq!(paths.notice, None, "不改用短路径时不写提示");
}

/// 超长数据根目录: 在本用例的临时目录下建一层 120 字节的目录名, 不论 TMPDIR 多长,
/// 基准路径都超过上限。
#[cfg(unix)]
fn overlong_root(scratch: &Scratch, fill: char) -> PathBuf {
    let root = scratch.0.join(fill.to_string().repeat(120));
    std::fs::create_dir_all(&root).expect("建超长数据根目录");
    root
}

/// unix: 基准路径超过上限时, socket 改用每用户私有临时目录下的短路径, 不超上限, 两次解析
/// 结果一致; 文件名是 sleepy- 加 16 位十六进制哈希, 私有目录下不带 uid; 锁文件仍在数据
/// 根目录; 提示含原因、默认路径与实际路径。
#[cfg(unix)]
#[test]
fn instance_paths_shorten_an_overlong_socket_path_on_unix() {
    let scratch = Scratch::new("long-root");
    let root = overlong_root(&scratch, 'd');
    let base = root.join(INSTANCE_SOCK_FILE);
    assert!(
        base.as_os_str().len() > SOCKET_PATH_MAX,
        "前提: 基准路径超过上限"
    );
    let env = SocketDirInputs {
        private_dir: Some(PathBuf::from("/run/user/1000")),
        uid: 1000,
    };
    let first = unix_instance_paths(&base, &env).expect("超长时必有短路径");
    let second = unix_instance_paths(&base, &env).expect("超长时必有短路径");
    assert_eq!(first, second, "两次解析必须一致");
    assert!(
        first.sock.as_os_str().len() <= SOCKET_PATH_MAX,
        "socket 路径不超上限: {:?}",
        first.sock
    );
    assert_eq!(
        first.sock.parent(),
        Some(Path::new("/run/user/1000")),
        "先用每用户私有临时目录"
    );
    let name = first
        .sock
        .file_name()
        .and_then(|name| name.to_str())
        .expect("文件名是 utf-8");
    let hash = name
        .strip_prefix("sleepy-")
        .and_then(|rest| rest.strip_suffix(".sock"))
        .expect("文件名形如 sleepy-<哈希>.sock");
    assert!(
        hash.len() == 16 && hash.chars().all(|c| c.is_ascii_hexdigit()),
        "私有目录下文件名只含 16 位十六进制哈希: {name}"
    );
    assert_eq!(
        first.lock,
        root.join("sleepy_instance.lock"),
        "锁文件仍在数据根目录"
    );
    let notice = first.notice.as_deref().expect("改用短路径时必有提示");
    assert!(
        notice.contains(&base.display().to_string()),
        "提示含默认路径: {notice}"
    );
    assert!(
        notice.contains(&first.sock.display().to_string()),
        "提示含实际路径: {notice}"
    );
    assert!(
        notice.contains(&SOCKET_PATH_MAX.to_string()),
        "提示含原因 (路径上限): {notice}"
    );
}

/// unix: 没有私有临时目录, 它不是绝对路径, 或它本身长到放不下时, 只能落到共享的 /tmp,
/// 文件名带 uid。
#[cfg(unix)]
#[test]
fn instance_paths_fall_back_to_shared_tmp_with_the_uid_on_unix() {
    let scratch = Scratch::new("long-root-shared");
    let root = overlong_root(&scratch, 'd');
    let base = root.join(INSTANCE_SOCK_FILE);
    let too_long = Path::new("/tmp").join("p".repeat(110));
    for private_dir in [
        None,
        Some(PathBuf::from("relative-runtime")),
        Some(too_long),
    ] {
        let env = SocketDirInputs {
            private_dir: private_dir.clone(),
            uid: 4242,
        };
        let paths = unix_instance_paths(&base, &env).expect("共享 /tmp 总放得下");
        assert_eq!(
            paths.sock.parent(),
            Some(Path::new("/tmp")),
            "私有目录 {private_dir:?} 不可用时落 /tmp"
        );
        let name = paths
            .sock
            .file_name()
            .and_then(|name| name.to_str())
            .expect("文件名是 utf-8");
        assert!(
            name.starts_with("sleepy-4242-") && name.ends_with(".sock"),
            "共享目录下文件名带 uid: {name}"
        );
        assert!(paths.sock.as_os_str().len() <= SOCKET_PATH_MAX);
        assert_eq!(paths.lock, root.join("sleepy_instance.lock"));
    }
}

/// unix: 文件名取数据根目录规范路径的哈希。经符号链接指到同一个根目录时算出同一个名字,
/// 主、次实例换个写法也对得上; 不同的根目录算出不同的名字。
#[cfg(unix)]
#[test]
fn instance_paths_hash_the_canonical_data_root_on_unix() {
    let scratch = Scratch::new("long-root-canonical");
    let root = overlong_root(&scratch, 'd');
    let other = overlong_root(&scratch, 'e');
    let link = scratch.0.join("l".repeat(120));
    std::os::unix::fs::symlink(&root, &link).expect("建指向根目录的符号链接");
    let env = SocketDirInputs {
        private_dir: Some(PathBuf::from("/run/user/1000")),
        uid: 1000,
    };
    let sock = |dir: &Path| {
        unix_instance_paths(&dir.join(INSTANCE_SOCK_FILE), &env)
            .expect("超长时必有短路径")
            .sock
    };
    assert_eq!(sock(&link), sock(&root), "同一个根目录换个写法, 名字不变");
    assert_ne!(sock(&other), sock(&root), "不同的根目录, 名字不同");
}

/// unix: 连接前核对 socket 属主: 不存在时可用 (首实例稍后自己建), 属主是当前用户时可用,
/// 对不上时不可用。
#[cfg(unix)]
#[test]
fn socket_owner_check_accepts_only_missing_or_own_files_on_unix() {
    use std::os::unix::fs::MetadataExt;
    let scratch = Scratch::new("socket-owner");
    std::fs::create_dir_all(&scratch.0).expect("临时目录");
    let uid = std::fs::metadata(&scratch.0).expect("临时目录元数据").uid();
    let path = scratch.0.join("sleepy-owner.sock");
    assert!(socket_owner_ok(&path, uid), "不存在时可用");
    std::fs::write(&path, b"").expect("占位文件");
    assert!(socket_owner_ok(&path, uid), "属主是当前用户时可用");
    assert!(
        !socket_owner_ok(&path, uid.wrapping_add(1)),
        "属主对不上时不可用"
    );
}

/// unix: 采集进程环境时 uid 取当前用户; 私有临时目录 macOS 取 TMPDIR, 其他 unix 取
/// XDG_RUNTIME_DIR。只读进程环境。
#[cfg(unix)]
#[test]
fn socket_dir_inputs_from_process_read_the_current_user_on_unix() {
    use std::os::unix::fs::MetadataExt;
    let scratch = Scratch::new("socket-env");
    std::fs::create_dir_all(&scratch.0).expect("临时目录");
    let uid = std::fs::metadata(&scratch.0).expect("临时目录元数据").uid();
    let var = if cfg!(target_os = "macos") {
        "TMPDIR"
    } else {
        "XDG_RUNTIME_DIR"
    };
    let inputs = SocketDirInputs::from_process();
    assert_eq!(inputs.uid, uid, "uid 取当前用户");
    assert_eq!(inputs.private_dir, std::env::var_os(var).map(PathBuf::from));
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
