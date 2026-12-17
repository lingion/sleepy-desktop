//! 外壳金像契约: 管理页、今日页、我的页。
//! 依据安卓基线 v1.1.0。
//! 全部为纯 CPU 无头 egui Context 单帧, 断言输出形状几何, 不出图、不碰 GPU。

use egui::epaint::ClippedShape;
use egui::{pos2, vec2, Context, RawInput, Rect, Shape};
use sleepy_app::theme::fonts::install_fonts;

/// 与宿主 paint_pane 同构: 给定容器 rect 设 max_rect 与裁剪后调用页面。
fn run_in_pane(pane: Rect, mut page: impl FnMut(&mut egui::Ui)) -> Vec<ClippedShape> {
    let ctx = Context::default();
    install_fonts(&ctx);
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 1200.0))),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
            ui.set_clip_rect(pane);
            page(ui);
        });
    });
    output.textures_delta.clear();
    output.shapes
}

/// 文本形状的可视矩形(galley 矩形平移到绘制位置)。
fn text_rect(shapes: &[ClippedShape], text: &str) -> Option<Rect> {
    shapes.iter().find_map(|c| match &c.shape {
        Shape::Text(t) if t.galley.job.text == text => {
            Some(t.galley.rect.translate(t.pos.to_vec2()))
        }
        _ => None,
    })
}

/// 文本形状的首段格式(字号、字族、行高)。
fn text_format_of(shapes: &[ClippedShape], text: &str) -> Option<egui::TextFormat> {
    shapes.iter().find_map(|c| match &c.shape {
        Shape::Text(t) if t.galley.job.text == text => {
            t.galley.job.sections.first().map(|s| s.format.clone())
        }
        _ => None,
    })
}

/// 指定底色的全部填充矩形形状(含圆角)。
fn rect_shapes(shapes: &[ClippedShape], fill: egui::Color32) -> Vec<egui::epaint::RectShape> {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) if r.fill == fill => Some(r.clone()),
            _ => None,
        })
        .collect()
}

/// 指定底色的全部填充矩形(卡片)。
fn filled_rects(shapes: &[ClippedShape], fill: egui::Color32) -> Vec<Rect> {
    rect_shapes(shapes, fill)
        .into_iter()
        .map(|r| r.rect)
        .collect()
}

/// 是否画了与参照网格同一图标(顶点数、包围盒与颜色一致)。
fn has_mesh_like(shapes: &[ClippedShape], expected: &egui::epaint::Mesh) -> bool {
    let want = expected.calc_bounds();
    shapes.iter().any(|c| match &c.shape {
        Shape::Mesh(m) => {
            let got = m.calc_bounds();
            m.vertices.len() == expected.vertices.len()
                && (got.min - want.min).length() < 0.01
                && (got.max - want.max).length() < 0.01
                && m.vertices.first().map(|v| v.color) == expected.vertices.first().map(|v| v.color)
        }
        _ => false,
    })
}

/// 手机单栏容器(金像视口 412 宽)。
fn single_pane() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(412.0, 800.0))
}

/// 平板双栏右栏, 与宿主 paint_split 同算法: Rail 80(main.rs RAIL_WIDTH_DP)
/// 加 split_geometry 外层 16/12、沟槽 12、间距 16; 1280 乘 800 下为 x 702 宽 562。
fn dual_right_pane() -> Rect {
    use sleepy_app::shell::layout::{
        split_geometry, GUTTER_WIDTH, HALF_SPACING, OUTER_PADDING_HORIZONTAL,
        OUTER_PADDING_VERTICAL,
    };
    let rail = 80.0;
    let g = split_geometry(1280.0 - rail, 800.0);
    let left_x = rail + OUTER_PADDING_HORIZONTAL;
    let right_x = left_x + g.half_width + HALF_SPACING + GUTTER_WIDTH + HALF_SPACING;
    Rect::from_min_size(
        pos2(right_x, OUTER_PADDING_VERTICAL),
        vec2(g.half_width, g.content_height),
    )
}

// ==================== 管理页 ====================

mod manage_page {
    use super::*;
    use sleepy_app::render::pages::{show_manage_tab, show_manage_tab_styled};
    use sleepy_app::theme::palette::light_scheme;
    use sleepy_core::model::TimeTable;
    use sleepy_core::prefs::store::UiStyle;

    fn table(name: &str) -> TimeTable {
        TimeTable {
            id: 1,
            name: name.to_owned(),
            start_date: "2026-09-07".to_owned(),
            max_week: 20,
            ..TimeTable::default()
        }
    }

    fn render(pane: Rect, table_name: &str) -> Vec<ClippedShape> {
        let scheme = light_scheme();
        let t = table(table_name);
        run_in_pane(pane, |ui| {
            show_manage_tab(ui, &scheme, Some(&t), 15, 10);
        })
    }

    /// ManagementPage.kt:77-82 LazyColumn contentPadding 四边 16。
    /// 不变量: 标题左缘永远等于容器左缘加 16, 顶缘等于容器顶加 16;
    /// 单栏与双栏右栏每次用同一组边距。
    #[test]
    fn manage_title_is_inset_16_from_container_in_both_panes() {
        for pane in [single_pane(), dual_right_pane()] {
            let shapes = render(pane, "金像课表");
            let title = text_rect(&shapes, "课表管理").expect("管理页标题");
            assert!(
                (title.left() - (pane.left() + 16.0)).abs() < 0.5,
                "标题左缘应为容器左缘加 16: 容器 {:?} 标题 {:?}",
                pane,
                title
            );
            assert!(
                (title.top() - (pane.top() + 16.0)).abs() < 0.5,
                "标题顶缘应为容器顶加 16: 容器 {:?} 标题 {:?}",
                pane,
                title
            );
        }
    }

    /// ManagementPage.kt:93-97 与 :188-196 每张卡 fillMaxWidth。
    /// 不变量: 每张卡左缘永远是容器左缘加 16, 右缘是容器右缘减 16,
    /// 宽度不随表名长短变化, 容器变宽时同步变宽。
    #[test]
    fn manage_cards_fill_container_width_minus_32_regardless_of_text() {
        let scheme = light_scheme();
        for pane in [single_pane(), dual_right_pane()] {
            for name in ["表", "一个名字非常非常长的金像测试课表用来拉开文字宽度"]
            {
                let shapes = render(pane, name);
                let cards = filled_rects(&shapes, scheme.surface_container);
                assert!(cards.len() >= 5, "至少五张卡: {}", cards.len());
                for card in cards {
                    assert!(
                        (card.left() - (pane.left() + 16.0)).abs() < 0.5
                            && (card.right() - (pane.right() - 16.0)).abs() < 0.5,
                        "卡应占满容器内容宽: 容器 {:?} 卡 {:?} 表名 {}",
                        pane,
                        card,
                        name
                    );
                }
            }
        }
    }

    /// 宿主级: 1280 乘 800 双栏右栏内标题左缘为 718(702 加 16)。
    #[test]
    fn manage_title_in_dual_right_pane_starts_at_718() {
        let pane = dual_right_pane();
        assert!((pane.left() - 702.0).abs() < 0.01, "右栏左缘 {:?}", pane);
        let shapes = render(pane, "金像课表");
        let title = text_rect(&shapes, "课表管理").expect("管理页标题");
        assert!((title.left() - 718.0).abs() < 0.5, "标题 {:?}", title);
    }

    // ---- 其余细节, 依据安卓 ManagementPage.kt 经典分支 ----

    use sleepy_app::render::pages::{
        MANAGE_ADD_TABLE, MANAGE_ADD_TABLE_SUB, MANAGE_EXPORT, MANAGE_EXPORT_SUB,
        MANAGE_MANUAL_ADD, MANAGE_MANUAL_ADD_SUB, MANAGE_PERIOD_TABLES, MANAGE_PERIOD_TABLES_SUB,
    };

    const ACTION_TITLES: [&str; 4] = [
        MANAGE_ADD_TABLE,
        MANAGE_MANUAL_ADD,
        MANAGE_PERIOD_TABLES,
        MANAGE_EXPORT,
    ];

    /// 包含给定文本的那张卡。
    fn card_of(shapes: &[ClippedShape], text: &str) -> Rect {
        let scheme = light_scheme();
        let inner = text_rect(shapes, text).unwrap_or_else(|| panic!("缺文本 {text}"));
        filled_rects(shapes, scheme.surface_container)
            .into_iter()
            .find(|c| c.contains_rect(inner))
            .unwrap_or_else(|| panic!("{text} 不在任何卡内"))
    }

    /// 字阶: ManagementPage.kt:88 标题 headlineMedium Bold; :109 当前课表 titleSmall
    /// SemiBold; :114 表名 titleLarge SemiBold; :123 表信息 bodySmall; :138 查看全部
    /// labelMedium; :217 操作卡标题 titleSmall SemiBold; :219 副标题 bodySmall。
    /// SemiBold 落 Medium 族(桌面只嵌三档字重, 先例 pages.rs today_card 课名)。
    /// 不变量: 每段文本的字号、行高、字族永远取对应字阶, 不随容器宽度变化。
    #[test]
    fn manage_texts_follow_android_type_tokens() {
        use egui::FontFamily;
        use sleepy_app::render::pages::manage_table_summary;
        use sleepy_app::theme::fonts::{bold_family, medium_family};
        let (_, detail) = manage_table_summary(Some(&table("金像课表")), 15, 10);
        let expected: Vec<(&str, f32, f32, FontFamily)> = vec![
            ("课表管理", 28.0, 36.0, bold_family()),
            ("当前课表", 14.0, 20.0, medium_family()),
            ("金像课表", 22.0, 28.0, medium_family()),
            (detail.as_str(), 12.0, 16.0, FontFamily::Proportional),
            ("查看全部", 12.0, 16.0, medium_family()),
            (MANAGE_ADD_TABLE, 14.0, 20.0, medium_family()),
            (MANAGE_ADD_TABLE_SUB, 12.0, 16.0, FontFamily::Proportional),
            (MANAGE_MANUAL_ADD, 14.0, 20.0, medium_family()),
            (MANAGE_MANUAL_ADD_SUB, 12.0, 16.0, FontFamily::Proportional),
            (MANAGE_PERIOD_TABLES, 14.0, 20.0, medium_family()),
            (
                MANAGE_PERIOD_TABLES_SUB,
                12.0,
                16.0,
                FontFamily::Proportional,
            ),
            (MANAGE_EXPORT, 14.0, 20.0, medium_family()),
            (MANAGE_EXPORT_SUB, 12.0, 16.0, FontFamily::Proportional),
        ];
        for pane in [single_pane(), dual_right_pane()] {
            let shapes = render(pane, "金像课表");
            for (text, size, line, family) in &expected {
                let format =
                    text_format_of(&shapes, text).unwrap_or_else(|| panic!("缺文本 {text}"));
                assert_eq!(format.font_id.size, *size, "{text} 字号");
                assert_eq!(format.font_id.family, *family, "{text} 字族");
                assert_eq!(format.line_height, Some(*line), "{text} 行高");
            }
        }
    }

    /// 查看全部: ManagementPage.kt:92-143 与当前课表文字列同处一个 Row(verticalAlignment
    /// Top); 经典分支 TextButton padding(top 4, end 8)、heightIn(min 48); 按钮本体是
    /// GlassButtons.kt:324-336 的 MaterialTextButton(contentPaddingFor(MinHeight) 水平 16,
    /// 最小宽 58)。文字列 :100-105 weight(1f)、padding 16、spacedBy 8。
    /// 不变量: 管理页永远只有 5 张卡; 查看全部永远在当前课表卡内, 按钮右缘永远是卡右缘减 8、
    /// 顶缘是卡顶加 4、高 48, 文字在按钮内居中; 当前课表标签永远在卡左上各内缩 16,
    /// 三行文字每次间隔 8。
    #[test]
    fn manage_view_all_is_inline_text_button_of_current_card() {
        let scheme = light_scheme();
        for pane in [single_pane(), dual_right_pane()] {
            let shapes = render(pane, "金像课表");
            assert_eq!(
                filled_rects(&shapes, scheme.surface_container).len(),
                5,
                "查看全部不应单独成卡"
            );
            let current = card_of(&shapes, "当前课表");
            let view_all = text_rect(&shapes, "查看全部").expect("查看全部");
            assert!(
                current.contains_rect(view_all),
                "查看全部应在当前课表卡内: 卡 {current:?} 文字 {view_all:?}"
            );
            let button_w = (view_all.width() + 32.0).max(58.0);
            let button_center_x = current.right() - 8.0 - button_w / 2.0;
            assert!(
                (view_all.center().x - button_center_x).abs() < 0.5,
                "查看全部水平位置: 文字 {view_all:?} 期望中心 {button_center_x}"
            );
            assert!(
                (view_all.center().y - (current.top() + 4.0 + 24.0)).abs() < 0.5,
                "查看全部垂直位置: 卡 {current:?} 文字 {view_all:?}"
            );
            let label = text_rect(&shapes, "当前课表").expect("当前课表");
            assert!(
                (label.left() - (current.left() + 16.0)).abs() < 0.5
                    && (label.top() - (current.top() + 16.0)).abs() < 0.5,
                "当前课表标签内缩: 卡 {current:?} 标签 {label:?}"
            );
            let name = text_rect(&shapes, "金像课表").expect("表名");
            assert!(
                (name.top() - label.bottom() - 8.0).abs() < 0.5,
                "文字列间隔 8: {label:?} {name:?}"
            );
        }
    }

    /// 操作卡间距: ManagementPage.kt:147 Column(spacedBy(SleepyTheme.Spacing.sm)),
    /// Theme.kt:411 sm = 12。
    /// 不变量: 相邻两张操作卡的竖向间距永远是 12; 当前课表卡到第一张操作卡永远是外层 16。
    #[test]
    fn manage_action_cards_are_spaced_by_spacing_sm() {
        for pane in [single_pane(), dual_right_pane()] {
            let shapes = render(pane, "金像课表");
            let actions: Vec<Rect> = ACTION_TITLES.iter().map(|t| card_of(&shapes, t)).collect();
            for pair in actions.windows(2) {
                assert!(
                    (pair[1].top() - pair[0].bottom() - 12.0).abs() < 0.5,
                    "操作卡间距应为 12: {:?} {:?}",
                    pair[0],
                    pair[1]
                );
            }
            let current = card_of(&shapes, "当前课表");
            assert!(
                (actions[0].top() - current.bottom() - 16.0).abs() < 0.5,
                "当前课表卡到第一张操作卡应为 16: {current:?} {:?}",
                actions[0]
            );
        }
    }

    /// 操作卡经典分支: ManagementPage.kt:188-220 Row(fillMaxWidth, padding 水平 16 垂直 16,
    /// CenterVertically); 前导 44dp 的 shapes.medium(Theme.kt:343 为 12)primaryContainer 盒,
    /// 盒内 22dp onPrimaryContainer 图标, 图标取 :149、:155、:161、:167 的 Outlined
    /// FileUpload、Add、Schedule、Share; 文字列 weight(1f).padding(start 14), 标题与副标题
    /// 之间 Spacer 2。
    /// 不变量: 每张操作卡的前导盒永远 44 见方、左缘是卡左缘加 16、与卡垂直居中; 盒内图标永远
    /// 是该卡在安卓声明的 Outlined 图标并 22 见方居中; 文字列左缘永远是盒右缘加 14, 标题与
    /// 副标题间距永远 2, 文字块与盒垂直居中。
    #[test]
    fn manage_action_cards_have_classic_leading_icon_box() {
        use sleepy_app::render::icons::{
            icon_mesh, ADD_OUTLINED, FILE_UPLOAD_OUTLINED, SCHEDULE_OUTLINED, SHARE_OUTLINED,
        };
        let scheme = light_scheme();
        let cases = [
            (
                MANAGE_ADD_TABLE,
                MANAGE_ADD_TABLE_SUB,
                &FILE_UPLOAD_OUTLINED,
            ),
            (MANAGE_MANUAL_ADD, MANAGE_MANUAL_ADD_SUB, &ADD_OUTLINED),
            (
                MANAGE_PERIOD_TABLES,
                MANAGE_PERIOD_TABLES_SUB,
                &SCHEDULE_OUTLINED,
            ),
            (MANAGE_EXPORT, MANAGE_EXPORT_SUB, &SHARE_OUTLINED),
        ];
        for pane in [single_pane(), dual_right_pane()] {
            let shapes = render(pane, "金像课表");
            let boxes = rect_shapes(&shapes, scheme.primary_container);
            for (title, sub, icon) in cases {
                let card = card_of(&shapes, title);
                let leading = boxes
                    .iter()
                    .find(|b| card.contains_rect(b.rect))
                    .unwrap_or_else(|| panic!("{title} 缺前导盒"));
                let b = leading.rect;
                assert!(
                    (b.width() - 44.0).abs() < 0.01 && (b.height() - 44.0).abs() < 0.01,
                    "{title} 前导盒应 44 见方: {b:?}"
                );
                assert!(
                    (b.left() - (card.left() + 16.0)).abs() < 0.5,
                    "{title} 盒左缘"
                );
                assert!(
                    (b.center().y - card.center().y).abs() < 0.5,
                    "{title} 盒垂直居中"
                );
                assert_eq!(
                    leading.corner_radius,
                    egui::CornerRadius::same(12),
                    "{title} 盒圆角"
                );
                let expected = icon_mesh(
                    icon,
                    Rect::from_center_size(b.center(), vec2(22.0, 22.0)),
                    scheme.on_primary_container,
                );
                assert!(has_mesh_like(&shapes, &expected), "{title} 前导图标不符");
                let title_rect = text_rect(&shapes, title).expect("标题");
                let sub_rect = text_rect(&shapes, sub).expect("副标题");
                assert!(
                    (title_rect.left() - (b.right() + 14.0)).abs() < 0.5,
                    "{title} 文字列左缘: 盒 {b:?} 标题 {title_rect:?}"
                );
                assert!(
                    (sub_rect.top() - title_rect.bottom() - 2.0).abs() < 0.5,
                    "{title} 标题与副标题间距 2"
                );
                let block_center = (title_rect.top() + sub_rect.bottom()) / 2.0;
                assert!(
                    (block_center - b.center().y).abs() < 0.5,
                    "{title} 文字块应与盒垂直居中"
                );
            }
        }
    }

    // ---- 液态玻璃分支, 依据安卓 ManagementPage.kt 的 isLiquidGlass 分支 ----

    fn render_styled(pane: Rect, table_name: &str, ui_style: UiStyle) -> Vec<ClippedShape> {
        let scheme = light_scheme();
        let t = table(table_name);
        run_in_pane(pane, |ui| {
            show_manage_tab_styled(ui, &scheme, Some(&t), 15, 10, ui_style);
        })
    }

    /// 液态玻璃分支: ManagementPage.kt:66-67 isLiquidGlass = LocalUiStyle.current ==
    /// UiStyle.LiquidGlass, 卡形取 FlClashGlassShape(26f), 桌面按圆角 26 画(同课程卡);
    /// :129-130 查看全部 padding(top = 8, end = 8)、heightIn(min = 44); :149、:155、:161、:167
    /// 四张操作卡的图标取 Rounded。ManageCard(:186-229): heightIn(min = 68)、padding(水平 16,
    /// 垂直 14)、CenterVertically; 前导是 24dp、着色 primary 的裸图标, 没有底盒; 文字列
    /// weight(1f).padding(start = 14); 其后 Spacer 8 加 20dp 的
    /// AutoMirrored.Filled.KeyboardArrowRight, 着色 onSurfaceVariant 透明度 0.55。
    ///
    /// 不变量(单栏与双栏右栏): 五张卡的圆角液态玻璃永远是 26, 经典永远是 16; 液态玻璃下没有
    /// primaryContainer 底盒; 查看全部的文字中心永远在卡顶加 8 再加 22 处, 水平位置同经典; 每张
    /// 操作卡的前导永远是该卡的 Rounded 图标, 24 见方, 左缘是卡左缘加 16, 与卡垂直居中, 着色
    /// primary; 行尾箭头永远 20 见方, 右缘是卡右缘减 16, 与卡垂直居中; 文字列左缘永远是卡左缘
    /// 加 54(16 + 24 + 14); 卡高永远是 68 与文字块高加 28 里较大的那个, 文字块与卡垂直居中。
    #[test]
    fn liquid_glass_manage_page_follows_glass_branch() {
        use sleepy_app::render::icons::{
            icon_mesh, ADD_ROUNDED, FILE_UPLOAD_ROUNDED, KEYBOARD_ARROW_RIGHT_FILLED,
            SCHEDULE_ROUNDED, SHARE_ROUNDED,
        };
        use sleepy_app::render::theme::with_alpha;
        let scheme = light_scheme();
        let cases = [
            (MANAGE_ADD_TABLE, MANAGE_ADD_TABLE_SUB, &FILE_UPLOAD_ROUNDED),
            (MANAGE_MANUAL_ADD, MANAGE_MANUAL_ADD_SUB, &ADD_ROUNDED),
            (
                MANAGE_PERIOD_TABLES,
                MANAGE_PERIOD_TABLES_SUB,
                &SCHEDULE_ROUNDED,
            ),
            (MANAGE_EXPORT, MANAGE_EXPORT_SUB, &SHARE_ROUNDED),
        ];
        let arrow_tint = with_alpha(scheme.on_surface_variant, 0.55);
        let mut misses = Vec::new();
        for (pane_name, pane) in [("单栏", single_pane()), ("双栏右栏", dual_right_pane())] {
            for (ui_style, corner) in [(UiStyle::Classic, 16), (UiStyle::LiquidGlass, 26)] {
                let shapes = render_styled(pane, "金像课表", ui_style);
                let cards = rect_shapes(&shapes, scheme.surface_container);
                assert_eq!(cards.len(), 5, "{pane_name} {ui_style:?} 应有五张卡");
                for card in &cards {
                    if card.corner_radius != egui::CornerRadius::same(corner) {
                        misses.push(format!(
                            "{pane_name} {ui_style:?} 卡 {:?} 圆角 {:?}, 应为 {corner}",
                            card.rect, card.corner_radius
                        ));
                    }
                }
            }
            let shapes = render_styled(pane, "金像课表", UiStyle::LiquidGlass);
            let boxes = rect_shapes(&shapes, scheme.primary_container);
            if !boxes.is_empty() {
                misses.push(format!(
                    "{pane_name} 液态玻璃不应画 primaryContainer 底盒, 画了 {} 个",
                    boxes.len()
                ));
            }
            let current = card_of(&shapes, "当前课表");
            let view_all = text_rect(&shapes, "查看全部").expect("查看全部");
            let button_w = (view_all.width() + 32.0).max(58.0);
            let want = pos2(
                current.right() - 8.0 - button_w / 2.0,
                current.top() + 8.0 + 22.0,
            );
            if (view_all.center() - want).length() >= 0.5 {
                misses.push(format!(
                    "{pane_name} 查看全部文字中心 {:?}, 应为 {want:?}",
                    view_all.center()
                ));
            }
            for (title, sub, icon) in cases {
                let card = card_of(&shapes, title);
                let title_rect = text_rect(&shapes, title).expect("标题");
                let sub_rect = text_rect(&shapes, sub).expect("副标题");
                let want_h = (sub_rect.bottom() - title_rect.top() + 28.0).max(68.0);
                if (card.height() - want_h).abs() >= 0.5 {
                    misses.push(format!(
                        "{pane_name} {title} 卡高 {}, 应为 {want_h}",
                        card.height()
                    ));
                }
                let block_center = (title_rect.top() + sub_rect.bottom()) / 2.0;
                if (block_center - card.center().y).abs() >= 0.5 {
                    misses.push(format!(
                        "{pane_name} {title} 文字块中线 {block_center}, 应为卡中线 {}",
                        card.center().y
                    ));
                }
                if (title_rect.left() - (card.left() + 54.0)).abs() >= 0.5 {
                    misses.push(format!(
                        "{pane_name} {title} 文字列左缘 {}, 应为卡左缘加 54 即 {}",
                        title_rect.left(),
                        card.left() + 54.0
                    ));
                }
                let leading = Rect::from_min_size(
                    pos2(card.left() + 16.0, card.center().y - 12.0),
                    vec2(24.0, 24.0),
                );
                if !has_mesh_like(&shapes, &icon_mesh(icon, leading, scheme.primary)) {
                    misses.push(format!(
                        "{pane_name} {title} 前导应是 Rounded 图标, 画在 {leading:?}, 着色 primary"
                    ));
                }
                let arrow = Rect::from_min_size(
                    pos2(card.right() - 16.0 - 20.0, card.center().y - 10.0),
                    vec2(20.0, 20.0),
                );
                if !has_mesh_like(
                    &shapes,
                    &icon_mesh(&KEYBOARD_ARROW_RIGHT_FILLED, arrow, arrow_tint),
                ) {
                    misses.push(format!(
                        "{pane_name} {title} 行尾应有右箭头, 画在 {arrow:?}, 着色 onSurfaceVariant 透明度 0.55"
                    ));
                }
            }
        }
        assert!(
            misses.is_empty(),
            "管理页液态玻璃分支:\n{}",
            misses.join("\n")
        );
    }
}

// ==================== 今日页课程卡宽度与分段标题 ====================

mod today_page {
    use super::*;
    use chrono::NaiveDate;
    use sleepy_app::render::pages::{show_today_page, TodayContainer};
    use sleepy_app::render::strings::resolve_string;
    use sleepy_app::render::theme::with_alpha;
    use sleepy_app::screens::today::model::{
        build_today_view_model, section_title, TodayInput, TodayViewModel,
    };
    use sleepy_app::theme::mode::alpha::HAIRLINE;
    use sleepy_app::theme::palette::light_scheme;
    use sleepy_core::model::{Course, TimeTable};

    /// 课色固定, 卡片按这一底色从形状里取出。
    const COURSE_ARGB: u32 = 0xFF30_3F9F;
    const SHORT_NAME: &str = "数学";
    const LONG_NAME: &str = "海洋科学导论与海洋技术综合实验实践";

    fn course(id: i64, start_node: i32, name: &str) -> Course {
        Course {
            id,
            day: 1,
            start_node,
            step: 2,
            start_week: 1,
            end_week: 20,
            course_name: name.to_owned(),
            teacher: "张三".to_owned(),
            room: "A101".to_owned(),
            ..Course::default()
        }
    }

    /// 2026-12-07 是周一, 学期第 14 周(与 render_today_name_wrap.rs 同一夹具)。
    fn model(courses: Vec<Course>) -> TodayViewModel {
        build_today_view_model(&TodayInput {
            today: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            current_table: Some(TimeTable {
                id: 1,
                name: "大三上".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                ..TimeTable::default()
            }),
            current_week: 14,
            courses,
            time_json: Some(sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned()),
            ..TodayInput::default()
        })
    }

    /// 07:00 渲染, 早于第一节, 没有进行中描边; 返回整页输出形状。
    fn render_shapes(
        pane: Rect,
        container: TodayContainer,
        m: &TodayViewModel,
    ) -> Vec<ClippedShape> {
        let scheme = light_scheme();
        let now = NaiveDate::from_ymd_opt(2026, 12, 7)
            .unwrap()
            .and_hms_opt(7, 0, 0)
            .unwrap();
        run_in_pane(pane, |ui| {
            show_today_page(ui, &scheme, m, now, false, container, |_| COURSE_ARGB);
        })
    }

    /// 全部课程卡矩形(按固定课色底色取出)。
    fn render_cards(pane: Rect, container: TodayContainer, m: &TodayViewModel) -> Vec<Rect> {
        filled_rects(
            &render_shapes(pane, container, m),
            egui::Color32::from_rgb(0x30, 0x3F, 0x9F),
        )
    }

    /// 单栏今日页(金像视口 412 宽)与双栏右栏(562 宽)两种容器。
    fn panes() -> [(Rect, TodayContainer); 2] {
        [
            (single_pane(), TodayContainer::FullPage { nav_extra: 0.0 }),
            (dual_right_pane(), TodayContainer::Compact),
        ]
    }

    /// TodayScreen.kt:583-589 TodayCourseCard 根 Row 用 Modifier.fillMaxWidth(),
    /// :614 课名列 Column(Modifier.weight(1f)); 单栏外层 :115-122 LazyColumn
    /// contentPadding 16, 双栏右栏 CompactTodayPane :271-276 水平 16, 同一个卡片组件。
    /// 不变量: 每张卡左缘永远是容器左缘加 16, 右缘永远是容器右缘减 16,
    /// 卡宽每次都不随课名长短变化。
    #[test]
    fn today_cards_fill_container_width_minus_32_regardless_of_name() {
        for (pane, container) in panes() {
            let m = model(vec![course(1, 1, SHORT_NAME), course(2, 3, LONG_NAME)]);
            assert!(
                m.rows.iter().all(|r| r.lane_count <= 1),
                "夹具应没有冲突分栏"
            );
            let cards = render_cards(pane, container, &m);
            assert_eq!(cards.len(), 2, "两门课应画两张卡: {cards:?}");
            for card in cards {
                assert!(
                    (card.left() - (pane.left() + 16.0)).abs() < 0.5
                        && (card.right() - (pane.right() - 16.0)).abs() < 0.5,
                    "卡应占满列宽: 容器 {pane:?} {container:?} 卡 {card:?}"
                );
            }
        }
    }

    /// 冲突分栏: TodayScreen.kt:169-172(双栏右栏 :314-320 同构)是
    /// Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(laneGap = 6.dp)),
    /// 第二栏起先放一条 0.5dp 细竖线(:175-185, 右栏 :326-327), 每栏是
    /// Column(Modifier.weight(1f))(:187-188, 右栏 :335), 栏内仍是 fillMaxWidth 的
    /// TodayCourseCard。
    /// 不变量: 冲突行里每张卡宽永远等于所在栏宽, 同一行各栏等宽; 第一栏卡左缘永远是
    /// 容器左缘加 16, 最后一栏卡右缘永远是容器右缘减 16; 相邻两栏卡的间距永远是
    /// 6 + 0.5 + 6; 卡宽不随课名长短变化。
    #[test]
    fn today_conflict_lane_cards_fill_lane_width_regardless_of_name() {
        for (pane, container) in panes() {
            let m = model(vec![course(1, 1, SHORT_NAME), course(2, 1, LONG_NAME)]);
            assert!(m.rows.iter().any(|r| r.lane_count == 2), "夹具应是两栏冲突");
            let mut cards = render_cards(pane, container, &m);
            cards.sort_by(|a, b| a.left().total_cmp(&b.left()));
            assert_eq!(cards.len(), 2, "两栏应画两张卡: {cards:?}");
            assert!(
                (cards[0].left() - (pane.left() + 16.0)).abs() < 0.5,
                "第一栏卡左缘应为容器左缘加 16: 容器 {pane:?} 卡 {cards:?}"
            );
            assert!(
                (cards[1].right() - (pane.right() - 16.0)).abs() < 0.5,
                "最后一栏卡右缘应为容器右缘减 16: 容器 {pane:?} {container:?} 卡 {cards:?}"
            );
            assert!(
                (cards[1].left() - cards[0].right() - 12.5).abs() < 0.5,
                "相邻两栏卡间距应为 6 + 0.5 + 6: 容器 {pane:?} {container:?} 卡 {cards:?}"
            );
            assert!(
                (cards[0].width() - cards[1].width()).abs() < 0.5,
                "两栏卡宽应相等且等于栏宽: 容器 {pane:?} {container:?} 卡 {cards:?}"
            );
        }
    }

    /// 冲突分栏的纵向: TodayScreen.kt:170-173(双栏右栏 :318-321)的
    /// Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min), spacedBy(laneGap)) 没写
    /// verticalAlignment, 取默认 Alignment.Top, 各栏 Column 顶对齐行顶; 行高取
    /// IntrinsicSize.Min, 即最高那栏的高; 栏间 0.5dp 竖线 fillMaxHeight(:177-184, 右栏
    /// :324-331)撑满整行。
    /// 不变量(单栏与双栏右栏): 冲突行里每栏首卡的顶边永远等于行顶, 也就是同一位置不冲突卡的
    /// 顶边(对照夹具只留第一门课, 它独占这一行); 栏间竖线的顶边永远等于行顶, 高永远等于整行
    /// 高(最高那栏的底边减行顶)。夹具两栏一短一长, 长课名折行, 第二栏更高。
    #[test]
    fn today_conflict_lanes_align_top_and_divider_spans_row() {
        let scheme = light_scheme();
        let divider_color = with_alpha(scheme.on_surface, HAIRLINE);
        let card_color = egui::Color32::from_rgb(0x30, 0x3F, 0x9F);
        let mut misses = Vec::new();
        for (pane, container) in panes() {
            let conflict = model(vec![course(1, 1, SHORT_NAME), course(2, 1, LONG_NAME)]);
            assert!(
                conflict.rows.iter().any(|r| r.lane_count == 2),
                "夹具应是两栏冲突"
            );
            let alone = model(vec![course(1, 1, SHORT_NAME)]);
            assert!(
                alone.rows.iter().all(|r| r.lane_count <= 1),
                "对照夹具应没有冲突分栏"
            );
            let reference = render_cards(pane, container, &alone);
            assert_eq!(reference.len(), 1, "对照夹具画一张卡: {reference:?}");
            let row_top = reference[0].top();

            let shapes = render_shapes(pane, container, &conflict);
            let mut cards = filled_rects(&shapes, card_color);
            cards.sort_by(|a, b| a.left().total_cmp(&b.left()));
            assert_eq!(cards.len(), 2, "两栏应画两张卡: {cards:?}");
            for (lane, card) in cards.iter().enumerate() {
                if (card.top() - row_top).abs() >= 0.01 {
                    misses.push(format!(
                        "{container:?} 第 {} 栏首卡顶 {}, 应为行顶 {row_top}(同位置不冲突卡的顶)",
                        lane + 1,
                        card.top()
                    ));
                }
            }
            let row_bottom = cards.iter().map(|c| c.bottom()).fold(f32::MIN, f32::max);
            let dividers: Vec<Rect> = filled_rects(&shapes, divider_color)
                .into_iter()
                .filter(|r| (r.width() - 0.5).abs() < 0.01)
                .collect();
            assert_eq!(
                dividers.len(),
                1,
                "{container:?} 两栏之间一条竖线: {dividers:?}"
            );
            let divider = dividers[0];
            if (divider.top() - row_top).abs() >= 0.01
                || (divider.bottom() - row_bottom).abs() >= 0.01
            {
                misses.push(format!(
                    "{container:?} 竖线 {divider:?}, 应从行顶 {row_top} 画到最高那栏底 {row_bottom}"
                ));
            }
        }
        assert!(
            misses.is_empty(),
            "冲突分栏应顶对齐行顶, 竖线撑满整行:\n{}",
            misses.join("\n")
        );
    }

    /// 冲突分栏的栏内: TodayScreen.kt:187-190(双栏右栏 :334-337)每栏是
    /// Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)),
    /// 同一栏的 TodayCourseCard 从上往下排, 相邻两张之间隔 6dp。冲突行整体是外层的一个
    /// 条目: 单栏是 LazyColumn 的 item(:168), 外层 spacedBy(16.dp)(:122); 双栏右栏是
    /// CompactTodayPane 外层 Column 的子项, 外层 spacedBy(12.dp)(:276)。
    /// 不变量(单栏与双栏右栏): 同一栏相邻两张卡, 下一张的顶边永远等于上一张的底边加 6;
    /// 冲突行之后那张不冲突卡的顶边永远等于冲突行底边(最高那栏的底)加外层条间距,
    /// 单栏 16, 双栏右栏 12, 不随栏内卡距变化。
    /// 夹具: 第一门课占 1 到 4 节, 第二、三门各占 1 到 2 节与 3 到 4 节, 与第一门都重叠、
    /// 彼此首尾相接不重叠, 于是分成两栏, 其中一栏放两张卡; 第四门占 5 到 6 节, 不与前三门
    /// 重叠, 独占冲突行下面那一行。
    #[test]
    fn today_conflict_lane_cards_stack_6_apart_and_row_keeps_outer_gap() {
        let card_color = egui::Color32::from_rgb(0x30, 0x3F, 0x9F);
        let mut misses = Vec::new();
        for (pane, container) in panes() {
            let outer_gap = match container {
                TodayContainer::FullPage { .. } => 16.0,
                TodayContainer::Compact => 12.0,
            };
            let m = model(vec![
                Course {
                    step: 4,
                    ..course(1, 1, SHORT_NAME)
                },
                course(2, 1, SHORT_NAME),
                course(3, 3, SHORT_NAME),
                course(4, 5, SHORT_NAME),
            ]);
            let conflict = m
                .rows
                .iter()
                .find(|r| r.lane_count == 2)
                .expect("夹具应有一行两栏冲突");
            let mut per_lane = [0usize; 2];
            for lane in conflict.lane_of.values() {
                per_lane[*lane as usize] += 1;
            }
            per_lane.sort_unstable();
            assert_eq!(
                per_lane,
                [1, 2],
                "夹具应是一栏一张卡、一栏两张卡: {:?}",
                conflict.lane_of
            );
            assert!(
                m.rows
                    .iter()
                    .any(|r| r.lane_count <= 1 && r.courses.iter().any(|c| c.id == 4)),
                "第四门课应独占冲突行下面那一行"
            );

            let cards = filled_rects(&render_shapes(pane, container, &m), card_color);
            assert_eq!(cards.len(), 4, "{container:?} 四门课应画四张卡: {cards:?}");
            let full_width = pane.width() - 32.0;
            let (lane_cards, alone): (Vec<Rect>, Vec<Rect>) = cards
                .into_iter()
                .partition(|c| c.width() < full_width - 0.5);
            assert_eq!(
                lane_cards.len(),
                3,
                "{container:?} 冲突行应有三张卡: {lane_cards:?}"
            );
            assert_eq!(
                alone.len(),
                1,
                "{container:?} 不冲突的那张卡应占满列宽: {alone:?}"
            );
            let first_left = lane_cards.iter().map(|c| c.left()).fold(f32::MAX, f32::min);
            let (first_lane, second_lane): (Vec<Rect>, Vec<Rect>) = lane_cards
                .iter()
                .copied()
                .partition(|c| (c.left() - first_left).abs() < 0.5);
            let mut stacked = if first_lane.len() == 2 {
                first_lane
            } else {
                second_lane
            };
            assert_eq!(
                stacked.len(),
                2,
                "{container:?} 应有一栏放两张卡: {lane_cards:?}"
            );
            stacked.sort_by(|a, b| a.top().total_cmp(&b.top()));
            let lane_gap = stacked[1].top() - stacked[0].bottom();
            if (lane_gap - 6.0).abs() >= 0.01 {
                misses.push(format!(
                    "{container:?} 同一栏相邻两卡间距 {lane_gap}, 应为 6: {stacked:?}"
                ));
            }
            let row_bottom = lane_cards
                .iter()
                .map(|c| c.bottom())
                .fold(f32::MIN, f32::max);
            let next_gap = alone[0].top() - row_bottom;
            if (next_gap - outer_gap).abs() >= 0.01 {
                misses.push(format!(
                    "{container:?} 冲突行底 {row_bottom} 到下一张卡顶 {} 的间距 {next_gap}, 应为外层条间距 {outer_gap}",
                    alone[0].top()
                ));
            }
        }
        assert!(
            misses.is_empty(),
            "同一栏相邻两卡应隔 6, 冲突行外的条间距应不变:\n{}",
            misses.join("\n")
        );
    }

    // ---------- 今日页分段标题 ----------

    /// TodayScreen.kt:149-151(双栏右栏 CompactTodayPane :298-301 同构)SectionHead 的标题是
    /// stringResource(if (showingNearestBusyDay) R.string.schedule_nearest_busy_day
    /// else R.string.widget_today_label)(:150, 右栏 :299)。金像夹具语言 zh-CN(targets.rs:733),
    /// 解析到 values-zh-rCN: strings.xml:3 widget_today_label 为「今日课程」, :52
    /// schedule_nearest_busy_day 为「最近有课的一天」。带尺寸后缀的那条只在 values 默认目录
    /// (values/strings.xml:8), 是设备语言没有对应资源目录时的回退。
    /// 不变量: 分段标题永远由这两个资源键经 render::strings 单点解析, 只随「最近有课日」状态
    /// 变化, 永远不带「 · 」尺寸后缀。修复前不在最近有课日时返回默认目录的回退文案。
    #[test]
    fn today_section_title_resolves_zh_cn_resource_keys() {
        let mut m = model(vec![course(1, 1, SHORT_NAME)]);
        assert!(!m.showing_nearest_busy_day, "夹具应是今天");
        let today = section_title(&m);
        assert_eq!(today, resolve_string("widget_today_label"));
        assert_eq!(today, "今日课程");
        assert!(!today.contains(" · "), "标题不应带尺寸后缀: {today}");
        m.showing_nearest_busy_day = true;
        let nearest = section_title(&m);
        assert_eq!(nearest, resolve_string("schedule_nearest_busy_day"));
        assert_eq!(nearest, "最近有课的一天");
    }

    /// 画面: 单栏与双栏右栏都把分段标题画成资源表文案, 右侧仍是 n_periods(:151)「2 节课」。
    /// 不变量: 两种容器画出的标题永远相同, 都等于 widget_today_label 的 zh-CN 文案;
    /// 修复前两种容器画的都是默认目录的回退文案。
    #[test]
    fn today_page_draws_resource_section_title_in_both_panes() {
        let m = model(vec![course(1, 1, SHORT_NAME), course(2, 3, LONG_NAME)]);
        let title = resolve_string("widget_today_label");
        for (pane, container) in panes() {
            let shapes = render_shapes(pane, container, &m);
            assert!(
                text_rect(&shapes, &title).is_some(),
                "{container:?} 应画出分段标题「{title}」"
            );
            assert!(
                text_rect(&shapes, "今日课程 · 大").is_none(),
                "{container:?} 不应画出 values 默认目录的回退文案"
            );
            assert!(
                text_rect(&shapes, "2 节课").is_some(),
                "{container:?} 分段标题右侧应是「2 节课」"
            );
        }
    }

    /// 源码扫描: 今日页模型不再内联 values 默认目录的回退文案(values/strings.xml:8)。
    #[test]
    fn today_model_source_does_not_inline_fallback_directory_label() {
        let src = include_str!("../src/screens/today/model.rs");
        assert!(
            !src.contains("今日课程 · 大"),
            "screens/today/model.rs 不应内联 values 默认目录的回退文案"
        );
    }
}

// ==================== 我的页入口图标 ====================

mod mine_page {
    use super::*;
    use sleepy_app::render::icons::{self as ic, icon_mesh, Icon};
    use sleepy_app::render::settings::{
        mine_separator_color, show_about_page, show_mine_page, show_settings_icon_row,
        show_settings_list_row, show_settings_row, AboutUpdateUi,
    };
    use sleepy_app::render::strings::resolve_string;
    use sleepy_app::screens::mine::model::{build_mine_view_model, MineCourse, MineInput};
    use sleepy_app::screens::mine::settings::layout::SettingsStyle;
    use sleepy_app::theme::fonts::medium_family;
    use sleepy_app::theme::palette::{light_scheme, WakeUpColorScheme};

    const CLASSIC: SettingsStyle = SettingsStyle::resolve(false, false);
    const GLASS_NO_HOST: SettingsStyle = SettingsStyle::resolve(true, false);
    const GLASMIO: SettingsStyle = SettingsStyle::resolve(true, true);

    /// MineScreen.kt 各入口声明的图标, 页面自上而下: :167 外观与主题 Palette、:174 课表设置
    /// ViewWeek、:191 提醒 Notifications、:198 节假日与调休 DateRange、:203 小组件 Widgets、
    /// :219 通用 Tune、:226 备份与恢复 SaveAlt、:238 关于 Info; isLiquidGlass 取 Filled, 否则 Outlined。
    fn android_entry_icons(liquid_glass: bool) -> [&'static Icon; 8] {
        if liquid_glass {
            [
                &ic::PALETTE_FILLED,
                &ic::VIEW_WEEK_FILLED,
                &ic::NOTIFICATIONS_FILLED,
                &ic::DATE_RANGE_FILLED,
                &ic::WIDGETS_FILLED,
                &ic::TUNE_FILLED,
                &ic::SAVE_ALT_FILLED,
                &ic::INFO_FILLED,
            ]
        } else {
            [
                &ic::PALETTE_OUTLINED,
                &ic::VIEW_WEEK_OUTLINED,
                &ic::NOTIFICATIONS_OUTLINED,
                &ic::DATE_RANGE_OUTLINED,
                &ic::WIDGETS_OUTLINED,
                &ic::TUNE_OUTLINED,
                &ic::SAVE_ALT_OUTLINED,
                &ic::INFO_OUTLINED,
            ]
        }
    }

    /// 412 宽单栏里画整页我的页(高度放足, 八个入口都在容器内)。
    fn render_mine(scheme: &WakeUpColorScheme, style: SettingsStyle) -> Vec<ClippedShape> {
        let view = build_mine_view_model(&MineInput {
            liquid_glass: style.liquid_glass,
            ..MineInput::default()
        });
        let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(412.0, 1180.0));
        run_in_pane(pane, |ui| {
            let _ = show_mine_page(ui, scheme, style, &view);
        })
    }

    /// icon 画在 size 见方格子里的全部位置(返回格子中心): 顶点数、首顶点颜色与包围盒尺寸
    /// 都和参照网格一致才算, 与位置无关。
    fn icon_centers(
        shapes: &[ClippedShape],
        icon: &Icon,
        size: f32,
        tint: egui::Color32,
    ) -> Vec<egui::Pos2> {
        let cell = Rect::from_min_size(pos2(0.0, 0.0), vec2(size, size));
        let probe = icon_mesh(icon, cell, tint);
        let want = probe.calc_bounds();
        shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::Mesh(m)
                    if m.vertices.len() == probe.vertices.len()
                        && m.vertices.first().map(|v| v.color)
                            == probe.vertices.first().map(|v| v.color) =>
                {
                    let got = m.calc_bounds();
                    ((got.size() - want.size()).length() < 0.01)
                        .then(|| got.min - want.min.to_vec2() + cell.center().to_vec2())
                }
                _ => None,
            })
            .collect()
    }

    /// 盒装前导: MineScreen.kt:336-349 非 isGlasmioSettings 时前导是 36dp、shapes.medium 的
    /// primaryContainer 盒, 盒内 20dp onPrimaryContainer 图标; 图标变体按 isLiquidGlass
    /// (:167-238), 所以液态玻璃而没有玻璃宿主时是盒装 Filled。
    /// 不变量: 八个入口自上而下, 每个盒中心永远画着该入口声明的图标; 修复前盒内是实心圆角方块。
    #[test]
    fn boxed_mine_entries_draw_declared_icon_centered_in_leading_box() {
        let scheme = light_scheme();
        for style in [CLASSIC, GLASS_NO_HOST] {
            let shapes = render_mine(&scheme, style);
            let mut boxes: Vec<Rect> = filled_rects(&shapes, scheme.primary_container)
                .into_iter()
                .filter(|r| (r.width() - 36.0).abs() < 0.01 && (r.height() - 36.0).abs() < 0.01)
                .collect();
            boxes.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
            assert_eq!(boxes.len(), 8, "{style:?} 八个入口各一个前导盒: {boxes:?}");
            for (b, icon) in boxes.iter().zip(android_entry_icons(style.liquid_glass)) {
                let centers = icon_centers(&shapes, icon, 20.0, scheme.on_primary_container);
                assert!(
                    centers.iter().any(|c| (*c - b.center()).length() < 0.01),
                    "{style:?} {} 应画在盒 {b:?} 中心, 实际 {centers:?}",
                    icon.name
                );
            }
        }
    }

    /// 裸图标前导: MineScreen.kt:328-334 isGlasmioSettings 时前导是 22dp primary 图标,
    /// 变体 Filled。不变量: 八个入口的图标各画一次, 自上而下顺序与安卓声明一致;
    /// 修复前是 primary 实心圆点。
    #[test]
    fn glasmio_mine_entries_draw_declared_filled_icon_bare() {
        let scheme = light_scheme();
        let shapes = render_mine(&scheme, GLASMIO);
        let mut last_y = f32::NEG_INFINITY;
        for icon in android_entry_icons(true) {
            let centers = icon_centers(&shapes, icon, 22.0, scheme.primary);
            assert_eq!(centers.len(), 1, "{} 应恰好画一次: {centers:?}", icon.name);
            assert!(centers[0].y > last_y, "{} 应在上一项之下", icon.name);
            last_y = centers[0].y;
        }
    }

    // ---------- 我的页 disclosure 箭头(与入口图标同一个行绘制函数) ----------

    /// 箭头着色。经典: SettingsLayout.kt:441 secondaryContentColor().copy(alpha = Alpha.inactive),
    /// secondaryContentColor 是 onSurfaceVariant(:127), Alpha.inactive 是 0.6(Theme.kt:395)。
    /// glasmio: :377 LocalGlassColors.tertiaryContent; 我的页各行都在 SettingsGroupedList 里,
    /// glasmio 时它提供 SettingsGlassColors(:167-168), 其中 tertiaryContent 为
    /// onSurfaceVariant.copy(alpha = .72f)(:148)。
    fn android_disclosure_tint(scheme: &WakeUpColorScheme, style: SettingsStyle) -> egui::Color32 {
        let alpha: f32 = if style.is_glasmio() { 0.72 } else { 0.6 };
        let c = scheme.on_surface_variant;
        egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (alpha * 255.0).round() as u8)
    }

    /// 箭头经典分支(非 isGlasmioSettings, 含液态玻璃而没有玻璃宿主): SettingsLayout.kt:437-444
    /// 画 Icons.AutoMirrored.Rounded.KeyboardArrowRight, 20dp; 行纵向居中(:408)。
    /// 不变量: 八个入口每行永远恰有一个 20dp 圆角箭头, 与该行前导盒在同一水平中线上, 八个箭头
    /// 右对齐在同一列, 且在前导盒右侧、卡片右缘(412 宽单栏为 396)之内; 修复前每行是一条 1px
    /// 竖线, 一个箭头图形都没有。同列断言防的是箭头逐行右移(曾实测经典 x 从 420 到 588)。
    /// 箭头到卡片右缘的距离由 mine_entry_rows_pad_like_android_settings_rows 锁。
    #[test]
    fn boxed_mine_entries_draw_rounded_keyboard_arrow_disclosure() {
        let scheme = light_scheme();
        for style in [CLASSIC, GLASS_NO_HOST] {
            let shapes = render_mine(&scheme, style);
            let mut boxes: Vec<Rect> = filled_rects(&shapes, scheme.primary_container)
                .into_iter()
                .filter(|r| (r.width() - 36.0).abs() < 0.01 && (r.height() - 36.0).abs() < 0.01)
                .collect();
            boxes.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
            let mut arrows = icon_centers(
                &shapes,
                &ic::KEYBOARD_ARROW_RIGHT_ROUNDED,
                20.0,
                android_disclosure_tint(&scheme, style),
            );
            arrows.sort_by(|a, b| a.y.total_cmp(&b.y));
            assert_eq!(arrows.len(), 8, "{style:?} 八个入口各一个箭头: {arrows:?}");
            assert_eq!(boxes.len(), 8, "{style:?} 前导盒: {boxes:?}");
            for (arrow, b) in arrows.iter().zip(&boxes) {
                assert!(
                    (arrow.y - b.center().y).abs() < 0.01,
                    "{style:?} 箭头 {arrow:?} 应与前导盒 {b:?} 同一中线"
                );
                assert!(
                    arrow.x > b.max.x,
                    "{style:?} 箭头 {arrow:?} 应在前导盒 {b:?} 右侧"
                );
                assert!(
                    (arrow.x - arrows[0].x).abs() < 0.01,
                    "{style:?} 箭头应右对齐同一列: {arrows:?}"
                );
                assert!(
                    arrow.x + 10.0 <= 396.0,
                    "{style:?} 箭头 {arrow:?} 应在卡片右缘 396 之内"
                );
            }
        }
    }

    /// 箭头 glasmio 分支: SettingsLayout.kt:368-381 在宽 8、最小高 22 的外框中心画 requiredSize
    /// 22 的 SF chevron.forward(17sp、字重 590)。桌面没有 SF 字形, 用同形的圆角
    /// KeyboardArrowRight 图形画满 22 见方代替, 尺寸与着色照安卓。
    /// 不变量: 八个入口每行永远恰有一个 22 见方箭头, 与该行裸图标在同一水平中线上, 且在裸图标
    /// 右侧, 八个箭头在同一列, 字形在卡片右缘(396)之内; 修复前每行是一条 1px 竖线。
    /// 同列的前提: 摘要传 detail, 行尾留白一律是安卓外层水平内边距 16(SettingsLayout.kt:482);
    /// 留白随描述变化(有描述 12、无描述 8)时箭头就不在同一列。
    #[test]
    fn glasmio_mine_entries_draw_chevron_disclosure_in_tertiary_content() {
        let scheme = light_scheme();
        let shapes = render_mine(&scheme, GLASMIO);
        let mut arrows = icon_centers(
            &shapes,
            &ic::KEYBOARD_ARROW_RIGHT_ROUNDED,
            22.0,
            android_disclosure_tint(&scheme, GLASMIO),
        );
        arrows.sort_by(|a, b| a.y.total_cmp(&b.y));
        assert_eq!(arrows.len(), 8, "八个入口各一个箭头: {arrows:?}");
        for (arrow, icon) in arrows.iter().zip(android_entry_icons(true)) {
            let lead = icon_centers(&shapes, icon, 22.0, scheme.primary);
            assert_eq!(lead.len(), 1, "{} 前导图标: {lead:?}", icon.name);
            assert!(
                (arrow.y - lead[0].y).abs() < 0.01,
                "{} 箭头 {arrow:?} 应与前导图标 {:?} 同一中线",
                icon.name,
                lead[0]
            );
            assert!(
                arrow.x > lead[0].x,
                "{} 箭头 {arrow:?} 应在前导图标右侧",
                icon.name
            );
            assert!(
                (arrow.x - arrows[0].x).abs() < 0.01,
                "{} 箭头应同一列: {arrows:?}",
                icon.name
            );
            assert!(
                arrow.x + 11.0 <= 396.0,
                "{} 箭头 {arrow:?} 应在卡片右缘 396 之内",
                icon.name
            );
        }
    }

    // ---------- 设置行不越出卡片 ----------

    /// 卡片左右边距: 页面 LazyColumn 的 contentPadding 左右为 SettingsLayout.pageInset 16
    /// (MineScreen.kt:121-123); 统计卡是 fillMaxWidth 的 Row(:262-264), 分组卡与关于卡里的
    /// SettingsListRow 也是 fillMaxWidth(SettingsLayout.kt:391、:398-400)。
    /// 不变量: 412 宽单栏里统计卡、三个分组卡和关于卡永远都是 x 16 到 396, 不随行数和风格变化;
    /// 设置行永远不比所在卡片宽。修复前 show_settings_icon_row 在占满剩余宽的 right_to_left
    /// 子区之后再留白, 每行比卡片宽 24, 卡片和后面各行逐个变宽。
    #[test]
    fn mine_cards_keep_page_inset_on_both_sides() {
        let scheme = light_scheme();
        for style in [CLASSIC, GLASS_NO_HOST, GLASMIO] {
            let shapes = render_mine(&scheme, style);
            let mut cards = filled_rects(&shapes, scheme.surface_container);
            cards.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
            assert_eq!(
                cards.len(),
                5,
                "{style:?} 统计卡、三个分组卡与关于卡: {cards:?}"
            );
            for card in &cards {
                assert!(
                    (card.min.x - 16.0).abs() < 0.01 && (card.max.x - 396.0).abs() < 0.01,
                    "{style:?} 卡片 {card:?} 应为 x 16 到 396: {cards:?}"
                );
            }
        }
    }

    // ---------- 统计卡 ----------

    /// 统计卡三列的数值与标签。数值取互不相同的 2、10、1, 便于按文字找到每一列。
    const STAT_VALUES: [&str; 3] = ["2", "10", "1"];
    const STAT_LABELS: [&str; 3] = ["课表数", "课程数", "作息表数"];

    /// 412 宽单栏里画整页我的页, 统计卡依次是课表 2、课程 10(去重后)、作息表 1。
    fn render_mine_stats(scheme: &WakeUpColorScheme, style: SettingsStyle) -> Vec<ClippedShape> {
        let view = build_mine_view_model(&MineInput {
            liquid_glass: style.liquid_glass,
            table_count: 2,
            courses: (0..10)
                .map(|i| MineCourse {
                    course_name: format!("课程{i}"),
                    group_id: i,
                })
                .collect(),
            period_table_count: 1,
            ..MineInput::default()
        });
        let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(412.0, 1180.0));
        run_in_pane(pane, |ui| {
            let _ = show_mine_page(ui, scheme, style, &view);
        })
    }

    /// 统计卡的两条 VerticalDivider(MineScreen.kt:272-284: height 36、width 1), 自左向右。
    fn stat_dividers(shapes: &[ClippedShape]) -> Vec<Rect> {
        let mut dividers: Vec<Rect> = shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::Rect(r)
                    if (r.rect.width() - 1.0).abs() < 0.01
                        && (r.rect.height() - 36.0).abs() < 0.01 =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .collect();
        dividers.sort_by(|a, b| a.min.x.total_cmp(&b.min.x));
        dividers
    }

    /// 统计卡: 包住第一列数值的那张 surfaceContainer 卡(MineScreen.kt:266)。
    fn stats_card(shapes: &[ClippedShape], scheme: &WakeUpColorScheme) -> Rect {
        let value = text_rect(shapes, STAT_VALUES[0]).expect("统计卡第一列数值");
        filled_rects(shapes, scheme.surface_container)
            .into_iter()
            .find(|r| r.contains_rect(value))
            .expect("包住数值的统计卡")
    }

    fn stat_texts(shapes: &[ClippedShape], style: SettingsStyle) -> (Vec<Rect>, Vec<Rect>) {
        let find =
            |t: &&str| text_rect(shapes, t).unwrap_or_else(|| panic!("{style:?} 统计卡缺文字 {t}"));
        (
            STAT_VALUES.iter().map(find).collect(),
            STAT_LABELS.iter().map(find).collect(),
        )
    }

    /// 统计卡纵向: MineScreen.kt:262-270 StatsCard 是 Row(verticalAlignment =
    /// Alignment.CenterVertically), padding(vertical = Spacing.md 16); 子项依次为 StatItem、
    /// VerticalDivider(36 高)、StatItem、VerticalDivider、StatItem(:271-285)。StatItem(:290-310)
    /// 是数值 headlineSmall 与标签 labelMedium 的 Column, spacedBy(Spacing.xxs 4),
    /// padding(horizontal = Spacing.sm 12, vertical = Spacing.xxs 4)(Theme.kt:409、:411、:412)。
    /// 不变量: 三列数值永远在同一水平线上, 三列标签也在同一水平线上; 每列(数值顶到标签底)与两条
    /// 分隔线永远以整行的垂直中线为中心; 卡高永远是上下内边距各 16 加最高子项的高。
    /// 修复前 ui.horizontal 边放边长, 第 2、3 列逐列下移(金像约 21 与 11 像素), 成阶梯状。
    #[test]
    fn mine_stats_items_and_dividers_share_row_center_line() {
        let scheme = light_scheme();
        for style in [CLASSIC, GLASS_NO_HOST, GLASMIO] {
            let shapes = render_mine_stats(&scheme, style);
            let (values, labels) = stat_texts(&shapes, style);
            let dividers = stat_dividers(&shapes);
            assert_eq!(
                dividers.len(),
                2,
                "{style:?} 统计卡两条分隔线: {dividers:?}"
            );
            let center = dividers[0].center().y;
            assert!(
                (dividers[1].center().y - center).abs() < 0.5,
                "{style:?} 两条分隔线应同一中线: {dividers:?}"
            );
            for (k, (v, l)) in values.iter().zip(&labels).enumerate() {
                assert!(
                    (v.center().y - values[0].center().y).abs() < 0.5,
                    "{style:?} 第 {} 列数值 {v:?} 应与第 1 列 {:?} 在同一水平线",
                    k + 1,
                    values[0]
                );
                assert!(
                    (l.center().y - labels[0].center().y).abs() < 0.5,
                    "{style:?} 第 {} 列标签 {l:?} 应与第 1 列 {:?} 在同一水平线",
                    k + 1,
                    labels[0]
                );
                let block = (v.min.y + l.max.y) / 2.0;
                assert!(
                    (block - center).abs() < 0.5,
                    "{style:?} 第 {} 列中线 {block} 应在整行中线 {center}",
                    k + 1
                );
            }
            let card = stats_card(&shapes, &scheme);
            let item_h = 4.0 + values[0].height() + 4.0 + labels[0].height() + 4.0;
            let want_h = 16.0 + item_h.max(36.0) + 16.0;
            assert!(
                (card.height() - want_h).abs() < 0.5,
                "{style:?} 统计卡高 {} 应为 {want_h}: {card:?}",
                card.height()
            );
        }
    }

    /// 统计卡横向: StatsCard(MineScreen.kt:262-268)是 fillMaxWidth 的 Row,
    /// padding(horizontal = Spacing.xs 8)(Theme.kt:410), horizontalArrangement =
    /// Arrangement.SpaceEvenly; 页面 LazyColumn 的 contentPadding 左右为 SettingsLayout.pageInset 16
    /// (:121-123)。SpaceEvenly 把行内剩余宽平均分成子项数加一份, 放在首个子项之前、相邻子项之间
    /// 和最后一个子项之后。StatItem 宽是数值与标签中较宽者加左右 Spacing.sm 12(:298), 两段文字
    /// 水平居中(:293)。
    /// 不变量: 412 宽单栏里统计卡永远是 x 16 到 396; 卡内六段空白永远等宽; 每列数值与标签永远在
    /// 同一竖直中线上。修复前列宽按可用宽除以 3 计算, 没扣两条分隔线与默认间距, 卡右缘到 430
    /// 左右, 越出视口。
    #[test]
    fn mine_stats_row_spaces_items_evenly_inside_page_inset() {
        let scheme = light_scheme();
        for style in [CLASSIC, GLASS_NO_HOST, GLASMIO] {
            let shapes = render_mine_stats(&scheme, style);
            let card = stats_card(&shapes, &scheme);
            assert!(
                (card.min.x - 16.0).abs() < 0.01 && (card.max.x - 396.0).abs() < 0.01,
                "{style:?} 统计卡 {card:?} 应为 x 16 到 396"
            );
            let (values, labels) = stat_texts(&shapes, style);
            let dividers = stat_dividers(&shapes);
            assert_eq!(
                dividers.len(),
                2,
                "{style:?} 统计卡两条分隔线: {dividers:?}"
            );
            let mut edges = vec![card.min.x + 8.0];
            for (k, (v, l)) in values.iter().zip(&labels).enumerate() {
                assert!(
                    (v.center().x - l.center().x).abs() < 0.5,
                    "{style:?} 第 {} 列数值 {v:?} 与标签 {l:?} 应同一竖直中线",
                    k + 1
                );
                let half = (v.width().max(l.width()) + 24.0) / 2.0;
                edges.push(l.center().x - half);
                edges.push(l.center().x + half);
                if let Some(d) = dividers.get(k) {
                    edges.push(d.min.x);
                    edges.push(d.max.x);
                }
            }
            edges.push(card.max.x - 8.0);
            let gaps: Vec<f32> = edges.chunks(2).map(|p| p[1] - p[0]).collect();
            assert_eq!(gaps.len(), 6, "{style:?} 五个子项应有六段空白: {edges:?}");
            for g in &gaps {
                assert!(
                    *g > 0.0 && (g - gaps[0]).abs() < 0.5,
                    "{style:?} 六段空白应等宽且为正: {gaps:?}"
                );
            }
        }
    }

    // ---------- 设置行纵向居中 ----------

    /// 前导图形中心: 盒装风格是盒中心的 20dp onPrimaryContainer 图标(MineScreen.kt:343-348),
    /// glasmio 是 22dp primary 裸图标(:328-334)。icon 在页面上只画一次, 用它认出所在行。
    fn leading_center(
        shapes: &[ClippedShape],
        scheme: &WakeUpColorScheme,
        style: SettingsStyle,
        icon: &Icon,
    ) -> egui::Pos2 {
        let centers = if style.is_glasmio() {
            icon_centers(shapes, icon, 22.0, scheme.primary)
        } else {
            icon_centers(shapes, icon, 20.0, scheme.on_primary_container)
        };
        assert_eq!(
            centers.len(),
            1,
            "{style:?} {} 前导应恰好画一次: {centers:?}",
            icon.name
        );
        centers[0]
    }

    /// 各行 disclosure 箭头中心, 自上而下(经典 20 见方, glasmio 22 见方, 着色见
    /// android_disclosure_tint)。
    fn disclosure_centers(
        shapes: &[ClippedShape],
        scheme: &WakeUpColorScheme,
        style: SettingsStyle,
    ) -> Vec<egui::Pos2> {
        let glyph = if style.is_glasmio() { 22.0 } else { 20.0 };
        let mut arrows = icon_centers(
            shapes,
            &ic::KEYBOARD_ARROW_RIGHT_ROUNDED,
            glyph,
            android_disclosure_tint(scheme, style),
        );
        arrows.sort_by(|a, b| a.y.total_cmp(&b.y));
        arrows
    }

    /// 我的页没有摘要的入口。经典 SettingsListRow 是 Row(verticalAlignment =
    /// Alignment.CenterVertically)(SettingsLayout.kt:398-410), 标题在 Column(weight 1f)里
    /// (:412-428); glasmio 委托 SettingsPreferenceEntry(:349-389), 外层 Row 与内层 Row 都是
    /// CenterVertically(:470-471、:488-496)。两支都是子项量完后整行统一纵向居中。
    /// 不变量: 节假日与调休、小组件、备份与恢复三行(MineScreen.kt:197-206、:225-229, 都不传
    /// detail)在三种风格下, 标题的纵向中线永远与该行前导图形、箭头的中线重合。修复前文字列是
    /// ui.vertical 子区, 从行顶往下排, 标题中线比前导高约 16(金像量到 15)。
    #[test]
    fn mine_entries_without_detail_center_title_on_leading_and_disclosure() {
        let scheme = light_scheme();
        // 页面自上而下第 4、5、7 个入口。
        let rows = [(3, "节假日与调休"), (4, "小组件"), (6, "备份与恢复")];
        let mut misses = Vec::new();
        for style in [CLASSIC, GLASS_NO_HOST, GLASMIO] {
            let shapes = render_mine(&scheme, style);
            let icons = android_entry_icons(style.liquid_glass);
            let arrows = disclosure_centers(&shapes, &scheme, style);
            assert_eq!(arrows.len(), 8, "{style:?} 八个入口各一个箭头: {arrows:?}");
            for (index, title) in rows {
                let lead = leading_center(&shapes, &scheme, style, icons[index]);
                let text =
                    text_rect(&shapes, title).unwrap_or_else(|| panic!("{style:?} 缺标题 {title}"));
                let title_mid = text.center().y;
                let arrow_mid = arrows[index].y;
                if (title_mid - lead.y).abs() >= 0.5 || (arrow_mid - lead.y).abs() >= 0.5 {
                    misses.push(format!(
                        "{style:?} {title}: 标题中线 {title_mid}, 前导中线 {}, 箭头中线 {arrow_mid}",
                        lead.y
                    ));
                }
            }
        }
        assert!(
            misses.is_empty(),
            "标题、前导与箭头应同一纵向中线:\n{}",
            misses.join("\n")
        );
    }

    /// 设置行各种形态。依据同上: 经典 SettingsLayout.kt:398-428, glasmio :466-514。
    /// 不变量: 无前导无描述、无前导有描述、有前导三行描述、有前导无描述四种行, 三种风格下文字列
    /// (标题顶到描述底)、前导图形、箭头的纵向中线永远两两重合; 三行描述让文字列高过最小行高,
    /// 行被文字撑高时三者仍在同一中线。修复前无描述行的标题比箭头高约 16; 三行描述行的前导按
    /// 放入时的最小行高居中, 比文字列与箭头高约 10。
    #[test]
    fn settings_rows_center_text_leading_and_disclosure_at_any_height() {
        let scheme = light_scheme();
        let tall = "第一行说明\n第二行说明\n第三行说明";
        // (标题, 描述, 前导): 前两行走不带前导的 show_settings_row, 后两行带前导。
        let rows: [(&str, Option<&str>, Option<&Icon>); 4] = [
            ("只有标题的行", None, None),
            ("带一行说明的行", Some("一行说明"), None),
            (
                "带前导与三行说明的行",
                Some(tall),
                Some(&ic::PALETTE_OUTLINED),
            ),
            ("带前导没有说明的行", None, Some(&ic::INFO_OUTLINED)),
        ];
        let mut misses = Vec::new();
        for style in [CLASSIC, GLASS_NO_HOST, GLASMIO] {
            let shapes = run_in_pane(single_pane(), |ui| {
                for (title, description, leading) in rows {
                    let _ = match leading {
                        None => show_settings_row(
                            ui,
                            &scheme,
                            style,
                            title,
                            description,
                            true,
                            false,
                            false,
                            false,
                        ),
                        Some(_) => show_settings_icon_row(
                            ui,
                            &scheme,
                            style,
                            title,
                            description,
                            true,
                            false,
                            false,
                            leading,
                        ),
                    };
                }
            });
            let arrows = disclosure_centers(&shapes, &scheme, style);
            assert_eq!(arrows.len(), 4, "{style:?} 四行各一个箭头: {arrows:?}");
            for ((title, description, leading), arrow) in rows.iter().zip(&arrows) {
                let head =
                    text_rect(&shapes, title).unwrap_or_else(|| panic!("{style:?} 缺标题 {title}"));
                let bottom = match description {
                    Some(d) => {
                        text_rect(&shapes, d)
                            .unwrap_or_else(|| panic!("{style:?} 缺说明 {d}"))
                            .max
                            .y
                    }
                    None => head.max.y,
                };
                let mut mids = vec![("文字列", (head.min.y + bottom) / 2.0), ("箭头", arrow.y)];
                if let Some(icon) = leading {
                    mids.push(("前导", leading_center(&shapes, &scheme, style, icon).y));
                }
                let top = mids.iter().map(|m| m.1).fold(f32::INFINITY, f32::min);
                let low = mids.iter().map(|m| m.1).fold(f32::NEG_INFINITY, f32::max);
                if low - top >= 0.5 {
                    misses.push(format!("{style:?} {title}: {mids:?}"));
                }
            }
        }
        assert!(
            misses.is_empty(),
            "文字列、前导与箭头应同一纵向中线:\n{}",
            misses.join("\n")
        );
    }

    // ---------- 我的页入口摘要画在行尾 ----------

    /// 摘要位置。MineScreen.kt:313-361 的 SettingsItem 把 detail 传给 SettingsListRow 的
    /// detail(:326), 不传 subtitle。经典分支 detail 是 Row 里标题列(weight 1f)之后的一项, 用
    /// descriptionStyle(bodySmall 12sp)与 secondaryContentColor(onSurfaceVariant)
    /// (SettingsLayout.kt:429-435、:96-100、:127), 与箭头隔 spacedBy(controlGap 12)(:409);
    /// glasmio 分支 detail 进 trailing Row(spacedBy 16)(:358-366), 用 itemStyle(14sp)(:89-93),
    /// 在宽 8 的箭头外框之前(:369); 没有 description, 最小行高取 52(:469)。
    /// 不变量: 外观与主题、课表设置、提醒、通用、关于五行, 三种风格下摘要永远与标题、前导在同一
    /// 纵向中线上, 在标题右侧, 右缘到箭头外框左缘经典 12、glasmio 16, 字号经典 12、glasmio 14,
    /// 着色 onSurfaceVariant; glasmio 有摘要的提醒行与没有摘要的节假日与调休行同高。修复前摘要
    /// 当作描述画在标题下面一行; glasmio 有摘要的行按「有描述」取最小行高 68。
    #[test]
    fn mine_entry_detail_sits_at_row_end_before_disclosure() {
        let scheme = light_scheme();
        let mut misses = Vec::new();
        for style in [CLASSIC, GLASS_NO_HOST, GLASMIO] {
            let view = build_mine_view_model(&MineInput {
                liquid_glass: style.liquid_glass,
                ..MineInput::default()
            });
            let entries: Vec<(String, Option<String>)> = view
                .sections
                .iter()
                .flat_map(|s| {
                    s.entries
                        .iter()
                        .map(|e| (e.label.clone(), e.detail.clone()))
                })
                .chain(std::iter::once((
                    view.about.label.clone(),
                    view.about.detail.clone(),
                )))
                .collect();
            assert_eq!(entries.len(), 8, "{style:?} 八个入口: {entries:?}");
            let shapes = render_mine(&scheme, style);
            let icons = android_entry_icons(style.liquid_glass);
            let arrows = disclosure_centers(&shapes, &scheme, style);
            assert_eq!(arrows.len(), 8, "{style:?} 八个入口各一个箭头: {arrows:?}");
            // 箭头外框半宽(经典 20 见方, glasmio 宽 8)、摘要到外框的间距、摘要字号。
            let (frame_half, gap, size) = if style.is_glasmio() {
                (4.0, 16.0, 14.0)
            } else {
                (10.0, 12.0, 12.0)
            };
            let mut lead_mids = Vec::new();
            for (index, (label, detail)) in entries.iter().enumerate() {
                let lead = leading_center(&shapes, &scheme, style, icons[index]);
                lead_mids.push(lead.y);
                let Some(detail) = detail.as_deref().filter(|d| !d.trim().is_empty()) else {
                    continue;
                };
                let title =
                    text_rect(&shapes, label).unwrap_or_else(|| panic!("{style:?} 缺标题 {label}"));
                let text = text_rect(&shapes, detail)
                    .unwrap_or_else(|| panic!("{style:?} 缺摘要 {detail}"));
                let format = text_format_of(&shapes, detail).expect("摘要格式");
                let arrow_left = arrows[index].x - frame_half;
                let ok = (title.center().y - lead.y).abs() < 0.5
                    && (text.center().y - lead.y).abs() < 0.5
                    && text.min.x > title.max.x
                    && (arrow_left - text.max.x - gap).abs() < 0.5
                    && (format.font_id.size - size).abs() < 0.01
                    && format.color == scheme.on_surface_variant;
                if !ok {
                    misses.push(format!(
                        "{style:?} {label} / {detail}: 标题 {title:?}, 摘要 {text:?}, 前导中线 {}, \
                         箭头外框左缘 {arrow_left}, 字号 {}, 颜色 {:?}",
                        lead.y, format.font_id.size, format.color
                    ));
                }
            }
            if style.is_glasmio() {
                // 提醒(有摘要)、节假日与调休、小组件三行相邻前导中线的间距应相等, 即三行同高。
                let with_detail = lead_mids[3] - lead_mids[2];
                let without = lead_mids[4] - lead_mids[3];
                if (with_detail - without).abs() >= 0.5 {
                    misses.push(format!(
                        "{style:?} 提醒到节假日与调休中线距 {with_detail}, 节假日与调休到小组件 {without}"
                    ));
                }
            }
        }
        assert!(
            misses.is_empty(),
            "我的页摘要应在行尾、箭头之前:\n{}",
            misses.join("\n")
        );
    }

    // ---------- 设置行内边距 ----------

    /// 我的页八个入口的标题, 页面自上而下。
    fn mine_entry_labels(style: SettingsStyle) -> Vec<String> {
        let view = build_mine_view_model(&MineInput {
            liquid_glass: style.liquid_glass,
            ..MineInput::default()
        });
        view.sections
            .iter()
            .flat_map(|s| s.entries.iter().map(|e| e.label.clone()))
            .chain(std::iter::once(view.about.label.clone()))
            .collect()
    }

    /// 我的页入口行的内边距。经典 SettingsListRow 是 Row(heightIn(min = 52), padding(horizontal =
    /// cardInset 16, vertical = 12))(SettingsLayout.kt:405-407、:66、:72), 内边距在最小行高之内,
    /// 子项 spacedBy(controlGap 12)(:409)。glasmio SettingsPreferenceEntry 外层 Row 左右 16
    /// (:482; SettingsGroupedList 不提供 LocalSettingsRowsAlreadyInset, :59、:159-189), 前导 Box 再
    /// 左右 4、隔 Spacer 12(:485-486), 内层 Row heightIn(min = 52)、上下 8(:469、:491-494), 前导在
    /// 内层之外。我的页每张分组卡与关于卡的第一行(外观与主题、提醒、通用、关于)上方没有分隔线,
    /// 行顶就是卡顶。
    /// 不变量: 412 宽单栏里经典与液态玻璃无宿主的入口行永远高 60(36 盒加上下 12), 盒左缘距卡左缘
    /// 16, 标题左缘距盒右缘 12, 箭头右缘距卡右缘 16; glasmio 入口行永远高 52, 图标左缘距卡左缘 20,
    /// 标题左缘距图标右缘 16, 箭头外框右缘距卡右缘 16。修复前左右留白取纵向内边距的值(经典 12、
    /// glasmio 8), 上下不留内边距, 经典入口行高 52。
    #[test]
    fn mine_entry_rows_pad_like_android_settings_rows() {
        let scheme = light_scheme();
        let mut misses = Vec::new();
        for style in [CLASSIC, GLASS_NO_HOST, GLASMIO] {
            let shapes = render_mine(&scheme, style);
            let mut cards = filled_rects(&shapes, scheme.surface_container);
            cards.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
            assert_eq!(
                cards.len(),
                5,
                "{style:?} 统计卡、三个分组卡与关于卡: {cards:?}"
            );
            let arrows = disclosure_centers(&shapes, &scheme, style);
            assert_eq!(arrows.len(), 8, "{style:?} 八个入口各一个箭头: {arrows:?}");
            let icons = android_entry_icons(style.liquid_glass);
            // (行高, 前导左缘距卡左缘, 前导宽, 标题距前导, 箭头外框半宽)
            let (row_h, lead_inset, lead_w, title_gap, frame_half) = if style.is_glasmio() {
                (52.0, 20.0, 22.0, 16.0, 4.0)
            } else {
                (60.0, 16.0, 36.0, 12.0, 10.0)
            };
            for (card_index, entry_index) in [(1, 0), (2, 2), (3, 5), (4, 7)] {
                let lead = leading_center(&shapes, &scheme, style, icons[entry_index]);
                let half = lead.y - cards[card_index].min.y;
                if (half - row_h / 2.0).abs() >= 0.5 {
                    misses.push(format!(
                        "{style:?} 第 {} 个入口: 前导中线距卡顶 {half}, 应为行高 {row_h} 的一半",
                        entry_index + 1
                    ));
                }
            }
            let card = cards[1];
            for (index, label) in mine_entry_labels(style).iter().enumerate() {
                let lead = leading_center(&shapes, &scheme, style, icons[index]);
                let lead_left = lead.x - lead_w / 2.0;
                let title =
                    text_rect(&shapes, label).unwrap_or_else(|| panic!("{style:?} 缺标题 {label}"));
                let frame_right = arrows[index].x + frame_half;
                let want_lead = card.min.x + lead_inset;
                let want_title = want_lead + lead_w + title_gap;
                let want_right = card.max.x - 16.0;
                if (lead_left - want_lead).abs() >= 0.5
                    || (title.min.x - want_title).abs() >= 0.5
                    || (frame_right - want_right).abs() >= 0.5
                {
                    misses.push(format!(
                        "{style:?} {label}: 前导左缘 {lead_left}(应为 {want_lead}), 标题左缘 {}\
                         (应为 {want_title}), 箭头外框右缘 {frame_right}(应为 {want_right})",
                        title.min.x
                    ));
                }
            }
        }
        assert!(
            misses.is_empty(),
            "我的页入口行内边距应与安卓一致:\n{}",
            misses.join("\n")
        );
    }

    /// 通用设置行的内边距, 依据同上(经典 SettingsLayout.kt:405-409; glasmio :469、:482-494)。
    /// 每次只画一行, 行顶就是 412 宽容器的顶(y 0)。
    /// 不变量: 经典无前导无描述行高 52、有一行描述 64(标题 20 加间距 4 加描述 16, 再加上下 12)、
    /// 有前导无描述 60; glasmio 分别为 52、68、52。标题左缘: 无前导时经典与 glasmio 都是 16; 有前导
    /// 时经典 16 加 36 加 12 为 64, glasmio 16 加 4 加 22 加 4 加 12 为 58。箭头外框右缘永远是 396
    /// (容器右缘减 16), 箭头中线永远在行高一半处。修复前左右留白取纵向内边距(经典 12, glasmio
    /// 无描述 8、有描述 12), 经典上下没有内边距, 三种行都是 52 高。
    #[test]
    fn settings_rows_pad_like_android_settings_rows() {
        // (标题, 描述, 前导, 行高, 标题左缘)
        type RowCase<'a> = (&'a str, Option<&'a str>, Option<&'a Icon>, f32, f32);
        let scheme = light_scheme();
        let mut misses = Vec::new();
        for style in [CLASSIC, GLASS_NO_HOST, GLASMIO] {
            let glasmio = style.is_glasmio();
            let cases: [RowCase<'_>; 3] = [
                ("只有标题的行", None, None, 52.0, 16.0),
                (
                    "带一行说明的行",
                    Some("一行说明"),
                    None,
                    if glasmio { 68.0 } else { 64.0 },
                    16.0,
                ),
                (
                    "带前导的行",
                    None,
                    Some(&ic::INFO_OUTLINED),
                    if glasmio { 52.0 } else { 60.0 },
                    if glasmio { 58.0 } else { 64.0 },
                ),
            ];
            let frame_half = if glasmio { 4.0 } else { 10.0 };
            for (title, description, leading, row_h, title_left) in cases {
                let shapes = run_in_pane(single_pane(), |ui| {
                    let _ = show_settings_icon_row(
                        ui,
                        &scheme,
                        style,
                        title,
                        description,
                        true,
                        false,
                        false,
                        leading,
                    );
                });
                let arrows = disclosure_centers(&shapes, &scheme, style);
                assert_eq!(arrows.len(), 1, "{style:?} {title} 一个箭头: {arrows:?}");
                let head =
                    text_rect(&shapes, title).unwrap_or_else(|| panic!("{style:?} 缺标题 {title}"));
                let frame_right = arrows[0].x + frame_half;
                if (arrows[0].y - row_h / 2.0).abs() >= 0.5
                    || (head.min.x - title_left).abs() >= 0.5
                    || (frame_right - 396.0).abs() >= 0.5
                {
                    misses.push(format!(
                        "{style:?} {title}: 箭头中线 {}(应为 {}), 标题左缘 {}(应为 {title_left}), \
                         箭头外框右缘 {frame_right}(应为 396)",
                        arrows[0].y,
                        row_h / 2.0,
                        head.min.x
                    ));
                }
            }
        }
        assert!(
            misses.is_empty(),
            "设置行内边距应与安卓一致:\n{}",
            misses.join("\n")
        );
    }

    // ---------- 文字列宽扣去行尾 ----------

    /// 设置行的文字列宽。经典 SettingsListRow 的 Row 是 spacedBy(controlGap 12)
    /// (SettingsLayout.kt:409), 标题列是 Column(weight 1f)(:412-415), 其后是 detail(:429-435)与
    /// 20 见方的箭头(:437-443); glasmio 内层 Row 里标题列同样是 Column(weight 1f)(:497-500), 其后是
    /// Spacer 12 与 trailing Row(spacedBy 16, 先 detail 后宽 8 的箭头外框)(:515-518、:358-369)。
    /// weight 1f 的列只拿其余子项量完后剩下的宽, 所以标题列右缘永远是「摘要左缘(没有摘要时为
    /// 箭头外框左缘)减 12」。
    /// 不变量: 412 宽单栏里三种风格下, 有无前导、有无摘要的四种行, 长标题都在标题列里折行: 标题
    /// 右缘不越过这条线, 第一行排到离这条线不足一个字宽处(列宽不比安卓窄), 且折成不止一行。
    /// 修复前标题列宽是前导之后到行右缘的全部剩余宽, 不扣行尾, 长标题压住摘要与箭头。
    #[test]
    fn long_titles_wrap_inside_text_column_before_detail_and_disclosure() {
        const LONG_TITLE: &str =
            "这是一个用来检查标题列宽度的很长很长的设置项标题它不应该压到行尾的摘要和箭头";
        const DETAIL: &str = "已关闭";
        let scheme = light_scheme();
        let mut misses = Vec::new();
        for style in [CLASSIC, GLASS_NO_HOST, GLASMIO] {
            let frame_half = if style.is_glasmio() { 4.0 } else { 10.0 };
            let draw = |title: &str, detail: Option<&str>, leading: Option<&Icon>| {
                run_in_pane(single_pane(), |ui| {
                    let _ = show_settings_list_row(
                        ui, &scheme, style, title, None, detail, true, false, false, leading,
                    );
                })
            };
            // 一个字的宽与单行高: 同一个行函数只画一个字的标题。
            let glyph = text_rect(&draw("长", None, None), "长").expect("单字标题");
            for (detail, leading) in [
                (None, None),
                (Some(DETAIL), None),
                (None, Some(&ic::INFO_OUTLINED)),
                (Some(DETAIL), Some(&ic::INFO_OUTLINED)),
            ] {
                let shapes = draw(LONG_TITLE, detail, leading);
                let arrows = disclosure_centers(&shapes, &scheme, style);
                assert_eq!(arrows.len(), 1, "{style:?} 一个箭头: {arrows:?}");
                let head =
                    text_rect(&shapes, LONG_TITLE).unwrap_or_else(|| panic!("{style:?} 缺长标题"));
                let trailing_left = match detail {
                    Some(d) => {
                        text_rect(&shapes, d)
                            .unwrap_or_else(|| panic!("{style:?} 缺摘要 {d}"))
                            .min
                            .x
                    }
                    None => arrows[0].x - frame_half,
                };
                let column_right = trailing_left - 12.0;
                if head.max.x > column_right + 0.5
                    || head.max.x <= column_right - glyph.width() - 0.5
                    || head.height() < 1.5 * glyph.height()
                {
                    misses.push(format!(
                        "{style:?} 摘要 {detail:?} 有前导 {}: 标题 {head:?}, 标题列右缘应为 \
                         {column_right}(行尾左缘 {trailing_left} 减 12), 一字宽 {}",
                        leading.is_some(),
                        glyph.width()
                    ));
                }
            }
        }
        assert!(
            misses.is_empty(),
            "长标题应在标题列里折行, 不压摘要与箭头:\n{}",
            misses.join("\n")
        );
    }

    // ---------- 设置行禁用态 ----------

    /// 形状的不透明度: 填充矩形取填充色, 网格(图标)取首个顶点色, 文本取字形网格的首个顶点色。
    /// 画笔的不透明度系数在每次加入形状时乘在它的颜色上(egui-0.38.0 src/painter.rs:201-208、
    /// :563-569), 文本乘的是字形网格的顶点色(epaint-0.38.0 src/shape_transform.rs:88-112),
    /// 排版格式里的颜色不变。
    fn shape_alpha(shape: &Shape) -> Option<u8> {
        match shape {
            Shape::Rect(r) => Some(r.fill.a()),
            Shape::Mesh(m) => m.vertices.first().map(|v| v.color.a()),
            Shape::Text(t) => t
                .galley
                .rows
                .iter()
                .flat_map(|placed| placed.row.visuals.mesh.vertices.iter())
                .next()
                .map(|v| v.color.a()),
            _ => None,
        }
    }

    /// 设置行的禁用态。经典 SettingsListRow 的 Row 带 .alpha(if (enabled) 1f else 0.38f)
    /// (SettingsLayout.kt:406), 前导(:411)、标题与副标题(:412-428)、摘要(:429-435)、箭头
    /// (:437-444)都在这个 Row 里, 一起变淡; 行顶 HorizontalDivider(:392-397)在 Row 之外。液态玻璃
    /// 没有玻璃宿主时 isGlasmioSettings 为假(:74-75), 同走经典这支。glasmio 委托 SettingsPreferenceEntry
    /// (:349-389): 前导 Box 自带 .alpha(if (enabled) 1f else .5f)(:485), 内层 Row 同样带
    /// .alpha(:493), 包着标题、描述与 trailing(摘要与箭头, :358-384); 分隔线修饰
    /// glasmioGroupedListSeparator 排在 alpha 之前(:492), 不跟着变淡。
    /// 不变量: 三种风格下, 带前导、描述、摘要与箭头的同一行, 禁用时画出的形状个数与各形状位置永远
    /// 与启用时相同; 行顶分隔线之外的每个形状, 不透明度永远等于启用时乘以禁用透明度(经典与液态玻璃
    /// 无宿主 0.38, glasmio 0.5); 分隔线的不透明度不变。修复前只有标题变淡。
    #[test]
    fn disabled_settings_row_fades_every_part_except_top_separator() {
        const TITLE: &str = "本地创建备份";
        const DESCRIPTION: &str = "保存到本机文件";
        const DETAIL: &str = "已关闭";
        let scheme = light_scheme();
        let mut misses = Vec::new();
        for style in [CLASSIC, GLASS_NO_HOST, GLASMIO] {
            let dim = if style.is_glasmio() { 0.5 } else { 0.38 };
            let draw = |enabled: bool| {
                run_in_pane(single_pane(), |ui| {
                    let _ = show_settings_list_row(
                        ui,
                        &scheme,
                        style,
                        TITLE,
                        Some(DESCRIPTION),
                        Some(DETAIL),
                        enabled,
                        false,
                        true,
                        Some(&ic::INFO_OUTLINED),
                    );
                })
            };
            let on = draw(true);
            let off = draw(false);
            for text in [TITLE, DESCRIPTION, DETAIL] {
                assert!(
                    text_rect(&on, text).is_some(),
                    "{style:?} 启用的行应画出「{text}」"
                );
            }
            assert_eq!(on.len(), off.len(), "{style:?} 禁用时形状个数应不变");
            let mut separators = 0;
            let mut faded = 0;
            for (index, (a, b)) in on.iter().zip(&off).enumerate() {
                let rect = a.shape.visual_bounding_rect();
                let rect_off = b.shape.visual_bounding_rect();
                assert!(
                    (rect.min - rect_off.min).length() < 0.01
                        && (rect.max - rect_off.max).length() < 0.01,
                    "{style:?} 第 {index} 个形状禁用时位置应不变: {rect:?} 与 {rect_off:?}"
                );
                let (Some(alpha_on), Some(alpha_off)) =
                    (shape_alpha(&a.shape), shape_alpha(&b.shape))
                else {
                    continue;
                };
                if alpha_on == 0 {
                    continue;
                }
                let is_separator = matches!(
                    &a.shape,
                    Shape::Rect(r) if r.rect.height() <= 1.01 && r.rect.width() > 200.0
                );
                let expected = if is_separator {
                    separators += 1;
                    f32::from(alpha_on)
                } else {
                    faded += 1;
                    f32::from(alpha_on) * dim
                };
                if (f32::from(alpha_off) - expected).abs() > 1.5 {
                    let kind = match &a.shape {
                        Shape::Text(t) => format!("文本「{}」", t.galley.job.text),
                        Shape::Mesh(_) => "图标".to_owned(),
                        _ if is_separator => "行顶分隔线".to_owned(),
                        _ => "填充矩形".to_owned(),
                    };
                    misses.push(format!(
                        "{style:?} {kind} {rect:?}: 启用不透明度 {alpha_on}, 禁用 {alpha_off}, 应为 {expected:.1}"
                    ));
                }
            }
            assert_eq!(separators, 1, "{style:?} 行顶应有一条分隔线");
            assert!(
                faded >= 5,
                "{style:?} 应比对到前导、标题、描述、摘要与箭头, 只比对到 {faded} 个形状"
            );
        }
        assert!(
            misses.is_empty(),
            "禁用的设置行应整行变淡, 只有行顶分隔线不变:\n{}",
            misses.join("\n")
        );
    }

    // ---------- 经典分组卡相邻两行多出 16 ----------

    /// 我的页分组卡的行间距与分组标题到卡的间距。安卓经典 SettingsGroupedList 是不带
    /// verticalArrangement 的 Column(SettingsLayout.kt:180-187), 行与行之间没有间距; 经典
    /// SettingsListRow 是 Column { HorizontalDivider; Row }(:391-398), 分隔线画在下一行的行顶。
    /// 液态玻璃没有玻璃宿主时 isGlasmioSettings 为假, 同走这两支。分组标题到卡: 经典
    /// MineSettingsSection 是 Column(spacedBy(headerGap 8))(MineScreen.kt:375-381); 液态玻璃是
    /// 不带间距的 Column(:369-373), 由 SettingsSectionTitle 的非 glasmio 分支自带
    /// padding(bottom = headerGap)(SettingsLayout.kt:280-283), 两支都是 8。
    /// 不变量: 经典与液态玻璃无宿主下, 三张分组卡里相邻两行之间永远只有分隔线的厚度(上一行底边
    /// 就是分隔线顶边, 分隔线底边就是下一行顶边), 末行底边就是卡底; 分组标题底边到卡顶永远是 8。
    /// 行的上下边由前导盒推出: 每张卡首行上方没有分隔线(MineScreen.kt:171、:195、:223), 行顶就是
    /// 卡顶; 盒在行内纵向居中, 每行盒上下的留白都等于首行盒顶到卡顶的距离。修复前卡内 Ui 继承
    /// 分组 ui.vertical 的 item_spacing.y = HEADER_GAP 8, 分隔线上下各多 8, 相邻两行多出 16。
    #[test]
    fn mine_section_cards_stack_rows_with_only_separator_between() {
        let scheme = light_scheme();
        let mut misses = Vec::new();
        for style in [CLASSIC, GLASS_NO_HOST] {
            let view = build_mine_view_model(&MineInput {
                liquid_glass: style.liquid_glass,
                ..MineInput::default()
            });
            let shapes = render_mine(&scheme, style);
            let mut cards = filled_rects(&shapes, scheme.surface_container);
            cards.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
            assert_eq!(
                cards.len(),
                5,
                "{style:?} 统计卡、三个分组卡与关于卡: {cards:?}"
            );
            let mut boxes: Vec<Rect> = filled_rects(&shapes, scheme.primary_container)
                .into_iter()
                .filter(|r| (r.width() - 36.0).abs() < 0.01 && (r.height() - 36.0).abs() < 0.01)
                .collect();
            boxes.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
            // 非 glasmio 的分隔线色与深浅模式无关; 统计卡里的竖分隔线同色, 只取横线。
            let sep_color = mine_separator_color(&scheme, style, false);
            let mut lines: Vec<Rect> = filled_rects(&shapes, sep_color)
                .into_iter()
                .filter(|r| r.width() > r.height())
                .collect();
            lines.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
            for (section, card) in view.sections.iter().zip(&cards[1..4]) {
                let title = resolve_string(&section.title);
                let rows: Vec<Rect> = boxes
                    .iter()
                    .copied()
                    .filter(|b| card.contains(b.center()))
                    .collect();
                let seps: Vec<Rect> = lines
                    .iter()
                    .copied()
                    .filter(|l| card.contains(l.center()))
                    .collect();
                assert_eq!(
                    rows.len(),
                    section.entries.len(),
                    "{style:?} {title} 每行一个前导盒: {rows:?}"
                );
                assert_eq!(
                    seps.len(),
                    section.entries.len() - 1,
                    "{style:?} {title} 首行之外每行一条分隔线: {seps:?}"
                );
                let slack = rows[0].min.y - card.min.y;
                for (i, sep) in seps.iter().enumerate() {
                    let above = rows[i].max.y + slack;
                    let below = rows[i + 1].min.y - slack;
                    if (sep.min.y - above).abs() >= 0.01 || (below - sep.max.y).abs() >= 0.01 {
                        misses.push(format!(
                            "{style:?} {title} 第 {} 行之后: 行底 {above}, 分隔线 {} 到 {}, \
                             下一行行顶 {below}",
                            i + 1,
                            sep.min.y,
                            sep.max.y
                        ));
                    }
                }
                let last = rows[rows.len() - 1].max.y + slack;
                if (card.max.y - last).abs() >= 0.01 {
                    misses.push(format!(
                        "{style:?} {title}: 末行行底 {last}, 卡底 {}",
                        card.max.y
                    ));
                }
                let head = text_rect(&shapes, &title)
                    .unwrap_or_else(|| panic!("{style:?} 缺分组标题 {title}"));
                if (card.min.y - head.max.y - 8.0).abs() >= 0.01 {
                    misses.push(format!(
                        "{style:?} {title}: 标题底边 {}, 卡顶 {}, 应相距 8",
                        head.max.y, card.min.y
                    ));
                }
            }
        }
        assert!(
            misses.is_empty(),
            "分组卡相邻两行之间应只有分隔线, 分组标题到卡应为 8:\n{}",
            misses.join("\n")
        );
    }

    // ---------- 我的页标题与统计卡数值 Bold ----------

    /// 我的页标题与统计卡数值的字重。安卓标题「我的」是 headlineMedium.copy(fontWeight =
    /// FontWeight.Bold)、onBackground(MineScreen.kt:132-136), 副标题 bodyMedium(:137-141);
    /// StatItem 的数值是 headlineSmall.copy(fontWeight = FontWeight.Bold)、primary(:300-304), 标签
    /// labelMedium(:305-309)。两处都不分风格。桌面 Bold 落 bold_family(先例: 管理页标题, 见
    /// manage_texts_follow_android_type_tokens), labelMedium 落 Medium 族(type_scale.rs:50)。
    /// 不变量: 三种风格下, 标题永远是 28/36 的 bold_family, 三个统计数值永远是 24/32 的
    /// bold_family; 副标题(14/20 Proportional)与统计标签(12/16 Medium 族)的字阶不跟着变。
    #[test]
    fn mine_header_title_and_stat_values_are_bold() {
        use egui::FontFamily;
        use sleepy_app::theme::fonts::{bold_family, medium_family};
        let view = build_mine_view_model(&MineInput::default());
        let title = resolve_string(&view.header_title);
        let subtitle = resolve_string(&view.header_subtitle);
        let mut expected: Vec<(&str, f32, f32, FontFamily)> = vec![
            (title.as_str(), 28.0, 36.0, bold_family()),
            (subtitle.as_str(), 14.0, 20.0, FontFamily::Proportional),
        ];
        expected.extend(STAT_VALUES.iter().map(|v| (*v, 24.0, 32.0, bold_family())));
        expected.extend(
            STAT_LABELS
                .iter()
                .map(|l| (*l, 12.0, 16.0, medium_family())),
        );
        let scheme = light_scheme();
        let mut misses = Vec::new();
        for style in [CLASSIC, GLASS_NO_HOST, GLASMIO] {
            let shapes = render_mine_stats(&scheme, style);
            for (text, size, line, family) in &expected {
                let format = text_format_of(&shapes, text)
                    .unwrap_or_else(|| panic!("{style:?} 缺文本 {text}"));
                let got = (
                    format.font_id.size,
                    format.line_height,
                    &format.font_id.family,
                );
                if got != (*size, Some(*line), family) {
                    misses.push(format!(
                        "{style:?} {text}: 字号 {} 行高 {:?} 字族 {:?}, 应为 {size} {line} {family:?}",
                        format.font_id.size, format.line_height, format.font_id.family
                    ));
                }
            }
        }
        assert!(
            misses.is_empty(),
            "我的页标题与统计数值应为 Bold, 副标题与统计标签字阶不变:\n{}",
            misses.join("\n")
        );
    }

    // ---------- 液态玻璃无宿主: 分组标题左右内缩 cardInset ----------

    /// 我的页分组标题的水平位置。安卓 MineSettingsSection 在 isLiquidGlass 时是不带间距的
    /// Column { SettingsSectionTitle(title); content() }(MineScreen.kt:369-373), 否则是
    /// Column(spacedBy(headerGap)) { SectionHeader(title); content() }(:375-381)。液态玻璃
    /// 没有玻璃宿主时 isGlasmioSettings 为假(SettingsLayout.kt:75-76), SettingsSectionTitle
    /// 走非 glasmio 分支, 把同一个 SectionHeader 包在
    /// padding(horizontal = cardInset).padding(bottom = headerGap) 里(:280-283); cardInset
    /// 是 Spacing.md 16(:66), headerGap 是 Spacing.xs 8(:69)。两支只差标题左右各 16 的内缩,
    /// 标题底边到卡顶都是 8(由上面的分组卡行距测试锁)。
    /// 不变量: 三个分组标题在液态玻璃无宿主下的文字框, 永远等于经典下的文字框右移 16(上下边
    /// 与宽度不变); 两种风格的五张卡(统计卡、三张分组卡、关于卡)位置相同。修复前两种风格的
    /// 分组标题都画在页边距处, 右移 0。
    #[test]
    fn glass_no_host_section_titles_inset_card_inset_beyond_classic() {
        let scheme = light_scheme();
        let classic = render_mine(&scheme, CLASSIC);
        let glass = render_mine(&scheme, GLASS_NO_HOST);
        let view = build_mine_view_model(&MineInput {
            liquid_glass: true,
            ..MineInput::default()
        });
        let mut misses = Vec::new();
        for section in &view.sections {
            let title = resolve_string(&section.title);
            let want = text_rect(&classic, &title)
                .unwrap_or_else(|| panic!("经典缺分组标题 {title}"))
                .translate(vec2(16.0, 0.0));
            let got = text_rect(&glass, &title)
                .unwrap_or_else(|| panic!("液态玻璃无宿主缺分组标题 {title}"));
            if (got.min - want.min).length() >= 0.01 || (got.max - want.max).length() >= 0.01 {
                misses.push(format!(
                    "{title}: 液态玻璃无宿主 {got:?}, 应为经典右移 16 即 {want:?}"
                ));
            }
        }
        let mut classic_cards = filled_rects(&classic, scheme.surface_container);
        let mut glass_cards = filled_rects(&glass, scheme.surface_container);
        classic_cards.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
        glass_cards.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
        assert_eq!(
            classic_cards.len(),
            5,
            "统计卡、三张分组卡与关于卡: {classic_cards:?}"
        );
        if classic_cards != glass_cards {
            misses.push(format!(
                "五张卡应相同: 经典 {classic_cards:?}, 液态玻璃无宿主 {glass_cards:?}"
            ));
        }
        assert!(
            misses.is_empty(),
            "液态玻璃无宿主的分组标题应比经典右移 cardInset 16, 卡不动:\n{}",
            misses.join("\n")
        );
    }

    // ---------- 关于页自动检查更新行: 行内纵向居中、标题 headingStyle、不设最小行高、开关贴行右缘 ----------

    /// 在给定容器里画整页关于页(无更新横幅, 自动检查开启), 一并取出父级的纵向间距与整页内容的右缘。
    fn render_about(
        scheme: &WakeUpColorScheme,
        style: SettingsStyle,
        pane: Rect,
        version: &str,
    ) -> (Vec<ClippedShape>, f32, f32) {
        let mut parent_gap = f32::NAN;
        let mut content_right = f32::NAN;
        let shapes = run_in_pane(pane, |ui| {
            parent_gap = ui.spacing().item_spacing.y;
            let _ = show_about_page(
                ui,
                scheme,
                style,
                version,
                &mut AboutUpdateUi {
                    update_version: None,
                    update_check_enabled: true,
                },
            );
            content_right = ui.min_rect().max.x;
        });
        (shapes, parent_gap, content_right)
    }

    /// 复选框的勾形: egui 复选框选中时画的三点开放折线(egui-0.38.0 src/widgets/checkbox.rs:142-151),
    /// 取三点的包围盒。
    fn check_mark_rects(shapes: &[ClippedShape]) -> Vec<Rect> {
        shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::Path(p) if p.points.len() == 3 && !p.closed => {
                    Some(Rect::from_points(&p.points))
                }
                _ => None,
            })
            .collect()
    }

    /// egui 空标签复选框在横排里的右侧留白: 控件右缘到勾形右缘的距离。单独放一个选中的复选框量出,
    /// 不依赖复选框内部的尺寸算法。
    fn checkbox_check_right_inset() -> f32 {
        let mut widget = Rect::NOTHING;
        let shapes = run_in_pane(
            Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0)),
            |ui| {
                ui.horizontal(|ui| {
                    let mut checked = true;
                    widget = ui.checkbox(&mut checked, "").rect;
                });
            },
        );
        let checks = check_mark_rects(&shapes);
        assert_eq!(
            checks.len(),
            1,
            "标定: 选中的复选框恰好画一个勾形: {checks:?}"
        );
        let inset = widget.max.x - checks[0].max.x;
        assert!(
            inset > 0.0,
            "标定: 勾形应在控件右缘以内, 控件 {widget:?}, 勾形 {:?}",
            checks[0]
        );
        inset
    }

    /// 关于页自动检查更新行。安卓 AboutScreen.kt:412-445 在 InfoCard 里放
    /// Row(verticalAlignment = CenterVertically, fillMaxWidth)(:413-416), 其中
    /// Column(weight 1f, spacedBy(descriptionGap)) 放标题与说明(:417-428), 后接 Switch(:429-443);
    /// 没有 heightIn, 行高就是文字列与开关里较高的那个。标题 style 是 SettingsLayout.headingStyle,
    /// color 显式取 onSurface(:420-421); headingStyle 在 glasmio 是 labelLarge Medium, 否则是
    /// titleSmall SemiBold(SettingsLayout.kt:79-86), 桌面没有 SemiBold 字重, 两支都落 14/20 的
    /// Medium 字族。说明是 bodySmall、onSurfaceVariant(AboutScreen.kt:423-427), 与标题隔
    /// descriptionGap(SettingsLayout.kt:70, Spacing.xxs 4)。
    /// 不变量(412 宽单栏与平板双栏右栏两种宽度, 经典、液态玻璃无宿主、glasmio 三种风格):
    /// - 标题是 14/20 的 medium_family、onSurface, 说明是 12/16 的 Proportional、onSurfaceVariant,
    ///   说明顶到标题底是 4;
    /// - 开关勾形的纵向中线与文字列(标题顶到说明底)的中线重合;
    /// - 文字列在行内上下留白相等, 且行内没有多出的纵向留白: 文字列比开关高, 行高就是文字列高。
    ///   行的上下沿由前后两行推出: 前一行 about_update 与后一行 about_feedback 都是单行标题的通用
    ///   设置行, 标题在行内居中, 所以文字列顶到前一行标题底、说明底到后一行标题顶这两段距离应相等,
    ///   两段之和应等于两条通用设置行之间的标题距离(版本行到 about_update 行)再加一个父级纵向间距。
    /// - 开关贴行右缘: Row 里 Column(weight 1f) 之后接 Switch, 没有 spacedBy(:413-443), Switch 的右缘
    ///   就是行右缘。桌面开关是 egui 复选框: 勾形右缘不越过行右缘, 且离行右缘的距离等于复选框自身的
    ///   右侧留白(单独放一个复选框量出的控件右缘到勾形右缘); 整页内容的右缘也不越过容器右缘。关于页在
    ///   容器里直接排, 行右缘就是容器右缘。
    ///
    /// 两种宽度都跑: 单栏下说明折成两行, 双栏右栏下只有一行; 文字列矮于最小行高时才露得出最小行高。
    /// 修复前文字列从行顶排、标题是 bodyMedium、行高取 list_row_min_height(经典 52, glasmio 68)。
    /// 开关列修复前定宽 40, 接在文字列实际占的宽之后(横排光标按子区的 min_rect 前进): 单栏说明折两行,
    /// 复选框右缘越出行右缘 3; 双栏右栏说明只有一行, 勾形离行右缘 130.4。
    #[test]
    fn about_update_check_row_centers_heading_text_without_min_height() {
        let scheme = light_scheme();
        let version = "版本 1.1.0（构建 10100）";
        let title_text = resolve_string("about_update_check");
        let detail_text = resolve_string("about_update_check_detail");
        let update_text = resolve_string("about_update");
        let feedback_text = resolve_string("about_feedback");
        // 开关是 egui 复选框, 高取 interact_size.y 与 icon_width 里较大者
        // (egui-0.38.0 src/theme/default_style.rs:180、:190, src/widgets/checkbox.rs:83-87)。
        let spacing = egui::Style::default().spacing;
        let switch_h = spacing.interact_size.y.max(spacing.icon_width);
        let check_inset = checkbox_check_right_inset();
        let panes = [
            (
                "单栏 412",
                Rect::from_min_size(pos2(0.0, 0.0), vec2(412.0, 1180.0)),
            ),
            ("双栏右栏 562", dual_right_pane()),
        ];
        let cases = panes.into_iter().flat_map(|(pane_name, pane)| {
            [CLASSIC, GLASS_NO_HOST, GLASMIO].map(move |style| (pane_name, pane, style))
        });
        let mut misses = Vec::new();
        for (pane_name, pane, style) in cases {
            let case = format!("{pane_name} {style:?}");
            let (shapes, parent_gap, content_right) = render_about(&scheme, style, pane, version);
            let rect_of = |text: &str| {
                text_rect(&shapes, text).unwrap_or_else(|| panic!("{case} 缺文本 {text}"))
            };
            let title = rect_of(&title_text);
            let detail = rect_of(&detail_text);
            let version_row = rect_of(version);
            let update_row = rect_of(&update_text);
            let feedback_row = rect_of(&feedback_text);

            let title_format = text_format_of(&shapes, &title_text).expect("标题格式");
            if title_format.font_id.size != 14.0
                || title_format.line_height != Some(20.0)
                || title_format.font_id.family != medium_family()
                || title_format.color != scheme.on_surface
            {
                misses.push(format!(
                    "{case} 标题 {:?} 行高 {:?} 色 {:?}, 应为 14 号 medium_family、行高 20、onSurface",
                    title_format.font_id, title_format.line_height, title_format.color
                ));
            }
            let detail_format = text_format_of(&shapes, &detail_text).expect("说明格式");
            if detail_format.font_id.size != 12.0
                || detail_format.line_height != Some(16.0)
                || detail_format.font_id.family != egui::FontFamily::Proportional
                || detail_format.color != scheme.on_surface_variant
            {
                misses.push(format!(
                    "{case} 说明 {:?} 行高 {:?} 色 {:?}, 应为 12 号 Proportional、行高 16、onSurfaceVariant",
                    detail_format.font_id, detail_format.line_height, detail_format.color
                ));
            }
            let description_gap = detail.min.y - title.max.y;
            if (description_gap - 4.0).abs() >= 0.01 {
                misses.push(format!(
                    "{case} 说明顶到标题底 {description_gap}, 应为 descriptionGap 4"
                ));
            }

            assert!(
                detail.max.y - title.min.y > switch_h,
                "{case} 前提: 文字列 {title:?} 到 {detail:?} 应比开关高 {switch_h}"
            );
            let checks = check_mark_rects(&shapes);
            assert_eq!(
                checks.len(),
                1,
                "{case} 自动检查开启时恰好画一个勾形: {checks:?}"
            );
            let column_mid = (title.min.y + detail.max.y) / 2.0;
            let check_mid = checks[0].center().y;
            if (column_mid - check_mid).abs() >= 0.01 {
                misses.push(format!(
                    "{case} 开关中线 {check_mid}, 文字列中线 {column_mid}, 应重合"
                ));
            }

            let row_right = pane.max.x;
            let check_right = checks[0].max.x;
            let right_gap = row_right - check_right;
            if check_right > row_right || (right_gap - check_inset).abs() >= 0.01 {
                misses.push(format!(
                    "{case} 勾形右缘 {check_right}, 行右缘 {row_right}, 相距 {right_gap}, 应不越过行右缘且相距复选框右侧留白 {check_inset}"
                ));
            }
            if content_right > row_right + 0.01 {
                misses.push(format!(
                    "{case} 整页内容右缘 {content_right}, 越过容器右缘 {row_right}"
                ));
            }

            let standard_gap = update_row.min.y - version_row.max.y;
            let above = title.min.y - update_row.max.y;
            let below = feedback_row.min.y - detail.max.y;
            if (above - below).abs() >= 0.01 {
                misses.push(format!(
                    "{case} 文字列上方 {above}、下方 {below}, 应相等(行内居中)"
                ));
            }
            let slack = above + below - standard_gap - parent_gap;
            if slack.abs() >= 0.01 {
                misses.push(format!(
                    "{case} 行内多出纵向留白 {slack}(上 {above}, 下 {below}, 通用行标题距 {standard_gap}, 父级间距 {parent_gap}), 应为 0"
                ));
            }
        }
        assert!(
            misses.is_empty(),
            "关于页自动检查更新行应纵向居中、标题走 headingStyle、不设最小行高、开关贴行右缘:\n{}",
            misses.join("\n")
        );
    }
}
