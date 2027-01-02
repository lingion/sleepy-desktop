//! 冲突样式 UI 编排层 — ConflictLayoutEngine.kt(layoutCluster/variantFor/assignLanes/
//! weekLaneRows/gridDayLanes/轮换五函数) + ConflictCard.kt(layoutFor/overlayMarkOrder/
//! foldSwitchHitArea/clusterForm/conflictShowBadge/整数矩形包装) +
//! ConflictDetailReporter.kt 直译。冻结基线 b356e2349。
//!
//! 聚簇/主序/链组/簇键/prune/frac 矩形/簇偏移复用 sleepy-core::conflict(单一真值);
//! 本文件只做渲染编排与详情报告。Kotlin 怪癖保留:
//! - applyLayerRotation 的 `===` 同实例语义 Rust 无对应, 按值等价(测试与报告记录)。
//! - foldEligible 的 topLayer 恒取 chainGroups 首层, 与 topOverrideId 无关(:540-545)。
//! - RAIL 测试注释写「默认 10」实码走 AppPrefs 默认 7(core CONFLICT_TOP_INSET_DEFAULT)。

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use sleepy_core::conflict::{
    chain_groups, conflict_card_rect_frac, conflict_mark_rect_frac, find_clusters, ConflictCluster,
    ConflictRect, ConflictVariant,
};
use sleepy_core::model::Course;
use sleepy_core::prefs::keys::CONFLICT_TOP_INSET_DEFAULT;
use sleepy_core::time_table::effective_course_time;

/// LaidOutCourse(ConflictLayoutEngine.kt:29-35)。
#[derive(Debug, Clone, PartialEq)]
pub struct LaidOutCourse {
    pub course: Course,
    pub z_rank: i32,
    pub hidden: bool,
    pub variant: ConflictVariant,
    pub chain_front: bool,
}

/// CourseDrawItem(ConflictCard.kt:101-104)。
// clippy::large_enum_variant: Card 载荷 LaidOutCourse 带整条 Course(至少 328 字节),
// Mark 只有 9 字节。CourseDrawItem 与 LaidOutCourse 都是 pub 类型, 变体载荷类型属于
// 公开 API(tests/screens_schedule_conflict_layout.rs 与 _card.rs 直接按变体解构);
// 改成 Box<LaidOutCourse> 会改公开类型定义, 按不改公开 API 的约束保留原定义。
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum CourseDrawItem {
    Card(LaidOutCourse),
    Mark {
        hidden_course_id: i64,
        variant: ConflictVariant,
    },
}

// ============================ 视觉常量(ConflictCard.kt:107-124) ============================

/// STACK/FOLD 命中区视觉基准边(dp): 16 + 内延 20 = 36dp 见方(:110)。
pub const MARK_SQUARE_DP: f32 = 16.0;
/// 指腹容差内延(:112)。
pub const MARK_HIT_PAD_DP: f32 = 20.0;
/// STACK 偏移测试基线(:115)。
pub const STACK_OFFSET_DP: f32 = 8.0;
/// FOLD 折角默认边长(:118)。
pub const FOLD_SIZE_DP: f32 = 16.0;
/// RAIL 收窄测试基线(:124)。
pub const RAIL_INSET_DP: f32 = 10.0;

// ============================ 排序键 ============================

/// primaryComparator(:157-161): step 降 > startNode 升 > id 升。
fn primary_cmp(a: &Course, b: &Course) -> std::cmp::Ordering {
    b.step
        .cmp(&a.step)
        .then(a.start_node.cmp(&b.start_node))
        .then(a.id.cmp(&b.id))
}

/// 层代表 = maxWith(primaryComparator)(:576-590 注释):
/// 比较器下最大者 = step 最小端; 同 step 取 startNode 最大端; 再同取 id 最大端。
/// 与 primaryOrder「主序最前」是两端, 三处同键(defaultLayerIdOrder/memberToLayerRep/
/// layoutCluster.layerOrderOverride)。
fn layer_rep(layer: &[Course]) -> &Course {
    layer
        .iter()
        .max_by(|a, b| primary_cmp(a, b))
        .expect("chainGroups 层恒非空")
}

/// LayerSortKey(:15-20): (-step, startNode, id) 升序。
fn layer_sort_key(rep: &Course) -> (i32, i32, i64) {
    (-rep.step, rep.start_node, rep.id)
}

/// orderedDefaultLayers(:592-598): chainGroups 后按层代表键升序(稳定排序)。
fn ordered_default_layers(courses: &[Course]) -> Vec<Vec<Course>> {
    let mut layers = chain_groups(courses);
    layers.sort_by_key(|g| layer_sort_key(layer_rep(g)));
    layers
}

// ============================ variantFor(:347-359) ============================

/// hidden 课的 variant 映射: rail 直配 RAIL; 链式模式 fold?FOLD:STACK;
/// fold 永远 FOLD; 其余 STACK。cluster_size 形参不参与分派(v7.6 历史保留)。
pub fn variant_for(style: &str, _layer_count: usize, chain_mode: bool) -> ConflictVariant {
    if style == "rail" {
        ConflictVariant::Rail
    } else if chain_mode {
        if style == "fold" {
            ConflictVariant::Fold
        } else {
            ConflictVariant::Stack
        }
    } else if style == "fold" {
        ConflictVariant::Fold
    } else {
        ConflictVariant::Stack
    }
}

// ============================ layoutCluster(:218-332) ============================

/// 布局一簇: 输出顺序 = zRank 升序。maxNode 非 None 时露出计算在同一裁剪空间;
/// layer_order_override 完整层序优先, 其次 top_override_id 单层前置, 否则默认序。
pub fn layout_cluster(
    cluster: &ConflictCluster,
    style: &str,
    top_override_id: Option<i64>,
    max_node: Option<i32>,
    layer_order_override: Option<&[i64]>,
) -> Vec<LaidOutCourse> {
    let layers = chain_groups(&cluster.courses);
    let layer_of: HashMap<i64, usize> = layers
        .iter()
        .enumerate()
        .flat_map(|(idx, g)| g.iter().map(move |c| (c.id, idx)))
        .collect();
    let has_chain_layer = layers.iter().any(|g| g.len() >= 2);

    // 层间默认序: 按层代表 (-step, startNode, id) 升序(Kotlin sortedBy 稳定)。
    let mut default_layer_order: Vec<usize> = (0..layers.len()).collect();
    default_layer_order.sort_by_key(|&i| layer_sort_key(layer_rep(&layers[i])));

    let ordered_layers: Vec<usize> = match layer_order_override {
        Some(order) => {
            // 按 rep id 映射; 重复 id 去重保留首个命中; 未知 id 跳过; 缺失层默认序补尾。
            let by_rep: HashMap<i64, usize> = default_layer_order
                .iter()
                .map(|&i| (layer_rep(&layers[i]).id, i))
                .collect();
            let mut seen: HashSet<usize> = HashSet::new();
            let mut front: Vec<usize> = Vec::new();
            for id in order {
                if let Some(&i) = by_rep.get(id) {
                    if seen.insert(i) {
                        front.push(i);
                    }
                }
            }
            for &i in &default_layer_order {
                if !seen.contains(&i) {
                    front.push(i);
                }
            }
            front
        }
        None => match top_override_id.and_then(|id| layer_of.get(&id).copied()) {
            Some(front_idx) => {
                let mut v = vec![front_idx];
                v.extend(
                    default_layer_order
                        .iter()
                        .copied()
                        .filter(|&i| i != front_idx),
                );
                v
            }
            None => default_layer_order,
        },
    };

    // z 序 = 层序拼接, 层内 startNode 升序(稳定)。
    let mut z_ordered: Vec<Course> = Vec::new();
    for &i in &ordered_layers {
        let mut layer = layers[i].clone();
        layer.sort_by_key(|c| c.start_node);
        z_ordered.extend(layer);
    }

    // 露出区间: maxNode 裁剪(整课出界 → 空区间, 不产生幻影覆盖)。
    let nodes_of = |course: &Course| -> Vec<i32> {
        let raw_start = course.start_node;
        let raw_end = course.start_node + course.step - 1;
        let (start, end) = match max_node {
            None => (raw_start, raw_end),
            Some(mn) => (raw_start.max(1), raw_end.min(mn)),
        };
        if start > end {
            Vec::new()
        } else {
            (start..=end).collect()
        }
    };

    let layer_count = layers.len();
    let front_layer = ordered_layers.first().copied();
    let mut covered: HashSet<i32> = HashSet::new();
    z_ordered
        .iter()
        .enumerate()
        .map(|(rank, course)| {
            let own_nodes = nodes_of(course);
            let own_layer = layer_of.get(&course.id).copied();
            let is_front_layer = own_layer.is_some() && own_layer == front_layer;
            // 判定顺序: foldSinkToDash → hasChainLayer → 空区间 → rank 0 → 覆盖并集。
            let fold_sink_to_dash = style == "fold" && own_layer.is_some() && !is_front_layer;
            let hidden = if fold_sink_to_dash {
                true
            } else if has_chain_layer {
                own_nodes.is_empty()
            } else if own_nodes.is_empty() {
                true
            } else if rank == 0 {
                false
            } else {
                own_nodes.iter().all(|n| covered.contains(n))
            };
            let chain_front = has_chain_layer
                && own_layer.map(|i| layers[i].len() >= 2).unwrap_or(false)
                && is_front_layer;
            let variant = if !hidden {
                ConflictVariant::None
            } else {
                let chain_mode =
                    has_chain_layer && own_layer.map(|i| layers[i].len() >= 2).unwrap_or(false);
                variant_for(style, layer_count, chain_mode)
            };
            covered.extend(own_nodes);
            LaidOutCourse {
                course: course.clone(),
                z_rank: rank as i32,
                hidden,
                variant,
                chain_front,
            }
        })
        .collect()
}

// ============================ 会话态消费组合(app-closeout 义务 3) ============================

/// ConflictClusterCard 会话态消费入口(CourseTableView.kt:1198-1206 +
/// ConflictCard.kt:485-500): 每簇 topOverrideId = 会话态 ?: 持久化默认,
/// rotationStep 按簇键隔离; N>=3 且 step>0 时完整轮换层序经
/// layer_order_override 通道落地, 否则走原 topOverride 通道。
/// 输出 (簇键, 布局结果) 对, 供网格层序消费(渲染批接线)。
pub fn layout_for_with_session(
    courses: &[Course],
    style: &str,
    session: &super::ScheduleOverrideSession,
    defaults: &HashMap<String, i64>,
    // conflict_paint 接线(app-closeout 义务跟进): 安卓 CourseTableView.kt:1198
    // 聚簇即传 timeJson, 与渲染网格同一时间域; 无调用方需要节点域聚簇时传 None。
    time_json: Option<&str>,
) -> Vec<(String, Vec<LaidOutCourse>)> {
    find_clusters(courses, time_json)
        .iter()
        .map(|cluster| {
            let key = sleepy_core::conflict::conflict_cluster_key(cluster);
            let top = session.effective_top_override(&key, defaults);
            let rotation_order = super::ScheduleOverrideSession::rotation_layer_order(
                &cluster.courses,
                top,
                session.rotation_steps.get(&key).copied(),
            );
            let laid = layout_cluster(cluster, style, top, None, rotation_order.as_deref());
            (key, laid)
        })
        .collect()
}

// ============================ layoutFor(ConflictCard.kt:87-93) ============================

/// UI 渲染唯一入口: findClusters(节点域, 无 timeJson)逐簇 layoutCluster(无 maxNode)展平。
pub fn layout_for(
    courses: &[Course],
    style: &str,
    top_override_id: Option<i64>,
) -> Vec<LaidOutCourse> {
    find_clusters(courses, None)
        .iter()
        .flat_map(|cluster| layout_cluster(cluster, style, top_override_id, None, None))
        .collect()
}

// ============================ overlayMarkOrder(ConflictCard.kt:394-405) ============================

/// 绘制序: 非顶卡(zRank 降序, 稳定) → 顶卡最后 → hidden Mark(zRank 升序)。
/// 顶层判定兜底: 无 zRank 0 时取列表首位; 空输入返回空。
/// Kotlin 用引用排除 top(`it !== top`); Rust 按首个命中的索引排除(等价语义)。
pub fn overlay_mark_order(laid: &[LaidOutCourse]) -> Vec<CourseDrawItem> {
    if laid.is_empty() {
        return Vec::new();
    }
    let top_idx = laid.iter().position(|l| l.z_rank == 0).unwrap_or(0);
    let mut others: Vec<&LaidOutCourse> = laid
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != top_idx)
        .map(|(_, l)| l)
        .collect();
    others.sort_by_key(|l| std::cmp::Reverse(l.z_rank)); // sortedByDescending 稳定
    let mut marks: Vec<&LaidOutCourse> = laid.iter().filter(|l| l.hidden).collect();
    marks.sort_by_key(|l| l.z_rank);
    let mut out: Vec<CourseDrawItem> = others
        .into_iter()
        .map(|l| CourseDrawItem::Card(l.clone()))
        .collect();
    out.push(CourseDrawItem::Card(laid[top_idx].clone()));
    out.extend(marks.into_iter().map(|l| CourseDrawItem::Mark {
        hidden_course_id: l.course.id,
        variant: l.variant,
    }));
    out
}

// ============================ 整数矩形包装(ConflictCard.kt:260-345) ============================

/// conflictCardRect(:260-282): ownRows.coerceAtLeast(1), startNode 直接作行分数。
#[allow(clippy::too_many_arguments)]
pub fn conflict_card_rect(
    start_node: i32,
    own_rows: i32,
    is_top: bool,
    form: ConflictVariant,
    col_w: f32,
    row_h: f32,
    gap_h: f32,
    min_start: i32,
    top_inset: f32,
) -> ConflictRect {
    let rows = own_rows.max(1);
    conflict_card_rect_frac(
        start_node as f32,
        rows as f32,
        is_top,
        form,
        col_w,
        row_h,
        gap_h,
        min_start as f32,
        top_inset,
        None,
        None,
    )
}

/// conflictMarkRect(:331-345): 同一 coerceAtLeast(1) 口径。
#[allow(clippy::too_many_arguments)]
pub fn conflict_mark_rect(
    start_node: i32,
    own_rows: i32,
    form: ConflictVariant,
    col_w: f32,
    row_h: f32,
    gap_h: f32,
    min_start: i32,
    cluster_h: f32,
    top_inset: f32,
) -> ConflictRect {
    let rows = own_rows.max(1);
    conflict_mark_rect_frac(
        start_node as f32,
        rows as f32,
        form,
        col_w,
        row_h,
        gap_h,
        min_start as f32,
        cluster_h,
        top_inset,
        None,
        None,
    )
}

/// clusterYOffset(ConflictCard.kt:240-245, issue#146): 恒向上或 0。
/// 与 core cluster_y_offset 同公式; 此处提供无闭包类型标注困扰的 f32 别名。
pub fn cluster_y_offset_dp(
    row_h: f32,
    base_row_frac: f32,
    min_start_row: f32,
    span_dp_of: Option<&dyn Fn(f32, f32) -> f32>,
) -> f32 {
    sleepy_core::conflict::cluster_y_offset(row_h, base_row_frac, min_start_row, span_dp_of)
}

// ============================ 形态/徽标/折角(ConflictCard.kt:186-224, 540-546) ============================

/// clusterForm(:208-217): hidden variant 优先; rail 恒 RAIL; fold 且 eligible → FOLD; 其余 STACK。
pub fn cluster_form(
    style: &str,
    first_hidden_variant: Option<ConflictVariant>,
    fold_eligible: bool,
) -> ConflictVariant {
    if let Some(v) = first_hidden_variant {
        v
    } else if style == "rail" {
        ConflictVariant::Rail
    } else if style == "fold" && fold_eligible {
        ConflictVariant::Fold
    } else {
        ConflictVariant::Stack
    }
}

/// foldEligible(:540-545): drawList 非空 && chainGroups(cluster.courses) 首层 >=2。
/// topLayer 恒取原始链组首层, 与 override 无关(基线语义)。
pub fn fold_eligible(draw_list: &[LaidOutCourse], cluster_courses: &[Course]) -> bool {
    if draw_list.is_empty() {
        return false;
    }
    chain_groups(cluster_courses)
        .first()
        .map(|g| g.len() >= 2)
        .unwrap_or(false)
}

/// conflictShowBadge(:223-224): layerCount>=3 && hiddenCount>0。
pub fn conflict_show_badge(layer_count: i32, hidden_count: i32) -> bool {
    layer_count >= 3 && hidden_count > 0
}

/// foldSwitchHitArea(:186-198): FOLD → side=min(foldSize+20, cardWidth, cardHeight); 其余 (0,0)。
pub fn fold_switch_hit_area(
    variant: ConflictVariant,
    card_width: f32,
    card_height: f32,
    fold_size: f32,
) -> (f32, f32) {
    if variant == ConflictVariant::Fold {
        let side = (fold_size + MARK_HIT_PAD_DP)
            .min(card_width)
            .min(card_height);
        (side, side)
    } else {
        (0.0, 0.0)
    }
}

// ============================ assignLanes(:170-197) ============================

/// 并排栏位分配: 按 (start, -span) 排序贪心, 第一个 laneEnd<=start+0.001 的栏复用。
pub fn assign_lanes(intervals: &[(i64, (f32, f32))]) -> HashMap<i64, i32> {
    let mut sorted: Vec<(i64, (f32, f32))> = intervals.to_vec();
    sorted.sort_by(|a, b| {
        a.1 .0
            .total_cmp(&b.1 .0)
            .then((-a.1 .1).total_cmp(&(-b.1 .1)))
    });
    let mut lane_ends: Vec<f32> = Vec::new();
    let mut out = HashMap::new();
    for (id, (start, span)) in sorted {
        let lane = lane_ends.iter().position(|&end| end <= start + 0.001);
        match lane {
            Some(l) => {
                lane_ends[l] = start + span;
                out.insert(id, l as i32);
            }
            None => {
                lane_ends.push(start + span);
                out.insert(id, lane_ends.len() as i32 - 1);
            }
        }
    }
    out
}

// ============================ weekLaneRows(:460-495) ============================

/// WeekLaneRow(:442-446)。
#[derive(Debug, Clone, PartialEq)]
pub struct WeekLaneRow {
    pub courses: Vec<Course>,
    pub lane_of: HashMap<i64, i32>,
    pub lane_count: usize,
}

/// mergeOverlapping(节点域, :417-432): 已排序课线性扫, 相邻区间相交合并。
fn merge_overlapping(sorted: &[Course]) -> Vec<Vec<Course>> {
    if sorted.is_empty() {
        return Vec::new();
    }
    let mut clusters: Vec<Vec<Course>> = vec![vec![sorted[0].clone()]];
    let mut current_end = sorted[0].start_node + sorted[0].step - 1;
    for c in sorted.iter().skip(1) {
        if c.start_node <= current_end {
            clusters.last_mut().unwrap().push(c.clone());
            current_end = current_end.max(c.start_node + c.step - 1);
        } else {
            clusters.push(vec![c.clone()]);
            current_end = c.start_node + c.step - 1;
        }
    }
    clusters
}

/// LocalTime.parse 后 toSecondOfDay — 单点走 core parse_local_time(G1: 含小数秒, 坏尾拒)。
fn parse_clock(s: &str) -> Option<i32> {
    let t = sleepy_core::time_table::parse_local_time(s)?;
    use chrono::Timelike;
    Some((t.hour() * 3600 + t.minute() * 60 + t.second()) as i32)
}

/// realIntervalOf(:145-155): effectiveCourseTime 同一契约; 不可解析/非正区间 → None。
fn real_interval_of(c: &Course, time_json: &str) -> Option<(i64, i64)> {
    let (s, e) = effective_course_time(
        c.is_irregular_time() || c.own_time,
        &c.start_time,
        &c.end_time,
        c.start_node,
        c.step,
        time_json,
    )?;
    let st = parse_clock(&s)?;
    let et = parse_clock(&e)?;
    if et <= st {
        return None;
    }
    Some((st as i64, et as i64))
}

/// mergeOverlappingByTime(:94-139): 双可解析 → 秒域 start<currentEnd;
/// 双不可解析 → 节点域 start<=currentEnd; 混合域 → 不并簇。
fn merge_overlapping_by_time(sorted: &[Course], time_json: &str) -> Vec<Vec<Course>> {
    if sorted.is_empty() {
        return Vec::new();
    }
    let intervals: Vec<Option<(i64, i64)>> = sorted
        .iter()
        .map(|c| real_interval_of(c, time_json))
        .collect();
    let mut clusters: Vec<Vec<Course>> = vec![vec![sorted[0].clone()]];
    let mut current_end = intervals[0]
        .map(|iv| iv.1)
        .unwrap_or((sorted[0].start_node + sorted[0].step - 1) as i64);
    let mut current_end_is_time = intervals[0].is_some();
    for i in 1..sorted.len() {
        let c = &sorted[i];
        let iv = intervals[i];
        let (start, end, is_time) = match iv {
            Some((s, e)) => (s, e, true),
            None => (
                c.start_node as i64,
                (c.start_node + c.step - 1) as i64,
                false,
            ),
        };
        let overlaps = if current_end_is_time && iv.is_some() {
            start < current_end
        } else if !current_end_is_time && iv.is_none() {
            start <= current_end
        } else {
            false
        };
        if overlaps {
            clusters.last_mut().unwrap().push(c.clone());
            if end > current_end {
                current_end = end;
                current_end_is_time = is_time;
            }
        } else {
            clusters.push(vec![c.clone()]);
            current_end = end;
            current_end_is_time = is_time;
        }
    }
    clusters
}

/// 按 day 分组保插入序(Kotlin groupBy LinkedHashMap 语义)。
fn group_by_day_insertion(courses: &[Course]) -> Vec<(i32, Vec<Course>)> {
    let mut order: Vec<i32> = Vec::new();
    let mut by_day: HashMap<i32, Vec<Course>> = HashMap::new();
    for c in courses {
        if !by_day.contains_key(&c.day) {
            order.push(c.day);
        }
        by_day.entry(c.day).or_default().push(c.clone());
    }
    order
        .into_iter()
        .map(|d| (d, by_day.remove(&d).unwrap()))
        .collect()
}

fn sort_by_start_step_id(courses: &mut [Course]) {
    courses.sort_by(|a, b| {
        a.start_node
            .cmp(&b.start_node)
            .then(a.step.cmp(&b.step))
            .then(a.id.cmp(&b.id))
    });
}

/// weekLaneRows(:469-495): 区域即划分(每课恰属一区域), 行序按行首课 startNode 升序(稳定)。
/// timeJson 非 None: ownTime 课先 normalizeNode, 区域按分钟域划分。
pub fn week_lane_rows(courses: &[Course], time_json: Option<&str>) -> Vec<WeekLaneRow> {
    if courses.is_empty() {
        return Vec::new();
    }
    let prepared: Vec<Course> = match time_json {
        None => courses.to_vec(),
        Some(tj) => courses.iter().map(|c| c.normalize_node(tj)).collect(),
    };
    let mut rows: Vec<WeekLaneRow> = Vec::new();
    for (_day, day_courses) in group_by_day_insertion(&prepared) {
        let mut sorted = day_courses;
        sort_by_start_step_id(&mut sorted);
        let regions = match time_json {
            Some(tj) => merge_overlapping_by_time(&sorted, tj),
            None => merge_overlapping(&sorted),
        };
        for region in regions {
            if region.len() < 2 {
                for c in region {
                    rows.push(WeekLaneRow {
                        courses: vec![c],
                        lane_of: HashMap::new(),
                        lane_count: 1,
                    });
                }
                continue;
            }
            let lanes = chain_groups(&region);
            let mut lane_of = HashMap::with_capacity(region.len());
            for (lane_idx, lane) in lanes.iter().enumerate() {
                for c in lane {
                    lane_of.insert(c.id, lane_idx as i32);
                }
            }
            let mut row_courses = region;
            row_courses.sort_by_key(|c| c.start_node); // 稳定
            rows.push(WeekLaneRow {
                courses: row_courses,
                lane_of,
                lane_count: lanes.len(),
            });
        }
    }
    rows.sort_by_key(|r| r.courses[0].start_node); // 稳定
    rows
}

// ============================ gridDayLanes(:517-542) ============================

/// GridLaneRect(:504-508)。
#[derive(Debug, Clone, PartialEq)]
pub struct GridLaneRect {
    pub course: Course,
    pub lane_start_fraction: f32,
    pub lane_width_fraction: f32,
}

/// 网格小组件单日分栏: 同分区+分栏, w=1/lanes, 输出按 startNode 升序(稳定)。
pub fn grid_day_lanes(courses: &[Course], time_json: Option<&str>) -> Vec<GridLaneRect> {
    if courses.is_empty() {
        return Vec::new();
    }
    let prepared: Vec<Course> = match time_json {
        None => courses.to_vec(),
        Some(tj) => courses.iter().map(|c| c.normalize_node(tj)).collect(),
    };
    let mut sorted = prepared;
    sort_by_start_step_id(&mut sorted);
    let regions = match time_json {
        Some(tj) => merge_overlapping_by_time(&sorted, tj),
        None => merge_overlapping(&sorted),
    };
    let mut out: Vec<GridLaneRect> = Vec::new();
    for region in regions {
        if region.len() < 2 {
            for c in region {
                out.push(GridLaneRect {
                    course: c,
                    lane_start_fraction: 0.0,
                    lane_width_fraction: 1.0,
                });
            }
            continue;
        }
        let lanes = chain_groups(&region);
        let w = 1.0f32 / lanes.len() as f32;
        for (lane_idx, lane) in lanes.iter().enumerate() {
            for c in lane {
                out.push(GridLaneRect {
                    course: c.clone(),
                    lane_start_fraction: lane_idx as f32 * w,
                    lane_width_fraction: w,
                });
            }
        }
    }
    out.sort_by_key(|r| r.course.start_node); // 稳定
    out
}

// ============================ 轮换五函数(:576-631) ============================

/// defaultLayerIdOrder(:576-577): 默认层序的层代表 id 列表。
pub fn default_layer_id_order(courses: &[Course]) -> Vec<i64> {
    ordered_default_layers(courses)
        .iter()
        .map(|g| layer_rep(g).id)
        .collect()
}

/// overrideAwareLayerOrder(:604-608): 用户置顶层前置, 其余默认相对序; 未命中退回默认序。
pub fn override_aware_layer_order(courses: &[Course], top_rep_id: Option<i64>) -> Vec<i64> {
    let default_order = default_layer_id_order(courses);
    match top_rep_id {
        Some(id) if default_order.contains(&id) => {
            let mut v = vec![id];
            v.extend(default_order.into_iter().filter(|&x| x != id));
            v
        }
        _ => default_order,
    }
}

/// hiddenLayerCount(:614): max(layerCount-2, 0)。基数 = 全量簇层数(不按可渲染层裁剪)。
pub fn hidden_layer_count(layer_count: i32) -> i32 {
    (layer_count - 2).max(0)
}

/// daysWithHiddenLayers(ConflictLayoutEngine.kt 同名函数): 至少有一周的重叠层数超过默认显示层数的星期, 升序。
/// 导入前用来提示, 课程可以还没有 id, 这里按输入顺序临时补上 id。
pub fn days_with_hidden_layers(courses: &[Course], time_json: Option<&str>) -> Vec<i32> {
    let mut by_day: BTreeMap<i32, Vec<Course>> = BTreeMap::new();
    for (index, course) in courses.iter().enumerate() {
        let mut indexed = course.clone();
        indexed.id = index as i64 + 1;
        by_day.entry(indexed.day).or_default().push(indexed);
    }
    by_day
        .into_iter()
        .filter(|(_, day_courses)| {
            // 同时上课的一组课, 必在其中某门课的首周、次周(单双周)或列出的周次里同时出现
            let weeks: BTreeSet<i32> = day_courses
                .iter()
                .flat_map(|c| {
                    c.explicit_weeks()
                        .unwrap_or_default()
                        .into_iter()
                        .chain([c.start_week, c.start_week + 1])
                })
                .collect();
            weeks.into_iter().any(|week| {
                let in_week: Vec<Course> = day_courses
                    .iter()
                    .filter(|c| c.in_week(week))
                    .cloned()
                    .collect();
                find_clusters(&in_week, time_json).iter().any(|cluster| {
                    hidden_layer_count(chain_groups(&cluster.courses).len() as i32) > 0
                })
            })
        })
        .map(|(day, _)| day)
        .collect()
}

/// memberToLayerRep(:620-627): 成员 id → 层代表 id(maxWith 三处同键)。
pub fn member_to_layer_rep(courses: &[Course]) -> HashMap<i64, i64> {
    let mut out = HashMap::with_capacity(courses.len());
    for layer in ordered_default_layers(courses) {
        let rep = layer_rep(&layer).id;
        for c in &layer {
            out.insert(c.id, rep);
        }
    }
    out
}

/// applyLayerRotation(:632-636): 循环左移 steps 位, 负数同余; steps%N==0 返回基准序本身
/// (Kotlin `===` 同实例; Rust 按值等价, 调用方用值比较跳过重组)。
pub fn apply_layer_rotation(baseline_order: &[i64], steps: i32) -> Vec<i64> {
    let n = baseline_order.len() as i32;
    if n < 2 || steps % n == 0 {
        return baseline_order.to_vec();
    }
    let k = ((steps % n) + n) % n;
    let k = k as usize;
    let mut out = baseline_order[k..].to_vec();
    out.extend_from_slice(&baseline_order[..k]);
    out
}

// ============================ ConflictDetailReporter.kt(全 190 行) ============================

/// ConflictDetail(:27-34)。
#[derive(Debug, Clone, PartialEq)]
pub struct ConflictDetail {
    pub existing_name: String,
    pub draft_name: String,
    pub day: i32,
    pub day_text: String,
    pub node_range_text: String,
    pub week_text: String,
}

struct CommonWeeks {
    weeks: Vec<i32>,
    parity: Option<i32>,
    has_explicit_selection: bool,
}

/// normalizedForCompare(:41-42): 非 ownTime 原样; ownTime 走 normalizeNode。
fn normalized_for_compare(c: &Course, time_json: &str) -> Course {
    if !c.own_time {
        c.clone()
    } else {
        c.normalize_node(time_json)
    }
}

/// nodesOverlap(:100-104)。
/// 基线写作 `a.startNode <= b.startNode + b.step - 1`, 整数比较下与去掉 `- 1` 的 `<` 等价。
fn nodes_overlap(a: &Course, b: &Course) -> bool {
    a.start_node < b.start_node + b.step && b.start_node < a.start_node + a.step
}

/// coursesOverlap(:110-116): 双可解析 → 秒域半开区间相交; 任一失败回落节点域。
fn courses_overlap(a: &Course, b: &Course, time_json: &str) -> bool {
    match (
        real_interval_of(a, time_json),
        real_interval_of(b, time_json),
    ) {
        (Some(iva), Some(ivb)) => iva.0 < ivb.1 && ivb.0 < iva.1,
        _ => nodes_overlap(a, b),
    }
}

/// nodeIntersection(:119-123)。
fn node_intersection(a: &Course, b: &Course) -> Option<(i32, i32)> {
    let lo = a.start_node.max(b.start_node);
    let hi = (a.start_node + a.step - 1).min(b.start_node + b.step - 1);
    if lo > hi {
        None
    } else {
        Some((lo, hi))
    }
}

/// commonWeeks(:126-152): inWeek 命中循环, 单双周继承, type=3 显式周集标记。
fn common_weeks(a: &Course, b: &Course) -> Option<CommonWeeks> {
    let lo = a.start_week.max(b.start_week);
    let hi = a.end_week.min(b.end_week);
    if lo > hi {
        return None;
    }
    let parity = if a.week_type == 1 || b.week_type == 1 {
        Some(1)
    } else if a.week_type == 2 || b.week_type == 2 {
        Some(2)
    } else {
        None
    };
    let weeks: Vec<i32> = (lo..=hi)
        .filter(|&w| a.in_week(w) && b.in_week(w))
        .collect();
    if weeks.is_empty() {
        return None;
    }
    let has_explicit_selection = (a.week_type == 3 && a.explicit_weeks().is_some())
        || (b.week_type == 3 && b.explicit_weeks().is_some());
    Some(CommonWeeks {
        weeks,
        parity,
        has_explicit_selection,
    })
}

/// nodeRangeText(:155-158): 单节 "5", 连节 "3-4"; 无交集 ""。
fn node_range_text(draft: &Course, s: &Course) -> String {
    match node_intersection(draft, s) {
        None => String::new(),
        Some((lo, hi)) if lo == hi => lo.to_string(),
        Some((lo, hi)) => format!("{lo}-{hi}"),
    }
}

/// weekText(:164-178): 显式周集逗号列举无前缀; 否则单双周前缀 + 首末周(单周点直写)。
fn week_text(common: &CommonWeeks) -> String {
    let week_label = if common.has_explicit_selection {
        common
            .weeks
            .iter()
            .map(|w| w.to_string())
            .collect::<Vec<_>>()
            .join(",")
    } else if common.weeks.len() == 1 {
        common.weeks[0].to_string()
    } else {
        format!(
            "{}-{}",
            common.weeks[0],
            common.weeks[common.weeks.len() - 1]
        )
    };
    let prefix = if common.has_explicit_selection {
        ""
    } else {
        match common.parity {
            Some(1) => "单周 ",
            Some(2) => "双周 ",
            _ => "",
        }
    };
    format!("{prefix}第{week_label}周")
}

/// draftConflictDetails(:56-89): 只报草稿参与的冲突; 逐对展开, 按存量课真实节点起点升序(稳定)。
/// dayText 越界回落空串(dayNames.getOrElse)。
pub fn draft_conflict_details(
    drafts: &[Course],
    stored: &[Course],
    day_names: &[&str],
    time_json: &str,
) -> Vec<ConflictDetail> {
    if drafts.is_empty() || stored.is_empty() {
        return Vec::new();
    }
    let normalized_drafts: Vec<Course> = drafts
        .iter()
        .map(|c| normalized_for_compare(c, time_json))
        .collect();
    let normalized_stored: Vec<Course> = stored
        .iter()
        .map(|c| normalized_for_compare(c, time_json))
        .collect();
    let mut by_day: HashMap<i32, Vec<&Course>> = HashMap::new();
    for s in &normalized_stored {
        by_day.entry(s.day).or_default().push(s);
    }
    let mut out = Vec::new();
    for (idx, draft) in drafts.iter().enumerate() {
        let n_draft = &normalized_drafts[idx];
        let Some(candidates) = by_day.get(&n_draft.day) else {
            continue;
        };
        let mut hits: Vec<(&Course, CommonWeeks)> = Vec::new();
        for s in candidates {
            let Some(weeks) = common_weeks(n_draft, s) else {
                continue;
            };
            if courses_overlap(n_draft, s, time_json) {
                hits.push((s, weeks));
            }
        }
        hits.sort_by_key(|(s, _)| s.start_node); // 稳定
        for (s, weeks) in hits {
            let day_idx = (draft.day - 1) as usize;
            out.push(ConflictDetail {
                existing_name: s.course_name.clone(),
                draft_name: draft.course_name.clone(),
                day: draft.day,
                day_text: day_names.get(day_idx).copied().unwrap_or("").to_string(),
                node_range_text: node_range_text(n_draft, s),
                week_text: week_text(&weeks),
            });
        }
    }
    out
}

/// formatDetail(:92-93): java String.format 4 位置占位(%1$s..%4$s)。
pub fn format_detail(d: &ConflictDetail, template: &str) -> String {
    template
        .replace("%1$s", &d.day_text)
        .replace("%2$s", &d.node_range_text)
        .replace("%3$s", &d.week_text)
        .replace("%4$s", &d.existing_name)
}

/// 旧共用 topInset 默认值只读迁移(core prefs 同源, 供调用方缺省)。
pub const CONFLICT_TOP_INSET_DEFAULT_DP: f32 = CONFLICT_TOP_INSET_DEFAULT;
