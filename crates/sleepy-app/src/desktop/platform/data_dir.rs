//! 数据目录修复: 库、偏好与 WebDAV 端点
//! 文档统一的落盘根目录。
//!
//! 安卓基线把库、偏好与 WebDAV 凭据放在应用私有目录 (AppDatabase.kt:38 DB_NAME
//! 等), 与启动方式无关。桌面对位为每用户本地数据目录下的应用子目录: Windows 为
//! %LOCALAPPDATA%, Linux 为 $XDG_DATA_HOME (缺省 ~/.local/share), macOS 为
//! ~/Library/Application Support, 由 dirs::data_local_dir 给出。
//!
//! 解析顺序: 测试与冒烟接缝 SLEEPY_DATA_DIR; 其次每用户目录下的应用子目录; 再次
//! 可执行文件所在目录。解析没有当前工作目录这个输入, 任何候选不是绝对路径都跳过,
//! 所以结果要么是绝对路径, 要么为空 (调用方按打开失败处理, 回落内存)。
//! 不做旧位置迁移: v0.1.0 首发, 没有旧用户数据。
//! 契约锁见 tests/host_platform_data_dir.rs。

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// 测试与冒烟接缝: 覆盖数据根目录。只认绝对路径, 否则忽略; 生产默认路径不受影响。
pub const DATA_DIR_ENV: &str = "SLEEPY_DATA_DIR";

/// 每用户数据目录下的应用子目录名, 沿用打包元数据里的应用标识: deb 包名、desktop
/// 条目名与 StartupWMClass、图标名、安装后的可执行文件名 (Linux 与 Windows) 都是
/// sleepy-desktop。
pub const APP_DIR_NAME: &str = "sleepy-desktop";

/// 库文件 (基线 AppDatabase.kt:38 DB_NAME="sleepy.db")。
pub const DB_FILE: &str = "sleepy.db";

/// 主偏好文档 (基线 SharedPreferences 文件 sleepy_prefs 对位)。
pub const PREFS_FILE: &str = "sleepy_prefs.json";

/// WebDAV 端点信封文档 (基线 WebDavCredentialStore PREFERENCES="sleepy_webdav" 对位)。
pub const WEBDAV_PREFS_FILE: &str = "sleepy_webdav.json";

/// 单实例锁与唤起通道的基准路径: unix 锁文件取同名 .lock 并在此 bind socket,
/// Windows 互斥体与命名管道名由它派生 (platform/instance.rs)。按平台的取法见
/// [`instance_base_path`]。
pub const INSTANCE_SOCK_FILE: &str = "sleepy_instance.sock";

/// 解析输入, 全部由调用方注入; 解析本身不读进程环境。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DataDirInputs {
    /// SLEEPY_DATA_DIR 的原值。
    pub override_dir: Option<OsString>,
    /// 每用户本地数据目录 (生产取 dirs::data_local_dir)。
    pub user_data_dir: Option<PathBuf>,
    /// 当前可执行文件路径 (生产取 std::env::current_exe)。
    pub exe_path: Option<PathBuf>,
}

impl DataDirInputs {
    /// 采集真实进程环境。只读, 不建目录。
    pub fn from_process() -> Self {
        Self {
            override_dir: std::env::var_os(DATA_DIR_ENV),
            user_data_dir: dirs::data_local_dir(),
            exe_path: std::env::current_exe().ok(),
        }
    }
}

/// 纯函数: 依次取覆盖变量、每用户目录下的应用子目录、可执行文件所在目录中第一个
/// 绝对路径。三路都不可用时为空, 绝不退到当前工作目录。
pub fn resolve_data_root(inputs: &DataDirInputs) -> Option<PathBuf> {
    let from_override = inputs
        .override_dir
        .as_ref()
        .map(PathBuf::from)
        .and_then(absolute);
    from_override
        .or_else(|| {
            inputs
                .user_data_dir
                .clone()
                .and_then(absolute)
                .map(|base| base.join(APP_DIR_NAME))
        })
        .or_else(|| {
            inputs
                .exe_path
                .as_deref()
                .and_then(Path::parent)
                .map(Path::to_path_buf)
                .and_then(absolute)
        })
}

fn absolute(path: PathBuf) -> Option<PathBuf> {
    path.is_absolute().then_some(path)
}

/// 数据根目录与其下各落盘文件。三个数据文件与单实例基准路径都由这里派生,
/// 根目录恒为绝对路径。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataPaths {
    root: PathBuf,
}

impl DataPaths {
    /// 生产入口: 按真实进程环境解析。取不到任何绝对路径时为空。
    pub fn from_process() -> Option<Self> {
        Self::resolve(&DataDirInputs::from_process())
    }

    /// 按注入的输入解析。
    pub fn resolve(inputs: &DataDirInputs) -> Option<Self> {
        resolve_data_root(inputs).map(|root| Self { root })
    }

    /// 直接指定根目录 (测试落临时目录用)。不是绝对路径时为空。
    pub fn at(root: impl Into<PathBuf>) -> Option<Self> {
        absolute(root.into()).map(|root| Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn db(&self) -> PathBuf {
        self.root.join(DB_FILE)
    }

    pub fn prefs(&self) -> PathBuf {
        self.root.join(PREFS_FILE)
    }

    pub fn webdav_prefs(&self) -> PathBuf {
        self.root.join(WEBDAV_PREFS_FILE)
    }

    pub fn instance_sock(&self) -> PathBuf {
        self.root.join(INSTANCE_SOCK_FILE)
    }

    /// 打开前建根目录。失败原样返回, 由调用方保持回落内存库、不崩启动的语义。
    pub fn ensure_root(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.root)
    }

    /// 启动装配用: 解析并建出根目录。解析不到, 或根目录能解析而建目录失败, 都返回错误,
    /// 建目录失败时带着根目录路径与原始的 io 错误往上传; 调用方据此让库、主偏好、
    /// WebDAV 文档与备份链偏好整体回落内存, 不崩启动 (建目录失败时偏好与库走同一条
    /// 内存路, 两者状态一致)。
    pub fn prepare(inputs: &DataDirInputs) -> Result<Self, PrepareError> {
        let paths = Self::resolve(inputs).ok_or(PrepareError::Unresolved)?;
        paths
            .ensure_root()
            .map_err(|error| PrepareError::CreateRoot {
                root: paths.root.clone(),
                error,
            })?;
        Ok(paths)
    }

    /// 启动装配并报告降级: 拿不到根目录时往 out 写一行原因 (建目录失败时含根目录路径
    /// 与 io 错误), 返回空, 本次数据只在内存。
    pub fn prepare_reporting(inputs: &DataDirInputs, out: &mut dyn std::io::Write) -> Option<Self> {
        match Self::prepare(inputs) {
            Ok(paths) => Some(paths),
            Err(err) => {
                // 提示写不出去也照样降级启动, 不因 stderr 不可用而崩。
                let _ = writeln!(out, "sleepy: {err}; 本次数据只在内存, 退出后不保存");
                None
            }
        }
    }

    /// 生产入口的 prepare: 按真实进程环境解析并建目录, 降级时把原因写到 stderr。只由
    /// main() 调用。
    pub fn prepare_from_process() -> Option<Self> {
        Self::prepare_reporting(&DataDirInputs::from_process(), &mut std::io::stderr())
    }
}

/// 启动装配拿不到可写数据根目录的原因, 由 [`DataPaths::prepare`] 往上传。调用方据此
/// 降级为只在内存, 并把原因写到 stderr。
#[derive(Debug)]
pub enum PrepareError {
    /// 覆盖变量、每用户目录与可执行文件所在目录都给不出绝对路径。
    Unresolved,
    /// 根目录能解析, 但建目录失败。
    CreateRoot {
        root: PathBuf,
        error: std::io::Error,
    },
}

impl std::fmt::Display for PrepareError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unresolved => {
                f.write_str("解析不到数据根目录: 覆盖变量、每用户目录与可执行文件所在目录都不可用")
            }
            Self::CreateRoot { root, error } => {
                write!(f, "建数据根目录 {} 失败: {error}", root.display())
            }
        }
    }
}

impl std::error::Error for PrepareError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unresolved => None,
            Self::CreateRoot { error, .. } => Some(error),
        }
    }
}

/// 单实例锁与唤起通道的基准路径, 按平台区分。unix 的锁文件与 socket 是
/// 真实落盘的文件, 跟数据根目录走: 有根目录时取 [`DataPaths::instance_sock`], 没有时为空,
/// 调用方据此不做单实例、走降级直启, 绝不退到当前工作目录。Windows 的互斥体与命名管道
/// 不落盘, 名字由固定的相对字符串派生, 与工作目录和数据根目录都无关, 保持原样。
pub fn instance_base_path(data: Option<&DataPaths>) -> Option<PathBuf> {
    if cfg!(windows) {
        Some(PathBuf::from(INSTANCE_SOCK_FILE))
    } else {
        data.map(DataPaths::instance_sock)
    }
}
