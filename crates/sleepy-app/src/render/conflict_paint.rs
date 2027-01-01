//! 冲突课叠层绘制(第 3 步: 补折角翻片/隐藏课虚线轮廓/数量徽标; 选课
//! 弹窗画面归 render::conflict_picker, 本文件只产出徽标命中矩形)。
//! 聚簇/层序/矩形几何单一真值在 sleepy_core::conflict 与
//! screens::schedule::conflict(layout_for_with_session); 本文件只做列内
//! 簇定位换算、画笔落地与命中矩形产出, 文字复用
//! pages::paint_course_card_contents, 手势判型归 host 层(main.rs)。

use std::collections::HashMap;

use egui::{Color32, Pos2, Rect, Stroke};

use sleepy_core::conflict::{
    chain_groups, conflict_card_rect_frac, conflict_mark_rect_frac, ConflictVariant,
};
use sleepy_core::model::Course;
use sleepy_core::time_table::{time_to_fractional_rows, TimeSlot};

use crate::screens::schedule::conflict::{
    assign_lanes, cluster_form, cluster_y_offset_dp, conflict_show_badge, fold_eligible,
    fold_switch_hit_area, hidden_layer_count, layout_for_with_session, member_to_layer_rep,
    overlay_mark_order, CourseDrawItem, LaidOutCourse,
};
use crate::screens::schedule::grid::{long_break_card_height_dp, GridGeometry};
use crate::screens::schedule::ScheduleOverrideSession;
use crate::theme::course_color::kotlin_is_blank;
use crate::theme::course_color::luminance_color;

use super::pages::{
    arc_polyline, fold_cut_polygon, paint_course_card, quad_bezier_polyline, ScheduleCardStyle,
    SchedulePageEnv,
};

/// FOLD 折角默认边长回退(AppPrefs.getConflictFoldSize 未命中时, 卡
/// CONFLICT_FOLD_SIZE_DEFAULT 同值); 本文件常量与安卓同名同值, 不是发明。
const FOLD_FLAP_CORNER_DP: f32 = 6.0;
/// N 徽标见方(卡 BADGE_SIZE_DP)。
const BADGE_SIZE_DP: f32 = 14.0;
/// 两位数徽标宽度倍率(卡 :1172)。
const BADGE_WIDE_RATIO: f32 = 1.7;
/// 虚线轮廓圆角/线宽/线段/内缩(卡 CARD_CORNER_DP/CARD_BORDER_DP/
/// DASH_LEN_DP/DASH_GAP_DP + DashOutline 内缩 2dp 调用处常量)。
const DASH_OUTLINE_CORNER_DP: f32 = 12.0;
const DASH_OUTLINE_WIDTH_DP: f32 = 1.0;
const DASH_LEN_DP: f32 = 4.0;
const DASH_GAP_DP: f32 = 3.0;
const DASH_OUTLINE_INSET_DP: f32 = 2.0;
/// 选课气泡 Check 勾大小(卡 :1240)。
pub const PICKER_CHECK_DP: f32 = 18.0;

/// 徽标命中承载的选课弹窗数据(义务 13 接缝: main.rs 打开弹窗直用, 不必
/// 反查聚簇; ConflictHit::course_id/course 字段对徽标无意义, 恒取簇顶课)。
#[derive(Debug, Clone)]
pub struct ConflictBadgeData {
    pub cluster_key: String,
    pub courses: Vec<Course>,
    pub layer_rep_of: HashMap<i64, i64>,
    pub top_rep_id: i64,
    pub layer_count: i32,
}

/// 叠层绘制配置(偏好决议 + 会话态), route_seam 每帧装配一次
/// (session 取 app.schedule_override_session, 其余取 AppPrefs get_conflict_*)。
#[derive(Debug, Clone)]
pub struct ConflictPaintConfig {
    pub style: String,
    pub stack_inset: f32,
    pub rail_inset: f32,
    pub fold_size: f32,
    pub session: ScheduleOverrideSession,
    pub default_top: HashMap<String, i64>,
}

/// 命中矩形种类(义务 13 接缝预留, 本步只落数据不接手势)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictHitKind {
    /// 顶层(露出)卡。
    FrontCard,
    /// 非顶层(被压)卡。
    BackCard,
    /// 隐藏层边条标记。
    Mark,
    /// 数量徽标(第 3 步): 命中优先于其下的卡片与标记(义务 13 命中序,
    /// 每簇内 push 在最后, 手势层按「最后画的那个」倒序查找天然命中它)。
    Badge,
}

/// 冲突命中矩形(ScheduleGridSnapshot::conflict_hits 元素, 第 2 步手势
/// 消费入口): course/layer_rep_id 直带, 手势层不重算聚簇。
#[derive(Debug, Clone)]
pub struct ConflictHit {
    pub cluster_key: String,
    pub course_id: i64,
    /// 命中对应的课程(Card = 自身, Mark = 被隐藏的那门, Badge = 簇顶课
    /// 占位, 字段对徽标无实际意义), 供手势层打开详情/浮起/选课次直用,
    /// 不必反查课表全量课程。
    pub course: Course,
    pub kind: ConflictHitKind,
    pub rect: Rect,
    pub layer_count: i32,
    pub layer_index: i32,
    /// memberToLayerRep(该课所在层的整层代表课 id, 卡 :664/:682/:928):
    /// 两层簇点击置顶时的目标 id(layerCount>=3 走轮换, 不消费本字段)。
    pub layer_rep_id: i64,
    /// Badge 命中携带的选课弹窗数据; 其余 kind 恒 None。
    pub badge: Option<ConflictBadgeData>,
}

/// 覆盖区命中判定(义务 13 命中序: 后层卡先画、前层卡后画, 两张卡矩形
/// 大面积重叠时命中的是画在最上面的那张): 按绘制顺序从后往前扫
/// `items`, 取第一个满足 `keep` 且 `rect_of` 包含 `pos` 的项; `keep`
/// 用来排除非真卡(如 Mark/Badge)或在不需要过滤时恒真。main.rs 的轻点
/// 判定(conflict_hits 只看 Front/BackCard)与长按判定/普通卡分支
/// (snapshot.cards 不过滤)都复用本函数, 便于离开 ShellApp 私有状态机
/// 单测。
pub fn rev_find_hit<T>(
    items: &[T],
    pos: egui::Pos2,
    rect_of: impl Fn(&T) -> Rect,
    keep: impl Fn(&T) -> bool,
) -> Option<&T> {
    items
        .iter()
        .rev()
        .find(|it| keep(it) && rect_of(it).contains(pos))
}

/// 单列绘制上下文(字段数超过函数形参上限, 用结构体打包避免 clippy
/// too_many_arguments; 字段均为调用方已持有的只读引用/值)。
pub struct ConflictColumnCtx<'a> {
    pub painter: &'a egui::Painter,
    pub scheme: &'a crate::theme::palette::WakeUpColorScheme,
    pub env: &'a SchedulePageEnv,
    pub card_style: &'a ScheduleCardStyle,
    pub geometry: &'a GridGeometry,
    pub body_y0: f32,
    pub row_h: f32,
    pub gap_h: f32,
    pub meal_gap_extra: f32,
    pub col_x: f32,
    pub col_w: f32,
    pub palette_dark: bool,
    pub is_grey: bool,
    pub slots: &'a [TimeSlot],
}

/// 冲突描边色(ConflictCard.kt:142-145 conflictBorderColor 直译):
/// 亮色课压暗 35%, 暗色课提亮 45%。
fn conflict_border_color(base: Color32) -> Color32 {
    if luminance_color(base) > 0.5 {
        lerp_color32(base, Color32::BLACK, 0.35)
    } else {
        lerp_color32(base, Color32::WHITE, 0.45)
    }
}

fn lerp_color32(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

fn argb_to_color32(argb: u32) -> Color32 {
    Color32::from_rgb(
        ((argb >> 16) & 0xFF) as u8,
        ((argb >> 8) & 0xFF) as u8,
        (argb & 0xFF) as u8,
    )
}

/// paint_day_conflicts 产出(修复轮: 普通单卡命中矩形与冲突命中矩形分两条
/// 通道, pages.rs 按各自口径接 snapshot.cards/conflict_hits, 互不混入)。
pub struct DayConflictPaint {
    pub plain_cards: Vec<(Course, Rect)>,
    pub conflict_hits: Vec<ConflictHit>,
}

/// 一列(单日)内绘制全部课卡: 不在冲突簇里的课走普通单卡(占满列宽), 命中
/// 矩形落 plain_cards(与旧 grid_day_lanes 路径同口径, 不论矩形是否退化都
/// 登记, 供宿主长按浮起/轻点详情入口); 簇内课交给 paint_cluster 叠层画,
/// 命中矩形落 conflict_hits(不进 plain_cards, 点击走切换而非详情)。
pub fn paint_day_conflicts(
    ctx: &ConflictColumnCtx,
    day_courses: &[Course],
    time_json: &str,
    cfg: &ConflictPaintConfig,
    color_of: &dyn Fn(&Course) -> u32,
) -> DayConflictPaint {
    let clusters = layout_for_with_session(
        day_courses,
        &cfg.style,
        &cfg.session,
        &cfg.default_top,
        Some(time_json),
    );
    let clustered_ids: std::collections::HashSet<i64> = clusters
        .iter()
        .flat_map(|(_, laid)| laid.iter().map(|l| l.course.id))
        .collect();

    let mut plain_cards = Vec::new();
    for course in day_courses {
        if clustered_ids.contains(&course.id) {
            continue;
        }
        let rect = paint_single_card(ctx, course, color_of);
        plain_cards.push((course.clone(), rect));
    }
    let mut hits = Vec::new();
    for (key, laid) in &clusters {
        hits.extend(paint_cluster(ctx, key, laid, cfg, color_of));
    }
    DayConflictPaint {
        plain_cards,
        conflict_hits: hits,
    }
}

/// 不冲突课的普通单卡(占满列宽, 几何与旧 grid_day_lanes 全宽道同口径)。
/// 修复轮: 矩形退化(宽或高不大于 0)也要返回并登记 — 旧 grid_day_lanes
/// 分支本就无守卫, 逐卡矩形恒 push 进 card_hits, 这里补齐同一口径
/// (此前的提前 return 漏登记, 把所有不冲突课从快照里丢了)。
fn paint_single_card(
    ctx: &ConflictColumnCtx,
    course: &Course,
    color_of: &dyn Fn(&Course) -> u32,
) -> Rect {
    // 自定时间课按真实分钟定位(不再吸整格), 换算与簇内同一真源
    // (course_row_geom), 普通整节课走同一条路径退化回旧公式
    // (CourseTableView.kt:1244-1268)。
    let (start, span, fractional) = course_row_geom(course, ctx.slots);
    let y0 = ctx.body_y0 + ctx.geometry.y_of_rows(start, ctx.row_h, ctx.meal_gap_extra);
    let natural_h =
        ctx.row_h * (ctx.geometry.natural_span(start + span) - ctx.geometry.natural_span(start));
    let min_h = if fractional { ctx.row_h * 0.3 } else { 0.0 };
    let y1 = y0 + long_break_card_height_dp(natural_h, ctx.gap_h, min_h);
    let outer = 2.0 * ctx.env.scale;
    let card_rect = Rect::from_min_max(
        egui::pos2(ctx.col_x + outer, y0 + outer),
        egui::pos2(ctx.col_x + ctx.col_w - outer, y1 - outer),
    );
    if card_rect.width() <= 0.0 || card_rect.height() <= 0.0 {
        return card_rect;
    }
    paint_course_card(
        ctx.painter,
        ctx.scheme,
        card_rect,
        course,
        color_of(course),
        ctx.env,
        ctx.card_style,
        ctx.is_grey,
        ctx.palette_dark,
        None,
    );
    card_rect
}

/// 单课行坐标换算(自定时间课按真实分钟定位, 不吸整格): 返回
/// (起始行, 行数, 是否换算出小数坐标/分道模式判据)。
fn course_row_geom(course: &Course, slots: &[TimeSlot]) -> (f32, f32, bool) {
    if course.own_time && !kotlin_is_blank(&course.start_time) && !kotlin_is_blank(&course.end_time)
    {
        if let Some((s, e)) = time_to_fractional_rows(&course.start_time, &course.end_time, slots) {
            return (s, e - s, true);
        }
    }
    if !slots.is_empty() {
        if let Some(i) = slots.iter().position(|s| s.node_start == course.start_node) {
            let step = course.step.max(1);
            let remain = (slots.len() - i).max(1) as i32;
            return (i as f32, step.min(remain) as f32, false);
        }
    }
    (
        (course.start_node - 1).max(0) as f32,
        course.step.max(1) as f32,
        false,
    )
}

/// 一簇叠层绘制: 层序/顶层已由 layout_for_with_session 解出(会话态遮蔽持久化
/// 默认置顶); 本函数只换算矩形并落画笔, 绘制顺序用 overlay_mark_order。
fn paint_cluster(
    ctx: &ConflictColumnCtx,
    key: &str,
    laid: &[LaidOutCourse],
    cfg: &ConflictPaintConfig,
    color_of: &dyn Fn(&Course) -> u32,
) -> Vec<ConflictHit> {
    if laid.is_empty() {
        return Vec::new();
    }
    // 自定时间课按真实分钟换算行坐标(不再吸整格); row_geom 是本簇单一
    // 真源, 下文所有几何一律查表, 函数体内不应再出现 start_node。
    let row_geom: HashMap<i64, (f32, f32, bool)> = laid
        .iter()
        .map(|l| (l.course.id, course_row_geom(&l.course, ctx.slots)))
        .collect();
    let geom_of = |course_id: i64| {
        row_geom
            .get(&course_id)
            .copied()
            .unwrap_or((0.0, 1.0, false))
    };
    let min_start_row = laid
        .iter()
        .map(|l| geom_of(l.course.id).0)
        .fold(f32::MAX, f32::min);
    let max_end_row = laid
        .iter()
        .map(|l| {
            let (s, span, _) = geom_of(l.course.id);
            s + span
        })
        .fold(f32::MIN, f32::max);
    // 不足一节的自定时间课, 簇高就是真实行数, 去掉旧的 1.0 下限。
    let cluster_h = max_end_row - min_start_row;

    let meal = ctx.meal_gap_extra;
    let geometry = ctx.geometry;
    let row_h = ctx.row_h;
    let pos_span = move |a: f32, b: f32| {
        geometry.y_of_rows(b, row_h, meal) - geometry.y_of_rows(a, row_h, meal)
    };
    let content_span =
        move |a: f32, b: f32| row_h * (geometry.natural_span(b) - geometry.natural_span(a));

    // clusterYOffset(issue#146): 锚课行即簇最早行, 本实现恒 0(与安卓同条件同值),
    // 单点走 core 公式避免两套算法分叉。
    let y_offset = cluster_y_offset_dp(ctx.row_h, min_start_row, min_start_row, None);
    let cluster_top_y =
        ctx.body_y0 + ctx.geometry.y_of_rows(min_start_row, ctx.row_h, meal) - y_offset;

    let outer = 2.0 * ctx.env.scale;

    // memberToLayerRep(卡 :664): 两层簇点击置顶的目标 id 直带进命中矩形,
    // 手势层(main.rs)不必反查聚簇。
    let cluster_courses: Vec<Course> = laid.iter().map(|l| l.course.clone()).collect();
    let layer_rep_of = member_to_layer_rep(&cluster_courses);
    let layer_rep_id_of =
        |course_id: i64| layer_rep_of.get(&course_id).copied().unwrap_or(course_id);

    // 第 1 步修正: 层数 = 图层数(首尾相接的一组课算一层, 卡 overrideAwareLayerOrder
    // 的长度, 与 override 无关 —— override 只重排层序不改层数), 不再用 laid.len()
    // (课程数, 链组内多课会被错计为多层)。layer_index 也改按图层索引。
    let layers = chain_groups(&cluster_courses);
    let layer_count = layers.len() as i32;
    let layer_index_of: HashMap<i64, i32> = layers
        .iter()
        .enumerate()
        .flat_map(|(idx, g)| g.iter().map(move |c| (c.id, idx as i32)))
        .collect();
    let layer_index_of_id = |course_id: i64| layer_index_of.get(&course_id).copied().unwrap_or(0);

    // 簇内任一课换算出小数行坐标(自定时间)时走分道模式(卡 560-615 行):
    // 道宽 = 列宽/道数, 不收窄不错位, 只有真卡, 不画折角/虚线轮廓/标记/
    // 徽标, 命中恒 FrontCard(点击打开详情)。
    let lane_mode = row_geom.values().any(|&(_, _, is_lane)| is_lane);
    if lane_mode {
        let intervals: Vec<(i64, (f32, f32))> = laid
            .iter()
            .map(|l| {
                let (s, span, _) = geom_of(l.course.id);
                (l.course.id, (s, span))
            })
            .collect();
        let lanes = assign_lanes(&intervals);
        let lane_count = lanes.values().copied().max().map(|m| m + 1).unwrap_or(1);
        let lane_w = ctx.col_w / lane_count as f32;
        let mut lane_hits = Vec::new();
        for l in laid {
            let (start_row, own_rows, _) = geom_of(l.course.id);
            let lane = *lanes.get(&l.course.id).unwrap_or(&0);
            let y0 = cluster_top_y + pos_span(min_start_row, start_row);
            let y1 = cluster_top_y + pos_span(min_start_row, start_row + own_rows);
            let x0 = ctx.col_x + lane_w * lane as f32;
            let card_rect = Rect::from_min_max(
                egui::pos2(x0 + outer, y0 + outer),
                egui::pos2(x0 + lane_w - outer, y1 - outer),
            );
            if card_rect.width() <= 0.0 || card_rect.height() <= 0.0 {
                continue;
            }
            paint_conflict_card(ctx, card_rect, &l.course, color_of, None);
            lane_hits.push(ConflictHit {
                cluster_key: key.to_string(),
                course_id: l.course.id,
                course: l.course.clone(),
                kind: ConflictHitKind::FrontCard,
                rect: card_rect,
                layer_count,
                layer_index: layer_index_of_id(l.course.id),
                layer_rep_id: layer_rep_id_of(l.course.id),
                badge: None,
            });
        }
        return lane_hits;
    }

    // clusterForm(卡 :208-217): hidden variant 优先; 其余按样式+fold_eligible
    // 判定; 本簇单一形态真源, 下文一律查 form, 不再直接看 cfg.style。
    let first_hidden_variant = laid.iter().find(|l| l.hidden).map(|l| l.variant);
    let fold_eligible_now = fold_eligible(laid, &cluster_courses);
    let form = cluster_form(&cfg.style, first_hidden_variant, fold_eligible_now);
    let top_inset = if form == ConflictVariant::Rail {
        cfg.rail_inset
    } else {
        cfg.stack_inset
    };

    let draw_items = overlay_mark_order(laid);
    let mut hits = Vec::new();

    // 顶课代表 id(义务 13: Mark/Badge 命中共用同一份选课弹窗数据)。
    let top_rep_id = laid
        .iter()
        .find(|l| l.z_rank == 0)
        .map(|l| layer_rep_id_of(l.course.id))
        .unwrap_or(0);
    let make_badge_data = || ConflictBadgeData {
        cluster_key: key.to_string(),
        courses: cluster_courses.clone(),
        layer_rep_of: layer_rep_of.clone(),
        top_rep_id,
        layer_count,
    };

    // 第 2 轮(折角裁角+拼条多折角): fold_on 已由 form 一次性判定(等价于
    // 「样式 fold 且 fold_eligible」), 拼条态与否都用 is_front 统一判断
    // 哪张卡带折角(卡 :900-926)。
    let fold_on = form == ConflictVariant::Fold;
    let mut fold_targets: Vec<(Rect, Course)> = Vec::new();

    // foldSwitchHitArea 锚点(卡 :839 cardYOf(topCourse)): fold 命中区贴顶卡
    // 右上角, 顶卡 y 与 Card 分支同式(span_dp_of(min_start_row, 自身起行)),
    // 这里只取 y, 不重复走整条 conflict_card_rect_frac。
    let top_card_y = laid
        .iter()
        .find(|l| l.z_rank == 0)
        .map(|l| pos_span(min_start_row, geom_of(l.course.id).0))
        .unwrap_or(0.0);
    // 第 8 步修正: 安卓 clusterH = spanDpOf(minStart,maxEnd) - gapH(卡 :604 附近),
    // 折角命中区高度参数用的就是它; 此前漏减了 gap_h, 补齐。
    let cluster_content_h = content_span(min_start_row, max_end_row) - ctx.gap_h;

    for item in &draw_items {
        match item {
            CourseDrawItem::Card(l) => {
                let (start_row, own_rows, _) = geom_of(l.course.id);
                let is_front = l.chain_front || l.z_rank == 0;
                let frac = conflict_card_rect_frac(
                    start_row,
                    own_rows,
                    is_front,
                    form,
                    ctx.col_w,
                    ctx.row_h,
                    ctx.gap_h,
                    min_start_row,
                    top_inset,
                    Some(&pos_span),
                    Some(&content_span),
                );
                let width = frac.width.min(ctx.col_w).max(1.0);
                let x0 = ctx.col_x + frac.x.min((ctx.col_w - width).max(0.0));
                let y0 = cluster_top_y + frac.y;
                if frac.height <= 0.0 || width <= 0.0 {
                    continue;
                }
                let card_rect = Rect::from_min_max(
                    egui::pos2(x0 + outer, y0 + outer),
                    egui::pos2(x0 + width - outer, y0 + frac.height - outer),
                );
                // fold 端态沉底(hidden=true)不渲染真卡(卡 :763-764「裸真卡尾巴
                // 就是用户报的重叠错位」) — 视觉收敛为下方虚线轮廓, 命中区不变
                // (仍是 Card 命中, 切换/浮起语义与可见后层卡一致)。
                // 折角目标: 顶卡或拼条前卡(is_front)都算, 且该课本身未被盖。
                let is_fold_target = fold_on && !l.hidden && is_front;
                if form == ConflictVariant::Fold && l.hidden {
                    paint_dash_outline(ctx, card_rect, color_of(&l.course));
                } else {
                    let fold_cut = if is_fold_target {
                        Some(cfg.fold_size * ctx.env.scale)
                    } else {
                        None
                    };
                    paint_conflict_card(ctx, card_rect, &l.course, color_of, fold_cut);
                }
                if is_fold_target {
                    fold_targets.push((card_rect, l.course.clone()));
                }
                hits.push(ConflictHit {
                    cluster_key: key.to_string(),
                    course_id: l.course.id,
                    course: l.course.clone(),
                    kind: if is_front {
                        ConflictHitKind::FrontCard
                    } else {
                        ConflictHitKind::BackCard
                    },
                    rect: card_rect,
                    layer_count,
                    layer_index: layer_index_of_id(l.course.id),
                    layer_rep_id: layer_rep_id_of(l.course.id),
                    badge: None,
                });
            }
            CourseDrawItem::Mark {
                hidden_course_id,
                variant,
            } => {
                let Some(l) = laid.iter().find(|l| l.course.id == *hidden_course_id) else {
                    continue;
                };
                let (start_row, own_rows, _) = geom_of(l.course.id);
                // FOLD 命中区(卡 :827-840 foldSwitchHitArea): 右上角贴顶卡,
                // conflict_mark_rect_frac 对 FOLD 恒返回零矩形(第 1 步已确认),
                // 单独按安卓公式算; STACK/RAIL 仍走该函数(视觉区即命中区)。
                let mark_rect = if *variant == ConflictVariant::Fold {
                    let (hit_w, hit_h) =
                        fold_switch_hit_area(*variant, ctx.col_w, cluster_content_h, cfg.fold_size);
                    if hit_w <= 0.0 || hit_h <= 0.0 {
                        None
                    } else {
                        let x0 = ctx.col_x + ctx.col_w - hit_w;
                        let y0 = cluster_top_y + top_card_y;
                        Some(Rect::from_min_max(
                            egui::pos2(x0, y0),
                            egui::pos2(x0 + hit_w, y0 + hit_h),
                        ))
                    }
                } else {
                    // RAIL 标记命中矩形复用 STACK 公式(卡 noRippleCombinedClickable
                    // 同口径: RAIL 没有独立的命中几何, 与 STACK 共用)。
                    let mark_variant = if *variant == ConflictVariant::Rail {
                        ConflictVariant::Stack
                    } else {
                        *variant
                    };
                    let mark_frac = conflict_mark_rect_frac(
                        start_row,
                        own_rows,
                        mark_variant,
                        ctx.col_w,
                        ctx.row_h,
                        ctx.gap_h,
                        min_start_row,
                        cluster_h,
                        top_inset,
                        Some(&pos_span),
                        Some(&content_span),
                    );
                    if mark_frac.width <= 0.0 || mark_frac.height <= 0.0 {
                        None
                    } else {
                        let x0 = ctx.col_x + mark_frac.x;
                        let y0 = cluster_top_y + mark_frac.y;
                        Some(Rect::from_min_max(
                            egui::pos2(x0, y0),
                            egui::pos2(x0 + mark_frac.width, y0 + mark_frac.height),
                        ))
                    }
                };
                let Some(mark_rect) = mark_rect else {
                    continue;
                };
                // 隐藏层标记(卡 :827-957 STACK/RAIL noRippleCombinedClickable):
                // 只是一块透明点击区, 不画任何东西; FOLD 走上面的 foldSwitchHitArea
                // 锚点, 同样不画。
                hits.push(ConflictHit {
                    cluster_key: key.to_string(),
                    course_id: *hidden_course_id,
                    course: l.course.clone(),
                    kind: ConflictHitKind::Mark,
                    rect: mark_rect,
                    layer_count,
                    layer_index: layer_index_of_id(*hidden_course_id),
                    layer_rep_id: layer_rep_id_of(*hidden_course_id),
                    badge: Some(make_badge_data()),
                });
            }
        }
    }

    // ---- FOLD 翻面折角(卡 :900-926): 右上角裁掉一角, 颜色=课色压暗
    // 0.28; fold_targets 由上面的 is_front 判据收集, 拼条态下每个可见
    // 拼条前卡各画一次(各取自身课色), 非拼条态仅顶卡一次。
    for (rect, course) in &fold_targets {
        paint_fold_flap(ctx, *rect, color_of(course), cfg.fold_size);
    }

    // ---- 折角命中区补登(ConflictCard.kt :827-840 foldSwitchHitArea 在
    // 「簇里没有隐藏课」情形下的另一路径): 这种簇里 CourseDrawItem 不产出
    // Mark 项(没有被完全盖住的课), 但折角仍要能点开选课弹窗 — 每张带折角
    // 的卡右上角单独补一个 Mark 命中, 大小按卡自身尺寸走 fold_switch_hit_area,
    // layer_rep_id/course 取第二图层(chain_groups 下标 1)的代表课(与轮换
    // 入口同语义)。有隐藏课时上面的 Mark 分支已经登记过命中, 这里不重复加。
    let no_hidden = laid.iter().all(|l| !l.hidden);
    if form == ConflictVariant::Fold && no_hidden && layer_count >= 2 {
        if let Some(rep_id) = layers
            .get(1)
            .and_then(|g| g.first())
            .map(|c| layer_rep_id_of(c.id))
        {
            if let Some(rep_course) = cluster_courses.iter().find(|c| c.id == rep_id) {
                for (rect, _course) in &fold_targets {
                    let (hit_w, hit_h) = fold_switch_hit_area(
                        ConflictVariant::Fold,
                        rect.width(),
                        rect.height(),
                        cfg.fold_size,
                    );
                    if hit_w <= 0.0 || hit_h <= 0.0 {
                        continue;
                    }
                    let x0 = rect.right() - hit_w;
                    let y0 = rect.top();
                    let mark_rect =
                        Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x0 + hit_w, y0 + hit_h));
                    hits.push(ConflictHit {
                        cluster_key: key.to_string(),
                        course_id: rep_course.id,
                        course: rep_course.clone(),
                        kind: ConflictHitKind::Mark,
                        rect: mark_rect,
                        layer_count,
                        layer_index: layer_index_of_id(rep_course.id),
                        layer_rep_id: rep_id,
                        badge: Some(make_badge_data()),
                    });
                }
            }
        }
    }

    // ---- N 徽标(卡 :981-1010): 层数>=3 且存在被盖层才显示, 命中优先于
    // 其下一切卡片/标记(push 在本簇 hits 最后, 手势层倒序查找天然命中)。
    let hidden_count = laid.iter().filter(|l| l.hidden).count() as i32;
    if conflict_show_badge(layer_count, hidden_count) {
        if let Some(top) = laid.iter().find(|l| l.z_rank == 0) {
            let n = hidden_layer_count(layer_count);
            let badge_rect = compute_badge_rect(
                ctx,
                cluster_top_y,
                form == ConflictVariant::Fold,
                cfg.fold_size,
                n,
            );
            paint_badge(ctx, badge_rect, n);
            hits.push(ConflictHit {
                cluster_key: key.to_string(),
                course_id: top.course.id,
                course: top.course.clone(),
                kind: ConflictHitKind::Badge,
                rect: badge_rect,
                layer_count,
                layer_index: layer_index_of_id(top.course.id),
                layer_rep_id: top_rep_id,
                badge: Some(make_badge_data()),
            });
        }
    }
    hits
}

/// 簇内课卡外观(ConflictCourseCard 对位): 外缘 2, 1 宽描边用 conflictBorderColor,
/// 内边距/文字沿用 paint_course_card_contents(由 paint_course_card 内部调用)。
/// fold_cut: Some(折角边长像素)时底色与描边都改用 fold_cut_polygon 同一组
/// 顶点(右上角真切掉, 不再是直角描边包住已被裁掉的底色)。
fn paint_conflict_card(
    ctx: &ConflictColumnCtx,
    card_rect: Rect,
    course: &Course,
    color_of: &dyn Fn(&Course) -> u32,
    fold_cut: Option<f32>,
) {
    if card_rect.width() <= 0.0 || card_rect.height() <= 0.0 {
        return;
    }
    let base_argb = color_of(course);
    paint_course_card(
        ctx.painter,
        ctx.scheme,
        card_rect,
        course,
        base_argb,
        ctx.env,
        ctx.card_style,
        ctx.is_grey,
        ctx.palette_dark,
        fold_cut,
    );
    let border = conflict_border_color(argb_to_color32(base_argb));
    let corner =
        crate::screens::schedule::grid::course_card_corner_dp(ctx.env.scale, ctx.env.corner_ratio);
    match fold_cut.filter(|f| *f > 0.0) {
        Some(cut) => {
            let poly = fold_cut_polygon(card_rect, corner, cut);
            ctx.painter.add(egui::Shape::closed_line(
                poly,
                Stroke::new(1.0 * ctx.env.scale, border),
            ));
        }
        None => {
            ctx.painter.rect_stroke(
                card_rect,
                corner,
                Stroke::new(1.0 * ctx.env.scale, border),
                egui::StrokeKind::Inside,
            );
        }
    }
}

/// FOLD 隐藏课虚线轮廓(卡 DashOutline, :1024-1043): 圆角矩形虚线框,
/// 内缩 2dp, 线宽 1dp, 虚线 4dp/间隙 3dp, 不接点击(命中区在调用方的
/// Card 分支已登记, 几何不变)。圆角半径取 DASH_OUTLINE_CORNER_DP, 四角
/// 各用 arc_polyline 折线近似圆弧(>=6 段/角)后拼成整条路径再交给
/// dashed_line, 不再是直角四边拼接。
fn paint_dash_outline(ctx: &ConflictColumnCtx, card_rect: Rect, base_argb: u32) {
    if card_rect.width() <= 0.0 || card_rect.height() <= 0.0 {
        return;
    }
    let inset = DASH_OUTLINE_INSET_DP * ctx.env.scale;
    let rect = card_rect.shrink(inset);
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let color = conflict_border_color(argb_to_color32(base_argb));
    let stroke = Stroke::new(DASH_OUTLINE_WIDTH_DP * ctx.env.scale, color);
    let r = (DASH_OUTLINE_CORNER_DP * ctx.env.scale)
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0);
    let mut path = Vec::new();
    path.extend(arc_polyline(
        Pos2::new(rect.left() + r, rect.top() + r),
        r,
        180.0,
        270.0,
    ));
    path.push(rect.right_top() - egui::vec2(r, 0.0));
    path.extend(arc_polyline(
        Pos2::new(rect.right() - r, rect.top() + r),
        r,
        270.0,
        360.0,
    ));
    path.push(rect.right_bottom() - egui::vec2(0.0, r));
    path.extend(arc_polyline(
        Pos2::new(rect.right() - r, rect.bottom() - r),
        r,
        0.0,
        90.0,
    ));
    path.push(rect.left_bottom() + egui::vec2(r, 0.0));
    path.extend(arc_polyline(
        Pos2::new(rect.left() + r, rect.bottom() - r),
        r,
        90.0,
        180.0,
    ));
    path.push(rect.left_top() + egui::vec2(0.0, r));
    let shapes = egui::Shape::dashed_line(
        &path,
        stroke,
        DASH_LEN_DP * ctx.env.scale,
        DASH_GAP_DP * ctx.env.scale,
    );
    ctx.painter.extend(shapes);
}

/// FOLD 翻面折角(卡 :900-926 flap Path): 折痕从顶边 (w-f,0) 到右边
/// (w,f); 内凹角(左下→左边)按安卓二次贝塞尔 quadTo((0,f),(0,f-c))
/// (控制点 (0,f), 终点 (0,f-c))用 quad_bezier_polyline 折线近似(>=6 段),
/// 不再是直线切角; 色 = 课色与黑按 0.28 混合, 锚点补偿卡自身 2dp 外边距。
fn paint_fold_flap(ctx: &ConflictColumnCtx, top_card_rect: Rect, base_argb: u32, fold_size: f32) {
    let f = fold_size * ctx.env.scale;
    if f <= 0.0 {
        return;
    }
    let margin = 2.0 * ctx.env.scale;
    let origin = Pos2::new(
        top_card_rect.right() - f - margin,
        top_card_rect.top() + margin,
    );
    let c = (FOLD_FLAP_CORNER_DP * ctx.env.scale).min(f);
    let mut points = vec![origin + egui::vec2(0.0, 0.0), origin + egui::vec2(f, f)];
    points.extend(quad_bezier_polyline(
        origin + egui::vec2(c, f),
        origin + egui::vec2(0.0, f),
        origin + egui::vec2(0.0, f - c),
    ));
    let color = lerp_color32(argb_to_color32(base_argb), Color32::BLACK, 0.28);
    ctx.painter
        .add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
}

/// N 徽标矩形(卡 :1150-1165 Modifier.align(TopEnd)+offset 直译): 右上角
/// 贴簇容器(不是贴卡), fold 样式再向左让出折角宽度+4dp。
fn compute_badge_rect(
    ctx: &ConflictColumnCtx,
    cluster_top_y: f32,
    is_fold: bool,
    fold_size: f32,
    n: i32,
) -> Rect {
    let scale = ctx.env.scale;
    let single = (0..=9).contains(&n);
    let w = if single {
        BADGE_SIZE_DP * scale
    } else {
        BADGE_SIZE_DP * BADGE_WIDE_RATIO * scale
    };
    let h = BADGE_SIZE_DP * scale;
    let offset_x = if is_fold {
        -(fold_size + 4.0) * scale
    } else {
        -2.0 * scale
    };
    let right = ctx.col_x + ctx.col_w + offset_x;
    let top = cluster_top_y + 2.0 * scale;
    Rect::from_min_max(egui::pos2(right - w, top), egui::pos2(right, top + h))
}

/// 徽标画笔(卡 ConflictBadge, :1163-1180): 圆角 50%(胶囊/圆), 底色
/// surface, 字色 onSurface, 字号 8sp, 文案「+N」。
fn paint_badge(ctx: &ConflictColumnCtx, rect: Rect, n: i32) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let corner = rect.height() / 2.0;
    ctx.painter.rect_filled(rect, corner, ctx.scheme.surface);
    let text = format!("+{n}");
    ctx.painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(8.0 * ctx.env.scale),
        ctx.scheme.on_surface,
    );
}

#[cfg(test)]
mod tests {
    use super::course_row_geom;
    use chrono::NaiveTime;
    use sleepy_core::model::Course;
    use sleepy_core::time_table::TimeSlot;

    fn slot(node: i32, start: &str, end: &str) -> TimeSlot {
        let parse = |s: &str| NaiveTime::parse_from_str(s, "%H:%M").unwrap();
        TimeSlot {
            label: node.to_string(),
            start: parse(start),
            end: parse(end),
            display_start: start.to_string(),
            display_end: end.to_string(),
            node_start: node,
            node_end: node,
        }
    }

    fn four_slots() -> Vec<TimeSlot> {
        vec![
            slot(1, "08:00", "08:45"),
            slot(2, "08:55", "09:40"),
            slot(3, "09:50", "10:35"),
            slot(4, "10:45", "11:30"),
        ]
    }

    fn course(start_node: i32, step: i32) -> Course {
        Course {
            start_node,
            step,
            ..Course::default()
        }
    }

    #[test]
    fn normal_course_returns_integer_row_and_false_flag() {
        let slots = four_slots();
        let c = course(2, 1_i32);
        let (row, rows, is_custom) = course_row_geom(&c, &slots);
        assert_eq!(row, 1.0_f32);
        assert_eq!(rows, 1.0_f32);
        assert!(!is_custom);
    }

    #[test]
    fn custom_time_course_returns_fractional_row_with_true_flag() {
        let slots = four_slots();
        let mut c = course(1, 1_i32);
        c.own_time = true;
        c.start_time = "08:10".to_string();
        c.end_time = "08:40".to_string();
        let (row, rows, is_custom) = course_row_geom(&c, &slots);
        assert!(is_custom, "自定时间课第三项应为真");
        let expected_start = 10.0_f32 / 45.0_f32;
        let expected_end = 40.0_f32 / 45.0_f32;
        assert!((row - expected_start).abs() < 0.001_f32);
        assert!(
            (rows - (expected_end - expected_start)).abs() < 0.001_f32,
            "第二项应是结束减开始, 实得 {rows}"
        );
    }

    #[test]
    fn own_time_with_blank_strings_falls_back_to_normal_course() {
        let slots = four_slots();
        let mut c = course(3, 1_i32);
        c.own_time = true;
        // start_time/end_time 留空: 不应走小数换算。
        let (row, rows, is_custom) = course_row_geom(&c, &slots);
        assert!(!is_custom);
        assert_eq!(row, 2.0_f32);
        assert_eq!(rows, 1.0_f32);
    }

    #[test]
    fn step_beyond_remaining_slots_is_truncated() {
        let slots = four_slots();
        let c = course(3, 5_i32);
        let (row, rows, is_custom) = course_row_geom(&c, &slots);
        assert!(!is_custom);
        assert_eq!(row, 2.0_f32);
        assert_eq!(rows, 2.0_f32, "节次表只剩 2 节, step 应被截断到 2");
    }

    use super::{paint_single_card, ConflictColumnCtx};
    use crate::render::pages::{ScheduleCardStyle, SchedulePageEnv};
    use crate::screens::schedule::grid::GridGeometry;
    use crate::theme::palette::light_scheme;

    /// 均匀权重(每行 1.0)+ 无带厚的网格几何, 令 `natural_span(r) == r`,
    /// 方便直接按行号核算像素(单节课测试的公用夹具)。
    fn uniform_geometry(rows: usize) -> GridGeometry {
        GridGeometry::new(
            &vec![1.0_f32; rows],
            &std::collections::HashSet::<usize>::new(),
        )
    }

    fn run_paint_single_card(
        geometry: &GridGeometry,
        slots: &[TimeSlot],
        course: &Course,
        row_h: f32,
        gap_h: f32,
    ) -> egui::Rect {
        let ctx_egui = egui::Context::default();
        crate::theme::fonts::install_fonts(&ctx_egui);
        let scheme = light_scheme();
        let env = SchedulePageEnv::default();
        let card_style = ScheduleCardStyle::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 900.0),
            )),
            ..Default::default()
        };
        let mut result = None;
        let mut out = ctx_egui.run_ui(input, |ui| {
            let ctx = ConflictColumnCtx {
                painter: ui.painter(),
                scheme: &scheme,
                env: &env,
                card_style: &card_style,
                geometry,
                body_y0: 0.0,
                row_h,
                gap_h,
                meal_gap_extra: 0.0,
                col_x: 0.0,
                col_w: 100.0,
                palette_dark: false,
                is_grey: false,
                slots,
            };
            result = Some(paint_single_card(&ctx, course, &|_| 0xFFE5_7373));
        });
        out.textures_delta.clear();
        result.expect("应产出卡片矩形")
    }

    /// 自定时间从某节中间开始的课, 矩形顶边应落在该节中部, 而不是吸附到
    /// 节首(安卓 CourseTableView.kt:1244-1268 按真实分钟定位)。
    #[test]
    fn custom_time_course_top_edge_lands_mid_slot_not_slot_start() {
        let slots = four_slots();
        let geometry = uniform_geometry(4);
        let row_h = 60.0_f32;
        let gap_h = 4.0_f32;
        let mut c = course(1, 1_i32);
        c.own_time = true;
        // 08:00-08:45 的第 1 节, 从 08:15 开始(节中部), 到 08:40 结束。
        c.start_time = "08:15".to_string();
        c.end_time = "08:40".to_string();
        let rect = run_paint_single_card(&geometry, &slots, &c, row_h, gap_h);
        let outer = 2.0 * SchedulePageEnv::default().scale;
        let expected_start_row = 15.0_f32 / 45.0_f32;
        let expected_top = row_h * expected_start_row + outer;
        assert!(
            (rect.top() - expected_top).abs() < 0.5,
            "顶边应落在节中部 {expected_top}, 实得 {}",
            rect.top()
        );
        let slot_start_top = outer; // 节首(行 0)对应的顶边。
        assert!(
            (rect.top() - slot_start_top).abs() > 1.0,
            "顶边不应吸附在节首 {slot_start_top}, 实得 {}",
            rect.top()
        );
    }

    /// 极短自定时间课(跨度远小于一行): 外缩前的自然高度应被钳到至少
    /// 0.3 行(long_break_card_height_dp 的 min_span_dp 口径)。
    #[test]
    fn very_short_custom_course_height_floors_at_0_3_row_before_shrink() {
        let slots = four_slots();
        let geometry = uniform_geometry(4);
        let row_h = 60.0_f32;
        let gap_h = 4.0_f32;
        let mut c = course(1, 1_i32);
        c.own_time = true;
        // 08:00-08:45 的第 1 节, 只占 3 分钟(远小于 0.3 行的自然高度)。
        c.start_time = "08:15".to_string();
        c.end_time = "08:18".to_string();
        let rect = run_paint_single_card(&geometry, &slots, &c, row_h, gap_h);
        let outer = 2.0 * SchedulePageEnv::default().scale;
        // 外缩前高度 = 卡高(已减 gap_h) + 2*outer + gap_h = 自然高度钳到
        // 0.3 行之后的值。
        let natural_before_shrink = rect.height() + 2.0 * outer + gap_h;
        assert!(
            natural_before_shrink >= row_h * 0.3 - 0.01,
            "外缩前自然高度应至少为 0.3 行({}), 实得 {natural_before_shrink}",
            row_h * 0.3
        );
    }

    /// 普通整节课(非自定时间)矩形应与旧公式逐位相同: 旧公式直接用
    /// start_node/step 定位, 新公式经 course_row_geom 退化到同一数值。
    #[test]
    fn normal_course_rect_matches_old_formula_exactly() {
        let slots = four_slots();
        let geometry = uniform_geometry(4);
        let row_h = 60.0_f32;
        let gap_h = 4.0_f32;
        let c = course(2, 2_i32);
        let rect = run_paint_single_card(&geometry, &slots, &c, row_h, gap_h);

        // 旧公式: start_idx=1, end_idx=3, 无外缩前高度 = row_h*(3-1) - gap_h。
        let outer = 2.0 * SchedulePageEnv::default().scale;
        let old_y0 = 0.0_f32 + row_h * 1.0_f32;
        let old_y1 = old_y0 + row_h * (3.0_f32 - 1.0_f32) - gap_h;
        let old_rect = egui::Rect::from_min_max(
            egui::pos2(0.0 + outer, old_y0 + outer),
            egui::pos2(0.0 + 100.0 - outer, old_y1 - outer),
        );
        assert!(
            (rect.top() - old_rect.top()).abs() < 0.01,
            "顶边应与旧公式一致"
        );
        assert!(
            (rect.bottom() - old_rect.bottom()).abs() < 0.01,
            "底边应与旧公式一致"
        );
        assert!(
            (rect.left() - old_rect.left()).abs() < 0.01,
            "左边应与旧公式一致"
        );
        assert!(
            (rect.right() - old_rect.right()).abs() < 0.01,
            "右边应与旧公式一致"
        );
    }
}
