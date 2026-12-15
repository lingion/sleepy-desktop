//! 课程编辑批: SameNameCoursePrompt(b356e2349 AddCourseScreen.kt:1067-1104)模型面。
//! Compose 语义树折算为动作/顺序/焦点/键盘/读屏标记模型(控制器裁决):
//! 「改名」永远在前, 「在同名课程基础上修改」永远在后, 各发各的动作;
//! 点「改名」同时请求课名框焦点并拉起键盘; 读屏礼貌读提示行本身(Polite liveRegion)。

/// 提示行读屏模式(:1074-1080 semantics liveRegion = Polite)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveRegion {
    Polite,
}

/// 提示区动作(:1085-1101)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptAction {
    Rename,
    ModifyExisting,
}

/// 点「改名」的副产物: 焦点回课名框 + 键盘拉起(:1086-1089)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenameEffect {
    pub request_name_focus: bool,
    pub show_keyboard: bool,
}

/// 提示行决策模型。
pub struct SameNameCoursePrompt;

impl SameNameCoursePrompt {
    /// 按钮顺序不变量(:1064-1065): 改名在前, 修改在后。
    pub fn actions() -> [PromptAction; 2] {
        [PromptAction::Rename, PromptAction::ModifyExisting]
    }

    /// 每个按钮发自己的动作(:1085-1101): 不串。
    pub fn action_of(index: usize) -> Option<PromptAction> {
        Self::actions().get(index).copied()
    }

    /// 「改名」副产物(:1086-1089): 光标回课名框 + 键盘回来。
    pub fn rename_effect() -> RenameEffect {
        RenameEffect {
            request_name_focus: true,
            show_keyboard: true,
        }
    }

    /// 「在同名课程基础上修改」不拉键盘(:1095-1101)。
    pub fn modify_effect() -> RenameEffect {
        RenameEffect {
            request_name_focus: false,
            show_keyboard: false,
        }
    }

    /// 读屏标记挂提示文字自己身上, 不带上按钮(:1074-1080)。
    pub fn live_region_of_message_only() -> LiveRegion {
        LiveRegion::Polite
    }
}
