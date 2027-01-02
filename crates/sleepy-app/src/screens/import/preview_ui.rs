//! screens-5 预览对话框 UI 状态模型 (基线 b356e2349 ImportSheet.kt L1388-1746)。
//! ImportPreviewDialog 的对话框状态/滚动钉住几何/文案模板;
//! 冲突计数与决策纯逻辑消费 sleepy-jw pipeline::preview (jw-1), 本层不重算。

use sleepy_jw::pipeline::import_policy::select_incoming;
use sleepy_jw::pipeline::preview::{ImportDecision, ImportPreview};

use crate::render::strings::resolve_string;
use crate::screens::schedule::conflict::days_with_hidden_layers;
use crate::screens::today::model::{current_day_name, short_node_string};

/// newlyOverlappedDays(ImportSheet.kt 同名函数): 导入之后才会超过默认显示层数的星期, 升序。
/// 只看导入新增的部分: 覆盖或新建时只看导入的课程; 追加时去掉未选中的冲突课程再比较。
pub fn newly_overlapped_days(
    preview: &ImportPreview,
    append_conflicts: bool,
    compares_existing: bool,
) -> Vec<i32> {
    let incoming = &preview.parse_result.courses;
    let time_json = preview.effective_time_json.as_str();
    if !compares_existing {
        return days_with_hidden_layers(incoming, Some(time_json));
    }
    let existing = &preview.existing_courses;
    let added = select_incoming(incoming, existing, append_conflicts, time_json);
    let mut merged = existing.clone();
    merged.extend(added);
    let before = days_with_hidden_layers(existing, Some(time_json));
    days_with_hidden_layers(&merged, Some(time_json))
        .into_iter()
        .filter(|day| !before.contains(day))
        .collect()
}

// ==================== 文案模板 (按当前界面语言解析, 键 = strings.xml 资源名) ====================
// fix(import): 原写死中文常量切换语言后仍是中文, 改走 resolve_string(key)
// 按 render::strings::current_ui_locale() 解析; 带占位符(%1$s/%1$d)的模板
// 自行替换, 键集确认见 render/strings_locales.rs zh_table。

/// strings.xml:126 import_preview_title。
pub fn msg_preview_title() -> String {
    resolve_string("import_preview_title")
}
/// strings.xml:128 import_new_table_hint。
pub fn msg_new_table_hint() -> String {
    resolve_string("import_new_table_hint")
}
/// strings.xml:129 import_courses。
pub fn label_courses() -> String {
    resolve_string("import_courses")
}
/// strings.xml:130 import_conflicts。
pub fn label_conflicts() -> String {
    resolve_string("import_conflicts")
}
/// strings.xml:131 import_appendable。
pub fn label_appendable() -> String {
    resolve_string("import_appendable")
}
/// strings.xml:132 import_table_name。
pub fn label_table_name() -> String {
    resolve_string("import_table_name")
}
/// strings.xml:133 import_start_date。
pub fn label_start_date() -> String {
    resolve_string("import_start_date")
}
/// strings.xml:134 import_suggestion。
pub fn label_suggestion() -> String {
    resolve_string("import_suggestion")
}
/// strings.xml:135 import_no_conflict。
pub fn msg_no_conflict() -> String {
    resolve_string("import_no_conflict")
}
/// strings.xml:303 import_multi_location_warning。
pub fn msg_multi_location_title() -> String {
    resolve_string("import_multi_location_warning")
}
/// strings.xml:246 import_dropped_hint。
pub fn msg_dropped_hint() -> String {
    resolve_string("import_dropped_hint")
}
/// strings.xml:247 import_warnings_title。
pub fn msg_warnings_title() -> String {
    resolve_string("import_warnings_title")
}
/// strings.xml:1207 import_backup_original。
pub fn msg_backup_title() -> String {
    resolve_string("import_backup_original")
}
/// strings.xml:1208 import_backup_original_sub。
pub fn msg_backup_sub() -> String {
    resolve_string("import_backup_original_sub")
}
/// strings.xml:1209 import_append_conflicts_option。
pub fn msg_append_title() -> String {
    resolve_string("import_append_conflicts_option")
}
/// strings.xml:1210 import_append_conflicts_option_sub。
pub fn msg_append_sub() -> String {
    resolve_string("import_append_conflicts_option_sub")
}
/// strings.xml:693 jw_diag_success_expand。
pub fn msg_diag_expand() -> String {
    resolve_string("jw_diag_success_expand")
}
/// strings.xml:260 collapse。
pub fn msg_collapse() -> String {
    resolve_string("collapse")
}
/// strings.xml:692 jw_diag_export_btn。
pub fn msg_diag_export() -> String {
    resolve_string("jw_diag_export_btn")
}

/// 按键取模板, 替换首个 %1$s/%1$d/%s/%d 占位符; 键缺席时 resolve_string
/// 回落中文单点(见 render/strings.rs resolve_string_locale), 不会裸键上屏。
fn format_template(key: &str, value: &str) -> String {
    let template = resolve_string(key);
    for placeholder in ["%1$s", "%1$d", "%s", "%d"] {
        if template.contains(placeholder) {
            return template.replacen(placeholder, value, 1);
        }
    }
    template
}

/// import_target_table (:127): 目标课表：%1$s。
pub fn target_table_text(name: &str) -> String {
    format_template("import_target_table", name)
}

/// import_conflict_count (:136)。
pub fn conflict_count_text(count: usize) -> String {
    format_template("import_conflict_count", &count.to_string())
}

/// import_conflict_more (:137): 冲突/丢行/表级提示共用同一溢出文案。
pub fn conflict_more_text(remaining: usize) -> String {
    format_template("import_conflict_more", &remaining.to_string())
}

/// more_unexpanded (:350): 多地点提示专用溢出文案。
pub fn more_unexpanded_text(remaining: usize) -> String {
    format_template("more_unexpanded", &remaining.to_string())
}

/// import_dropped_title (:245)。
pub fn dropped_title_text(count: usize) -> String {
    format_template("import_dropped_title", &count.to_string())
}

// ==================== 布局常量 (基线行号) ====================

/// ImportPreviewDialog 几何常量。actions_outside_body = L1657-1659 注释:
/// AlertDialog 先量动作区再量滚动正文, 开关钉在 confirmButton 槽 (滚动区外),
/// 冲突/提示再多也滚不走导入选项。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewLayout {
    /// L1657-1659: 开关+按钮在 confirmButton 槽, 不在 text 滚动区。
    pub actions_outside_body: bool,
    /// L1430 text Column spacedBy(14.dp)。
    pub body_spacing_dp: f32,
    /// L1410 title Column spacedBy(6.dp)。
    pub title_spacing_dp: f32,
    /// L1438 指标卡行 spacedBy(8.dp)。
    pub metric_row_gap_dp: f32,
    /// L1787 PreviewMetricCard padding(vertical 12, horizontal 10)。
    pub metric_card_padding_v_dp: f32,
    pub metric_card_padding_h_dp: f32,
    /// L1788 PreviewMetricCard 内 spacedBy(4.dp)。
    pub metric_card_spacing_dp: f32,
    /// L1469/L1523/L1555/L1592 各分区 padding(14.dp)。
    pub section_padding_dp: f32,
    /// L1470/L1524 信息区与冲突区 spacedBy(8.dp)。
    pub section_spacing_dp: f32,
    /// L1491/L1556/L1593 多地点/丢行/提示区 spacedBy(6.dp)。
    pub warning_section_spacing_dp: f32,
    /// L1760 ImportOptionSwitch 行 spacedBy(10.dp)。
    pub switch_row_gap_dp: f32,
    /// L1702 非玻璃动作 Column spacedBy(12.dp); L1669 玻璃开关组同值。
    pub action_column_gap_dp: f32,
    /// L1722 取消/确认 Row spacedBy(8.dp)。
    pub action_row_gap_dp: f32,
    /// L1665-1667 NativeGlassAlertActionMetrics.inset (GlassOverlayContent.kt:86)。
    pub native_action_inset_dp: f32,
    /// L1498 多地点 take(5)。
    pub multi_location_cap: usize,
    /// L1531/L1568 冲突与丢行 take(3)。
    pub conflict_cap: usize,
    /// L1600 表级提示 take(4)。
    pub warning_cap: usize,
    /// L295 错误弹窗正文 heightIn(max=320.dp)。
    pub error_dialog_max_height_dp: f32,
    /// L1434 parserWarning 红条 padding(12.dp)。
    pub parser_warning_padding_dp: f32,
}

pub const LAYOUT: PreviewLayout = PreviewLayout {
    actions_outside_body: true,
    body_spacing_dp: 14.0,
    title_spacing_dp: 6.0,
    metric_row_gap_dp: 8.0,
    metric_card_padding_v_dp: 12.0,
    metric_card_padding_h_dp: 10.0,
    metric_card_spacing_dp: 4.0,
    section_padding_dp: 14.0,
    section_spacing_dp: 8.0,
    warning_section_spacing_dp: 6.0,
    switch_row_gap_dp: 10.0,
    action_column_gap_dp: 12.0,
    action_row_gap_dp: 8.0,
    native_action_inset_dp: 16.0,
    multi_location_cap: 5,
    conflict_cap: 3,
    warning_cap: 4,
    error_dialog_max_height_dp: 320.0,
    parser_warning_padding_dp: 12.0,
};

// ==================== 标题/副标题/指标卡 ====================

pub fn preview_title() -> String {
    msg_preview_title()
}

/// L1412-1424: targetTableId==0 → 新课表提示(primary 色); 否则目标课表名。
/// 返回 (文案, 是否新课表提示)。
pub fn preview_subtitle(target_table_id: i64, target_table_name: &str) -> (String, bool) {
    if target_table_id == 0 {
        (msg_new_table_hint(), true)
    } else {
        (target_table_text(target_table_name), false)
    }
}

/// 指标卡种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewBadge {
    Incoming,
    ConflictHit,
    Appendable,
}

/// 指标卡: label/value/背景前景 token。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricCard {
    pub badge: PreviewBadge,
    pub label: String,
    pub value: String,
    pub bg: &'static str,
    pub fg: &'static str,
}

/// 徽章色决策 (L1443-1461): 冲突卡 count>0 → errorContainer, 否则 secondaryContainer;
/// 导入卡恒 primaryContainer, 可追加卡恒 tertiaryContainer。
pub fn preview_badge(preview: &ImportPreview, badge: PreviewBadge) -> (&'static str, &'static str) {
    match badge {
        PreviewBadge::Incoming => ("primaryContainer", "onPrimaryContainer"),
        PreviewBadge::ConflictHit => {
            if preview.conflict_count() > 0 {
                ("errorContainer", "onErrorContainer")
            } else {
                ("secondaryContainer", "onSecondaryContainer")
            }
        }
        PreviewBadge::Appendable => ("tertiaryContainer", "onTertiaryContainer"),
    }
}

/// L1440-1462: 导入卡恒显; 冲突/可追加卡仅 targetTableId != 0。
pub fn preview_metrics(preview: &ImportPreview) -> Vec<MetricCard> {
    let mut cards = Vec::new();
    let (bg, fg) = preview_badge(preview, PreviewBadge::Incoming);
    cards.push(MetricCard {
        badge: PreviewBadge::Incoming,
        label: label_courses(),
        value: preview.incoming_count().to_string(),
        bg,
        fg,
    });
    if preview.target_table_id != 0 {
        let (bg, fg) = preview_badge(preview, PreviewBadge::ConflictHit);
        cards.push(MetricCard {
            badge: PreviewBadge::ConflictHit,
            label: label_conflicts(),
            value: preview.conflict_count().to_string(),
            bg,
            fg,
        });
        let (bg, fg) = preview_badge(preview, PreviewBadge::Appendable);
        cards.push(MetricCard {
            badge: PreviewBadge::Appendable,
            label: label_appendable(),
            value: preview.clean_count().to_string(),
            bg,
            fg,
        });
    }
    cards
}

// ==================== 冲突行与分区 ====================

/// L1533 冲突行模板: • {incoming.courseName} ↔ {existing.courseName}（{周几} {节次}）。
/// 周几/节次消费 today/model 既有单点 (localizedDay/shortNodeString), 禁第二份。
pub fn conflict_line(conflict: &sleepy_jw::pipeline::preview::CourseConflict) -> String {
    let day = current_day_name(conflict.incoming.day);
    let nodes = short_node_string(&conflict.incoming);
    format!(
        "• {} ↔ {}（{} {}）",
        conflict.incoming.course_name, conflict.existing.course_name, day, nodes
    )
}

/// L1531-1537: conflicts.take(3) 的显示行。
pub fn conflict_lines(preview: &ImportPreview) -> Vec<String> {
    preview
        .conflicts
        .iter()
        .take(LAYOUT.conflict_cap)
        .map(conflict_line)
        .collect()
}

/// 分区种类 (渲染顺序即 Vec 顺序)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewSectionKind {
    /// parserWarning 红条 (L1432-1435), 仅外部传入时。
    ParserWarning,
    /// 信息区 L1464-1483。
    Info,
    /// 多地点 L1484-1516。
    MultiLocation,
    /// 冲突 L1517-1546。
    Conflicts,
    /// 丢行 L1547-1583。
    Dropped,
    /// 表级提示 L1584-1615。
    Warnings,
}

/// 一个正文分区: 标题/提示行/条目(已截断)/溢出文案/容器 token/等宽标记。
/// Info 区专用键值对承载 label/value (PreviewInfoRow L1796-1802)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewSection {
    pub kind: PreviewSectionKind,
    pub container: &'static str,
    /// 显式前景 token (基线仅红条显式给字色); 其余分区由 container 配对推导。
    pub fg: Option<&'static str>,
    pub title: Option<String>,
    pub hint: Option<String>,
    pub items: Vec<String>,
    pub overflow: Option<String>,
    pub monospace: bool,
}

impl PreviewSection {
    fn base(kind: PreviewSectionKind, container: &'static str) -> Self {
        Self {
            kind,
            container,
            fg: None,
            title: None,
            hint: None,
            items: Vec::new(),
            overflow: None,
            monospace: false,
        }
    }
}

/// Info 区键值行 (L1472-1482)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoRow {
    pub label: String,
    pub value: String,
}

/// 正文分区列表 (无 parserWarning), 顺序 = 基线渲染顺序:
/// MultiLocation → Conflicts → Dropped → Warnings。
pub fn preview_sections(preview: &ImportPreview) -> Vec<PreviewSection> {
    preview_sections_with_warning(preview, None)
}

/// 带 parserWarning 的正文分区列表: 红条 (L1432-1435, errorContainer 底 /
/// onErrorContainer 字 / padding 12.dp) 恒在正文分区首位, 仅外部传入时产出。
/// 实际调用方 JwImportActivity.kt:821 (THU 跳课提示) 归宿主批接线;
/// ImportSheet.kt:719 调用不传 (None)。
pub fn preview_sections_with_warning(
    preview: &ImportPreview,
    parser_warning: Option<&str>,
) -> Vec<PreviewSection> {
    let mut sections = Vec::new();

    // parserWarning 红条 L1432-1435: 基线仅判 null, 空串照渲。
    if let Some(warning) = parser_warning {
        let mut section = PreviewSection::base(PreviewSectionKind::ParserWarning, "errorContainer");
        section.fg = Some("onErrorContainer");
        section.items.push(warning.to_string());
        sections.push(section);
    }

    // 信息区: 名称/日期/建议行以 InfoRow 表达, 在 items 中按 "label|value" 不合适 —
    // 直接由 preview_info_rows 独立提供, 此处以键值串行化对位测试断言。
    let mut info = PreviewSection::base(PreviewSectionKind::Info, "surfaceContainer");
    for row in preview_info_rows(preview) {
        info.items.push(format!("{}\u{1}{}", row.label, row.value));
    }
    sections.push(info);

    // 多地点 L1484-1516: take(5) + more_unexpanded 溢出。
    if !preview.multi_location_warnings.is_empty() {
        let mut section =
            PreviewSection::base(PreviewSectionKind::MultiLocation, "secondaryContainer");
        section.title = Some(msg_multi_location_title());
        section.items = preview
            .multi_location_warnings
            .iter()
            .take(LAYOUT.multi_location_cap)
            .map(|w| format!("• {w}"))
            .collect();
        if preview.multi_location_warnings.len() > LAYOUT.multi_location_cap {
            section.overflow = Some(more_unexpanded_text(
                preview.multi_location_warnings.len() - LAYOUT.multi_location_cap,
            ));
        }
        sections.push(section);
    }

    // 冲突 L1517-1546: take(3) + import_conflict_more 溢出。
    if !preview.conflicts.is_empty() {
        let mut section = PreviewSection::base(PreviewSectionKind::Conflicts, "surfaceContainer");
        section.title = Some(label_conflicts());
        section.items = conflict_lines(preview);
        if preview.conflicts.len() > LAYOUT.conflict_cap {
            section.overflow = Some(conflict_more_text(
                preview.conflicts.len() - LAYOUT.conflict_cap,
            ));
        }
        sections.push(section);
    }

    // 丢行 L1547-1583: errorContainer + 等宽 + take(3) + import_conflict_more 溢出。
    let dropped = &preview.parse_result.dropped_lines;
    if !dropped.is_empty() {
        let mut section = PreviewSection::base(PreviewSectionKind::Dropped, "errorContainer");
        section.title = Some(dropped_title_text(dropped.len()));
        section.hint = Some(msg_dropped_hint());
        section.monospace = true;
        section.items = dropped
            .iter()
            .take(LAYOUT.conflict_cap)
            .map(|l| format!("• {l}"))
            .collect();
        if dropped.len() > LAYOUT.conflict_cap {
            section.overflow = Some(conflict_more_text(dropped.len() - LAYOUT.conflict_cap));
        }
        sections.push(section);
    }

    // 表级提示 L1584-1615: secondaryContainer + take(4) + import_conflict_more 溢出。
    let warnings = &preview.parse_result.warnings;
    if !warnings.is_empty() {
        let mut section = PreviewSection::base(PreviewSectionKind::Warnings, "secondaryContainer");
        section.title = Some(msg_warnings_title());
        section.items = warnings
            .iter()
            .take(LAYOUT.warning_cap)
            .map(|l| format!("• {l}"))
            .collect();
        if warnings.len() > LAYOUT.warning_cap {
            section.overflow = Some(conflict_more_text(warnings.len() - LAYOUT.warning_cap));
        }
        sections.push(section);
    }

    sections
}

/// Info 区行 (L1472-1482): 表名/开始日期恒显; 建议行仅 targetTableId != 0。
pub fn preview_info_rows(preview: &ImportPreview) -> Vec<InfoRow> {
    let mut rows = vec![
        InfoRow {
            label: label_table_name(),
            value: preview.parse_result.table_name.clone(),
        },
        InfoRow {
            label: label_start_date(),
            value: preview.parse_result.start_date.clone(),
        },
    ];
    if preview.target_table_id != 0 {
        let value = if preview.conflict_count() == 0 {
            msg_no_conflict()
        } else {
            conflict_count_text(preview.conflict_count())
        };
        rows.push(InfoRow {
            label: label_suggestion(),
            value,
        });
    }
    rows
}

// ==================== 动作区 (钉在滚动区外) ====================

/// 动作按钮种类 (L1722-1740 顺序 cancel → apply)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewAction {
    Cancel,
    Apply,
}

/// 单个开关行 (ImportOptionSwitch L1749-1773)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionSwitch {
    pub id: &'static str,
    pub title: String,
    pub subtitle: String,
    pub checked: bool,
    pub enabled: bool,
}

/// 动作区模型: 开关组 + 按钮行, 恒在正文滚动区外。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedActions {
    pub outside_scroll: bool,
    pub switches: Vec<OptionSwitch>,
    pub buttons: Vec<PreviewAction>,
    pub cancel_enabled: bool,
    pub apply_enabled: bool,
}

/// 按钮行自由函数 (isApplying 时双键禁用 :1692-1695/:1726-1734)。
pub fn decision_actions(is_applying: bool) -> PinnedActions {
    PinnedActions {
        outside_scroll: true,
        switches: Vec::new(),
        buttons: vec![PreviewAction::Cancel, PreviewAction::Apply],
        cancel_enabled: !is_applying,
        apply_enabled: !is_applying,
    }
}

/// 诊断折叠行 (L1616-1654)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticsRow {
    pub toggle_label: String,
    pub export_label: Option<String>,
    /// L1639-1641 导出按钮 enabled = !isApplying。
    pub export_enabled: bool,
}

/// ImportPreviewDialog 的 rememberSaveable(preview.targetTableId) 三态 + isApplying。
#[derive(Debug, Clone)]
pub struct PreviewDialogState {
    target_key: i64,
    backup_original: bool,
    append_conflicts: bool,
    diagnostics_expanded: bool,
    is_applying: bool,
    pending_apply: Option<(u64, bool, bool)>,
}

impl PreviewDialogState {
    pub fn new(target_table_id: i64) -> Self {
        Self {
            target_key: target_table_id,
            backup_original: true,       // L1400 mutableStateOf(true)
            append_conflicts: false,     // L1401 mutableStateOf(false)
            diagnostics_expanded: false, // L1402 mutableStateOf(false)
            is_applying: false,
            pending_apply: None,
        }
    }

    /// rememberSaveable(key) 语义: key 变 → 回初值; key 同 → 保留。
    pub fn reset_for_target(&mut self, target_table_id: i64) {
        if self.target_key != target_table_id {
            *self = Self::new(target_table_id);
        }
    }

    pub fn backup_original(&self) -> bool {
        self.backup_original
    }

    pub fn append_conflicts(&self) -> bool {
        self.append_conflicts
    }

    pub fn diagnostics_expanded(&self) -> bool {
        self.diagnostics_expanded
    }

    pub fn is_applying(&self) -> bool {
        self.is_applying
    }

    pub fn set_backup_original(&mut self, value: bool) {
        if !self.is_applying {
            self.backup_original = value;
        }
    }

    pub fn set_append_conflicts(&mut self, value: bool) {
        if !self.is_applying {
            self.append_conflicts = value;
        }
    }

    pub fn set_applying(&mut self, value: bool) {
        self.is_applying = value;
        if !value {
            self.pending_apply = None;
        }
    }

    /// 锁定一次决定；先让下一帧真实绘制禁用态，再允许同步提交。
    pub fn announce_apply(&mut self, frame: u64) -> bool {
        let Some((backup, append)) = self.apply() else {
            return false;
        };
        self.is_applying = true;
        self.pending_apply = Some((frame, backup, append));
        true
    }

    pub fn take_ready_apply(&mut self, frame: u64) -> Option<(bool, bool)> {
        let (announced, backup, append) = self.pending_apply?;
        if frame <= announced.saturating_add(1) {
            return None;
        }
        self.pending_apply = None;
        Some((backup, append))
    }

    pub fn toggle_diagnostics(&mut self) {
        self.diagnostics_expanded = !self.diagnostics_expanded;
    }

    /// 动作区 (L1660-1743): 开关仅 targetTableId != 0; 按钮恒 cancel/apply。
    pub fn pinned_actions(&self, target_table_id: i64) -> PinnedActions {
        let mut actions = decision_actions(self.is_applying);
        if target_table_id != 0 {
            actions.switches = vec![
                OptionSwitch {
                    id: "backup",
                    title: msg_backup_title(),
                    subtitle: msg_backup_sub(),
                    checked: self.backup_original,
                    enabled: !self.is_applying,
                },
                OptionSwitch {
                    id: "append",
                    title: msg_append_title(),
                    subtitle: msg_append_sub(),
                    checked: self.append_conflicts,
                    enabled: !self.is_applying,
                },
            ];
        }
        actions
    }

    /// L1403: apply = { if (!isApplying) onApply(ImportDecision(...)) }。
    pub fn apply(&self) -> Option<(bool, bool)> {
        if self.is_applying {
            return None;
        }
        let decision = ImportDecision {
            backup_original: self.backup_original,
            append_conflicts: self.append_conflicts,
        };
        Some((decision.backup_original, decision.append_conflicts))
    }

    /// L1406: onDismissRequest = { if (!isApplying) onDismiss() }。
    pub fn dismiss(&self) -> Option<()> {
        if self.is_applying {
            None
        } else {
            Some(())
        }
    }

    /// 诊断折叠行: 无导出回调 → None (L1616 onExportDiagnostics?.let)。
    pub fn diagnostics_row(&self, has_export_hook: bool) -> Option<DiagnosticsRow> {
        if !has_export_hook {
            return None;
        }
        Some(DiagnosticsRow {
            toggle_label: if self.diagnostics_expanded {
                msg_collapse()
            } else {
                msg_diag_expand()
            },
            export_label: if self.diagnostics_expanded {
                Some(msg_diag_export())
            } else {
                None
            },
            export_enabled: !self.is_applying,
        })
    }
}

// ==================== 导出决策单点 (app-closeout 义务 4) ====================

/// exportDiagnosticDump 两路决策 (JwImportActivity.kt:369-375)。
/// 判定顺序即基线语句序: 忙闸先于记录判定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportDumpDecision {
    /// :370 if (dumpProgress != null) return — 忙闸, 静默。
    Busy,
    /// :372-374 snapshot/lastCaptureResult 均空 → statusMsg =
    /// jw_diag_export_failed("无抓取记录") 后早退。
    NoRecord,
    /// :384+ 有记录 → 进入 dump 管线(快照路 ZipAssembly / 现抓路)。
    Proceed,
}

/// 决策单点纯函数。has_record = snapshot?.result ?: lastCaptureResult
/// 非空(两源择一, :372); dump_busy = dumpProgress != null(:370)。
pub fn export_diagnostics_decision(dump_busy: bool, has_record: bool) -> ExportDumpDecision {
    if dump_busy {
        return ExportDumpDecision::Busy;
    }
    if !has_record {
        return ExportDumpDecision::NoRecord;
    }
    ExportDumpDecision::Proceed
}
