//! desktop-2 金像目标表 (DESIGN.md:143-146 验收双轨; brief 控制器增补 3)。
//! 本文件同时被 harness.rs 以 #[path] 引入 (crate 外集成测试, 无新依赖)。
//!
//! 截屏目标清单按 DESIGN.md 列全: 双栏/单栏主壳、五形态悬浮小窗、
//! 经典/液态玻璃×明/暗主题切换。固定种子数据 + 固定窗口逻辑尺寸 (dp)
//! + 固定主题 = 金像基线三要素。
//!
//! 渲染入口未收口 (glass_host 生产端/widgets 渲染接线在飞, glass-3 报告坑位 7):
//! capture_via_unwired_entry 显式 Err, 禁伪造空 PNG; 接线归属记档:
//! - shell 主壳帧 = shell-3/host wiring 消费面 (decide_shell_frame → egui 帧);
//! - widget 五形态帧 = widgets 渲染批 (RemoteViews→egui 直绘);
//! - 玻璃档帧 = glass-3 GlassHostState capture_renderer 消费批。
//! 本机 (Hackintosh) 禁跑任何渲染路径; harness 只在 CI xvfb+llvmpipe 执行。

/// 固定种子 (全部目标同一份种子数据, 数据构造归渲染批消费)。
pub const GOLDEN_SEED: u64 = 1_735_654_321;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GoldenFamily {
    Shell,
    Widget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThemeVariant {
    ClassicLight,
    ClassicDark,
    GlassLight,
    GlassDark,
}

impl ThemeVariant {
    pub fn slug(self) -> &'static str {
        match self {
            ThemeVariant::ClassicLight => "classic_light",
            ThemeVariant::ClassicDark => "classic_dark",
            ThemeVariant::GlassLight => "glass_light",
            ThemeVariant::GlassDark => "glass_dark",
        }
    }
}

/// 五形态族 (widgets::forms::WidgetFamily 的族级投影, 档位变体不逐个截)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WidgetForm {
    Today,
    TwoDay,
    WeekList,
    WeekView,
    WeekGrid,
}

impl WidgetForm {
    pub fn slug(self) -> &'static str {
        match self {
            WidgetForm::Today => "today",
            WidgetForm::TwoDay => "two_day",
            WidgetForm::WeekList => "week_list",
            WidgetForm::WeekView => "week_view",
            WidgetForm::WeekGrid => "week_grid",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GoldenTarget {
    /// 唯一 id = 基线 PNG 相对路径 (含 .png 后缀)。
    pub id: &'static str,
    pub family: GoldenFamily,
    pub theme: ThemeVariant,
    pub widget_form: Option<WidgetForm>,
    /// 逻辑像素 (dp) 宽高; DPI=1 截屏保证跨 runner 物理尺寸一致。
    pub width: u32,
    pub height: u32,
    pub seed: u64,
}

impl GoldenTarget {
    pub fn baseline_path(&self) -> String {
        format!("tests/golden/baselines/{}", self.id)
    }
}

const THEMES: [ThemeVariant; 4] = [
    ThemeVariant::ClassicLight,
    ThemeVariant::ClassicDark,
    ThemeVariant::GlassLight,
    ThemeVariant::GlassDark,
];

/// 全量目标表 (确定性排序, 契约锁 ids_are_unique_and_deterministically_sorted)。
pub fn golden_targets() -> Vec<GoldenTarget> {
    let mut out = Vec::new();
    for theme in THEMES {
        // 双栏平板态: 宽>=600dp 且 宽>=高 (DESIGN.md 自适应不变量 1)。
        out.push(GoldenTarget {
            id: leak_id(format!("shell/dual_pane/{}.png", theme.slug())),
            family: GoldenFamily::Shell,
            theme,
            widget_form: None,
            width: 1280,
            height: 800,
            seed: GOLDEN_SEED,
        });
        // 单栏手机态: 宽<600dp。
        out.push(GoldenTarget {
            id: leak_id(format!("shell/single_pane/{}.png", theme.slug())),
            family: GoldenFamily::Shell,
            theme,
            widget_form: None,
            width: 412,
            height: 915,
            seed: GOLDEN_SEED,
        });
        for form in [
            WidgetForm::Today,
            WidgetForm::TwoDay,
            WidgetForm::WeekList,
            WidgetForm::WeekView,
            WidgetForm::WeekGrid,
        ] {
            out.push(GoldenTarget {
                id: leak_id(format!("widget/{}/{}.png", form.slug(), theme.slug())),
                family: GoldenFamily::Widget,
                theme,
                widget_form: Some(form),
                width: 320,
                height: 240,
                seed: GOLDEN_SEED,
            });
        }
    }
    out.sort_by(|a, b| a.id.cmp(b.id));
    out
}

/// id 集合在进程生命周期内固定 (每目标一条, 一次性泄漏换 'static 简洁签名)。
fn leak_id(id: String) -> &'static str {
    Box::leak(id.into_boxed_str())
}

/// 渲染入口接缝: 未收口显式 Err (TODO(render-entry)), 禁伪造空 PNG。
/// 渲染批收口后由消费方注入真实离屏渲染函数替换本调用点。
pub fn capture_via_unwired_entry(target: &GoldenTarget) -> Result<(), String> {
    Err(format!(
        "TODO(render-entry): golden target {} render wiring pending (glass_host/widgets batches)",
        target.id
    ))
}
