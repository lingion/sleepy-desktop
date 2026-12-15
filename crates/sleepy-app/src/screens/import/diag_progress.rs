//! B2 单元 13: 排查包导出进度模型 — 基线 DiagDumpProgress.kt 逐字移植。
//! 枚举序 = JwImportActivity.exportDiagnosticDump 管线真实采集顺序(枚举序即
//! UI 展示序); percent = 已完成步骤数 / 总步骤数, 单调不减、终态 100、超 100 钳位。
//! 阶段文案三语真源: values:701-709 / values-en:825-833 / values-zh-rCN:738-746;
//! zh-rCN 与默认值的差异(zh "≤30秒/≤16秒" vs 默认 "≤30s/≤16s")按基线保留并
//! 由 zh 表消费, 差异已入册。

use crate::render::strings::resolve_string_locale;

/// DumpStage(DiagDumpProgress.kt:14-35): 9 阶段, 顺序即 UI 展示序。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DumpStage {
    DomInventory,
    Storage,
    Links,
    NetworkSnapshot,
    NetworkReplay,
    ResourceReplay,
    Cookies,
    ZipAssembly,
    SaveShare,
}

impl DumpStage {
    pub const ALL: [DumpStage; 9] = [
        DumpStage::DomInventory,
        DumpStage::Storage,
        DumpStage::Links,
        DumpStage::NetworkSnapshot,
        DumpStage::NetworkReplay,
        DumpStage::ResourceReplay,
        DumpStage::Cookies,
        DumpStage::ZipAssembly,
        DumpStage::SaveShare,
    ];

    /// labelRes 对位(资源键逐字)。
    pub const fn label_key(self) -> &'static str {
        match self {
            DumpStage::DomInventory => "jw_diag_stage_dom_inventory",
            DumpStage::Storage => "jw_diag_stage_storage",
            DumpStage::Links => "jw_diag_stage_links",
            DumpStage::NetworkSnapshot => "jw_diag_stage_network_snapshot",
            DumpStage::NetworkReplay => "jw_diag_stage_network_replay",
            DumpStage::ResourceReplay => "jw_diag_stage_resource_replay",
            DumpStage::Cookies => "jw_diag_stage_cookies",
            DumpStage::ZipAssembly => "jw_diag_stage_zip",
            DumpStage::SaveShare => "jw_diag_stage_save_share",
        }
    }

    pub fn label(self, locale: &str) -> String {
        resolve_string_locale(self.label_key(), locale)
    }
}

/// DiagDumpProgress(DiagDumpProgress.kt:42-50): 单一进度快照。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiagDumpProgress {
    pub stage: DumpStage,
    pub steps_done: i32,
}

impl DiagDumpProgress {
    pub const TOTAL: i32 = 9;

    /// percent: (stepsDone*100/total).coerceIn(0,100)。
    pub fn percent(self) -> i32 {
        (self.steps_done * 100 / Self::TOTAL).clamp(0, 100)
    }

    /// jw_diag_progress_step = "步骤 %1$d / %2$d"(:1437-1441, stepsDone+1)。
    pub fn step_text(self, locale: &str) -> String {
        resolve_string_locale("jw_diag_progress_step", locale)
            .replacen("%1$d", &(self.steps_done + 1).to_string(), 1)
            .replacen("%2$d", &Self::TOTAL.to_string(), 1)
    }

    /// jw_diag_progress_percent = "%1$d%%"(values:700, 三表同文; 错误弹窗卡
    /// 末尾 :1542-1548 getString(…, progress.percent)): %1$d 填 percent,
    /// %% 按 Formatter 语义转字面 %(P3-2 注记: percent 模板随错误卡补齐)。
    pub fn percent_text(self, locale: &str) -> String {
        resolve_string_locale("jw_diag_progress_percent", locale)
            .replacen("%1$d", &self.percent().to_string(), 1)
            .replace("%%", "%")
    }
}

/// P2-4 (c) 宣布-再执行的跨帧折算(控制器裁决 c)。基线 entering(ZipAssembly)
/// 在主线程置 dumpProgress, zip 组装落 IO 协程(JwImportActivity.kt:385-418),
/// 组装期间卡片持续上屏; 桌面组装为同步调用, 与宣布同帧执行则卡片一帧不可见
/// (「同步装配一帧即清」)。等价折算: 宣布帧上屏 → 下一帧执行装配 → 终态帧清
/// (终态与执行同帧落地, 执行期间屏上停留的是宣布帧画面)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DumpFramePhase {
    /// 无在途作业。
    #[default]
    Idle,
    /// 已宣布(进度卡已置当前段), 尚未经历帧首推进。
    Announced,
    /// 宣布帧已上屏, 下一次帧首推进执行装配。
    OnScreen,
}

impl DumpFramePhase {
    /// 帧首推进一步(每帧一次), 返回本帧是否执行装配; 执行后回 Idle。
    pub fn advance(&mut self) -> bool {
        match *self {
            DumpFramePhase::Idle => false,
            DumpFramePhase::Announced => {
                *self = DumpFramePhase::OnScreen;
                false
            }
            DumpFramePhase::OnScreen => {
                *self = DumpFramePhase::Idle;
                true
            }
        }
    }

    /// 作业在途(宿主据此持续请求重绘, 无输入也推进)。
    pub fn pending(self) -> bool {
        self != DumpFramePhase::Idle
    }
}
