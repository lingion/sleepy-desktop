use egui::Align;
use sleepy_app::render::grid_card_text_layout::{align, line_left, sub_max_height, tops, Tops};
use sleepy_core::prefs::grid_text::GridCardTextSpec;

fn steps() -> Vec<f32> {
    (0..=20).map(|i| i as f32 / 20.0).collect()
}

#[test]
fn defaults_reproduce_the_fixed_layout() {
    let spec = GridCardTextSpec::default();
    assert_eq!(
        Tops {
            name: 26.0,
            sub: 78.0
        },
        tops(100.0, 26.0, 22.0, spec.name.y, spec.sub.y)
    );
    assert_eq!(100.0, sub_max_height(100.0, spec.sub.max_lines, 13.0, 11.0));
    assert_eq!(Align::Center, align(spec.name.x));
    assert_eq!(20.0, line_left(60.0, 20.0, 20.0, spec.name.x));
}

#[test]
fn default_placement_centers_the_name_and_pins_the_sub_line_to_the_bottom() {
    let spec = GridCardTextSpec::default();
    let placed = tops(60.0, 13.0, 11.0, spec.name.y, spec.sub.y);
    assert_eq!(
        Tops {
            name: 18.0,
            sub: 49.0
        },
        placed
    );
}

#[test]
fn lines_never_overlap_or_leave_the_card_and_the_higher_position_is_always_on_top() {
    for name_y in steps() {
        for sub_y in steps() {
            for (name_h, sub_h) in [(26.0, 22.0), (13.0, 11.0), (60.0, 40.0)] {
                let t = tops(100.0, name_h, sub_h, name_y, sub_y);
                let at = format!("name_y={name_y} sub_y={sub_y}");
                if sub_y >= name_y {
                    assert!(t.name + name_h <= t.sub, "{at}");
                } else {
                    assert!(t.sub + sub_h <= t.name, "{at}");
                }
                assert!(t.name >= 0.0 && t.name + name_h <= 100.0, "{at}");
                assert!(t.sub >= 0.0 && t.sub + sub_h <= 100.0, "{at}");
            }
        }
    }
}

#[test]
fn extra_sub_lines_leave_one_line_for_the_course_name() {
    assert_eq!(47.0, sub_max_height(60.0, 6, 13.0, 11.0));
    assert_eq!(22.0, sub_max_height(30.0, 6, 13.0, 11.0));
    assert_eq!(15.0, sub_max_height(15.0, 6, 13.0, 11.0));
}

#[test]
fn horizontal_position_moves_the_ink_from_edge_to_edge() {
    let left_edge = |x: f32| line_left(60.0, 40.0, 40.0, x);
    assert_eq!(0.0, left_edge(0.0));
    assert_eq!(20.0, left_edge(1.0));
    let positions: Vec<f32> = steps().into_iter().map(left_edge).collect();
    assert!(positions.windows(2).all(|pair| pair[0] <= pair[1]));
    assert_eq!(Align::Min, align(0.0));
    assert_eq!(Align::Max, align(1.0));
}

#[test]
fn line_left_places_each_line_by_its_alignment_inside_the_block() {
    let (width, ink) = (100.0, 60.0);
    assert_eq!(5.0, line_left(width, ink, 20.0, 0.125));
    assert_eq!(45.0, line_left(width, ink, 20.0, 0.625));
    assert_eq!(75.0, line_left(width, ink, 20.0, 0.875));
}

#[test]
fn line_left_uses_the_widest_line_as_the_ink_block_for_uneven_lines() {
    let (width, ink) = (100.0, 60.0);
    let lines = [30.0, 60.0, 45.0];
    let at = |x: f32| -> Vec<f32> {
        lines
            .iter()
            .map(|line_width| line_left(width, ink, *line_width, x))
            .collect()
    };
    assert_eq!(vec![0.0, 0.0, 0.0], at(0.0));
    assert_eq!(vec![35.0, 20.0, 27.5], at(0.5));
    assert_eq!(vec![70.0, 40.0, 55.0], at(1.0));
}
