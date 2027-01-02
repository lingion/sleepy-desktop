//! 契约锁: 网格卡片文字与节次栏尺寸的偏好 (grid-text)。
//! 折算来源: GridAppearancePrefsTest (v1.1.3, 6def7b5)。
//! 另锁: 非有限浮点回落默认、备份编解码后行数键仍为整型。

use indexmap::IndexMap;
use sleepy_core::prefs::codec::{self, PrefType, PrefsSnapshot};
use sleepy_core::prefs::grid_text::{GridCardTextSpec, GridTextSpec};
use sleepy_core::prefs::keys::*;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs, PrefsStore};

fn fresh() -> AppPrefs<JsonFilePrefs> {
    AppPrefs::new(JsonFilePrefs::in_memory())
}

#[test]
fn unset_values_are_the_original_appearance() {
    let p = fresh();
    assert_eq!(GridCardTextSpec::default(), p.get_grid_card_text());
    assert_eq!(1.0, p.get_period_header_font_scale());
    assert_eq!(1.0, p.get_period_header_width_scale());
}

#[test]
fn card_text_round_trips_each_field() {
    let mut p = fresh();
    let spec = GridCardTextSpec {
        name: GridTextSpec {
            scale: 1.25,
            max_lines: 3,
            x: 0.1,
            y: 0.2,
        },
        sub: GridTextSpec {
            scale: 0.8,
            max_lines: 4,
            x: 0.9,
            y: 0.6,
        },
    };
    p.set_grid_card_text(&spec);
    assert_eq!(spec, p.get_grid_card_text());
}

#[test]
fn out_of_range_values_are_clamped_on_write() {
    let mut p = fresh();
    p.set_grid_card_text(&GridCardTextSpec {
        name: GridTextSpec {
            scale: 9.0,
            max_lines: 99,
            x: -1.0,
            y: 2.0,
        },
        sub: GridTextSpec {
            scale: 0.0,
            max_lines: 0,
            x: 2.0,
            y: -1.0,
        },
    });
    assert_eq!(
        GridCardTextSpec {
            name: GridTextSpec {
                scale: 1.6,
                max_lines: 10,
                x: 0.0,
                y: 1.0,
            },
            sub: GridTextSpec {
                scale: 0.7,
                max_lines: 1,
                x: 1.0,
                y: 0.0,
            },
        },
        p.get_grid_card_text()
    );
    p.set_period_header_font_scale(5.0);
    p.set_period_header_width_scale(0.0);
    assert_eq!(1.5, p.get_period_header_font_scale());
    assert_eq!(0.7, p.get_period_header_width_scale());
}

#[test]
fn out_of_range_stored_values_are_clamped_on_read() {
    let mut p = fresh();
    p.store_mut().put_float(KEY_GRID_NAME_TEXT_SCALE, 9.0);
    p.store_mut().put_int(KEY_GRID_NAME_MAX_LINES, 99);
    p.store_mut().put_float(KEY_GRID_SUB_POS_X, -3.0);
    p.store_mut().put_int(KEY_GRID_SUB_MAX_LINES, 0);
    p.store_mut().put_float(KEY_PERIOD_HEADER_FONT_SCALE, 0.1);
    p.store_mut().put_float(KEY_PERIOD_HEADER_WIDTH_SCALE, 7.0);
    let got = p.get_grid_card_text();
    assert_eq!(1.6, got.name.scale);
    assert_eq!(10, got.name.max_lines);
    assert_eq!(0.0, got.sub.x);
    assert_eq!(1, got.sub.max_lines);
    assert_eq!(0.7, p.get_period_header_font_scale());
    assert_eq!(1.5, p.get_period_header_width_scale());
}

#[test]
fn non_finite_values_fall_back_to_defaults() {
    let mut p = fresh();
    p.set_grid_card_text(&GridCardTextSpec {
        name: GridTextSpec {
            scale: f32::NAN,
            max_lines: 6,
            x: f32::INFINITY,
            y: f32::NEG_INFINITY,
        },
        sub: GridTextSpec {
            scale: f32::INFINITY,
            max_lines: 2,
            x: f32::NAN,
            y: 1.0,
        },
    });
    assert_eq!(GridCardTextSpec::default(), p.get_grid_card_text());
    p.set_period_header_font_scale(f32::NAN);
    assert_eq!(1.0, p.get_period_header_font_scale());
    p.set_period_header_width_scale(f32::INFINITY);
    assert_eq!(1.0, p.get_period_header_width_scale());
}

#[test]
fn grid_card_text_write_notifies_once() {
    let mut p = fresh();
    let sub = p.subscribe_changes();
    p.set_grid_card_text(&GridCardTextSpec::default());
    let mut got = Vec::new();
    while let Ok(key) = sub.try_recv() {
        got.push(key);
    }
    assert_eq!(got, vec![KEY_GRID_NAME_TEXT_SCALE]);
}

#[test]
fn line_counts_stay_int_after_backup_round_trip() {
    let mut p = fresh();
    p.set_grid_card_text(&GridCardTextSpec::default());
    let mut files = IndexMap::new();
    files.insert("sleepy_prefs".to_string(), codec::collect(p.store().all()));
    let text = codec::encode(&PrefsSnapshot { files });
    let back = codec::decode(&text).unwrap();
    let entries = &back.files.get("sleepy_prefs").unwrap().entries;
    let name = entries.get(KEY_GRID_NAME_MAX_LINES).unwrap();
    let sub = entries.get(KEY_GRID_SUB_MAX_LINES).unwrap();
    assert_eq!(name.kind, PrefType::INT);
    assert_eq!(name.number, 6);
    assert_eq!(sub.kind, PrefType::INT);
    assert_eq!(sub.number, 2);
}
