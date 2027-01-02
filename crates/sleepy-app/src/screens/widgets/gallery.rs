//! WidgetGalleryScreen.kt(b356e2349)页级决策直译(样式库)。
//! - :82 两列; :87-89 extractBaseName; :110-147 行排布(展开组独占整行,
//!   before/after 各自从组序头重新两列分排); rowKey 命名逐字。
//! - :321-328/:343-348 折叠卡点击: 多尺寸展开 / 单尺寸直进创建唯一通路;
//!   :483 变体卡点击 → 创建; :302 展开头点击收起(壳层置 expanded=None)。
//! - :167/:222-239 冷却 2000ms 按 receiverClass 全名逐卡独立;
//!   :175-185 全局互斥按压; :187-220 失焦/暂停释放按压, 回焦/恢复清冷却。
//! - :312/:333/:473 行框比例越界回落 1.2f。
//!   桌面新增(DESIGN.md :135-137): 创建入口文案键 widget_create_floating_title;
//!   「添加到桌面」pin 语义对位「创建悬浮小窗」, 创建请求模型在 create.rs。
//!   分组/行缩放单点 = widgets-1 widgets::gallery, 本层只消费。

use std::collections::{HashMap, HashSet};

use crate::widgets::gallery::WidgetGalleryGroup;

/// GALLERY_COLUMNS(:82)。
pub const GALLERY_COLUMNS: usize = 2;

/// pin 冷却时长(:236 delay(2000))。
pub const PIN_COOLDOWN_MS: u64 = 2000;

/// extractBaseName(:87-89): split(" · ") 首段(无空格 "·" 不切)。
pub fn extract_base_name(full_name: &str) -> String {
    full_name
        .split(" · ")
        .next()
        .unwrap_or(full_name)
        .to_string()
}

/// GalleryRowItem(:92-108)。
#[derive(Debug, Clone, PartialEq)]
pub enum GalleryRow {
    Collapsed {
        first: WidgetGalleryGroup,
        second: Option<WidgetGalleryGroup>,
        row_key: String,
    },
    Expanded {
        group: WidgetGalleryGroup,
    },
}

impl GalleryRow {
    pub fn key(&self) -> String {
        match self {
            GalleryRow::Collapsed { row_key, .. } => row_key.clone(),
            GalleryRow::Expanded { group } => format!("expanded_{}", group.key),
        }
    }
}

/// chunked(2) → 折叠行(rowKey 逐字 :120/:132/:142)。
fn collapsed_rows(groups: &[WidgetGalleryGroup]) -> Vec<GalleryRow> {
    groups
        .chunks(GALLERY_COLUMNS)
        .map(|chunk| GalleryRow::Collapsed {
            first: chunk[0].clone(),
            second: chunk.get(1).cloned(),
            row_key: format!(
                "collapsed_row_{}_{}",
                chunk[0].key,
                chunk.get(1).map(|g| g.key.as_str()).unwrap_or("none")
            ),
        })
        .collect()
}

/// buildGalleryRowItems(:110-147): 无展开(或 key 无命中) → 全折叠;
/// 有展开 → before 分排 + Expanded 独占 + after 分排。
pub fn build_gallery_rows(
    groups: &[WidgetGalleryGroup],
    expanded_group_key: Option<&str>,
) -> Vec<GalleryRow> {
    let expanded = expanded_group_key.and_then(|k| groups.iter().find(|g| g.key == k));
    let Some(expanded) = expanded else {
        return collapsed_rows(groups);
    };
    let key = expanded_group_key.unwrap();
    let before: Vec<WidgetGalleryGroup> = groups
        .iter()
        .take_while(|g| g.key != key)
        .cloned()
        .collect();
    let after: Vec<WidgetGalleryGroup> = groups
        .iter()
        .skip_while(|g| g.key != key)
        .skip(1)
        .cloned()
        .collect();
    let mut rows = collapsed_rows(&before);
    rows.push(GalleryRow::Expanded {
        group: expanded.clone(),
    });
    rows.extend(collapsed_rows(&after));
    rows
}

/// 折叠卡标题(:375-379): 基础名 + 多尺寸组按资源格式串 widget_multi_size_suffix
/// (`%1$s` 占位基名)追加后缀; 单尺寸组只出基名。格式串由调用方传入(本函数
/// 不碰 render::strings, 保持本文件纯逻辑层, 不消费资源单点)。
pub fn collapsed_display_name(
    group: &WidgetGalleryGroup,
    full_label: &str,
    suffix_format: &str,
) -> String {
    let base = extract_base_name(full_label);
    if group.is_multi_size {
        suffix_format.replace("%1$s", &base)
    } else {
        base
    }
}

/// 展开头标题(:431-432): 仅基础名, 无后缀。
pub fn expanded_display_name(_group: &WidgetGalleryGroup, full_label: &str) -> String {
    extract_base_name(full_label)
}

/// 折叠卡点击结果(:321-328/:343-348)。变体卡点击恒创建(:483), 不经此决策。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalleryClickOutcome<'a> {
    /// 多尺寸 → 展开该组(expandedGroupKey = group.key)。
    ExpandGroup(&'a str),
    /// 单尺寸 → 直接创建主变体(唯一通路)。
    CreateVariant(&'static str),
}

pub fn gallery_click(group: &WidgetGalleryGroup) -> GalleryClickOutcome<'_> {
    if group.is_multi_size {
        GalleryClickOutcome::ExpandGroup(group.key.as_str())
    } else {
        GalleryClickOutcome::CreateVariant(group.primary_variant.receiver_name)
    }
}

/// 画廊交互态(:167-173): 冷却集 / 互斥按压 / 失焦与暂停记忆。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GalleryInteraction {
    /// receiverClass 全名集(:167 cooling)。
    pub cooling: HashSet<String>,
    /// 同一时刻至多一张卡按压(:169 activePressedCardKey)。
    pub active_pressed_card: Option<String>,
    pub saw_window_unfocused: bool,
    pub saw_lifecycle_paused: bool,
    /// receiverClass 全名 → 冷却到期时刻(ms, 口径同 egui
    /// `ui.input(|i| i.time) * 1000.0`), 由壳层驱动 expire_cooldowns 逐帧
    /// 到期判定与重绘请求, 不在本结构内部自行计时。
    pub cooling_until_ms: HashMap<String, u64>,
}

/// 卡可点 = 不在冷却(:317/:338/:479 enabled)。
pub fn card_enabled(ui: &GalleryInteraction, receiver_name: &str) -> bool {
    !ui.cooling.contains(receiver_name)
}

/// tryBeginCardPress(:175-179): 他卡占用 → false; 空闲或同卡 → 占用并 true。
pub fn press_begin(ui: &mut GalleryInteraction, card_key: &str) -> bool {
    if let Some(active) = &ui.active_pressed_card {
        if active != card_key {
            return false;
        }
    }
    ui.active_pressed_card = Some(card_key.to_string());
    true
}

/// endCardPress(:181-185): 仅当前按压卡松手才释放。
pub fn press_end(ui: &mut GalleryInteraction, card_key: &str) {
    if ui.active_pressed_card.as_deref() == Some(card_key) {
        ui.active_pressed_card = None;
    }
}

/// pin(:222-239)进入段: 释放按压 + 加入冷却(2000ms 后由壳层调 pin_cooldown_expired)。
pub fn pin_begin(ui: &mut GalleryInteraction, receiver_name: &str) {
    ui.active_pressed_card = None;
    ui.cooling.insert(receiver_name.to_string());
}

/// pin_begin 的带时刻版本: 额外记下到期时刻(now_ms + PIN_COOLDOWN_MS),
/// 供 expire_cooldowns 逐帧判定到期, 不改既有 pin_begin 签名(既有测试在用)。
pub fn pin_begin_at(ui: &mut GalleryInteraction, receiver_name: &str, now_ms: u64) {
    pin_begin(ui, receiver_name);
    ui.cooling_until_ms
        .insert(receiver_name.to_string(), now_ms + PIN_COOLDOWN_MS);
}

/// 逐帧冷却到期判定: 到期(now_ms >= 到期时刻)的调 pin_cooldown_expired
/// 并从表里移除; 返回剩余未到期里最近一个的剩余毫秒数(供壳层
/// request_repaint_after 唤醒下一帧判定), 都到期或表为空则 None。
pub fn expire_cooldowns(ui: &mut GalleryInteraction, now_ms: u64) -> Option<u64> {
    let expired: Vec<String> = ui
        .cooling_until_ms
        .iter()
        .filter(|(_, &until)| now_ms >= until)
        .map(|(name, _)| name.clone())
        .collect();
    for name in expired {
        ui.cooling_until_ms.remove(&name);
        pin_cooldown_expired(ui, &name);
    }
    ui.cooling_until_ms
        .values()
        .map(|&until| until.saturating_sub(now_ms))
        .min()
}

/// delay(2000) 到期(:235-238): 移出冷却集。
pub fn pin_cooldown_expired(ui: &mut GalleryInteraction, receiver_name: &str) {
    ui.cooling.remove(receiver_name);
}

/// 窗口失焦(:188-190): 置 saw + 释放按压。
pub fn on_focus_lost(ui: &mut GalleryInteraction) {
    ui.saw_window_unfocused = true;
    ui.active_pressed_card = None;
}

/// 窗口回焦(:191-195): 曾失焦才清冷却与记忆。
pub fn on_focus_gained(ui: &mut GalleryInteraction) {
    if ui.saw_window_unfocused {
        ui.saw_window_unfocused = false;
        ui.active_pressed_card = None;
        ui.cooling.clear();
        ui.cooling_until_ms.clear();
    }
}

/// ON_PAUSE / ON_STOP(:202-205)。
pub fn on_pause(ui: &mut GalleryInteraction) {
    ui.saw_lifecycle_paused = true;
    ui.active_pressed_card = None;
}

/// ON_RESUME(:206-212): 恒释放按压; 曾暂停才清冷却。
pub fn on_resume(ui: &mut GalleryInteraction) {
    ui.active_pressed_card = None;
    if ui.saw_lifecycle_paused {
        ui.saw_lifecycle_paused = false;
        ui.cooling.clear();
        ui.cooling_until_ms.clear();
    }
}

/// 行框比例取值(:312/:333/:473): 越界回落 1.2f。
pub fn box_ratio_at(ratios: &[f32], index: usize) -> f32 {
    ratios.get(index).copied().unwrap_or(1.2)
}
