use egui::Align;
use sleepy_app::render::grid_card_text_layout::{align, left, sub_max_height, tops, Tops};
use sleepy_core::prefs::grid_text::GridCardTextSpec;

fn steps() -> Vec<f32> {
    (0..=20).map(|i| i as f32 / 20.0).collect()
}

#[test]
fn defaults_reproduce_the_fixed_layout() {
    let spec = GridCardTextSpec::default();
    assert_eq!(
        Tops { name: 26, sub: 78 },
        tops(100, 26, 22, spec.name.y, spec.sub.y)
    );
    assert_eq!(100, sub_max_height(100, spec.sub.max_lines, 13.0, 11.0));
    assert_eq!(Align::Center, align(spec.name.x));
    assert_eq!(10, left(60, 40, 3.0, 30.0, spec.name.x));
}

#[test]
fn lines_never_overlap_or_leave_the_card_and_the_higher_position_is_always_on_top() {
    for name_y in steps() {
        for sub_y in steps() {
            for (name_h, sub_h) in [(26, 22), (13, 11), (60, 40)] {
                let t = tops(100, name_h, sub_h, name_y, sub_y);
                let at = format!("name_y={name_y} sub_y={sub_y}");
                if sub_y >= name_y {
                    assert!(t.name + name_h <= t.sub, "{at}");
                } else {
                    assert!(t.sub + sub_h <= t.name, "{at}");
                }
                assert!(t.name >= 0 && t.name + name_h <= 100, "{at}");
                assert!(t.sub >= 0 && t.sub + sub_h <= 100, "{at}");
            }
        }
    }
}

#[test]
fn extra_sub_lines_leave_one_line_for_the_course_name() {
    assert_eq!(47, sub_max_height(60, 6, 13.0, 11.0));
    assert_eq!(22, sub_max_height(30, 6, 13.0, 11.0));
    assert_eq!(15, sub_max_height(15, 6, 13.0, 11.0));
}

#[test]
fn horizontal_position_moves_the_ink_from_edge_to_edge() {
    let ink_left = |x: f32| left(60, 60, 10.0, 50.0, x) + 10;
    assert_eq!(0, ink_left(0.0));
    assert_eq!(20, ink_left(1.0));
    let positions: Vec<i32> = steps().into_iter().map(ink_left).collect();
    let mut sorted = positions.clone();
    sorted.sort();
    assert_eq!(sorted, positions);
    assert_eq!(Align::Min, align(0.0));
    assert_eq!(Align::Max, align(1.0));
}
