//! WeekGridWidePreviewLoader.load(b356e2349)状态决策纯函数直译。
//! 判定顺序对基线逐值: 接收器可解析 → 渲染后二次可用性 → 绑定/设置/主题/别名
//! 重读比对(任一变化 = STALE, 作废不发布) → 数据源缺失 = NO_TABLE →
//! 全天空课 = EMPTY → READY。observe 流的 SharedPreferences/Room 监听注册、
//! 60 秒 ticker、conflate/transformLatest 取消语义与位图渲染归平台壳与 widgets-2。
//! LOADING 由流在每次失效时先发; ERROR 由异常兜底发出, 两者都无帧。

/// WideGridPreviewStatus(:25)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidePreviewStatus {
    Loading,
    Ready,
    Empty,
    NoTable,
    Unavailable,
    Stale,
    Error,
}

/// load 各检查点的输入快照(全部为渲染前后真实读到的比较结果)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidePreviewInput {
    /// modeForReceiverName(receiver) != null(:76-78)。
    pub mode_known: bool,
    /// 渲染后 isAvailable(): provider 与首次读到的一致(:102)。
    pub receiver_unchanged: bool,
    /// 渲染前后 WidgetBindingStore.get 相等(:103)。
    pub binding_unchanged: bool,
    /// 渲染前后 WeekGridWideSettingsStore.read 相等(:104)。
    pub settings_unchanged: bool,
    /// 渲染前后 AppPrefs.getThemeKey 相等(:105)。
    pub theme_unchanged: bool,
    /// 渲染前后 AppPrefs.isWidgetUseAlias 相等(:105)。
    pub alias_unchanged: bool,
    /// WidgetWeekDataLoader.resolve 非 null(:109)。
    pub has_source: bool,
    /// 所有帧所有天 courses 全空(:110)。
    pub all_days_empty: bool,
}

/// load 的状态判定(:76-111)。
pub fn resolve_wide_preview_status(input: &WidePreviewInput) -> WidePreviewStatus {
    if !input.mode_known {
        return WidePreviewStatus::Unavailable;
    }
    if !input.receiver_unchanged {
        return WidePreviewStatus::Unavailable;
    }
    if !input.binding_unchanged
        || !input.settings_unchanged
        || !input.theme_unchanged
        || !input.alias_unchanged
    {
        return WidePreviewStatus::Stale;
    }
    if !input.has_source {
        return WidePreviewStatus::NoTable;
    }
    if input.all_days_empty {
        return WidePreviewStatus::Empty;
    }
    WidePreviewStatus::Ready
}

/// 带帧状态: READY/EMPTY/NO_TABLE 都携带一帧诚实图像(空表/空课也画真实空态),
/// LOADING/UNAVAILABLE/STALE/ERROR 无帧; STALE 在流层直接吞掉不发布(:64)。
pub fn status_has_frames(status: WidePreviewStatus) -> bool {
    matches!(
        status,
        WidePreviewStatus::Ready | WidePreviewStatus::Empty | WidePreviewStatus::NoTable
    )
}
