//! 顶栏纯决策层(screens-1)。
//!
//! 直译冻结基线 b356e2349:
//! - ScheduleToolbarLayout.kt:36-71 档位降级(默认边距 → 边距梯 → 缩放梯 → Grouped 兜底)
//! - ScheduleToolbarLayout.kt:76-104 fitScale/居中/左右锚放公式
//! - ScheduleScreen.kt:703-716 宽度预算(actionSize/中心 Full·Grouped/两侧 normal·tight)
//! - ScheduleScreen.kt:678-683/781-805 周文案/描述/openWeek 点击
//! - ScheduleViewModel.kt:719-724 changeWeek 拒绝越界; :80-88 withWeekRange 钳制
//! - ScheduleWeekPager.kt targetPage/beyondViewportPageCount; ScheduleFloatWeekEffect:42-54
//!
//! 移植边界:
//! - Kotlin roundToPx/ceil 取整归渲染层, 本层全 f32 dp 域几何。
//! - SubcomposeLayout 测量/placeWithLayer 不移植, 只输出 mode/side/inset/gap 决策。
//! - core-6 UndoManager 未落地: 本层只定义只读 [`ScheduleUndoSource`] 注入接缝
//!   (has_undo/has_redo 快照), 撤销栈实现留给 core-6, 这里绝不出现第二份。

/// 边距降级梯 (inset, gap, side.gap): 先耗尽边距再缩控件(ScheduleToolbarLayout.kt:47-53)。
pub const TOOLBAR_MARGIN_LADDER: &[(f32, f32, f32); 3] =
    &[(8.0, 4.0, 4.0), (4.0, 0.0, 0.0), (0.0, 0.0, 0.0)];

/// 控件缩放梯(ScheduleToolbarLayout.kt:56-64), 单调递减, 末档 2/3。
pub const TOOLBAR_SCALE_LADDER: [f32; 7] = [0.95, 0.9, 0.85, 0.8, 0.75, 0.7, 2.0 / 3.0];

/// 周控件密度档位(ScheduleToolbarLayout.kt WeekControlDensity)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeekControlDensity {
    /// 完整文案「第 X 周」。
    Full,
    /// 紧凑数字「X」。
    Grouped,
}

/// 课表视图模式(ScheduleScreen.kt ViewMode)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Full,
    Cards,
}

/// 学期状态(ScheduleScreen.kt SemesterStatus)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemesterStatus {
    BeforeStart,
    InRange,
    AfterEnd,
}

/// 周文案点击去向(ScheduleScreen.kt openWeek: 在实际周开选择器, 否则跳回实际周)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeekLabelClick {
    OpenPicker,
    JumpToActual,
}

/// 一侧控件密度: gap 参与 normal↔tight 插值, scale 乘在插值之后。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToolbarSideDensity {
    pub gap: f32,
    pub scale: f32,
}

/// 一侧控件宽度预算(normal=内部间距 8dp, tight=0dp)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToolbarSideWidths {
    pub normal: f32,
    pub tight: f32,
}

/// ScheduleToolbarLayout.kt:38-39: sideWidth = (tight + (normal-tight)×(gap/8)) × scale。
pub fn side_width_dp(widths: &ToolbarSideWidths, side: &ToolbarSideDensity) -> f32 {
    (widths.tight + (widths.normal - widths.tight) * (side.gap / 8.0)) * side.scale
}

/// ScheduleToolbarLayout.kt:40-41: 两侧对称按 max(start,end) 预留, 钳 0。
pub fn toolbar_available_width(width: f32, inset: f32, gap: f32, start_w: f32, end_w: f32) -> f32 {
    (width - 2.0 * (inset + gap + start_w.max(end_w))).max(0.0)
}

/// 顶栏布局输入: 容器宽 + 中心两档文案宽 + 两侧宽度预算。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToolbarLayoutInput {
    pub width: f32,
    pub center_full: f32,
    pub center_grouped: f32,
    pub start: ToolbarSideWidths,
    pub end: ToolbarSideWidths,
}

/// 顶栏布局决策输出: 密度档位 + 末次尝试的 side 密度与边距。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToolbarLayoutDecision {
    pub mode: WeekControlDensity,
    pub side: ToolbarSideDensity,
    pub inset: f32,
    pub gap: f32,
}

/// ScheduleToolbarLayout.kt:36-71 档位降级:
/// 默认(inset12/gap8/side8×1) → 边距梯(scale 保持 1) → 缩放梯(side.gap=0) →
/// Grouped 兜底(保留末档 side 密度与边距, 不再回梯)。
pub fn decide_toolbar_layout(input: &ToolbarLayoutInput) -> ToolbarLayoutDecision {
    let fits = |center: f32, inset: f32, gap: f32, side: &ToolbarSideDensity| -> bool {
        let available = toolbar_available_width(
            input.width,
            inset,
            gap,
            side_width_dp(&input.start, side),
            side_width_dp(&input.end, side),
        );
        center + 2.0 <= available
    };

    let mut inset = 12.0;
    let mut gap = 8.0;
    let mut side = ToolbarSideDensity {
        gap: 8.0,
        scale: 1.0,
    };
    if fits(input.center_full, inset, gap, &side) {
        return ToolbarLayoutDecision {
            mode: WeekControlDensity::Full,
            side,
            inset,
            gap,
        };
    }
    for &(edge, between, internal) in TOOLBAR_MARGIN_LADDER.iter() {
        inset = edge;
        gap = between;
        side = ToolbarSideDensity {
            gap: internal,
            scale: 1.0,
        };
        if fits(input.center_full, inset, gap, &side) {
            return ToolbarLayoutDecision {
                mode: WeekControlDensity::Full,
                side,
                inset,
                gap,
            };
        }
    }
    for &scale in TOOLBAR_SCALE_LADDER.iter() {
        side = ToolbarSideDensity { gap: 0.0, scale };
        if fits(input.center_full, inset, gap, &side) {
            return ToolbarLayoutDecision {
                mode: WeekControlDensity::Full,
                side,
                inset,
                gap,
            };
        }
    }
    ToolbarLayoutDecision {
        mode: WeekControlDensity::Grouped,
        side,
        inset,
        gap,
    }
}

/// ScheduleToolbarLayout.kt:76-80: requiredWidth = middle + 2×max(left,right) + 2×gap + 2。
pub fn toolbar_required_width(middle: f32, left: f32, right: f32, gap: f32) -> f32 {
    middle + 2.0 * left.max(right) + 2.0 * gap + 2.0
}

/// ScheduleToolbarLayout.kt:82-84: fitScale = min(1, max(width-2×inset,0)/required)。
pub fn toolbar_fit_scale(
    width: f32,
    inset: f32,
    gap: f32,
    middle: f32,
    left: f32,
    right: f32,
) -> f32 {
    let required = toolbar_required_width(middle, left, right, gap);
    ((width - 2.0 * inset).max(0.0) / required).min(1.0)
}

/// ScheduleToolbarLayout.kt:88: 中心槽 x = (width - middle×fitScale)/2, 精确水平居中。
pub fn toolbar_center_x(width: f32, middle: f32, fit_scale: f32) -> f32 {
    (width - middle * fit_scale) / 2.0
}

/// ScheduleToolbarLayout.kt:95-104: leading 组在 LTR 贴左缘, RTL 镜像;
/// x = onLeft ? inset : width - inset - childW×fitScale。
pub fn toolbar_action_x(
    width: f32,
    inset: f32,
    child_w: f32,
    fit_scale: f32,
    leading: bool,
    ltr: bool,
) -> f32 {
    let on_left = leading == ltr;
    if on_left {
        inset
    } else {
        width - inset - child_w * fit_scale
    }
}

/// ScheduleScreen.kt:703: 液态玻璃 36dp, 否则 48dp。
pub fn action_size_dp(liquid_glass: bool) -> f32 {
    if liquid_glass {
        36.0
    } else {
        48.0
    }
}

/// ScheduleScreen.kt:707: groupedLabelWidth = max(32, numberTextWidth + 8)。
pub fn grouped_label_width(number_text_width: f32) -> f32 {
    32.0f32.max(number_text_width + 8.0)
}

/// ScheduleScreen.kt:756: labelMaxWidth = (maxWidth - actionSize*2 - gap*2).coerceAtLeast(0dp)。
/// 非分组形态的周文案盒按此上限截断, 保证右侧次周箭头不被文案挤出可用宽度。
pub fn week_label_max_width(center_slot_width: f32, action_size: f32, gap: f32) -> f32 {
    (center_slot_width - 2.0 * action_size - 2.0 * gap).max(0.0)
}

/// ScheduleScreen.kt:724-735: AnimatedVisibility(visibleState = historyVisibility) 的内容
/// 在退场过程中(target=false 但 currentState 还没落定)不应继续响应撤销/重做点击;
/// 进场过程中(target=true)内容已挂载, 立即可点。入参即撤销/重做胶囊的目标可见态
/// (hasUndo||hasRedo), 与渲染层的淡入淡出进度(fraction)分离, 单独可测。
pub fn history_capsule_interactive(history_target_present: bool) -> bool {
    history_target_present
}

/// 顶栏宽度预算(ScheduleScreen.kt:703-716)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToolbarWidthBudget {
    pub center_full: f32,
    pub center_grouped: f32,
    pub start: ToolbarSideWidths,
    pub end: ToolbarSideWidths,
}

/// ScheduleScreen.kt:703-716:
/// centerFull = 2a+16+28+fullText; centerGrouped = 64+2+groupedLabel;
/// start.normal = a+(hist?73:0)+(scaleUncommitted?a+8:0); start.tight = a+(hist?65:0)+(scaleUncommitted?a:0);
/// end.normal = 2a+8; end.tight = 2a。
pub fn toolbar_width_budget(
    action_size: f32,
    full_text_width: f32,
    number_text_width: f32,
    history_present: bool,
    scale_uncommitted: bool,
) -> ToolbarWidthBudget {
    let a = action_size;
    ToolbarWidthBudget {
        // ScheduleScreen.kt:704-709: centerWidths 的两档都是「各常量项/文字实测宽
        // 先各自 roundToPx() 取整, 取整后再相加」, 不是先加后一次性取整。常量项
        // (action/8dp/14dp/32dp/1dp)本身是整数, 取整不变; 只有文字实测宽
        // (fullTextWidth/groupedLabelWidth 内含的 numberTextWidth)取整会真正生效。
        center_full: 2.0 * a + 16.0 + 28.0 + full_text_width.round(),
        center_grouped: 64.0 + 2.0 + grouped_label_width(number_text_width).round(),
        start: ToolbarSideWidths {
            normal: a
                + if history_present { 73.0 } else { 0.0 }
                + if scale_uncommitted { a + 8.0 } else { 0.0 },
            tight: a
                + if history_present { 65.0 } else { 0.0 }
                + if scale_uncommitted { a } else { 0.0 },
        },
        end: ToolbarSideWidths {
            normal: 2.0 * a + 8.0,
            tight: 2.0 * a,
        },
    }
}

/// ScheduleScreen.kt:678-679/R.string.schedule_current_week: weekLabel 走资源文案,
/// 随界面语言变化(与安卓 stringResource(R.string.schedule_current_week, currentWeek)
/// 对齐), 不再写死中文；文案表单点见 render::strings::resolve_string。
pub fn week_full_label(week: i32) -> String {
    crate::render::strings::resolve_string("schedule_current_week")
        .replace("%1$d", &week.to_string())
}

/// ScheduleScreen.kt:679: numberLabel = week.toString()。
pub fn week_number_label(week: i32) -> String {
    week.to_string()
}

/// 当前密度档位下可见的周文案。
pub fn week_visible_label(mode: WeekControlDensity, week: i32) -> String {
    match mode {
        WeekControlDensity::Full => week_full_label(week),
        WeekControlDensity::Grouped => week_number_label(week),
    }
}

/// ScheduleScreen.kt:781-805: 学期内只报周文案; 学期外前置状态描述 "{status} · {label}"。
pub fn week_description(status: SemesterStatus, week: i32, status_label: Option<&str>) -> String {
    let label = week_full_label(week);
    match (status, status_label) {
        (SemesterStatus::InRange, _) | (_, None) => label,
        (_, Some(status_text)) => format!("{status_text} · {label}"),
    }
}

/// ScheduleScreen.kt openWeek: 在实际周 → 开周选择器; 否则跳回实际周。
pub fn week_label_click(is_on_actual_week: bool) -> WeekLabelClick {
    if is_on_actual_week {
        WeekLabelClick::OpenPicker
    } else {
        WeekLabelClick::JumpToActual
    }
}

/// ScheduleViewModel.kt:719-724: changeWeek 越界(week<1 或 week>maxWeek)拒绝, 返回 None。
pub fn change_week(week: i32, max_week: i32) -> Option<i32> {
    if week < 1 || week > max_week {
        None
    } else {
        Some(week)
    }
}

/// ScheduleViewModel.kt:80-88: withWeekRange 把选中周 coerceIn(1, displayMaxWeek)。
pub fn clamp_selected_week(week: i32, display_max_week: i32) -> i32 {
    week.clamp(1, display_max_week)
}

/// ScheduleWeekPager.kt: targetPage = (week-1).coerceIn(0, pageCount-1)。
pub fn week_target_page(week: i32, page_count: i32) -> i32 {
    (week - 1).clamp(0, page_count - 1)
}

/// ScheduleWeekPager.kt: beyondViewportPageCount = 拖拽课程时 1, 否则 0。
pub fn beyond_viewport_page_count(dragging_course: bool) -> i32 {
    if dragging_course {
        1
    } else {
        0
    }
}

/// ScheduleFloatWeekEffect:42-54 输入快照。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FloatWeekEffectInput {
    pub dragging: bool,
    pub chip_pending: bool,
    /// pager 停稳周(滚动中为 None)。
    pub settled_week: Option<i32>,
    pub selected_week: i32,
    /// 浮层是否处于浮起态。
    pub active: bool,
    pub card_week: i32,
}

/// ScheduleFloatWeekEffect:42-54 输出: 是否消费 chip / 是否收起浮层。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FloatWeekEffectDecision {
    pub clear_chip: bool,
    pub dismiss: bool,
}

/// ScheduleFloatWeekEffect:42-54:
/// 拖拽中全部不动; chipPending 等 settled==selected 才消费并顺带收过期卡;
/// 无 chipPending 时仅当 active 且卡周与选中周不同才收层。
pub fn float_week_effect_decision(input: &FloatWeekEffectInput) -> FloatWeekEffectDecision {
    if input.dragging {
        return FloatWeekEffectDecision {
            clear_chip: false,
            dismiss: false,
        };
    }
    if input.chip_pending {
        if input.settled_week != Some(input.selected_week) {
            return FloatWeekEffectDecision {
                clear_chip: false,
                dismiss: false,
            };
        }
        return FloatWeekEffectDecision {
            clear_chip: true,
            dismiss: input.active && input.card_week != input.selected_week,
        };
    }
    FloatWeekEffectDecision {
        clear_chip: false,
        dismiss: input.active && input.card_week != input.selected_week,
    }
}

/// core-6 UndoManager 注入接缝: 只读快照, 撤销栈本体由 core-6 提供。
/// 本批只消费 has_undo/has_redo, 严禁在此实现第二份撤销栈。
pub trait ScheduleUndoSource {
    fn has_undo(&self) -> bool;
    fn has_redo(&self) -> bool;
}

/// ScheduleScreen.kt historyPresent = canUndo || canRedo(撤销或重做任一可用即亮历史入口)。
pub fn history_present(source: &impl ScheduleUndoSource) -> bool {
    source.has_undo() || source.has_redo()
}
