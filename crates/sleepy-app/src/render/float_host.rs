//! 归位动画宿主循环(修复轮 P2-8, screens-1 报告 §7 F1 宿主接线)。
//! 对位基线 CourseTableView.kt:655-659 LaunchedEffect(returnTick):
//! springFloatBack 翻新凭据 → 每帧 sync 取代旧作用域 → 贝塞尔插值 →
//! try_write_frame 过 return_animation_admits 四条件门闩 → 播完 complete。
//! 缓动走 FLOAT_PAGE_EASING(EdgePeek.kt:62 CubicBezier(0.1,0.1,0,1));
//! 基线 returnSpec = motionScheme.defaultSpatialSpec(弹簧), 桌面以同一
//! 浮卡贝塞尔近似, 时长 RETURN_ANIM_SECONDS 为桌面标定值(CI 标定清单)。
//! 真实长按/拖拽手势输入平台面归 host-runtime 批(修复报告记档)。

use crate::render::easing::evaluate_bezier;
use crate::render::return_scope::ReturnAnimationScope;
use crate::screens::schedule::float_drag::{float_scrim_visible, scrim_alpha_for};
use crate::screens::schedule::float_drag::{
    CourseFloatState, ReturnAnimationLaunch, FLOAT_PAGE_EASING,
};
use crate::screens::schedule::grid::GRID_BG_CORNER_DP;

/// 归位动画时长(秒)。桌面标定值: 基线 defaultSpatialSpec 弹簧无固定
/// 时长, 取 0.35s 对位 M3 spatial 默认档; 列入 CI 标定清单。
pub const RETURN_ANIM_SECONDS: f32 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatAction {
    Adjust,
    Delete,
}

/// 菜单命中范围写回网格本地域, 防止下一帧按下被判作空白收层。
pub fn show_float_actions(
    ui: &mut egui::Ui,
    state: &mut CourseFloatState,
    origin: egui::Pos2,
    stacked: bool,
) -> Option<FloatAction> {
    use crate::render::strings::resolve_string;
    use crate::screens::schedule::float_drag::FloatRect;
    let mut action = None;
    let layout = if stacked {
        egui::Layout::top_down(egui::Align::Center)
    } else {
        egui::Layout::left_to_right(egui::Align::Center)
    };
    let response = egui::Area::new(egui::Id::unique("float_adjust_entry"))
        .order(egui::Order::Foreground)
        .fixed_pos(egui::pos2(
            state.x + origin.x,
            state.y + origin.y + state.height + 4.0,
        ))
        .show(ui.ctx(), |ui| {
            ui.with_layout(layout, |ui| {
                if ui.button(resolve_string("occurrence_adjust")).clicked() {
                    action = Some(FloatAction::Adjust);
                }
                if ui.button(resolve_string("occurrence_delete")).clicked() {
                    action = Some(FloatAction::Delete);
                }
            });
        });
    let rect = response.response.rect.translate(-origin.to_vec2());
    state.popup_row_bounds = Some(FloatRect::new(
        rect.left(),
        rect.top(),
        rect.right(),
        rect.bottom(),
    ));
    action
}

/// 在途动画: 凭据 + 起点快照 + 已播秒数。
#[derive(Debug, Clone)]
struct Running {
    launch: ReturnAnimationLaunch,
    from_x: f32,
    from_y: f32,
    from_height: f32,
    elapsed: f32,
}

/// 宿主侧浮卡归位循环: ShellApp 每帧 advance(state, dt)。
#[derive(Debug, Clone, Default)]
pub struct FloatReturnHost {
    scope: ReturnAnimationScope,
    running: Option<Running>,
}

impl FloatReturnHost {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn scope(&self) -> &ReturnAnimationScope {
        &self.scope
    }

    pub fn scope_mut(&mut self) -> &mut ReturnAnimationScope {
        &mut self.scope
    }

    /// 每帧推进(基线 LaunchedEffect + Animatable.animateTo 的宿主等价):
    /// 1. sync: 凭据出现/变化即取消旧作用域(LaunchedEffect 重启);
    /// 2. 新凭据快照当前位置为插值起点(基线 animateTo 从当前值出发);
    /// 3. 贝塞尔求进度, try_write_frame 过 admits(拖拽中帧静默丢弃,
    ///    时钟不回拨, 松手续播);
    /// 4. fraction>=1 时 complete 落回原位并关闭作用域。
    pub fn advance(&mut self, state: &mut CourseFloatState, dt_seconds: f32) {
        self.scope.sync(state);
        let Some(launch) = self.scope.active_launch().copied() else {
            self.running = None;
            return;
        };
        let fresh = self.running.as_ref().map(|r| r.launch) != Some(launch);
        if fresh {
            self.running = Some(Running {
                launch,
                from_x: state.x,
                from_y: state.y,
                from_height: state.height,
                elapsed: 0.0,
            });
        }
        let running = self.running.as_mut().expect("刚建立");
        running.elapsed += dt_seconds.max(0.0);
        let fraction = (running.elapsed / RETURN_ANIM_SECONDS).clamp(0.0, 1.0);
        let eased = evaluate_bezier(&FLOAT_PAGE_EASING, fraction);
        let lerp = |a: f32, b: f32| a + (b - a) * eased;
        let x = lerp(running.from_x, state.origin_x);
        let y = lerp(running.from_y, state.origin_y);
        let height = lerp(running.from_height, state.origin_height);
        // 逐帧写回必过门闩; 拒绝即静默丢弃该帧(基线协程内 if 守卫)。
        self.scope.try_write_frame(state, &launch, x, y, height);
        if fraction >= 1.0 {
            self.scope.complete(state, &launch);
            // complete 可能被门闩拒(过期完成回调), 以作用域实况收敛。
            if self.scope.active_launch().is_none() {
                self.running = None;
            }
        }
    }
}

/// 浮起遮罩绘制(批次 2 G07-059 接线: 对位 CourseTableView.kt:1398-1416
/// `Box(...).testTag("float-backdrop").clip(gridBgShape).background(colors.scrim
/// .copy(alpha = scrimAlpha))`)。显隐判据见 float_drag::float_scrim_visible,
/// 圆角复用网格外框圆角(GRID_BG_CORNER_DP, 与 pages.rs 网格底色同一口径)。
/// 此兼容入口取 API 31 的值；生产网格由 glass_host::neutral_blur 先画
/// 中性真模糊，再按实际 GPU 能力和过渡进度调用 paint_float_scrim_alpha。
/// 无 GPU 时用低版本的 0.35 遮罩，该降级不称作模糊。
pub fn paint_float_scrim(
    painter: &egui::Painter,
    grid_rect: egui::Rect,
    state: &CourseFloatState,
    current_week: i32,
    scheme: &crate::theme::palette::WakeUpColorScheme,
) {
    if !float_scrim_visible(state, current_week) {
        return;
    }
    paint_float_scrim_alpha(painter, grid_rect, scheme, scrim_alpha_for(31));
}

pub fn paint_float_scrim_alpha(
    painter: &egui::Painter,
    grid_rect: egui::Rect,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    alpha: f32,
) {
    let color = crate::render::theme::with_alpha(scheme.scrim, alpha);
    painter.rect_filled(grid_rect, GRID_BG_CORNER_DP, color);
}

/// 浮卡卡体绘制(N4 对位 CourseOverlayCard): 拖拽浮卡 = 课程卡复用,
/// 圆角恒 course_card_corner_dp(12*scale*cornerRatio)
/// (FloatOccurrence.kt:487 / CourseTableView.kt:1739), 底 = pick 课色;
/// peek_progress/edge_dir 不驱动卡体形状(基线 progress 只驱动预览条
/// alpha/shrink, EdgePeek.kt:84-90)。peek 0/16 取侧(16*scale)属
/// FloatEdgePeek 预览条(render::peek::paint_edge_peek), 禁 graft 到卡体。
/// 位置/尺寸取 CourseFloatState x/y/width/height(归位循环写回的同一真源)。
/// host-runtime 义务 12 补齐: 阴影 6*scale(FloatOccurrence.kt:493,
/// 桌面以 epaint Shadow blur 对位 Compose elevation, 黑影 alpha 0.30
/// 为桌面标定值列 CI 清单); 上下 14dp 把手区中央 16x3 primary 胶囊
/// (:513-531, dp 不乘 scale 基线原样); 卡内文字复用 CourseOverlayCard
/// 管线单点 paint_course_card_contents。编辑弹窗绘制归后续批。
pub fn paint_float_card(
    ui: &mut egui::Ui,
    state: &CourseFloatState,
    env: &crate::render::pages::SchedulePageEnv,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    style: &crate::render::pages::ScheduleCardStyle,
    dark: bool,
    color_of: impl Fn(&sleepy_core::model::Course) -> u32,
) {
    let Some(course) = state.course.as_ref() else {
        return;
    };
    let rect = egui::Rect::from_min_size(
        egui::pos2(state.x, state.y),
        egui::vec2(state.width, state.height),
    );
    let corner = crate::screens::schedule::grid::course_card_corner_dp(env.scale, env.corner_ratio);
    let argb = color_of(course);
    let bg = egui::Color32::from_rgb(
        ((argb >> 16) & 0xFF) as u8,
        ((argb >> 8) & 0xFF) as u8,
        (argb & 0xFF) as u8,
    );
    let fill = if state.is_grey {
        // 灰日整卡降透明度(基线 effectiveBg inactive, CourseTableView.kt:1752)。
        crate::render::theme::with_alpha(bg, crate::theme::mode::alpha::INACTIVE)
    } else {
        bg
    };
    let painter = ui.painter();
    // 阴影投自卡体矩形, 先画(shadow 在 background 之下)。
    let shadow = egui::epaint::Shadow {
        offset: [0, 0],
        blur: (6.0 * env.scale).round().clamp(0.0, 255.0) as u8,
        spread: 0,
        color: egui::Color32::from_black_alpha(77),
    };
    painter.add(shadow.as_shape(rect, corner));
    painter.rect_filled(rect, corner, fill);
    // 卡内文字(CourseOverlayCard 复用单点)。
    let palette_dark = crate::theme::course_color::is_palette_dark(if dark {
        crate::theme::palette::dark_course_palette_primary()
    } else {
        crate::theme::palette::light_course_palette_primary()
    });
    crate::render::pages::paint_course_card_contents(
        painter,
        scheme,
        rect,
        course,
        bg,
        env,
        style,
        state.is_grey,
        palette_dark,
        // 浮卡跟手恒全亮(CourseTableView.kt:1763 注释), 不按 env.drag_dim
        // 重判: 它与自己的原占位身份同日同节次, 重判会把自己置灰。
        false,
    );
    // 上下把手: 14dp 命中区中央 16x3 primary 胶囊(FloatOccurrence.kt:513-531)。
    let handle = egui::vec2(16.0, 3.0);
    let pill = ((handle.y / 2.0).round().max(1.0)) as u8;
    for top in [true, false] {
        let cy = if top {
            rect.top() + 7.0
        } else {
            rect.bottom() - 7.0
        };
        let hr = egui::Rect::from_center_size(egui::pos2(rect.center().x, cy), handle);
        painter.rect_filled(hr, pill, scheme.primary);
    }
}
