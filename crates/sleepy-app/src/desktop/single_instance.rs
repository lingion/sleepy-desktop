//! 单实例锁与二次启动唤起 (桌面新增能力, DESIGN.md:141)。
//! 语义: 首实例拿锁成为 Primary 常驻; 二次启动拿锁失败 → Secondary,
//! 经 IPC 通知 Primary 唤起主窗后自身退出。
//! 真实实现在 platform/instance.rs: Windows 为命名互斥体加命名管道; unix (macOS 与
//! Linux) 为 flock 锁文件加文件系统 unix socket。锁文件落数据根目录, socket 默认也在
//! 那里, 路径超过上限时改用临时目录下的短路径 (见 data_dir::instance_base_path 与
//! data_dir::unix_instance_paths)。本模块的测试用内存替身, 不建真实 socket。

/// 平台锁/IPC 接缝。
pub trait InstanceBackend {
    /// 尝试拿单实例锁; 已被持有 → Err。
    fn try_acquire(&self) -> Result<(), String>;
    /// 二次实例 → 首实例的唤起通知 (IPC send)。
    fn notify_primary(&self) -> Result<(), String>;
    /// Primary 退出时释放锁。
    fn release(&self);
}

/// host-runtime 义务 2: 通道消息面(长度帧扩容, 锁语义零触碰)。
/// 线格式: 首字节 tag — 0x01 = 纯唤起(已锁单字节语义原样保留);
/// 0x02 = 载荷消息, 后随 import_seam::frame_payload
/// (u32 BE 长度 + 载荷字节), 上限 MAX_CHANNEL_PAYLOAD_BYTES(64MiB)。
/// 坏帧(超限/截断/沉默对端)不投递不阻塞, 通道保留可重入。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelMessage {
    /// 纯唤起(Secondary 无文件载荷): 主窗显示并聚焦。
    Wake,
    /// 导入载荷原始字节(import_seam 编码), 消费端走
    /// ImportReceiver.receive_channel_frame → consume_pending。
    Payload(Vec<u8>),
}

/// 载荷通道接缝(平台实现: unix socket / Windows 命名管道)。
pub trait PayloadChannel {
    /// Secondary → Primary 送导入载荷; 超上限在连接前拒绝。
    fn notify_primary_payload(&self, payload: &[u8]) -> Result<(), String>;
    /// Primary 等待消息: 送达 Some(Wake/Payload); 超时/坏帧 None。
    /// timeout 真生效, 绝不永久阻塞; 超时不消费监听端, 可重入。
    fn wait_message(&self, timeout: std::time::Duration) -> Option<ChannelMessage>;
}

/// Primary 通道等待线程: 循环 wait_message → mpsc 交宿主主循环
/// (真实宿主在专用线程等待后转主循环事件, instance.rs 注释契约)。
/// 返回停止旗; 置 true 后下一次消息/超时即退出 (宿主退出前应再
/// notify 一次唤醒 poll)。B 需可跨线程共享 (平台实现内部 Mutex)。
pub fn spawn_instance_waiter<B>(
    backend: std::sync::Arc<B>,
    tx: std::sync::mpsc::Sender<ChannelMessage>,
) -> std::sync::Arc<std::sync::atomic::AtomicBool>
where
    B: PayloadChannel + Send + Sync + 'static,
{
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = stop.clone();
    std::thread::spawn(move || {
        while !flag.load(std::sync::atomic::Ordering::SeqCst) {
            if let Some(message) = backend.wait_message(std::time::Duration::from_millis(250)) {
                if tx.send(message).is_err() {
                    break; // 宿主已收通道: 退出线程
                }
            }
        }
    });
    stop
}

/// Secondary 收到 Primary 确认后的固定动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecondaryAction {
    /// 通知已送达: 请求主窗显示并聚焦, 然后本进程退出。
    ShowMainWindowThenExit,
}

/// 启动判定结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceLaunch {
    Primary,
    Secondary,
}

impl InstanceLaunch {
    pub fn secondary_action(&self) -> Option<SecondaryAction> {
        match self {
            InstanceLaunch::Secondary => Some(SecondaryAction::ShowMainWindowThenExit),
            InstanceLaunch::Primary => None,
        }
    }

    /// Primary 正常退出时调用; Secondary 无锁可放, 空操作。
    pub fn release<B: InstanceBackend>(&self, backend: &B) {
        if matches!(self, InstanceLaunch::Primary) {
            backend.release();
        }
    }
}

/// 启动判定: 拿锁成功 → Primary; 失败 → 通知 Primary (失败上抛, 调用方决定重试/报错)。
pub fn launch_instance<B: InstanceBackend>(backend: &B) -> Result<InstanceLaunch, String> {
    match backend.try_acquire() {
        Ok(()) => Ok(InstanceLaunch::Primary),
        Err(_) => {
            backend.notify_primary()?;
            Ok(InstanceLaunch::Secondary)
        }
    }
}
