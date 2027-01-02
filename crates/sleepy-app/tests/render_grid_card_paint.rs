//! render-1 义务3: 竖排整卡编排纯逻辑锁(基线 b356e2349
//! WeekGridWidgetProvider.kt :690-905)。
//! 编排层只允许消费已锁模型(glass-4 fit/layout、grid_card re-export、
//! theme/course_color 取色、widgets/text 显示名), 断言只锁接线行为:
//! 编号钳制、字号档位、配色 alpha 矩阵、角标带钳制、截断。

use sleepy_app::render::grid_card_paint::{
    budget_step, card_budgets, card_start_index, draw_step, name_text_alpha, plan_card,
    room_requested_size, strike_thru, CardBitmapEnv,
};
use sleepy_app::widgets::grid_card::{span_height_px, Measure};
use sleepy_app::widgets::text::display_name;
use sleepy_core::model::Course;

fn course(name: &str, start_node: i32, step: i32, room: &str) -> Course {
    Course {
        course_name: name.to_string(),
        start_node,
        step,
        room: room.to_string(),
        ..Default::default()
    }
}

/// 固定度量表: CJK 每字 = size, Latin 每字 = 0.5×size, 标点 = 0.5×size。
struct TableMeasure;

impl Measure for TableMeasure {
    fn measure_text(&self, text: &str, text_size: f32) -> f32 {
        text.chars()
            .map(|c| {
                let wide = !c.is_ascii();
                if wide {
                    text_size
                } else {
                    text_size * 0.5
                }
            })
            .sum()
    }
}

#[test]
fn card_start_index_clamps_edge_slots_to_zero() {
    assert_eq!(card_start_index(1), 0);
    assert_eq!(card_start_index(5), 4);
    assert_eq!(card_start_index(0), 0);
    assert_eq!(card_start_index(-1), 0);
}

#[test]
fn budget_and_draw_step_keep_baseline_clamp_orders() {
    // :696 coerceIn(1, maxNode - startIdx).coerceAtLeast(1)
    assert_eq!(budget_step(0, 0, 10), 1);
    assert_eq!(budget_step(3, 8, 10), 2);
    // :725-726 coerceAtLeast(1).coerceAtMost(maxNode - startIdx) — 顺序相反,
    // 越界时返回负余量而不是抛错。
    assert_eq!(draw_step(0, 8, 10), 1);
    assert_eq!(draw_step(3, 8, 10), 2);
    assert_eq!(draw_step(5, 11, 10), -1);
}

#[test]
fn room_requested_size_is_062_em_capped_and_floored() {
    // :887 (charSize*0.62).coerceAtMost(dp8).coerceAtLeast(dp5)
    assert_eq!(room_requested_size(13.0, 8.0, 5.0), 8.0);
    assert_eq!(room_requested_size(5.0, 8.0, 5.0), 5.0);
    assert_eq!(room_requested_size(30.0, 8.0, 5.0), 8.0);
}

#[test]
fn name_text_alpha_and_strike_follow_grey_matrix() {
    assert_eq!(name_text_alpha(true), 153);
    assert_eq!(name_text_alpha(false), 255);
    assert!(strike_thru(true, "strikethrough"));
    assert!(!strike_thru(true, "dot"));
    assert!(!strike_thru(false, "strikethrough"));
}

#[test]
fn card_budgets_use_display_name_and_raw_room_blank_check() {
    let courses = vec![
        course("高等数学", 1, 2, "A101"),
        course("线性代数", 3, 1, "   "),
    ];
    let budgets = card_budgets(&courses, 10, 30.0, 4.0, false);
    assert_eq!(budgets.len(), 2);
    assert_eq!(budgets[0].name, display_name(&courses[0], false));
    assert!(budgets[0].has_room);
    assert_eq!(budgets[0].card_height, span_height_px(30.0, 4.0, 0, 2, 10));
    // 预算期 room 判定是 isNotBlank 原文口径(:698), 纯空格算无 room。
    assert!(!budgets[1].has_room);
    assert_eq!(budgets[1].card_height, span_height_px(30.0, 4.0, 2, 1, 10));
}

#[test]
fn plan_card_applies_color_alpha_matrix_and_text_color() {
    let c = course("高等数学", 1, 1, "");
    let env = CardBitmapEnv {
        unified_pad: 4.0,
        name_min: 11.0,
        char_size: 13.0,
        colorless: false,
        use_alias: false,
        use_vert_forms: false,
        holiday_style: "dot",
        dp5: 5.0,
        dp8: 8.0,
    };
    let rect = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(40.0, 80.0));
    // 亮底 0xFFFFF8EB → 暗字 0xFF1D1B20。
    let light = plan_card(rect, &c, false, 0xFFFF_F8EB, &env, &TableMeasure);
    assert_eq!(light.fill.to_srgba_unmultiplied()[3], 200);
    assert_eq!(light.stroke.to_srgba_unmultiplied()[3], 80);
    assert_eq!(light.name_color.to_srgba_unmultiplied()[3], 255);
    assert_eq!(light.name_color.r(), 0x1D);
    assert_eq!(light.name_color.g(), 0x1B);
    assert_eq!(light.name_color.b(), 0x20);
    // 暗底 0xFF1D1B20 → 白字。
    let dark = plan_card(rect, &c, true, 0xFF1D_1B20, &env, &TableMeasure);
    assert_eq!(dark.fill.to_srgba_unmultiplied()[3], 120);
    assert_eq!(dark.name_color.to_srgba_unmultiplied()[3], 153);
    // Color32 内部预乘 alpha, 取原色须走 unmultiplied 面。
    assert_eq!(dark.name_color.to_srgba_unmultiplied()[0], 0xFF);
    // 统一底色开关(colorless): alpha 改走 153/255 档。
    let colorless = CardBitmapEnv {
        colorless: true,
        ..env
    };
    let grey = plan_card(rect, &c, true, 0xFFFF_F8EB, &colorless, &TableMeasure);
    assert_eq!(grey.fill.to_srgba_unmultiplied()[3], 153);
    let normal = plan_card(rect, &c, false, 0xFFFF_F8EB, &colorless, &TableMeasure);
    assert_eq!(normal.fill.to_srgba_unmultiplied()[3], 255);
}

#[test]
fn plan_card_room_label_clamps_to_reserve_band_and_truncates() {
    let c = course("高等数学", 1, 1, "东A101");
    let env = CardBitmapEnv {
        unified_pad: 4.0,
        name_min: 11.0,
        char_size: 13.0,
        colorless: false,
        use_alias: false,
        use_vert_forms: false,
        holiday_style: "dot",
        dp5: 5.0,
        dp8: 8.0,
    };
    // 卡高 80 → availCardH=72, roomReserve=min(7.7,25.2)=7.7,
    // requested=min(8.06,8)=8 → size=min(8, 7.7/1.1=7)=7, baseline=80-4-2.1=73.9。
    let rect = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(20.0, 80.0));
    let plan = plan_card(rect, &c, false, 0xFFFF_F8EB, &env, &TableMeasure);
    let room = plan.room.as_ref().expect("room 非空必出角标");
    assert!((room.size - 7.0).abs() < 1e-4);
    assert!((room.baseline - 73.9).abs() < 1e-4);
    // availRoomW=20-8=12, roomSize=7 → maxChars=floor(12/3.85)=3 → 地板 2 生效为 3,
    // "东A101" 5 字 > 3 → take(2)+"…"。
    assert_eq!(room.text, "东A…");
    assert_eq!(room.color.to_srgba_unmultiplied()[3], 160);
}

#[test]
fn plan_card_routes_latin_group_into_rotated_mesh_path() {
    // Latin>=2 整组不可拆且带旋转中心(:854-863), 编排必须把整组送进
    // paint_rotated 的 mesh 路径(rotation_center=Some), 而非拆成直立字。
    let c = course("大学英语AB", 1, 1, "");
    let env = CardBitmapEnv {
        unified_pad: 4.0,
        name_min: 11.0,
        char_size: 13.0,
        colorless: false,
        use_alias: false,
        use_vert_forms: false,
        holiday_style: "dot",
        dp5: 5.0,
        dp8: 8.0,
    };
    let rect = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(40.0, 200.0));
    let plan = plan_card(rect, &c, false, 0xFFFF_F8EB, &env, &TableMeasure);
    let latin = plan
        .name
        .tokens
        .iter()
        .find(|t| t.kind == sleepy_app::widgets::grid_card::TokenType::Latin)
        .expect("Latin>=2 必须成组保留");
    assert_eq!(latin.text, "AB");
    let (cx, cy) = latin.rotation_center.expect("Latin 组必有旋转中心");
    assert_eq!(cx, rect.center().x);
    assert!(cy > latin.top);
    // 局部基线 = size×0.35(:861)。
    assert!((latin.baseline - latin.size * 0.35).abs() < 1e-5);
}

#[test]
fn plan_card_without_room_skips_label_and_uses_full_height() {
    let c = course("高等数学", 1, 1, "  \n ");
    let env = CardBitmapEnv {
        unified_pad: 4.0,
        name_min: 11.0,
        char_size: 13.0,
        colorless: false,
        use_alias: false,
        use_vert_forms: false,
        holiday_style: "strikethrough",
        dp5: 5.0,
        dp8: 8.0,
    };
    let rect = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(40.0, 80.0));
    let plan = plan_card(rect, &c, true, 0xFFFF_F8EB, &env, &TableMeasure);
    assert!(plan.room.is_none());
    // 绘制期 room 判定走过滤后空集(:769/:773): 纯空格/换行 → 无预留带,
    // 四个字全部放下且块顶居中于 availCardH=72 内。
    assert_eq!(plan.name.tokens.len(), 4);
    let expected_top = 4.0 + (72.0 - 52.0) / 2.0;
    assert!((plan.name.block_top - expected_top).abs() < 1e-4);
    assert!(plan.strike);
}
