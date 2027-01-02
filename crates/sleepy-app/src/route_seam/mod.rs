//! B00 批(路由接缝预埋): 为后续页面批次预留 main.rs 之外的落点。
//! 本模块下每个子模块对应 `paint_subpage`/`paint_mine_route` 的一个分支体,
//! 现有分支体原样搬迁(行为零变化); 新增 `Subpage` 占位分支无任何入口可达,
//! 真实实现留给各自负责批次(模块文档标注对应批次编号)。
pub(crate) mod mine_about;
pub(crate) mod mine_all_tables;
pub(crate) mod mine_appearance;
pub(crate) mod mine_backup;
pub(crate) mod mine_course_list;
pub(crate) mod mine_general;
pub(crate) mod mine_holiday;
pub(crate) mod mine_period_tables;
pub(crate) mod mine_reminder;
pub(crate) mod mine_schedule_display;
pub(crate) mod mine_widget;

pub(crate) mod edit_table;

pub(crate) mod create_period_table;
pub(crate) mod custom_theme_editor;
pub(crate) mod diag_save;
pub(crate) mod export;
pub(crate) mod header_settings;
pub(crate) mod holiday_page;
pub(crate) mod period_edit;
pub(crate) mod school_select;
pub(crate) mod table_holiday;
pub(crate) mod table_reminder;
pub(crate) mod widget_edit;
pub(crate) mod widget_management;
pub(crate) mod widget_settings;
pub(crate) mod widget_store;

pub(crate) mod course_edit;
pub(crate) mod import_confirm;
pub(crate) mod import_entry;
pub(crate) mod manage_page;
pub(crate) mod mine_page;
pub(crate) mod nav_shell;
pub(crate) mod schedule_page;
pub(crate) mod today_page;
pub(crate) mod widget_gallery;
