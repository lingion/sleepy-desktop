# PR 161 资源键消费者静态走查

审计起点为 `3c02ccdb8a22ba87fac278f029cae75dbef8ba5b`。开工先执行
`git fetch origin`，工作树干净，本地与 `origin/fix/hardcoded-zh-1` 相同，左右提交差均为零。
最近 17 个提交的范围为 `7b1ec9f..3c02ccd`，即 `e61b2cf` 至 `3c02ccd`。
另核对分支更早的两个文案提交：深浅选项和课程详情字段直接返回解析后的文字，不返回裸键。

## 返回键名的完整清单与消费者

下表路径均相对 `crates/sleepy-app`。静态走查包含生产调用、`src` 内测试、
`tests/` 集成测试及仓库根 `tests/golden/targets.rs`。表中“已解析”仅表示源码调用链成立，
不表示本轮运行过测试。

| 定义及输出 | 消费与断言核对 | 结果 |
| --- | --- | --- |
| `src/route_seam/export.rs:53` 的 `EXPORT_TITLE`、`EXPORT_NO_TABLE` | `paint` 将两者交给宿主 `styled_label`；该辅助没有解析资源键。 | 本轮在上屏前显式 `resolve_string`。 |
| 同文件 `EXPORT_PICK_TABLE` | 目标卡 hover 与 `paint_table_picker` 窗口标题。 | 原来已解析，保留。 |
| 同文件 `EXPORT_CURRENT_TABLE_BADGE`、`PERIOD_TABLES_TITLE` | `paint_table_picker` → `paint_picker_row` 副标题；作息表目标摘要另在 `top_card_subtitle` 解析。 | 本轮补副标题解析，目标名字继续按用户数据绘制。 |
| 同文件 `SETTINGS_EXPORT_SHARING`、`SETTINGS_EXPORT_CALENDAR_ASSISTANTS`，以及返回它们的 `ScheduleExportEntry::group_title` | `paint_schedule_groups`；同文件分组顺序测试断言键。 | 本轮补分组标题解析，顺序断言保留。 |
| `src/screens/mine/model.rs:197` 的 `style_summary` | 返回 `dock_theme_liquid_glass` 或 `dock_theme_classic`，放入 `MineEntry.detail`。 | `show_mine_page` → `show_settings_list_row` → `styled_galley` → `formatted_galley` 解析。 |
| 同文件 `start_view_summary` | 返回 `settings_start_view_full`、`tab_today`、`settings_start_view_cards`，放入 `MineEntry.detail`。 | 同一绘制链解析；`screens_mine_model.rs` 断言键。 |
| 同文件 `build_mine_view_model` 的 `MineViewModel.header_title/header_subtitle` | `tab_mine`、`mine_subtitle`；`show_mine_page` 的粗体/普通标题。 | `formatted_label` 解析；绘制契约已有解析后的标题取样。 |
| 同函数 `MineStat.label` | `mine_stat_tables`、`mine_stat_courses`、`mine_stat_period_tables`；`show_mine_stats_row`。 | `styled_galley` 解析；统计测试用中文取样，模型测试用键。 |
| 同函数 `MineSection.title` | `settings_group_appearance_display`、`settings_group_schedule_reminders`、`settings_group_general_data`；`settings_section_title`。 | 绘制已解析；本轮修两份布局测试的取样文字。 |
| 同函数 `MineEntry.label` | `mine_appearance`、`mine_schedule_settings`、`reminder_title`、`settings_holidays`、`mine_widget`、`mine_general`、`settings_backup`。 | `styled_wrapped_galley` 解析；本轮修 `render_shell_parity_contract.rs` 两处按模型取样的入口标题。 |
| 同函数提醒 `MineEntry.detail` | `settings_state_on`、`settings_state_off`。 | `formatted_galley` 解析；本轮摘要几何取样同步解析。语言摘要仍是原生语言名字，不是改成键的字段。 |
| 同函数 `MineAboutCard.label/detail` | `about_title`、有更新时的 `settings_update_available_short`；无更新时版本串保持数据。 | 经典、玻璃无宿主、玻璃宿主共用 `formatted_galley` 解析；本轮宿主测试分别断言键和中文“有新版本”。 |
| `src/screens/mine/settings/display.rs:38` 的 `DisplaySliderConfig.label`，经 `display_content_sliders`/`scale_slider` 产生 | `settings_pill_scale`、`settings_pill_week_scale`、`settings_pill_corner`、`settings_conflict_stack_inset`、`settings_conflict_fold_size`、`settings_conflict_rail_inset`。 | 没有读取标签上屏的生产调用；模型测试先解析再断言中文，跨语言绘制测试保留模型后切语言。 |
| 同文件 `CONFLICT_STYLE_OPTIONS` 的显示标签 | `settings_conflict_stack`、`settings_conflict_fold`、`settings_conflict_rail`。 | 生产只读取内部值；跨语言测试解析显示标签。内部值 stack/fold/rail 不翻译。 |
| 同文件 `grid_rows`、`holiday_rows` 返回的 `DisplayRowKind::Segmented.options` 标签 | `settings_grid_sub_room/teacher/none`，`settings_holiday_style_grey/strikethrough`。 | 网格行由 `main.rs` 的 `paint_display_row` 上屏前解析；holiday_rows 没有生产调用。模型测试断言内部值及顺序，跨语言测试解析标签。 |
| `src/screens/mine/settings/appearance.rs:167` 的 `DockThemeOption.label/badge`，由 `dock_theme_options` 和 `dock_theme_row` 转出 | `dock_theme_classic`、`dock_theme_liquid_glass`、`dock_theme_experimental`。 | 跨语言绘制用例显式解析；`glasmio_dock_rows` 只转交内部 key，当前宿主仅绘制深浅选项，这些标签没有生产调用。 |
| 同文件 `course_color_options` 的标签 | `course_color_uniform`、`course_color_classic`、`course_color_follow_theme`、`course_color_custom_seed`。 | 当前只有模型/跨语言测试消费者，测试解析后断言；没有裸键生产上屏点。 |
| `src/screens/mine/settings/reminder.rs:231` 的 `mode_options` | `reminder_mode_banner`、`reminder_mode_fluid`。 | 生产 `render/settings/before_class.rs` 从相同内部值构造并解析显示标签；模型和语言测试用途正确。 |
| 同文件 `FLUID_FIELD_OPTIONS` 标签与 `fluid_primary_label` 返回值 | `reminder_fluid_field_name/time/room/countdown`，未知值回落 room。 | 生产选择框构造时解析；字段/回落测试已解析后比中文，跨语言测试没有缓存翻译。 |
| `src/screens/today/model.rs:594` 的 `AGENDA_TITLE/LOAD_ERROR/RETRY/LOADING/EMPTY` | 分别为 `agenda_title`、`agenda_load_error`、`holiday_data_retry`、`loading`、`agenda_empty`。 | 当前没有生产引用；`screens_today_route.rs` 与跨语言测试均显式解析。 |
| 同文件 `AGENDA_TIME_UNKNOWN`、`AGENDA_TABLE_UNKNOWN`、`NOTIF_ROOM_UNKNOWN` | `agenda_time_unknown`、`agenda_table_unknown`、`notif_room_unknown`；`agenda_item_row` 三处兜底。 | 在进入行字段前解析；行测试断言中文是正确的文字层断言。 |
| `src/desktop/notify.rs:22` 的 `UNKNOWN_ROOM/TIME/TABLE` | 同上述三个资源键；课前、每日摘要及 `scheduler_loop.rs` 来源标记。 | 全部用偏好语言 `resolve_string_locale` 后传入通知内容。旧中文通知测试仍断言最终文字，保持正确。 |
| `src/theme/palette.rs:570` 的 `ThemePreset.name`，由五个 preset 构造、`all` 和 `by_key` 转出 | `theme_name_default/spring/ocean/peach/slate`。 | 当前没有读取 preset 名字的生产绘制；名称契约和保留模型跨语言测试均解析后比文字。 |

## 没有改成裸键的函数

以下改变的是本地化文字的生成，返回值仍是可直接展示的文字。逐个检查了调用及旧中文断言，
没有将这些最终文字层断言错误地改成键。

- `route_seam/export.rs`：`period_table_nodes_count`、`export_course_count`、`export_start_date`、`top_card_subtitle`。
  七个导出条目的 `text` 和两个作息条目的 `text` 原来就解析标题及副标题。
- `screens/mine/backup_form.rs`：`webdav_error_message`、`webdav_card_rows` 的 subtitle、
  `import_done_toast`、`upload_confirm_target`、`remote_dialog_view` 的 detail。
  宿主卡片、上传确认和远端列表直接接收已格式化文字；错误、状态、大小等契约中的中文仍和中文资源一致。
- `screens/today/detail.rs` 的 `course_detail_with_saved` 字段及周次格式；
  `screens/today/model.rs` 的 `today_header`、`section_action`、`period_conflict_banner`、
  `short_node_string`、`node_string`、`agenda_count_text`、`agenda_item_row`。
- `screens/manage/tables.rs` 的 `new_table_draft`、`table_delete_message`；
  `screens/manage/periods.rs` 的 `period_bound_subtitle`、`period_preview_display`、
  `period_delete_dialog`、`new_period_editor_draft`。
- `screens/mine/settings/holiday.rs` 的 `dropdown_candidates`、`build_orphan_rows`；
  `render/widgets_paint.rs` 的 `two_day_column_title`；`theme/custom.rs` 的 `default_draft`。
  这些返回值是创建或绘制时的文字，保存后的用户名称仍是数据。
- `desktop/notify.rs` 的 `before_class_notification`、`daily_summary_notification`、
  `daily_summary_notification_locale`；后台 dispatch 和 scheduler 显式传偏好语言。
- `render/strings.rs` 的 `format_string`、`format_string_locale` 返回完整格式化文字；
  reminder 仅复用格式化实现，未把预览正文改成键。

## 本轮修复与验证边界

导出页修复四处绘制调用：页标题、空态、分组标题、选择框副标题。保留原中文逐项断言，
增加对应英文八项逐字断言及七个裸键不得上屏的断言。关于卡模型断言改为资源键，另锁中文解析结果；
既有我的页中英往返绘制测试扩展到经典、玻璃无宿主及玻璃宿主三种样式。

`render_settings_section_title_contract.rs`、`render_settings_spacing_contract.rs`、
`render_shell_parity_contract.rs` 的文字取样改为解析后的文案；几何、顺序、字号、颜色和容差断言保留。
`main.rs` 的分段控件测试改从 `grid_rows(false)` 取得真实标签键，显式使用中文环境，
不再用手写中文选项绕过解析。`tests/golden/targets.rs` 的既有外观占位回调也补解析，
但没有将占位回调扩展为尚未接线的外观选项。没有生成或修改基线图片。
另一线程涉及的 `render/manage.rs`、`render/widgets_paint.rs`、`screens/edit/course_editor.rs`、
`screens/edit/occurrence_editor.rs`、`screens/mine/settings/holiday_transfer_card.rs`、
`screens/today/model.rs` 均未修改。
其中调休日历卡 `date_weekday_label` 仍使用静态 `DAY_NAMES`，属于另一线程正在处理的星期名范围；
它返回中文文字，不是本轮返回键改造后的漏解析调用。本轮没有覆盖该线程的修改。

本轮没有运行本地编译、测试或 clippy。后续测试程序是否通过仍待线上验证，
静态走查不替代实际执行结果。
