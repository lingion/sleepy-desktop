//! B04 日期选择器组件（对照安卓 v1.1.0 b356e2349 `ui/component/DateTimePickers.kt:121-516`）。
//!
//! 本模块实现 `DatePickerField`（日期输入字段 + 日历按钮 + 日期选择弹窗）与
//! `SleepyDatePicker` 的日历本体；时间选择器见 `render/time_picker.rs`。
//!
//! 尺寸/颜色取自安卓源码与 Material3 1.5.0 官方 token（本机 gradle 缓存字节码核对）：
//! - 弹窗容器 `surfaceContainerHigh`、`extraLarge` 28dp 圆角（DatePickerModalTokens）；
//! - 日期格 40dp 圆形、选中 `primary`/`onPrimary`、今天未选中 1dp `primary` 描边、
//!   未选中 `onSurface`、禁用内容 `onSurface` 38% 透明；字档 bodyLarge 16sp；
//! - 头部最小高 120dp、标题 padding 24/12/16、headline padding 24/12/12；
//! - 导航行 56dp、水平 12dp、月份按钮内边距 12dp、间隔 8dp、18dp 下拉箭头；
//! - 月网格 水平 12dp、星期行 48dp、6 行 × 48dp；
//! - 年份网格 3 列、高 335dp、行距 16dp、年格 72×36dp 胶囊；
//! - 确认按钮经典态 `medium` 12dp 圆角，玻璃态原生动作；取消按钮经典态
//!   `secondaryContainer`/`onSecondaryContainer`，玻璃态原生动作；
//! - 写回 `yyyy-MM-dd`，时区硬编码 `Asia/Shanghai`（`:490-493`）。
//!
//! 交互状态机与绘制分离：`DatePickerState` / `DatePickerMode` 是可单测的纯数据。

use chrono::{Datelike, NaiveDate};
use egui::{Color32, Pos2, Rect};

use crate::render::icons;
use crate::render::strings::resolve_string;
use crate::render::time_picker::{block_button, paint_dialog_actions};
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};
use sleepy_core::prefs::store::UiStyle;

/// 日期格边长 40dp（DatePickerModalTokens.DateContainerHeight/Width）。
pub const DAY_CELL_DP: f32 = 40.0;
/// 日期格行高 48dp（`:368` Row.height(48.dp)）。
pub const DAY_ROW_DP: f32 = 48.0;
/// 星期行高 48dp（`:353`）。
pub const WEEKDAY_ROW_DP: f32 = 48.0;
/// 月网格 6 行（`:366`）。
pub const DAY_ROWS: usize = 6;
/// 头部最小高 120dp（`:199`）。
pub const HEADER_MIN_DP: f32 = 120.0;
/// 导航行高 56dp（`:276`）。
pub const NAV_ROW_DP: f32 = 56.0;
/// 主体区固定高 336dp（`:300`）。
pub const BODY_HEIGHT_DP: f32 = 336.0;
/// 年份网格高 335dp（`:398`）。
pub const YEAR_GRID_HEIGHT_DP: f32 = 335.0;
/// 年格尺寸 72×36dp（`:411`）。
pub const YEAR_CELL_W_DP: f32 = 72.0;
pub const YEAR_CELL_H_DP: f32 = 36.0;
/// 年份网格 3 列、行距 16dp（`:398`）。
pub const YEAR_COLUMNS: usize = 3;
pub const YEAR_ROW_GAP_DP: f32 = 16.0;
/// 面板最小宽 360dp（`:196`）。
pub const PANEL_MIN_W_DP: f32 = 360.0;
/// 今天描边 1dp（DatePickerModalTokens.DateTodayContainerOutlineWidth）。
pub const TODAY_BORDER_DP: f32 = 1.0;
/// 禁用内容 alpha 38%（Material3 disabled content）。
pub const DISABLED_ALPHA: f32 = 0.38;
/// 默认年份范围 1900..=2100（Material3 DatePickerState yearRange 默认值）。
pub const DEFAULT_YEAR_RANGE: (i32, i32) = (1900, 2100);
/// 写回时区固定 `Asia/Shanghai`（`:490-493`），中国无夏令时，固定 +8 小时。
pub const SHANGHAI_OFFSET_SECONDS: i64 = 8 * 3600;

/// 展示模式（`DisplayMode.Picker` / `DisplayMode.Input`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatePickerMode {
    Calendar,
    Input,
}

/// 日期选择器状态（`rememberDatePickerState` 的桌面投影）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DatePickerState {
    /// 当前展示的年份（年份网格选中高亮用）。
    pub displayed_year: i32,
    /// 当前展示的月份 1..=12。
    pub displayed_month: u32,
    /// 选中日期（未选为 None）。
    pub selected: Option<NaiveDate>,
    /// 今天（今天描边与高亮用；金像夹具固定为 2026-12-07）。
    pub today: NaiveDate,
    /// 年份网格是否展开。
    pub years_visible: bool,
    /// 年份范围（含端点）。
    pub year_range: (i32, i32),
    /// 展示模式。
    pub mode: DatePickerMode,
}

impl DatePickerState {
    pub fn new(today: NaiveDate) -> Self {
        Self {
            displayed_year: today.year(),
            displayed_month: today.month(),
            selected: Some(today),
            today,
            years_visible: false,
            year_range: DEFAULT_YEAR_RANGE,
            mode: DatePickerMode::Calendar,
        }
    }

    /// 从 `yyyy-MM-dd` 文本构造（解析失败回落到 today）。
    pub fn from_value(value: &str, today: NaiveDate) -> Self {
        let mut state = Self::new(today);
        if let Ok(date) = NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d") {
            state.selected = Some(date);
            state.displayed_year = date.year();
            state.displayed_month = date.month();
        }
        state
    }

    /// 当前展示月份的 1 号。
    pub fn displayed_first(&self) -> NaiveDate {
        NaiveDate::from_ymd_opt(self.displayed_year, self.displayed_month, 1)
            .unwrap_or_else(|| self.today.with_day(1).unwrap_or(self.today))
    }

    /// 上/下一个月（钳制在年份范围内）。
    pub fn shift_month(&mut self, delta: i32) {
        let first = self.displayed_first();
        let total = (first.year() - self.year_range.0) * 12 + (first.month() as i32 - 1) + delta;
        let max = (self.year_range.1 - self.year_range.0 + 1) * 12 - 1;
        let clamped = total.clamp(0, max);
        let year = self.year_range.0 + clamped / 12;
        let month = (clamped % 12 + 1) as u32;
        self.displayed_year = year;
        self.displayed_month = month;
    }

    /// 月份能否向前/向后翻（`pager.currentPage > 0` / `< monthCount - 1`，`:285-291`）。
    pub fn can_prev(&self) -> bool {
        let first = self.displayed_first();
        first.year() > self.year_range.0 || first.month() > 1
    }

    pub fn can_next(&self) -> bool {
        let first = self.displayed_first();
        first.year() < self.year_range.1 || first.month() < 12
    }

    /// 年份是否可选（`selectableDates.isSelectableYear`，`:344`）。
    pub fn year_selectable(&self, year: i32) -> bool {
        year >= self.year_range.0 && year <= self.year_range.1
    }

    /// 选中某天（可选日期闸由调用方传 `selectable`）。
    pub fn select(&mut self, date: NaiveDate, selectable: impl Fn(NaiveDate) -> bool) -> bool {
        if !self.year_selectable(date.year()) || !selectable(date) {
            return false;
        }
        self.selected = Some(date);
        true
    }

    /// 年份网格选年：切到该年同月（`GlassDateCalendar` 的 `onYear`，`:301-308`）。
    pub fn pick_year(&mut self, year: i32) {
        if self.year_selectable(year) {
            self.displayed_year = year;
            self.years_visible = false;
        }
    }

    /// 确认写回：`Instant.ofEpochMilli(millis).atZone(ZoneId.of("Asia/Shanghai")).toLocalDate()`
    /// 再 `ISO_LOCAL_DATE`（`:490-493`）。
    pub fn confirm_text(&self) -> Option<String> {
        let date = self.selected?;
        Some(format_shanghai_date(date_to_utc_midnight_millis(date)))
    }

    /// 模式切换（`:203-206`）：日历 ↔ 输入。
    pub fn toggle_mode(&mut self) {
        self.mode = match self.mode {
            DatePickerMode::Calendar => DatePickerMode::Input,
            DatePickerMode::Input => DatePickerMode::Calendar,
        };
    }
}

/// `LocalDate` → UTC 零点毫秒（`GlassDateMonth` 的 `atStartOfDay(ZoneOffset.UTC)`，`:373`）。
pub fn date_to_utc_midnight_millis(date: NaiveDate) -> i64 {
    let epoch = NaiveDate::from_ymd_opt(1970, 1, 1).expect("epoch");
    date.signed_duration_since(epoch).num_milliseconds()
}

/// 毫秒 → `Asia/Shanghai` 本地日期 → `yyyy-MM-dd`（`:490-493`）。
pub fn format_shanghai_date(utc_millis: i64) -> String {
    let epoch = NaiveDate::from_ymd_opt(1970, 1, 1).expect("epoch");
    let local_seconds = utc_millis.div_euclid(1000) + SHANGHAI_OFFSET_SECONDS;
    let days = local_seconds.div_euclid(86_400);
    let date = epoch
        .checked_add_signed(chrono::Duration::days(days))
        .unwrap_or(epoch);
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}

/// 月份第一天在周网格中的偏移（周一为一周首日，`WeekFields` 默认 ISO）。
/// 返回 0..=6。
pub fn month_offset(first: NaiveDate) -> u32 {
    first.weekday().num_days_from_monday()
}

/// 某年某月的天数。
pub fn days_in_month(year: i32, month: u32) -> u32 {
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap();
    next.unwrap().signed_duration_since(first).num_days() as u32
}

/// 某单元格（行, 列）的日期；不在本月范围返回 None。
pub fn cell_date(state: &DatePickerState, row: usize, column: usize) -> Option<NaiveDate> {
    let first = state.displayed_first();
    let offset = month_offset(first) as i32;
    let number = row as i32 * 7 + column as i32 - offset + 1;
    if number < 1 || number > days_in_month(state.displayed_year, state.displayed_month) as i32 {
        return None;
    }
    NaiveDate::from_ymd_opt(state.displayed_year, state.displayed_month, number as u32)
}

/// 日期格内容色（`GlassDateMonth` 的 `content` 分支，`:380-386`）。
pub fn day_content_color(
    scheme: &WakeUpColorScheme,
    selected: bool,
    enabled: bool,
    is_today: bool,
) -> Color32 {
    if selected && enabled {
        scheme.on_primary
    } else if selected {
        disabled(scheme.on_primary)
    } else if !enabled {
        disabled(scheme.on_surface)
    } else if is_today {
        scheme.primary
    } else {
        scheme.on_surface
    }
}

/// 日期格底色（`:374-378`）。
pub fn day_container_color(scheme: &WakeUpColorScheme, selected: bool, enabled: bool) -> Color32 {
    if selected && enabled {
        scheme.primary
    } else if selected {
        disabled(scheme.primary)
    } else {
        Color32::TRANSPARENT
    }
}

fn disabled(color: Color32) -> Color32 {
    let a = (DISABLED_ALPHA * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

/// 月份标题文本，随界面语种显示。
pub fn month_label(state: &DatePickerState) -> String {
    month_year_text(
        state.displayed_year,
        state.displayed_month,
        &crate::render::strings::current_ui_locale(),
    )
}

const ENGLISH_MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const ENGLISH_MONTH_ABBRS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

const SPANISH_MONTH_NAMES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

const SPANISH_MONTH_ABBRS: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic",
];

fn month_year_text(year: i32, month: u32, locale: &str) -> String {
    let index = month as usize - 1;
    match locale {
        "zh-CN" | "zh-TW" | "ja" => format!("{year}年{month}月"),
        "es" => format!("{} de {year}", SPANISH_MONTH_NAMES[index]),
        _ => format!("{} {year}", ENGLISH_MONTH_NAMES[index]),
    }
}

fn headline_date_text(date: NaiveDate, locale: &str) -> String {
    let index = date.month() as usize - 1;
    match locale {
        "zh-CN" | "zh-TW" | "ja" => format!("{}年{}月{}日", date.year(), date.month(), date.day()),
        "es" => format!(
            "{} {} {}",
            date.day(),
            SPANISH_MONTH_ABBRS[index],
            date.year()
        ),
        _ => format!(
            "{} {}, {}",
            ENGLISH_MONTH_ABBRS[index],
            date.day(),
            date.year()
        ),
    }
}

/// 完整日期文案（对应安卓 `FormatStyle.FULL`），随界面语种显示。
pub fn full_date_text(date: NaiveDate, locale: &str) -> String {
    let month = date.month() as usize - 1;
    let weekday = date.weekday().num_days_from_monday() as usize;
    let (year, number, day) = (date.year(), date.month(), date.day());
    match locale {
        "zh-CN" => format!(
            "{year}年{number}月{day}日星期{}",
            ["一", "二", "三", "四", "五", "六", "日"][weekday]
        ),
        "zh-TW" => format!(
            "{year}年{number}月{day}日 星期{}",
            ["一", "二", "三", "四", "五", "六", "日"][weekday]
        ),
        "ja" => format!(
            "{year}年{number}月{day}日{}曜日",
            ["月", "火", "水", "木", "金", "土", "日"][weekday]
        ),
        "es" => format!(
            "{}, {day} de {} de {year}",
            [
                "lunes",
                "martes",
                "miércoles",
                "jueves",
                "viernes",
                "sábado",
                "domingo"
            ][weekday],
            SPANISH_MONTH_NAMES[month]
        ),
        _ => format!(
            "{}, {} {day}, {year}",
            [
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday"
            ][weekday],
            ENGLISH_MONTH_NAMES[month]
        ),
    }
}

/// 星期表头（周一..周日，窄体），随界面语种显示。
fn narrow_weekday_headers(locale: &str) -> [&'static str; 7] {
    match locale {
        "zh-CN" | "zh-TW" => ["一", "二", "三", "四", "五", "六", "日"],
        "ja" => ["月", "火", "水", "木", "金", "土", "日"],
        "es" => ["L", "M", "X", "J", "V", "S", "D"],
        _ => ["M", "T", "W", "T", "F", "S", "S"],
    }
}

/// 弹窗容器圆角：经典 `extraLarge` 28dp，玻璃态 `FlClashGlassShape(34)` 折算 28dp 连续曲率。
pub fn dialog_corner() -> f32 {
    corner_radius(ShapeToken::ExtraLarge)
}

/// 弹窗容器底色：经典 `surfaceContainerHigh`，玻璃态透明载体重绘（本层透明，
/// 由宿主玻璃材质承载）。
pub fn dialog_container_color(scheme: &WakeUpColorScheme, style: UiStyle, glass: bool) -> Color32 {
    if style == UiStyle::LiquidGlass && glass {
        Color32::TRANSPARENT
    } else {
        scheme.surface_container_high
    }
}

/// 日期字段：`DateTimePickers.kt:435-479`。返回 true 表示点击了日历按钮。
pub fn paint_date_field(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    value: &str,
    label: &str,
    width: f32,
    is_error: bool,
) -> bool {
    let mut clicked = false;
    let icon_w = 48.0;
    let field_w = (width - icon_w - 4.0).max(0.0);
    let field_rect = Rect::from_min_size(ui.cursor().min, egui::vec2(field_w, 56.0));
    ui.painter().rect_filled(
        field_rect,
        corner_radius(ShapeToken::Medium),
        scheme.surface_container_highest,
    );
    let painter = ui.painter();
    let label_color = if is_error {
        scheme.error
    } else {
        scheme.on_surface_variant
    };
    let label_galley = painter.layout_no_wrap(
        label.to_string(),
        text_format(TypeToken::BodySmall).font_id,
        label_color,
    );
    painter.galley(
        Pos2::new(field_rect.left() + 12.0, field_rect.top() + 8.0),
        label_galley,
        label_color,
    );
    let value_galley = painter.layout_no_wrap(
        value.to_string(),
        text_format(TypeToken::BodyMedium).font_id,
        scheme.on_surface,
    );
    painter.galley(
        Pos2::new(field_rect.left() + 12.0, field_rect.top() + 26.0),
        value_galley,
        scheme.on_surface,
    );
    ui.allocate_rect(field_rect, egui::Sense::hover());
    ui.add_space(4.0);
    let (icon_rect, response) =
        ui.allocate_exact_size(egui::vec2(icon_w, 48.0), egui::Sense::click());
    let icon_box = Rect::from_center_size(icon_rect.center(), egui::vec2(24.0, 24.0));
    icons::paint_icon(
        ui.painter(),
        &icons::CALENDAR_MONTH_OUTLINED,
        icon_box,
        scheme.primary,
    );
    clicked |= response.clicked();
    clicked
}

/// 画整个日期选择面板（不含弹窗容器与确认/取消按钮）。
pub fn paint_date_panel(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    state: &mut DatePickerState,
    show_mode_toggle: bool,
    selectable: &dyn Fn(NaiveDate) -> bool,
) {
    paint_date_panel_impl(ui, scheme, state, show_mode_toggle, selectable, false);
}

fn paint_date_panel_impl(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    state: &mut DatePickerState,
    show_mode_toggle: bool,
    selectable: &dyn Fn(NaiveDate) -> bool,
    glass: bool,
) {
    let panel_w = if glass {
        ui.available_width()
    } else {
        ui.available_width().max(PANEL_MIN_W_DP)
    };
    // 头部（`:198-222`）：最小高 120dp，标题 labelLarge + 标题 headlineLarge + 模式切换。
    // `allocate_exact_size` 先申报占用的矩形再在其中绘制：闭包只用 painter 画而不
    // 申报空间会让光标几乎不动，后面的导航行/月网格会从头部同一起点画起，
    // 造成标题、headline、星期行层层重叠（原 `allocate_ui` 写法的问题）。
    let (header, _header_response) =
        ui.allocate_exact_size(egui::vec2(panel_w, HEADER_MIN_DP), egui::Sense::hover());
    let painter = ui.painter();
    let title_galley = painter.layout_no_wrap(
        resolve_string("select_date"),
        text_format(TypeToken::LabelLarge).font_id,
        scheme.on_surface_variant,
    );
    painter.galley(
        Pos2::new(header.left() + 24.0, header.top() + 16.0),
        title_galley,
        scheme.on_surface_variant,
    );
    let locale = crate::render::strings::current_ui_locale();
    let headline = state
        .selected
        .map(|d| headline_date_text(d, &locale))
        .unwrap_or_else(|| resolve_string("select_date"));
    let headline_galley = painter.layout_no_wrap(
        headline,
        text_format(TypeToken::HeadlineLarge).font_id,
        scheme.on_surface_variant,
    );
    painter.galley(
        Pos2::new(
            header.left() + 24.0,
            header.bottom() - 12.0 - headline_galley.size().y,
        ),
        headline_galley,
        scheme.on_surface_variant,
    );
    if show_mode_toggle {
        let toggle_box = Rect::from_center_size(
            Pos2::new(header.right() - 12.0 - 24.0, header.bottom() - 12.0 - 24.0),
            egui::vec2(24.0, 24.0),
        );
        let icon = if state.mode == DatePickerMode::Calendar {
            &icons::EDIT_FILLED
        } else {
            &icons::DATE_RANGE_FILLED
        };
        icons::paint_icon(ui.painter(), icon, toggle_box, scheme.on_surface_variant);
        let response = ui.interact(
            Rect::from_center_size(toggle_box.center(), egui::vec2(48.0, 48.0)),
            ui.scope_id().with("date_mode_toggle"),
            egui::Sense::click(),
        );
        if response.clicked() {
            state.toggle_mode();
        }
    }
    let divider = Rect::from_min_size(
        Pos2::new(header.left(), header.bottom() - 0.5),
        egui::vec2(panel_w, 0.5),
    );
    ui.painter()
        .rect_filled(divider, 0.0, scheme.outline_variant);

    if state.mode == DatePickerMode::Input {
        // 输入模式：本批只绘制只读提示，输入解析归后续接入批。
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(panel_w, BODY_HEIGHT_DP), egui::Sense::hover());
        let galley = ui.painter().layout_no_wrap(
            "yyyy-MM-dd".to_string(),
            text_format(TypeToken::BodyMedium).font_id,
            scheme.on_surface,
        );
        ui.painter().galley(
            rect.center() - galley.size() / 2.0,
            galley,
            scheme.on_surface,
        );
        return;
    }

    if state.years_visible {
        paint_year_grid(ui, scheme, state, panel_w);
        return;
    }

    // 导航行（`:275-293`）。
    let nav = Rect::from_min_size(ui.cursor().min, egui::vec2(panel_w, NAV_ROW_DP));
    let painter = ui.painter();
    let month_galley = painter.layout_no_wrap(
        month_label(state),
        text_format(TypeToken::LabelLarge).font_id,
        scheme.on_surface,
    );
    let month_box_w = month_galley.size().x + 24.0 + 8.0 + 18.0;
    let month_rect = Rect::from_min_size(
        Pos2::new(nav.left() + 12.0, nav.top() + (NAV_ROW_DP - 40.0) / 2.0),
        egui::vec2(month_box_w, 40.0),
    );
    painter.galley(
        Pos2::new(
            month_rect.left() + 12.0,
            month_rect.center().y - month_galley.size().y / 2.0,
        ),
        month_galley,
        scheme.on_surface,
    );
    let arrow_box = Rect::from_center_size(
        Pos2::new(month_rect.right() - 12.0 - 9.0, month_rect.center().y),
        egui::vec2(18.0, 18.0),
    );
    let rotation = if state.years_visible {
        std::f32::consts::PI
    } else {
        0.0
    };
    paint_rotated_icon(
        ui.painter(),
        &icons::ARROW_DROP_DOWN_FILLED,
        arrow_box,
        scheme.on_surface,
        rotation,
    );
    let month_response = ui.interact(
        month_rect,
        ui.scope_id().with("date_month_button"),
        egui::Sense::click(),
    );
    if month_response.clicked() {
        state.years_visible = !state.years_visible;
    }
    if !state.years_visible {
        let right_edge = nav.right() - 12.0;
        for (enabled, delta, icon, id) in [
            (
                state.can_prev(),
                -1,
                &icons::KEYBOARD_ARROW_LEFT_FILLED,
                "date_prev",
            ),
            (
                state.can_next(),
                1,
                &icons::KEYBOARD_ARROW_RIGHT_FILLED,
                "date_next",
            ),
        ] {
            let center = Pos2::new(
                right_edge - if delta < 0 { 72.0 } else { 24.0 },
                nav.center().y,
            );
            let tint = if enabled {
                scheme.on_surface
            } else {
                disabled(scheme.on_surface)
            };
            let icon_box = Rect::from_center_size(center, egui::vec2(24.0, 24.0));
            icons::paint_icon(ui.painter(), icon, icon_box, tint);
            let hit = Rect::from_center_size(center, egui::vec2(48.0, 48.0));
            let response = ui.interact(hit, ui.scope_id().with(id), egui::Sense::click());
            if enabled && response.clicked() {
                state.shift_month(delta);
            }
        }
    }
    ui.allocate_rect(nav, egui::Sense::hover());

    paint_month_grid(ui, scheme, state, panel_w, selectable);
}

fn paint_month_grid(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    state: &mut DatePickerState,
    panel_w: f32,
    selectable: &dyn Fn(NaiveDate) -> bool,
) {
    let left = ui.cursor().min.x + 12.0;
    let width = panel_w - 24.0;
    let col_w = width / 7.0;
    let top = ui.cursor().min.y;
    // 星期行 48dp（`:352-364`）。
    let weekday_headers = narrow_weekday_headers(&crate::render::strings::current_ui_locale());
    for (i, label) in weekday_headers.iter().enumerate() {
        let cell = Rect::from_min_size(
            Pos2::new(left + col_w * i as f32, top),
            egui::vec2(col_w, WEEKDAY_ROW_DP),
        );
        let galley = ui.painter().layout_no_wrap(
            label.to_string(),
            text_format(TypeToken::BodyLarge).font_id,
            scheme.on_surface,
        );
        ui.painter().galley(
            cell.center() - galley.size() / 2.0,
            galley,
            scheme.on_surface,
        );
    }
    ui.allocate_rect(
        Rect::from_min_size(Pos2::new(left, top), egui::vec2(width, WEEKDAY_ROW_DP)),
        egui::Sense::hover(),
    );
    for row in 0..DAY_ROWS {
        // 行位置统一按 top + 星期行高 + 行号 * 行高 计算，不与下面 `ui.cursor()`
        // 混用：之前绘制用光标、申报用 top 起算的公式，两者不一致时会错位重叠。
        let row_top = top + WEEKDAY_ROW_DP + DAY_ROW_DP * row as f32;
        let row_rect = Rect::from_min_size(Pos2::new(left, row_top), egui::vec2(width, DAY_ROW_DP));
        for column in 0..7 {
            let cell_center = Pos2::new(
                row_rect.left() + col_w * (column as f32 + 0.5),
                row_rect.center().y,
            );
            if let Some(date) = cell_date(state, row, column) {
                let selected = state.selected == Some(date);
                let enabled = state.year_selectable(date.year()) && selectable(date);
                let is_today = date == state.today;
                let container = day_container_color(scheme, selected, enabled);
                let content = day_content_color(scheme, selected, enabled, is_today);
                if container != Color32::TRANSPARENT {
                    ui.painter()
                        .circle_filled(cell_center, DAY_CELL_DP / 2.0, container);
                }
                if is_today && !selected {
                    ui.painter().circle_stroke(
                        cell_center,
                        DAY_CELL_DP / 2.0,
                        egui::Stroke::new(TODAY_BORDER_DP, scheme.primary),
                    );
                }
                let galley = ui.painter().layout_no_wrap(
                    date.day().to_string(),
                    text_format(TypeToken::BodyLarge).font_id,
                    content,
                );
                ui.painter()
                    .galley(cell_center - galley.size() / 2.0, galley, content);
                let hit = Rect::from_center_size(cell_center, egui::vec2(DAY_CELL_DP, DAY_CELL_DP));
                let response = ui.interact(
                    hit,
                    ui.scope_id().with(("date_day", row, column)),
                    if enabled {
                        egui::Sense::click()
                    } else {
                        egui::Sense::hover()
                    },
                );
                if enabled && response.clicked() {
                    state.select(date, selectable);
                }
            }
        }
        ui.allocate_rect(row_rect, egui::Sense::hover());
    }
}

fn paint_year_grid(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    state: &mut DatePickerState,
    panel_w: f32,
) {
    let left = ui.cursor().min.x + 12.0;
    let width = panel_w - 24.0;
    let col_w = width / YEAR_COLUMNS as f32;
    let top = ui.cursor().min.y;
    let cell_w = YEAR_CELL_W_DP.min(col_w);
    let cell_h = YEAR_CELL_H_DP;
    for year in state.year_range.0..=state.year_range.1 {
        let index = (year - state.year_range.0) as usize;
        let row = index / YEAR_COLUMNS;
        let column = index % YEAR_COLUMNS;
        let center = Pos2::new(
            left + col_w * (column as f32 + 0.5),
            top + row as f32 * (cell_h + YEAR_ROW_GAP_DP) + cell_h / 2.0,
        );
        let selected = year == state.displayed_year;
        let enabled = state.year_selectable(year);
        let is_current = year == state.today.year();
        let container = if !selected {
            Color32::TRANSPARENT
        } else if enabled {
            scheme.primary
        } else {
            disabled(scheme.primary)
        };
        let content = if selected && enabled {
            scheme.on_primary
        } else if selected {
            disabled(scheme.on_primary)
        } else if !enabled {
            disabled(scheme.on_surface_variant)
        } else if is_current {
            scheme.primary
        } else {
            scheme.on_surface_variant
        };
        let rect = Rect::from_center_size(center, egui::vec2(cell_w, cell_h));
        if container != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, cell_h / 2.0, container);
        }
        if is_current && !selected {
            ui.painter().rect_stroke(
                rect,
                cell_h / 2.0,
                egui::Stroke::new(TODAY_BORDER_DP, scheme.primary),
                egui::StrokeKind::Inside,
            );
        }
        let galley = ui.painter().layout_no_wrap(
            year.to_string(),
            text_format(TypeToken::BodyLarge).font_id,
            content,
        );
        ui.painter()
            .galley(center - galley.size() / 2.0, galley, content);
        let response = ui.interact(
            rect,
            ui.scope_id().with(("date_year", year)),
            if enabled {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        if enabled && response.clicked() {
            state.pick_year(year);
        }
    }
    let rows = (state.year_range.1 - state.year_range.0 + 1) as f32 / YEAR_COLUMNS as f32;
    ui.allocate_rect(
        Rect::from_min_size(
            Pos2::new(left, top),
            egui::vec2(
                width,
                (rows * (cell_h + YEAR_ROW_GAP_DP)).min(YEAR_GRID_HEIGHT_DP),
            ),
        ),
        egui::Sense::hover(),
    );
}

/// 旋转绘制图标（下拉箭头展开时旋转 180°，`:283`）。
fn paint_rotated_icon(
    painter: &egui::Painter,
    icon: &icons::Icon,
    rect: Rect,
    tint: Color32,
    rotation: f32,
) {
    let mesh = icons::icon_mesh(icon, rect, tint);
    if rotation == 0.0 {
        painter.add(egui::Shape::mesh(mesh));
        return;
    }
    let center = rect.center();
    let mut rotated = mesh;
    for vertex in &mut rotated.vertices {
        let v = vertex.pos - center;
        let cos = rotation.cos();
        let sin = rotation.sin();
        vertex.pos = center + egui::vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos);
    }
    painter.add(egui::Shape::mesh(rotated));
}

/// 日期选择结果三态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DatePickerOutcome {
    Confirm(String),
    Cancel,
    None,
}

/// Full glass date overlay. The host must replace its old Modal/Window wrapper
/// with this entry, supplying the resolved theme and material tier.
pub fn show_glass_date_picker(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    state: &mut DatePickerState,
    theme: crate::render::dialog_shell::DialogTheme,
    id: egui::Id,
    selectable: &dyn Fn(NaiveDate) -> bool,
) -> DatePickerOutcome {
    use crate::render::dialog_actions::{
        show_glass_dialog_actions, DialogActionChoice, DialogActionSpec,
    };
    use crate::render::dialog_shell::{dismiss_requested, glass_picker_dialog};
    let cancel = resolve_string("cancel");
    let confirm = resolve_string("ok");
    let (response, mut outcome) = glass_picker_dialog(
        ctx,
        scheme,
        theme,
        id,
        |ui, _| {
            paint_date_panel_impl(ui, scheme, state, true, selectable, true);
            state
                .selected
                .filter(|date| selectable(*date))
                .and_then(|_| state.confirm_text())
        },
        |ui, width, value| match show_glass_dialog_actions(
            ui,
            scheme,
            &DialogActionSpec {
                dismiss: Some(&cancel),
                third: None,
                confirm: &confirm,
                destructive: false,
                third_destructive: false,
            },
            width,
            value.is_some(),
        ) {
            Some(DialogActionChoice::Confirm) => {
                value.map_or(DatePickerOutcome::None, DatePickerOutcome::Confirm)
            }
            Some(DialogActionChoice::Dismiss | DialogActionChoice::Third) => {
                DatePickerOutcome::Cancel
            }
            None => DatePickerOutcome::None,
        },
    );
    if outcome == DatePickerOutcome::None && dismiss_requested(&response) {
        outcome = DatePickerOutcome::Cancel;
    }
    outcome
}

/// 统一的模态日期选择入口：玻璃风格走 `show_glass_date_picker`，经典风格走
/// `egui::Modal`（点挡板或按 Esc 等于取消）。
pub fn show_date_picker_modal(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    state: &mut DatePickerState,
    theme: crate::render::dialog_shell::DialogTheme,
    id: egui::Id,
    selectable: &dyn Fn(NaiveDate) -> bool,
) -> DatePickerOutcome {
    let outcome = if theme.style == crate::shell::nav::UiStyle::LiquidGlass {
        show_glass_date_picker(ctx, scheme, state, theme, id, selectable)
    } else {
        let modal = egui::Modal::new(id)
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                ui.set_width(PANEL_MIN_W_DP);
                paint_date_dialog(ui, scheme, state, UiStyle::Classic, false, selectable)
            });
        let should_close = modal.should_close();
        match modal.inner {
            DatePickerOutcome::None if should_close => DatePickerOutcome::Cancel,
            outcome => outcome,
        }
    };
    crate::render::dialog_shell::set_self_closing_dialog_open(
        ctx,
        outcome == DatePickerOutcome::None,
    );
    outcome
}

/// 画完整日期选择对话框内容（容器 + 面板 + 动作行）。
pub fn paint_date_dialog(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    state: &mut DatePickerState,
    style: UiStyle,
    glass_host_present: bool,
    selectable: &dyn Fn(NaiveDate) -> bool,
) -> DatePickerOutcome {
    let mut outcome = DatePickerOutcome::None;
    egui::Frame::new()
        .fill(dialog_container_color(scheme, style, glass_host_present))
        .corner_radius(dialog_corner())
        .show(ui, |ui| {
            ui.set_width(PANEL_MIN_W_DP);
            // 面板内部（头部/导航行/月网格）相邻矩形之间不应再叠加 item_spacing：
            // 安卓主体区固定 336dp = 星期行 48 + 6 行 × 48，行间没有额外缝隙。用
            // `ui.scope` 把 item_spacing.y 清零的范围限制在面板内部，面板与下方
            // 确认/取消按钮行之间的间距仍按原来的 8.0 不变。
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                paint_date_panel(ui, scheme, state, true, selectable);
            });
            ui.spacing_mut().item_spacing.y = 8.0;
            let (confirmed, cancelled) = if style == UiStyle::LiquidGlass && glass_host_present {
                paint_dialog_actions(ui, scheme, style, glass_host_present)
            } else {
                paint_classic_date_actions(ui, scheme)
            };
            if confirmed {
                if let Some(text) = state.confirm_text() {
                    outcome = DatePickerOutcome::Confirm(text);
                } else {
                    outcome = DatePickerOutcome::Cancel;
                }
            } else if cancelled {
                outcome = DatePickerOutcome::Cancel;
            }
        });
    outcome
}

fn paint_classic_date_actions(ui: &mut egui::Ui, scheme: &WakeUpColorScheme) -> (bool, bool) {
    let ok = resolve_string("ok");
    let cancel = resolve_string("cancel");
    let mut confirmed = false;
    let mut cancelled = false;
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 12,
            right: 6,
            top: 0,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 48.0),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let ok_width = action_text_width(ui, scheme, &ok) + 48.0;
                    let cancel_width = action_text_width(ui, scheme, &cancel) + 48.0;
                    confirmed = block_button(ui, scheme, &ok, ok_width, true);
                    cancelled = block_button(ui, scheme, &cancel, cancel_width, false);
                },
            );
        });
    (confirmed, cancelled)
}

fn action_text_width(ui: &egui::Ui, scheme: &WakeUpColorScheme, text: &str) -> f32 {
    let font_id = text_format(TypeToken::LabelLarge).font_id;
    ui.painter()
        .layout_no_wrap(text.to_string(), font_id, scheme.on_primary)
        .size()
        .x
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn month_offset_monday_first() {
        // 2026-12-01 是周二 → 偏移 1。
        assert_eq!(month_offset(d(2026, 12, 1)), 1);
        // 2026-11-01 是周日 → 偏移 6。
        assert_eq!(month_offset(d(2026, 11, 1)), 6);
        // 2026-06-01 是周一 → 偏移 0。
        assert_eq!(month_offset(d(2026, 6, 1)), 0);
    }

    #[test]
    fn days_in_month_handles_leap_year() {
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 12), 31);
        assert_eq!(days_in_month(2026, 4), 30);
    }

    #[test]
    fn cell_dates_follow_offset() {
        let mut state = DatePickerState::new(d(2026, 12, 7));
        state.displayed_year = 2026;
        state.displayed_month = 12;
        // 第一行第一列（offset=1）为空，第二列为 1 号。
        assert_eq!(cell_date(&state, 0, 0), None);
        assert_eq!(cell_date(&state, 0, 1), Some(d(2026, 12, 1)));
        // 最后一行不含本月日期。
        assert_eq!(cell_date(&state, 5, 6), None);
    }

    #[test]
    fn shanghai_writeback_is_iso_date() {
        // 2026-12-07 UTC 零点 → 上海 2026-12-07 08:00 → 2026-12-07。
        let millis = date_to_utc_midnight_millis(d(2026, 12, 7));
        assert_eq!(format_shanghai_date(millis), "2026-12-07");
        assert_eq!(date_to_utc_midnight_millis(d(1970, 1, 1)), 0);
        assert_eq!(format_shanghai_date(0), "1970-01-01");
    }

    #[test]
    fn confirm_text_uses_shanghai_and_iso_format() {
        let mut state = DatePickerState::new(d(2026, 12, 7));
        state.select(d(2027, 1, 5), |_| true);
        assert_eq!(state.confirm_text().as_deref(), Some("2027-01-05"));
        state.selected = None;
        assert_eq!(state.confirm_text(), None);
    }

    #[test]
    fn selectable_gate_rejects_dates() {
        let mut state = DatePickerState::new(d(2026, 12, 7));
        let original = state.selected;
        assert!(!state.select(d(2026, 12, 10), |_| false));
        assert_eq!(state.selected, original);
        assert!(state.select(d(2026, 12, 10), |_| true));
        assert_eq!(state.selected, Some(d(2026, 12, 10)));
        // 年份范围外拒绝。
        assert!(!state.select(d(1899, 1, 1), |_| true));
        assert!(!state.select(d(2101, 1, 1), |_| true));
    }

    #[test]
    fn shift_month_clamps_at_year_range() {
        let mut state = DatePickerState::new(d(2026, 12, 7));
        state.shift_month(1);
        assert_eq!((state.displayed_year, state.displayed_month), (2027, 1));
        state.displayed_year = 1900;
        state.displayed_month = 1;
        assert!(!state.can_prev());
        assert!(state.can_next());
        state.shift_month(-5);
        assert_eq!((state.displayed_year, state.displayed_month), (1900, 1));
        state.displayed_year = 2100;
        state.displayed_month = 12;
        assert!(!state.can_next());
        state.shift_month(5);
        assert_eq!((state.displayed_year, state.displayed_month), (2100, 12));
    }

    #[test]
    fn pick_year_switches_month_and_closes_grid() {
        let mut state = DatePickerState::new(d(2026, 12, 7));
        state.years_visible = true;
        state.pick_year(2030);
        assert_eq!(state.displayed_year, 2030);
        assert_eq!(state.displayed_month, 12);
        assert!(!state.years_visible);
        state.years_visible = true;
        state.pick_year(2200);
        assert_eq!(state.displayed_year, 2030);
        assert!(state.years_visible);
    }

    #[test]
    fn toggle_mode_switches_calendar_and_input() {
        let mut state = DatePickerState::new(d(2026, 12, 7));
        assert_eq!(state.mode, DatePickerMode::Calendar);
        state.toggle_mode();
        assert_eq!(state.mode, DatePickerMode::Input);
        state.toggle_mode();
        assert_eq!(state.mode, DatePickerMode::Calendar);
    }

    #[test]
    fn from_value_parses_iso_date() {
        let state = DatePickerState::from_value("2027-01-05", d(2026, 12, 7));
        assert_eq!(state.selected, Some(d(2027, 1, 5)));
        assert_eq!((state.displayed_year, state.displayed_month), (2027, 1));
        // 非法文本回落 today。
        let fallback = DatePickerState::from_value("bad", d(2026, 12, 7));
        assert_eq!(fallback.selected, Some(d(2026, 12, 7)));
    }

    #[test]
    fn day_colors_follow_android_branches() {
        let scheme = crate::theme::palette::light_scheme();
        assert_eq!(day_container_color(&scheme, true, true), scheme.primary);
        assert_eq!(
            day_container_color(&scheme, true, false),
            disabled(scheme.primary)
        );
        assert_eq!(
            day_container_color(&scheme, false, true),
            Color32::TRANSPARENT
        );
        assert_eq!(
            day_content_color(&scheme, true, true, false),
            scheme.on_primary
        );
        assert_eq!(
            day_content_color(&scheme, true, false, false),
            disabled(scheme.on_primary)
        );
        assert_eq!(
            day_content_color(&scheme, false, false, false),
            disabled(scheme.on_surface)
        );
        assert_eq!(
            day_content_color(&scheme, false, true, true),
            scheme.primary
        );
        assert_eq!(
            day_content_color(&scheme, false, true, false),
            scheme.on_surface
        );
    }

    #[test]
    fn container_color_is_transparent_only_for_glass_with_host() {
        let scheme = crate::theme::palette::light_scheme();
        assert_eq!(
            dialog_container_color(&scheme, UiStyle::Classic, false),
            scheme.surface_container_high
        );
        assert_eq!(
            dialog_container_color(&scheme, UiStyle::LiquidGlass, false),
            scheme.surface_container_high
        );
        assert_eq!(
            dialog_container_color(&scheme, UiStyle::LiquidGlass, true),
            Color32::TRANSPARENT
        );
    }

    #[test]
    fn dialog_corner_is_extra_large_28() {
        assert_eq!(dialog_corner(), 28.0);
    }

    /// 递归从 `ctx.run_ui` 输出的图形树里收集所有文字图元，记录绘制文本与
    /// 其外接矩形（`Shape::Text` 的 `pos` + `galley.rect.size()`）。
    fn collect_text_rects(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
        match shape {
            egui::Shape::Vec(shapes) => {
                for inner in shapes {
                    collect_text_rects(inner, out);
                }
            }
            egui::Shape::Text(text_shape) => {
                let rect = Rect::from_min_size(text_shape.pos, text_shape.galley.rect.size());
                out.push((text_shape.galley.job.text.clone(), rect));
            }
            _ => {}
        }
    }

    fn find_rect<'a>(texts: &'a [(String, Rect)], label: &str) -> &'a Rect {
        texts
            .iter()
            .find(|(text, _)| text.as_str() == label)
            .map(|(_, rect)| rect)
            .unwrap_or_else(|| panic!("未在绘制输出中找到文字 {label:?}"))
    }

    /// 真实跑一帧 `paint_date_dialog`，从输出图形里取文字位置核对头部/导航行/
    /// 月网格互不重叠，行距与安卓 48dp 一致（覆盖本批修复的三处重叠）。
    #[test]
    fn date_dialog_layout_has_no_overlaps() {
        let ctx = egui::Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let scheme = crate::theme::palette::light_scheme();
        let mut state = DatePickerState::new(d(2026, 12, 7));
        // 2026-12-01 偏移 1（周二），第 0 行第 1 列为 1 号，第 1 行第 1 列为 8 号，
        // 同列相邻两行用于核对行高 48dp。
        // `run_ui` 直接给一个 `&mut egui::Ui`，不需要再套 `CentralPanel`；
        // `screen_rect` 要给够大（600x900），否则按钮和日期格会被裁掉。
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 900.0),
            )),
            ..Default::default()
        };
        let mut full_output = ctx.run_ui(input, |ui| {
            paint_date_dialog(ui, &scheme, &mut state, UiStyle::Classic, false, &|_| true);
        });
        full_output.textures_delta.clear();

        let mut texts = Vec::new();
        for clipped in &full_output.shapes {
            collect_text_rects(&clipped.shape, &mut texts);
        }

        let title_rect = *find_rect(&texts, &resolve_string("select_date"));
        let headline_rect = *find_rect(&texts, "2026年12月7日");
        let month_rect = *find_rect(&texts, &month_label(&state));
        let weekday_rect = *find_rect(&texts, "一");
        let day1_rect = *find_rect(&texts, "1");
        let day8_rect = *find_rect(&texts, "8");

        // 标题与大号日期都在月份行上方，互不相交。
        assert!(title_rect.max.y <= month_rect.min.y);
        assert!(headline_rect.max.y <= month_rect.min.y);
        assert!(!title_rect.intersects(headline_rect));
        // 月份行在星期行上方。
        assert!(month_rect.max.y <= weekday_rect.min.y);
        // 星期行在第一行日期上方。
        assert!(weekday_rect.max.y <= day1_rect.min.y);
        // 相邻两行日期（同列，1 号与 8 号）中心相距 48dp（DAY_ROW_DP）。
        assert!((day8_rect.center().y - day1_rect.center().y - DAY_ROW_DP).abs() < 0.01);
    }

    /// 经典日期弹窗：面板固定 360 宽、四周无额外 24 边距；确定在右、取消在左，
    /// 两者文字同一水平线；标题左边距为 24。
    #[test]
    fn classic_date_dialog_actions_sit_right_in_360_panel() {
        let ctx = egui::Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let scheme = crate::theme::palette::light_scheme();
        let mut state = DatePickerState::new(d(2026, 12, 7));
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 900.0),
            )),
            ..Default::default()
        };
        let mut origin = egui::Pos2::ZERO;
        let mut full_output = ctx.run_ui(input, |ui| {
            origin = ui.cursor().min;
            paint_date_dialog(ui, &scheme, &mut state, UiStyle::Classic, false, &|_| true);
        });
        full_output.textures_delta.clear();

        let mut texts = Vec::new();
        for clipped in &full_output.shapes {
            collect_text_rects(&clipped.shape, &mut texts);
        }
        let title_rect = *find_rect(&texts, &resolve_string("select_date"));
        let ok_rect = *find_rect(&texts, &resolve_string("ok"));
        let cancel_rect = *find_rect(&texts, &resolve_string("cancel"));

        assert!(ok_rect.max.x <= origin.x + 360.0);
        assert!(cancel_rect.max.x <= ok_rect.min.x);
        assert!((cancel_rect.center().y - ok_rect.center().y).abs() < 0.5);
        assert!((title_rect.min.x - (origin.x + 24.0)).abs() < 0.5);
    }

    #[test]
    fn full_date_text_follows_locale() {
        let date = d(2026, 9, 21);
        assert_eq!(full_date_text(date, "zh-CN"), "2026年9月21日星期一");
        assert_eq!(full_date_text(date, "zh-TW"), "2026年9月21日 星期一");
        assert_eq!(full_date_text(date, "ja"), "2026年9月21日月曜日");
        assert_eq!(
            full_date_text(date, "es"),
            "lunes, 21 de septiembre de 2026"
        );
        assert_eq!(full_date_text(date, "en"), "Monday, September 21, 2026");
    }

    #[test]
    fn headline_and_month_text_follow_ui_locale() {
        let date = d(2026, 12, 7);
        assert_eq!(headline_date_text(date, "zh-CN"), "2026年12月7日");
        assert_eq!(headline_date_text(date, "zh-TW"), "2026年12月7日");
        assert_eq!(headline_date_text(date, "ja"), "2026年12月7日");
        assert_eq!(headline_date_text(date, "en"), "Dec 7, 2026");
        assert_eq!(headline_date_text(date, "es"), "7 dic 2026");
        assert_eq!(month_year_text(2026, 12, "zh-CN"), "2026年12月");
        assert_eq!(month_year_text(2026, 12, "zh-TW"), "2026年12月");
        assert_eq!(month_year_text(2026, 12, "ja"), "2026年12月");
        assert_eq!(month_year_text(2026, 12, "en"), "December 2026");
        assert_eq!(month_year_text(2026, 12, "es"), "diciembre de 2026");
    }

    #[test]
    fn narrow_weekday_headers_follow_ui_locale() {
        assert_eq!(
            narrow_weekday_headers("zh-CN"),
            ["一", "二", "三", "四", "五", "六", "日"]
        );
        assert_eq!(
            narrow_weekday_headers("zh-TW"),
            ["一", "二", "三", "四", "五", "六", "日"]
        );
        assert_eq!(
            narrow_weekday_headers("ja"),
            ["月", "火", "水", "木", "金", "土", "日"]
        );
        assert_eq!(
            narrow_weekday_headers("en"),
            ["M", "T", "W", "T", "F", "S", "S"]
        );
        assert_eq!(
            narrow_weekday_headers("es"),
            ["L", "M", "X", "J", "V", "S", "D"]
        );
    }

    #[test]
    fn unknown_locale_falls_back_to_english() {
        let date = d(2026, 12, 7);
        assert_eq!(headline_date_text(date, "fr"), "Dec 7, 2026");
        assert_eq!(month_year_text(2026, 12, "fr"), "December 2026");
        assert_eq!(narrow_weekday_headers("fr"), narrow_weekday_headers("en"));
    }
}
