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

/// 浮卡操作胶囊的主题、真实管线能力和课表缩放。旧入口缺这些宿主参数，
/// 保留经典回退；有能力信息的宿主应调用 `show_float_actions_with_material`。
#[derive(Debug, Clone, Copy)]
pub struct FloatActionAppearance {
    pub theme: crate::theme::mode::ThemeResolution,
    pub tier: Option<sleepy_glass::pipeline::decide::PipelineTier>,
    pub scale: f32,
}

/// 兼容现有调整、删除分派。颜色取当前 egui 视觉态，不猜测玻璃能力。
pub fn show_float_actions(
    ui: &mut egui::Ui,
    state: &mut CourseFloatState,
    origin: egui::Pos2,
    stacked: bool,
) -> Option<FloatAction> {
    let visuals = ui.visuals();
    let mut scheme = if visuals.dark_mode {
        crate::theme::palette::dark_scheme()
    } else {
        crate::theme::palette::light_scheme()
    };
    scheme.primary = visuals.hyperlink_color;
    scheme.error = visuals.error_fg_color;
    scheme.surface_container_high = visuals.window_fill;
    scheme.outline_variant = visuals.window_stroke.color;
    let appearance = FloatActionAppearance {
        theme: crate::theme::mode::ThemeResolution {
            scheme,
            dark: visuals.dark_mode,
            ui_style: sleepy_core::prefs::store::UiStyle::Classic,
        },
        tier: None,
        scale: 1.0,
    };
    show_float_actions_with_material(ui, state, origin, stacked, &appearance)
}

fn popup_label(
    ui: &egui::Ui,
    key: &str,
    color: egui::Color32,
    scale: f32,
) -> std::sync::Arc<egui::Galley> {
    // FloatOccurrence.kt:554-557: labelLarge 的 20sp 行高、0.1sp 字距，
    // 字号覆盖为 12*scale。现有字体只有 Regular/Medium/Bold，
    // SemiBold 沿用 dialog_shell 的 Bold 折算，不添加第二套字体。
    let mut format =
        crate::theme::type_scale::text_format(crate::theme::type_scale::TypeToken::LabelLarge);
    format.font_id = egui::FontId::new(12.0 * scale, crate::theme::fonts::bold_family());
    format.color = color;
    ui.painter()
        .layout_job(egui::text::LayoutJob::single_section(
            crate::render::strings::resolve_string(key),
            format,
        ))
}

fn popup_local_rect(
    rect: egui::Rect,
    origin: egui::Pos2,
) -> crate::screens::schedule::float_drag::FloatRect {
    let rect = rect.translate(-origin.to_vec2());
    crate::screens::schedule::float_drag::FloatRect::new(
        rect.left(),
        rect.top(),
        rect.right(),
        rect.bottom(),
    )
}

/// FloatActionPopup(:538-619)：横排共用一枚胶囊，末列上下各一枚。
/// 点击矩形包含 14*scale/8*scale 内边距，写回手势层使用的网格本地域。
pub fn show_float_actions_with_material(
    ui: &mut egui::Ui,
    state: &mut CourseFloatState,
    origin: egui::Pos2,
    stacked: bool,
    appearance: &FloatActionAppearance,
) -> Option<FloatAction> {
    state.clear_popup_bounds();
    if state.course.is_none() || state.dragging {
        return None;
    }
    let scale = if appearance.scale.is_finite() && appearance.scale > 0.0 {
        appearance.scale
    } else {
        1.0
    };
    let scheme = &appearance.theme.scheme;
    let labels = [
        popup_label(ui, "occurrence_adjust", scheme.primary, scale),
        popup_label(ui, "occurrence_delete", scheme.error, scale),
    ];
    let sizes = labels
        .each_ref()
        .map(|label| label.size() + egui::vec2(28.0 * scale, 16.0 * scale));
    let popup_id = egui::Id::unique("float_adjust_entry");
    // 在胶囊及其文字入场前冻结底图，不能捕获自己或上一枚胶囊的内容。
    let background = egui::LayerId::background();
    let mut layers = vec![background];
    ui.ctx().memory(|memory| {
        layers.extend(memory.layer_ids().filter(|layer| {
            *layer != background
                && layer.order <= ui.layer_id().order
                && ![popup_id, popup_id.with(0_usize), popup_id.with(1_usize)].contains(&layer.id)
        }));
    });
    let scene =
        crate::glass_host::dock_frame::scene_capture_shapes(ui.ctx(), &layers, egui::Pos2::ZERO);
    let center_x = origin.x + state.x + state.width / 2.0;
    let top = origin.y + state.y;
    let enabled = ui.is_enabled();
    let mut action = None;
    if stacked {
        for (index, size) in sizes.iter().enumerate() {
            let pos = egui::pos2(
                center_x - size.x / 2.0,
                if index == 0 {
                    top - size.y - 4.0 * scale
                } else {
                    top + state.height + 4.0 * scale
                },
            );
            let (clicked, rect) = popup_capsule(
                ui.ctx(),
                popup_id.with(index),
                pos,
                &labels[index..=index],
                *size,
                appearance,
                &scene,
                enabled,
            );
            if enabled {
                let bounds = Some(popup_local_rect(rect, origin));
                if index == 0 {
                    state.popup_edit_bounds = bounds;
                } else {
                    state.popup_delete_bounds = bounds;
                }
            }
            if clicked.is_some() {
                action = Some(if index == 0 {
                    FloatAction::Adjust
                } else {
                    FloatAction::Delete
                });
            }
        }
    } else {
        let size = egui::vec2(
            sizes[0].x + 1.0 + sizes[1].x,
            sizes[0].y.max(sizes[1].y).max(20.0),
        );
        let pos = egui::pos2(center_x - size.x / 2.0, top - size.y - 4.0 * scale);
        let (clicked, rect) = popup_capsule(
            ui.ctx(),
            popup_id,
            pos,
            &labels,
            size,
            appearance,
            &scene,
            enabled,
        );
        if enabled {
            state.popup_row_bounds = Some(popup_local_rect(rect, origin));
        }
        action = clicked.map(|index| {
            if index == 0 {
                FloatAction::Adjust
            } else {
                FloatAction::Delete
            }
        });
    }
    action
}

fn popup_capsule(
    ctx: &egui::Context,
    id: egui::Id,
    pos: egui::Pos2,
    labels: &[std::sync::Arc<egui::Galley>],
    size: egui::Vec2,
    appearance: &FloatActionAppearance,
    scene: &[egui::epaint::ClippedShape],
    enabled: bool,
) -> (Option<usize>, egui::Rect) {
    let scale = if appearance.scale.is_finite() && appearance.scale > 0.0 {
        appearance.scale
    } else {
        1.0
    };
    let scheme = &appearance.theme.scheme;
    egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .default_size(size)
        .movable(false)
        .sense(egui::Sense::hover())
        .enabled(enabled)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            let corner = 10.0 * scale;
            ui.painter().add(
                egui::epaint::Shadow {
                    offset: [0, 0],
                    blur: (4.0 * scale).round().clamp(0.0, 255.0) as u8,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(77),
                }
                .as_shape(rect, corner),
            );
            let mut local_scene = scene.to_vec();
            for shape in &mut local_scene {
                shape.shape.translate(-rect.min.to_vec2());
                shape.clip_rect = shape.clip_rect.translate(-rect.min.to_vec2());
            }
            let material = crate::glass_host::seat_frame::SeatFrameExecutor::for_component(
                ctx.clone(),
                rect,
                &appearance.theme,
                appearance.tier,
                crate::glass_host::component::Backdrop::Host,
                sleepy_glass::control::Component::Control(
                    sleepy_glass::control::GlassControl::default(),
                ),
                [corner; 4],
                false,
                local_scene,
            );
            if let Some(material) = material {
                ui.painter().add(material.into_shape());
            } else {
                ui.painter()
                    .rect_filled(rect, corner, scheme.surface_container_high);
            }
            ui.painter().rect_stroke(
                rect,
                corner,
                egui::Stroke::new(1.0, scheme.outline_variant),
                egui::StrokeKind::Inside,
            );
            let mut clicked = None;
            let mut left = rect.left();
            for (index, label) in labels.iter().enumerate() {
                let width = label.size().x + 28.0 * scale;
                let hit = egui::Rect::from_min_size(
                    egui::pos2(left, rect.top()),
                    egui::vec2(width, size.y),
                );
                let response = ui.interact(hit, id.with(index), egui::Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, enabled, &label.job.text)
                });
                if response.clicked() {
                    clicked = Some(index);
                }
                ui.painter()
                    .with_clip_rect(rect.intersect(ui.clip_rect()))
                    .galley(
                        hit.center() - label.size() / 2.0,
                        label.clone(),
                        label.job.sections[0].format.color,
                    );
                left += width;
                if index + 1 < labels.len() {
                    ui.painter().rect_filled(
                        egui::Rect::from_center_size(
                            egui::pos2(left + 0.5, rect.center().y),
                            egui::vec2(1.0, 20.0),
                        ),
                        0,
                        scheme.outline_variant,
                    );
                    left += 1.0;
                }
            }
            (clicked, rect)
        })
        .inner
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
