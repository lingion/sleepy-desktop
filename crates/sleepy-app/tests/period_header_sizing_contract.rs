use sleepy_app::render::period_header_sizing::{
    max_text_scale, solve, ColumnSolveInput, SizingResult, MAX_WIDTH_FRACTION, MIN_TEXT_SCALE,
    MIN_WIDTH_DP,
};
use sleepy_app::screens::schedule::header::adaptive_font_for_preview;

const PAD: f32 = 6.0;
const TOTAL: f32 = 360.0;

fn input(font: f32, width: f32, max_text: f32) -> ColumnSolveInput {
    ColumnSolveInput {
        font_scale: font,
        width_scale: width,
        max_text_scale: max_text,
        min_width_dp: MIN_WIDTH_DP,
        horizontal_pad_dp: PAD,
        total_width_dp: TOTAL,
    }
}

fn solve_text(font: f32, width: f32, max_text: f32, text: f32) -> SizingResult {
    let reserved = move |t: f32| PAD + text * t;
    solve(&input(font, width, max_text), None, &reserved)
}

fn scales() -> Vec<f32> {
    (14..=30).map(|i| i as f32 / 20.0).collect()
}

#[test]
fn defaults_keep_the_content_width_with_the_minimum() {
    assert_eq!(
        SizingResult {
            width_dp: 56.0,
            text_scale: 1.0
        },
        solve_text(1.0, 1.0, 2.0, 50.0)
    );
    assert_eq!(
        SizingResult {
            width_dp: 46.0,
            text_scale: 1.0
        },
        solve_text(1.0, 1.0, 2.0, 30.0)
    );
    assert_eq!(
        SizingResult {
            width_dp: 56.0,
            text_scale: 0.8
        },
        solve_text(1.0, 1.0, 0.8, 50.0)
    );
}

#[test]
fn text_always_fits_the_column_and_stays_readable() {
    for font in scales() {
        for width in scales() {
            for text in [30.0, 50.0, 90.0, 200.0] {
                let r = solve_text(font, width, 2.0, text);
                let at = format!("font={font} width={width} text={text} {r:?}");
                assert!(PAD + text * r.text_scale <= r.width_dp + 0.01, "{at}");
                assert!(r.text_scale >= MIN_TEXT_SCALE - 0.001, "{at}");
                assert!(r.text_scale <= font + 0.001, "{at}");
            }
        }
    }
}

#[test]
fn width_follows_the_slider_and_stops_at_the_share_of_the_grid() {
    let widths: Vec<f32> = scales()
        .into_iter()
        .map(|w| solve_text(1.0, w, 2.0, 50.0).width_dp)
        .collect();
    let mut sorted = widths.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    assert_eq!(sorted, widths);
    assert!(widths[0] < 56.0 && *widths.last().unwrap() > 56.0);
    assert!((solve_text(1.0, 1.5, 2.0, 100.0).width_dp - TOTAL * MAX_WIDTH_FRACTION).abs() < 0.01);
    assert!((solve_text(1.0, 1.0, 2.0, 200.0).width_dp - 206.0).abs() < 0.01);
}

#[test]
fn narrowing_uses_up_the_reserved_width_before_shrinking_text() {
    let drawn_text = 35.0;
    let reserved = |t: f32| PAD + 50.0 * t;
    let drawn_closure = move |t: f32| PAD + drawn_text * t;
    let drawn_ref: &dyn Fn(f32) -> f32 = &drawn_closure;
    let drawn = |width: f32| solve(&input(1.0, width, 1.0), Some(drawn_ref), &reserved);
    assert_eq!(
        SizingResult {
            width_dp: 56.0,
            text_scale: 1.0
        },
        drawn(1.0)
    );
    assert_eq!(1.0, drawn(0.8).text_scale);
    for width in scales() {
        let r = drawn(width);
        assert!(
            PAD + drawn_text * r.text_scale <= r.width_dp + 0.01,
            "{width} {r:?}"
        );
    }
    assert!(drawn(0.7).text_scale < 1.0);
}

#[test]
fn a_column_reserved_too_narrow_grows_to_the_text_actually_drawn() {
    let reserved = |t: f32| PAD + 50.0 * t;
    let drawn_closure = |t: f32| PAD + 70.0 * t;
    let drawn_ref: &dyn Fn(f32) -> f32 = &drawn_closure;
    assert_eq!(
        SizingResult {
            width_dp: 76.0,
            text_scale: 1.0
        },
        solve(&input(1.0, 1.0, 1.0), Some(drawn_ref), &reserved)
    );
}

#[test]
fn enlarged_text_is_capped_by_row_height() {
    assert!((solve_text(1.5, 1.0, 2.0, 50.0).text_scale - 1.5).abs() < 0.001);
    assert!((solve_text(1.5, 1.0, 1.2, 50.0).text_scale - 1.2).abs() < 0.001);
    assert!((solve_text(1.5, 1.0, 0.8, 50.0).text_scale - 0.8).abs() < 0.001);
    assert!((solve_text(0.8, 1.0, 0.8, 50.0).text_scale - 0.64).abs() < 0.001);
}

#[test]
fn three_line_text_that_fills_the_row_has_no_room_to_grow() {
    let label = adaptive_font_for_preview(80.0, 50.0).label_size;
    let at = |height: f32| max_text_scale(height, 1.0, 1.0, Some(label), false);
    assert!((at(50.0) - 1.0).abs() < 0.001);
    assert!(at(80.0) > 1.4);
}

#[test]
fn legacy_text_grows_until_its_rows_fill_the_height() {
    assert!((max_text_scale(59.5, 1.0, 1.0, None, false) - 2.0).abs() < 0.001);
    assert!(
        max_text_scale(59.5, 1.0, 1.0, None, true) > max_text_scale(59.5, 1.0, 1.0, None, false)
    );
    assert!((max_text_scale(29.0, 1.0, 1.0, None, false) - 1.0).abs() < 0.001);
    assert!((max_text_scale(14.375, 1.0, 1.0, None, false) - 0.5).abs() < 0.001);
}
