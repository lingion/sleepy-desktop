//! screens-5 导入入口分支决策 (基线 b356e2349 ImportSheet.kt AddTableScreen)。
//! 行序对位 2026-10-26 用户定令后的方法行列表 (:399-520 / grouped :855-948):
//! 加课模式 existing → jw → paste → ai → manual → file; 新建模式去掉 existing。
//! 本层只做 UI 状态模型, 解析/落库消费 sleepy-jw pipeline 纯逻辑, 禁重写第二份。

use sleepy_core::format::kotlin_is_blank;
use sleepy_core::import_text;

/// 文件选择器 MIME 数组 (ImportSheet.kt:385/518 逐字, 两处同值)。
pub const FILE_PICKER_MIMES: [&str; 5] = [
    "application/json",
    "text/plain",
    "text/csv",
    "text/html",
    "*/*",
];

/// strings.xml:1205 add_course_manual。
pub const MSG_MANUAL_ADD_COURSE: &str = "手动添加课程";
/// strings.xml:1196 manage_create_blank_table。
pub const MSG_MANUAL_CREATE_BLANK: &str = "新建空白课表";
/// strings.xml:150 import_content_empty。
pub const MSG_CONTENT_EMPTY: &str = "内容为空";
/// strings.xml:1204 import_selection_empty。
pub const MSG_SELECTION_EMPTY: &str = "未选择任何课程";
/// strings.xml:122 import_failed 格式 (导入失败：%1$s)。
pub const MSG_IMPORT_FAILED_FMT: &str = "导入失败：";
/// strings.xml:152 read_failed 格式 (读取失败: %1$s, 冒号后半角空格)。
pub const MSG_READ_FAILED_FMT: &str = "读取失败: ";
/// import_file_too_large 简中 (%1$d 换成 import_text::MAX_MEGABYTES)。
pub const MSG_FILE_TOO_LARGE_FMT: &str = "文件超过 %1$d MB，无法导入";

/// 入口行种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// import_existing (:400-406), 仅加课模式。
    ExistingTables,
    /// import_jw (:415-424)。
    JwDirect,
    /// import_paste (:427-434), 可折叠。
    PasteText,
    /// import_ai (:487-497), 复制提示词 + snackbar。
    AiPrompt,
    /// import_manual (:502-508), 2026-10-26 定令方法行。
    Manual,
    /// import_file (:511-520)。
    File,
}

/// 单个入口行的启用态与调试台语义身份。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryRow {
    pub kind: EntryKind,
    pub dbg_tag: &'static str,
    pub enabled: bool,
}

/// 页面上下文 (:139-141 参数 + :172 canImport 判据输入)。
#[derive(Debug, Clone, Copy)]
pub struct EntryContext {
    pub adding_courses: bool,
    pub target_table_id: i64,
    /// state.tables.any { it.id == targetTableId } (:172/:354/:407)。
    pub has_target_table: bool,
}

/// canImport (:172): !isLoading && (!addingCourses || 目标表存在)。
pub fn can_import(
    is_loading: bool,
    adding_courses: bool,
    _target_table_id: i64,
    has_target_table: bool,
) -> bool {
    !is_loading && (!adding_courses || has_target_table)
}

/// 手动入口标签 (:504): 加课=手动添加课程; 新建=新建空白课表。
pub fn manual_entry_label(adding_courses: bool) -> &'static str {
    if adding_courses {
        MSG_MANUAL_ADD_COURSE
    } else {
        MSG_MANUAL_CREATE_BLANK
    }
}

/// acceptPreview (:203-214) + 预览渲染分支 (:598-676) 的路由决策。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewRoute {
    /// 加课模式先进逐组勾选 (:209-211, 2026-10-26 定令)。
    Selection { course_count: usize },
    /// 纯作息导入独立命名框 (:599-603: courses 空 && periodTable != null)。
    PurePeriodDialog,
    /// 新建课表确认框 ImportConfirmDialog (:677-717)。
    NewTableConfirmDialog,
    /// 加课冲突预览框 ImportPreviewDialog (:719-745, 勾选确认后 :760-762)。
    ConflictDialog,
    /// 拒绝, 错误进统一弹窗 (:284-308, 2026-09-18 定令不再 Snackbar)。
    Rejected(ImportError),
}

/// 入口错误种类 → 统一错误弹窗文案。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportError {
    ContentEmpty,
    SelectionEmpty,
    ImportFailed,
    ReadFailed,
    TooLarge,
}

impl ImportError {
    pub fn message(self, detail: &str) -> String {
        match self {
            Self::ContentEmpty => MSG_CONTENT_EMPTY.to_string(),
            Self::SelectionEmpty => MSG_SELECTION_EMPTY.to_string(),
            Self::ImportFailed => format!("{MSG_IMPORT_FAILED_FMT}{detail}"),
            Self::ReadFailed => format!("{MSG_READ_FAILED_FMT}{detail}"),
            Self::TooLarge => {
                MSG_FILE_TOO_LARGE_FMT.replace("%1$d", &import_text::MAX_MEGABYTES.to_string())
            }
        }
    }
}

/// 预览路由自由函数 (acceptPreview + isPurePeriod 判定合成)。
/// has_period_table = parseResult.periodTable != null (:601-602)。
pub fn preview_route(
    adding_courses: bool,
    course_count: usize,
    has_period_table: bool,
) -> PreviewRoute {
    if adding_courses {
        if course_count == 0 {
            // :205-207 加课模式空课程 → import_content_empty。
            return PreviewRoute::Rejected(ImportError::ContentEmpty);
        }
        return PreviewRoute::Selection { course_count };
    }
    if course_count == 0 && has_period_table {
        return PreviewRoute::PurePeriodDialog;
    }
    PreviewRoute::NewTableConfirmDialog
}

/// AddTableScreen 的 UI 状态模型 (rememberSaveable/remember 各态 :153-177)。
#[derive(Debug, Clone)]
pub struct ImportEntryState {
    ctx: EntryContext,
    text_expanded: bool,
    input_text: String,
    is_loading: bool,
    error_msg: Option<String>,
    has_preview: bool,
    pending_selection: bool,
}

impl ImportEntryState {
    pub fn new(ctx: EntryContext) -> Self {
        Self {
            ctx,
            text_expanded: false, // :153 mutableStateOf(false)
            input_text: String::new(),
            is_loading: false,
            error_msg: None,
            has_preview: false,
            pending_selection: false,
        }
    }

    /// 更新路目标表注入判定(JwImportActivity EXTRA_TARGET_TABLE_ID 对位)。
    pub fn context_has_target(&self) -> bool {
        self.ctx.has_target_table && self.ctx.target_table_id > 0
    }

    /// 入口行列表, 顺序即渲染顺序 (完整 Vec 由契约测试锁死)。
    pub fn rows(&self) -> Vec<EntryRow> {
        let enabled = can_import(
            self.is_loading,
            self.ctx.adding_courses,
            self.ctx.target_table_id,
            self.ctx.has_target_table,
        );
        let mut rows = Vec::new();
        if self.ctx.adding_courses {
            rows.push(EntryRow {
                kind: EntryKind::ExistingTables,
                dbg_tag: "import_existing",
                enabled,
            });
        }
        rows.push(EntryRow {
            kind: EntryKind::JwDirect,
            dbg_tag: "import_jw",
            enabled,
        });
        rows.push(EntryRow {
            kind: EntryKind::PasteText,
            dbg_tag: "import_paste",
            enabled,
        });
        rows.push(EntryRow {
            kind: EntryKind::AiPrompt,
            dbg_tag: "import_ai",
            enabled,
        });
        rows.push(EntryRow {
            kind: EntryKind::Manual,
            dbg_tag: "import_manual",
            enabled,
        });
        rows.push(EntryRow {
            kind: EntryKind::File,
            dbg_tag: "import_file",
            enabled,
        });
        rows
    }

    /// 无目标表提示行 (:407-409 / grouped :950-957): 加课且目标表不存在。
    pub fn shows_missing_target_hint(&self) -> bool {
        self.ctx.adding_courses && !self.ctx.has_target_table
    }

    pub fn text_expanded(&self) -> bool {
        self.text_expanded
    }

    /// 折叠开关 (:433 textExpanded = !textExpanded)。
    pub fn toggle_paste(&mut self) {
        self.text_expanded = !self.text_expanded;
    }

    pub fn set_input_text(&mut self, text: String) {
        self.input_text = text;
    }

    /// 解析按钮启用 (:474/:913): canImport && inputText.isNotBlank()。
    pub fn parse_enabled(&self) -> bool {
        self.parse_enabled_for(&self.input_text)
    }

    /// 宿主持有编辑缓冲时，直接检查本帧文本。
    pub fn parse_enabled_for(&self, text: &str) -> bool {
        can_import(
            self.is_loading,
            self.ctx.adding_courses,
            self.ctx.target_table_id,
            self.ctx.has_target_table,
        ) && !kotlin_is_blank(text)
    }

    pub fn set_loading(&mut self, loading: bool) {
        self.is_loading = loading;
    }

    /// 绘制面只读态消费点(render-1: 解析中禁用粘贴框/按钮文案切换)。
    pub fn is_loading(&self) -> bool {
        self.is_loading
    }

    /// acceptPreview (:203-214): 路由 + 状态副作用 (错误文案/勾选暂存/预览在场)。
    pub fn accept_preview(&mut self, course_count: usize, has_period_table: bool) -> PreviewRoute {
        let route = preview_route(self.ctx.adding_courses, course_count, has_period_table);
        match route {
            PreviewRoute::Rejected(err) => self.error_msg = Some(err.message("")),
            PreviewRoute::Selection { .. } => self.pending_selection = true,
            _ => self.has_preview = true,
        }
        route
    }

    /// 勾选确认 (:753-764): 清空暂存; 空选 → 提示; 非空 → 重建预览进冲突框。
    pub fn confirm_selection(&mut self, selected_count: usize) -> PreviewRoute {
        self.pending_selection = false;
        if selected_count == 0 {
            self.error_msg = Some(MSG_SELECTION_EMPTY.to_string());
            return PreviewRoute::Rejected(ImportError::SelectionEmpty);
        }
        self.has_preview = true;
        PreviewRoute::ConflictDialog
    }

    pub fn pending_selection(&self) -> bool {
        self.pending_selection
    }

    pub fn has_preview(&self) -> bool {
        self.has_preview
    }

    pub fn error_message(&self) -> Option<&str> {
        self.error_msg.as_deref()
    }

    /// host-runtime 义务 1 接缝微调: onError 回调对位
    /// (ImportSheet.kt:1966 onError → errorMsg = msg)。
    /// buildImportPreview 失败 detail(vendor/parser 文案)进统一错误弹窗。
    pub fn report_error(&mut self, error: ImportError, detail: &str) {
        self.error_msg = Some(error.message(detail));
    }

    /// host-runtime 义务 11 (u11r) 接缝微调: 落库 onError 原文透传对位
    /// (ImportSheet.kt:632/:735 onError = { errorMsg = it }, 无格式前缀;
    /// 与 buildImportPreview 的 import_failed 包装路径区分)。
    pub fn report_raw_error(&mut self, message: &str) {
        self.error_msg = Some(message.to_string());
    }

    /// 错误弹窗 dismiss (ImportSheet.kt:288/:301 errorMsg = null)。
    pub fn clear_error(&mut self) {
        self.error_msg = None;
    }

    /// 预览对话框 dismiss 守卫 (:643/:688/:721): if (!isLoading)。
    pub fn dismiss_allowed(&self) -> bool {
        !self.is_loading
    }

    /// 应用守卫 (:696/:725): if (!isLoading)。
    pub fn apply_allowed(&self) -> bool {
        !self.is_loading
    }
}
