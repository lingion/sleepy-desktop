//! shell-3 交付 3: is_split 输入语义契约锁 — 窗口逻辑尺寸, 不是面板 available_size。
//! 锁的不变量: 判定输入 = 窗口矩形逻辑像素 (物理 inner_size ÷ pixels_per_point);
//! 600dp 边界对位 shell_layout_contract 既有黄金值;
//! available_size 小于窗口时会误判 (判别用例)。

use egui::{pos2, Rect};
use sleepy_app::host::window::{logical_window_size, window_logical_size, WindowSize};
use sleepy_app::shell::layout::is_split;

#[test]
fn physical_inner_size_divides_by_pixels_per_point() {
    // Retina 2x: 物理 1280x1600 → 逻辑 640x800。
    let size = logical_window_size(1280.0, 1600.0, 2.0);
    assert_eq!(size.width.to_bits(), 640.0_f32.to_bits());
    assert_eq!(size.height.to_bits(), 800.0_f32.to_bits());
}

#[test]
fn split_decision_uses_window_logic_size_at_600dp_boundary() {
    // 物理 1200x800 @2x → 逻辑 600x400: 恰好双栏阈值 (黄金值 600dp)。
    let size = logical_window_size(1200.0, 800.0, 2.0);
    assert!(is_split(size.width, size.height), "600dp 横屏必须双栏");
    // 物理 1199.8x800 @2x → 逻辑 599.9: 仍 Compact。
    let size = logical_window_size(1199.8, 800.0, 2.0);
    assert!(!is_split(size.width, size.height));
    // 1x 直传: 1280x800 双栏。
    let size = logical_window_size(1280.0, 800.0, 1.0);
    assert!(is_split(size.width, size.height));
}

#[test]
fn available_size_is_not_the_decision_input_discriminator() {
    // 判别用例: 窗口逻辑 1280x800 (双栏), 但面板 available_size 只剩 500x760
    // (顶栏/边距吃掉)。若误用 available_size 判定会翻成单栏 — 断言两种输入
    // 给出相反结论, 证明输入语义可区分。
    let window = logical_window_size(1280.0, 800.0, 1.0);
    let available = (500.0_f32, 760.0_f32);
    assert!(is_split(window.width, window.height));
    assert!(!is_split(available.0, available.1), "误用面板输入会误判");
}

#[test]
fn window_logical_size_reads_viewport_rect_not_available_size() {
    let viewport = Rect::from_min_size(pos2(10.0, 20.0), egui::vec2(640.0, 480.0));
    let size = window_logical_size(viewport);
    assert_eq!(
        size,
        WindowSize {
            width: 640.0,
            height: 480.0
        }
    );
}

#[test]
fn degenerate_pixels_per_point_falls_back_to_one() {
    // 0/负/非有限 scale 按 1 处理, 不产生 inf/NaN 几何。
    for ppp in [0.0_f32, -1.0, f32::NAN, f32::INFINITY] {
        let size = logical_window_size(1280.0, 800.0, ppp);
        assert_eq!(size.width.to_bits(), 1280.0_f32.to_bits());
        assert_eq!(size.height.to_bits(), 800.0_f32.to_bits());
    }
}
