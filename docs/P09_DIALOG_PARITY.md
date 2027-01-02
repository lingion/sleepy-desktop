# P09 弹窗、选择器与课程编辑交付记录

分支为 `feat/dialog-parity`，PR 186 当前基线为 `feat/desktop-port`，本次已合入 fetch 得到的 `3121d311f15724d1eb17b7a420b3b9f10841fcda`。初始实现开始点仍为包含公共材质入口的 `d0c63c63fd0679ab6db37985661a1e11c11dbb2c`，与当前 PR 基线区分记录。安卓参照固定为 `b356e2349f2faa35fb760a9d76a66e573ba207dc`，源码均通过指定的 GitHub contents API 读取。逐编号表的源码行号保留 `8cfffc8f` 后的初始实现锚点；本轮合并和静态复核的位置见文末附录。

本包完成了课程弹窗与时间选择器的生产接线，提供日期和作息弹窗的完整玻璃入口，补充了更新弹窗的宽度修正和带版本号的下载失败夹具。日期、作息、删表及关于页还存在调用方接线工作，详见后文，不能把独立截图入口视为全部生产路径已经接通。

## 验收范围与当前证据

1. 时长编辑应从开始时间反算结束时间，遵守 1 至 1440 分钟、非法输入保持模型、跨午夜清空的规则。实现与八个模型回归已提交；测试未执行。
2. 玻璃弹窗的外壳、动作域、按压反馈和材质入口应共用，普通主题保留原分支。代码及事件回归已提交；编译、clippy、GPU 像素和普通主题金像均待线上验证。
3. 新状态应有独立截图目标，弹层预热产生的全部纹理增量应保留，基线 PNG 应不变。新增 21 个状态、四主题共 84 个目标，目标总数契约由 289 调整到 373；截图和契约测试未执行。

本机只进行源码读取、Git 检查、rustfmt、JSON 语法检查和截图清单静态展开，没有执行编译、测试、clippy 或截图。下文的“已实现”只说明源码落点，不表示线上检查已经通过。

## 源码简称

安卓路径均位于 `app/src/main/java/com/lingion/sleepy/`：

- A：`ui/screen/edit/AddCourseScreen.kt`。
- C：`ui/component/liquidglass/GlassOverlayContent.kt`。
- O：`ui/component/liquidglass/GlassOverlays.kt`。
- E：`ui/screen/mine/EditTableScreen.kt`。
- S：`ui/component/liquidglass/GlassSliderThumb.kt`；范围滑杆调用还参照 `ui/component/IntRangeSlider.kt`。
- P：`ui/screen/mine/PeriodTableEditScreen.kt`。
- U：`ui/screen/mine/UpdateChangelogDialog.kt`。

桌面路径简称：`render/` 指 `crates/sleepy-app/src/render/`；`edit/` 指 `crates/sleepy-app/src/screens/edit/`；`tests/` 在回归名称表中注明。

## 逐编号核验

| 编号 | 安卓依据 | 桌面落点 | 回归名称 | 状态、仍有差异和未核实部分 |
| --- | --- | --- | --- | --- |
| G10-046 | E:543–577，玻璃动作放独立 confirm 槽，取消在前、删除在后 | `render/edit_paint.rs:277`；`render/dialog_shell.rs:133` | `g046_table_delete_and_course_save_error_use_scoped_glass_shell` | 渲染入口已支持玻璃。基线已有的取消、删除顺序和经典色块保留；`main.rs:5598` 尚需主题作用域，生产删表路径未全部接通。 |
| G11-096 | C:71–78，玻璃动作样式作用域 | `render/dialog_shell.rs:225,303`；`render/dialog_actions.rs:68`；`route_seam/course_edit.rs:31` | `g096_action_scope_excludes_body_and_restores_parent_theme` | 已实现仅 footer 生效的作用域；正文按钮不进入该样式。真实外观待线上。 |
| G11-097 | C:85–95，16 内缩、17/21、最小高 48、文字内距 12/8 | `render/dialog_actions.rs:143,169`；`render/dialog_shell.rs:666` | `g097_glass_actions_have_native_type_and_body_keeps_its_style` | 已实现；动作字体使用已有 Medium，普通主题原分支保留。像素未核实。 |
| G11-099 | C:242–330，实测文案、双键等宽、放不下整组竖排 | `render/dialog_actions.rs:154,169` | `g099_equal_cells_use_widest_label_and_three_actions_stack`；`g099_painted_short_actions_are_equal_and_long_pair_wraps_together` | 已实现最宽文案测量、双键等宽、三键竖排、组内等高。长翻译实机截图待线上。 |
| G11-100 | C:99–121、339–349，汇总任一动作的 Press | `render/dialog_shell.rs:236,303,696` | `g100_each_action_press_move_release_scales_the_whole_panel` | 已写真实按下、移动、抬起事件回归；测试未执行。 |
| G11-101 | C:124–152，先预留 halo 再测量面板 | `render/dialog_shell.rs:92,96,633` | `g101_drawing_halo_reserves_scaled_edges_inside_narrow_viewport` | 已扣除视口预算并扩展实际绘制边界。GPU 边缘抗锯齿与极矮视口待线上核实。 |
| G11-102 | C:166–218，最大 320、内距 30/22/30/4、标题正文间距 7 | `render/dialog_shell.rs:582`；`render/edit_paint.rs:86` | `g102_course_save_uses_shared_glass_geometry_and_classic_keeps_its_shell` | 课程保存等弹窗已迁入。标题字重仍受 SemiBold 字体缺失限制。 |
| G11-106 | O:58–69、183、366，浅色 0.2、深色 0.48 的 dim | `render/dialog_shell.rs:364,762`；`render/time_picker_field.rs:96`；`render/date_time_pickers.rs:758` | `g106_time_field_uses_glass_scrim_and_cancel_keeps_original_value` | 课程和时间字段生产路径已接通；日期完整入口已提供，外层包装仍待替换。 |
| G11-109 | O:141–155，目标 1 与 1.0125，弹簧 damping .565、stiffness 256 | `render/dialog_shell.rs:246,264,696` | `g109_press_spring_has_fixed_start_middle_end_and_continuous_release`；`g100_each_action_press_move_release_scales_the_whole_panel` | 已用解析弹簧和固定时间覆盖起点、中点、终点及反向连续性；事件和动画测试均未运行。 |
| G11-113 | O:261–277，玻璃载体和场景采样 | `render/dialog_shell.rs:529,556,582,708` | `glass_full_tier_paints_single_callback_below_title`；`g113_material_uses_scaled_screen_rect_and_stationary_backdrop`；`g113_nested_material_callbacks_are_excluded_but_front_rims_remain` | 所有新弹窗材质经 `SeatFrameExecutor::into_shape()`。父窗在正文前快照，递归剔除组合回调；执行器按最终缩放矩形取样。嵌套子窗未捕获父窗 GPU 材质的最终像素，只保留可录制的内容与前缘，这是现有快照架构的限制。 |
| G11-114 | O:283–347，日期最大 360、圆角 34、正文和动作独立滚动 | `render/dialog_shell.rs:157,582`；`render/date_time_pickers.rs:355,758`；`render/time_picker.rs:589` | `g114_date_overlay_uses_360_pane_34_corners_and_keeps_window_margins`；`g106_time_field_uses_glass_scrim_and_cancel_keeps_original_value` | 新完整入口已实现。旧日期调用点仍有外层 Modal 或 Window，尚未生产替换。月份标题采用数值年月；平台日期格式、周起点和完整输入模式未在本包重做。 |
| M-191 | A:1384、1386、1392，分区标题 SemiBold | `render/edit_paint.rs:2763,2779`；`theme/fonts.rs:16–27` | 无新增字重回归，因为该项没有替换字重 | 未完成精确字重。仓库只有 Regular、Medium、Bold 三个 OTF；分区标题保留 TitleMedium 对应的 Medium，没有描边伪造。 |
| M-194 | A:1462、1465、1471、1501，时段标题 SemiBold | `render/edit_paint.rs:658`；`theme/fonts.rs:16–27` | 无新增字重回归，因为该项没有替换字重 | 未完成精确字重。时段标题保留 TitleSmall 对应的 Medium；公共玻璃标题沿用已有 Bold 近似，二者均不是 SemiBold。 |
| M-198 | `IntRangeSlider.kt:71–99`；S:63–75、108–117，抬升 lens 采样轨道和场景，白色随 lift 褪去 | `render/edit_paint.rs:2549,2685` | `m198_range_thumb_material_follows_real_press_drag_release_and_fixed_time` | 已接 RangeSlider 材质，保留已有几何、刻度、幽灵及经典交互。测试使用真实按下、移动、抬起和固定时间。已有阴影近似与 lift 动画参数保留，最终折射像素未核实。 |
| M-199 | A:1302–1313、1922–1959、2446–2490，严格 LocalTime、分钟差、NumberField 原文和模型分离 | `edit/course_editor.rs:32,41,73,82`；`render/edit_paint.rs:933,955` | `m199_duration_updates_end_and_time_edits_recompute_duration` 等八项，见下表 | 已实现空输入回调最小值、整数 1 至 1440、非法或溢出不改模型、反算结束时间、跨午夜清空、保留秒和纳秒。保存校验仍复用未修改的 `edit/validation.rs:72`，该模块不接受小数秒；小数秒联动与全局保存校验之间仍有既有差异。 |
| M-200 | A:1980–2034；O:182–187 | `render/edit_paint.rs:1403`；`render/dialog_shell.rs:133` | `m200_candidate_picker_uses_shared_glass_shell` | 候选节次生产路径已迁入，已有候选顺序和行决策保留；GPU 及真实选中流程未运行。 |
| M-201 | A:2043–2083，新建槽位及动作槽 | `render/edit_paint.rs:1514,1661` | `m201_new_slot_uses_shared_shell_and_preserves_entered_times` | 新建槽位生产路径已迁入，时间字段保持原草稿并通过公共时间选择器写回；真实保存未运行。 |
| M-202 | A:2094–2134，编辑槽位及动作槽 | `render/edit_paint.rs:1583,1661` | `m202_edit_slot_uses_shared_shell_and_preserves_entered_times` | 编辑槽位生产路径已迁入；增加真实点击时间字段后的嵌套截图状态，像素和输入链待线上。 |
| M-208 | A:959–995，删除确认及独立动作；O:131–188 | `render/edit_paint.rs:1164` | `m208_delete_course_uses_shared_glass_shell` | 删除课程生产路径已迁入，取消和确认结果仍交原状态机；没有执行删除或真实数据库操作。 |

M-199 的其余七个回归名称位于 `crates/sleepy-app/tests/p09_course_duration.rs`：

- `m199_empty_and_nonpositive_input_use_one_minute`。
- `m199_midnight_and_maximum_clear_end_and_duration_for_validation`。
- `m199_invalid_and_overflowing_integers_keep_last_valid_model`。
- `m199_invalid_start_retains_end_but_accepts_duration_like_android`。
- `m199_kotlin_integer_digits_and_local_time_seconds_are_preserved`。
- `m199_local_time_fraction_is_retained_and_diff_uses_only_hour_and_minute`。
- `m199_duration_rejects_non_iso_time_and_leap_seconds`。

## 外壳位置与顺序不变量

```text
视口边距与放大包络
  +--------------- 面板最大宽 320，圆角 34 ---------------+
  | 上 22；左 30；右 30                                  |
  | 标题 17 / 行高 21                                    |
  | 间距 7                                              |
  | 正文独立滚动                                        |
  | 下 4                                                |
  +-----------------------------------------------------+
  | 动作区四边 16；键间 8；每键至少高 48                 |
  | 取消在前；第三动作居中；确认在后                     |
  | 双键等宽；放不下则整组竖排；三键始终竖排             |
  +-----------------------------------------------------+
日期面板最大宽 360，自带标题区，不再重复绘制 Alert 标题。
```

材质位于正文和动作之下，遮罩不随按压缩放。按住任一启用动作时整板缩放，前缘、文字、动作和材质使用同一最终屏幕几何。动作样式只在玻璃外壳 footer 生效。普通主题继续调用已有 Modal、按钮与内容绘制代码。

## 更新弹窗、作息弹窗和取色面板

更新窄窗问题的根因是 `render/update_dialog.rs` 原宽度只做 280 至 560 的 clamp，没有扣窗口两侧空间。现在在外框宽度上再扣每侧 24，正文另扣自身 24 内距，回归为 `narrow_update_dialog_keeps_window_margins`，位置为该文件第 375 行。安卓 U:83–99 使用平台 AlertDialog，桌面的 24 窗口留白是适配窄窗口的数值，未声称它是安卓源码中的显式窗口边距常量。

缺版本号的旧截图是检查失败场景：`tests/golden/targets.rs:2005–2014` 明确给空 `version`，并设置 `is_check_failure: true`。生产检查失败在 `route_seam/mine_about.rs:285–290` 同样没有已知版本号。安卓 U:58–66 对 Failed 直接取 `state.version`，U:93–96 直接格式化标题，不能据此断言桌面下载失败丢了版本。本包新增 `p09_update_download_failed`，传入版本 `9.9.9` 和 `is_check_failure: false`；回归为 `failed_download_retains_supplied_version_in_title`。桌面当前生产动作打开浏览器，未实现应用内下载，见 `route_seam/mine_about.rs:55–79`。

更新玻璃路径已提供并由 `scoped_glass_update_uses_shared_pane` 覆盖源码回归，仍需关于页提供 `DialogTheme`。没有改动检查失败夹具的语义，也没有补造版本号。

作息参照 P:385–437 的保存预览、439–478 的删除确认，以及 488–513 的复制命名。`CopyNameDialog.kt:35–78` 单独确认动作和撞名检查。新增 `show_glass_period_preview_dialog`、`show_glass_period_delete_dialog`、`show_glass_period_copy_dialog`，分别位于 `render/period_edit.rs:705,731,766`，共用同一外壳及动作域。复制继续使用现有名称校验，空名或撞名不可确认。回归为 `period_dialogs_share_the_alert_shell_and_copy_preserves_draft`，生产外层包装待替换。

取色面板的实现未修改。本包只把改组色的第二段确认弹窗接到玻璃外壳，位置为 `render/edit_paint.rs:1256`，回归为 `group_color_confirmation_uses_glass_shell_without_changing_picker_state`。

## 待统一接线清单

这些调用点未在本包修改。接线时应提供来自应用主题解析结果的 `style`、`dark` 和真实 `glass_tier`，不要从调色板颜色猜测深浅模式。

| 位置 | 要接的入口或作用域 | 保留的行为 |
| --- | --- | --- |
| `main.rs:5598`，删表确认调用周围，已按本轮合并刷新行号 | `with_dialog_theme(ctx, DialogTheme { style, dark, tier }, ...)`，继续调用 `show_delete_table_confirm` | 原 `DeleteTableAnswer` 分派和数据库处理 |
| `route_seam/mine_about.rs:45` | 对 `paint_update_dialog` 加同一主题作用域 | 原检查结果、浏览器出口和重试分派 |
| `render/manage.rs:1790–1818`，开学日期字段弹窗 | 玻璃分支用 `show_glass_date_picker` 替代整个外层 Modal；不要在原 Modal 内再嵌完整入口 | 原字段临时状态和确认写回 |
| `screens/mine/settings/holiday_edit_dialog.rs:568–605` | 玻璃分支用 `show_glass_date_picker` 替代外层 Window 或 Modal | 日期范围限制及取消不写回 |
| `screens/mine/settings/holiday_transfer_card.rs:257` 所在外层包装 | 同上 | 原日期选择和调休业务动作 |
| `route_seam/period_edit.rs:151–174` | 玻璃分支替换外层 Modal，调用 `show_glass_period_preview_dialog` | 原 `ConfirmSave`、`CancelSave` |
| `route_seam/period_edit.rs:181–205` | 玻璃分支调用 `show_glass_period_delete_dialog` | 原删表守卫及动作 |
| `route_seam/period_edit.rs:212–238` | 玻璃分支调用 `show_glass_period_copy_dialog` | 原名称草稿和确认动作 |
| `route_seam/mine_period_tables.rs:40–57`，列表复制入口 | 玻璃分支调用同一复制完整入口 | 列表复制使用相同名称校验 |

`show_glass_date_picker` 和作息三个入口已经包含遮罩与居中面板，接线必须替换外层包装，避免双重遮罩。课程页顶栏仍由页面外壳提供，本包没有改动。

## 资源、字体与 API 核对

没有新增资源键；新增界面文案均复用 `resolve_string` 或 `format_string`，日期星期使用现有星期资源。当前 `screens/mine/settings/general.rs:24–30` 实际只有五项语言，`render/strings_locales.rs` 也只有简中、繁中、英文、日文、西班牙文五张表。新增用到的日期、星期、动作及标题键可在这五张表中找到。当前分支没有可核实的第六种语言，本包没有擅自新增一种语言或声称六语言已齐。既有经典日期绘制里的中文格式仍保留，新增玻璃路径没有引入硬编码中文。

字体实物只有 `NotoSansSC-Regular.otf`、`NotoSansSC-Medium.otf`、`NotoSansSC-Bold.otf`，注册见 `theme/fonts.rs:16–27,39–60`。M-191、M-194 和公共标题的精确 SemiBold 仍待真实字体资源，未用描边模拟。

新增 egui 调用按本机 registry 的 0.38.0 源码核对，未使用新版本或弃用 API。关键入口为 `Context::set_transform_layer`、`layer_transform_to_global`、`set_sublayer`、`layer_painter`、`Memory::set_modal_layer`、`top_modal_layer`、`layer_ids`、`Ui::add_enabled_ui`、`add_sized`、`set_clip_rect`、`Painter::add`、`set`、`layout_job`、`Shape::transform`、`TSTransform::inverse`。0.38.0 的 `Memory::areas().compare_order` 是 crate 私有方法，未调用。API 源码核对不等于 clippy 已通过。

## 截图和回归入口

新增分派在 `tests/golden/p09.rs`；配置在 `tests/golden/scenes.json:287`；预热和事件输入在 `tests/golden/targets.rs:1342`。21 个状态包括保存、保存失败、删课、候选、新建槽位、编辑槽位、嵌套时间、日期、时间、动作按住、回弹结束、长动作、作息预览、作息删除、作息复制、更新窄窗、更新下载失败、改组色确认、删表、时长联动、范围滑杆按住。

通常先输入 0 至 0.5 秒的六帧稳定几何。按压场景输入真实 down 和 move，回弹场景再输入 up，最终固定到 3.3 秒；嵌套时间场景真实点击字段后额外预热六帧。全部预热的纹理创建和局部更新通过 `merge_frame_textures` 按帧合并，不能只保留正式帧。`p09_six_warmups_keep_atlas_allocation_and_every_partial_update` 锁定分配在前、全部局部增量在后的序列。旧更新弹窗场景补充预热；原冲突选课的两次预热也保留两帧的增量。

新模型回归位于 `crates/sleepy-app/tests/p09_course_duration.rs`，新图形和事件回归位于 `crates/sleepy-app/tests/p09_dialogs.rs`。外壳、更新和范围滑杆另有模块内回归。只检查形状的单测显式清理纹理工作；截图路径保留并上传纹理工作。没有生成或修改任何基线 PNG。

## 独立提交

| 提交 | 变更单元 |
| --- | --- |
| `cf6c4e54` | M-199 时长反算和午夜处理 |
| `0a6208ac` | 公共弹窗改用统一材质形状入口 |
| `22a9b8c9` | 玻璃动作样式作用域 |
| `2a9dadf9` | 玻璃动作字阶和胶囊几何 |
| `71fc7152` | 实测文案、等宽和整组换行 |
| `e97272f9` | 课程保存弹窗迁入公共壳 |
| `693c17a0` | 整板动作按压弹簧 |
| `61046b45` | 放大包络与绘制边界 |
| `4412891f` | 删除课程确认迁入公共壳 |
| `95b40bff` | 候选节次迁入公共壳 |
| `279b3054` | 新建槽位迁入公共壳 |
| `8da6589f` | 编辑槽位迁入公共壳 |
| `dfdebca4` | 时间选择器玻璃入口与字段接线 |
| `b926dfc9` | 日期选择器完整玻璃入口 |
| `a1a1072f` | 删表及保存错误主题作用域 |
| `6a3a7728` | 改组色确认迁入公共壳 |
| `0fe3fdb6` | 图形单测显式处理纹理增量 |
| `5357c654` | 范围滑杆折射材质 |
| `5bab200f` | 作息预览、删除、复制完整入口 |
| `9806b810` | 更新窄窗留白与版本回归 |
| `6e2eacab` | 更新玻璃主题作用域 |
| `b038ec24` | 首批二十状态、预热纹理合并 |
| `23ab6418` | 图形助手冗余借用修正 |
| `31f6b6fd` | 材质缩放坐标、父窗采样时点、嵌套时间场景 |
| `519ce1eb` | 严格 LocalTime 及小数秒联动 |
| `8cfffc8f` | 组合材质回调递归剔除 |

## 验证与未完成工作

初始实现阶段已执行的静态检查如下，本轮合并检查另列在附录中：

- `cargo fmt --all -- --check` 返回 0。
- `git diff --check d0c63c63fd0679ab6db37985661a1e11c11dbb2c..HEAD` 和 `git diff --check` 均返回 0。
- `python3 -B -m json.tool tests/golden/scenes.json` 返回 0。
- 逐项核对 26 个实现提交的作者，均为 `lingion <lingion@hrbeu.edu.cn>`；消息扫描没有协作者尾注和自动关帖语句。
- Git 变更清单仅含十个归属生产文件、六个测试或截图配置文件及本报告。禁止修改的主程序、页面外壳、导航及基线 PNG 没有变更。

没有本机编译、测试或 clippy 结果，没有生成截图，没有查看或宣称线上检查成功。

尚未完成：上表列出的生产调用方接线、真实 SemiBold 字体、第六种语言的资源架构确认、全局保存校验的小数秒支持，以及 CI 编译、clippy、事件测试和 GPU 金像验收。普通主题视觉回归也需由线上截图确认。

## PR 186 基线同步与静态复核附录

2027 年 1 月 1 日先执行 `git fetch origin`，再以合并提交同步移植分支。第一轮合入 `21c64a6c3e55d292726dfc90ed8f3146126ede5b`，提交为 `f1709b6a6ecdc3f5369537b5554c059aaf10c5cf`；复核期间再次 fetch 得到 `3121d311f15724d1eb17b7a420b3b9f10841fcda`，第二轮合并提交为 `d61d1f2e7c32c86a7127697825a6ca7e21a4eb27`。后续增量核对固定使用这个移植分支提交，避免其它工作树刷新远端引用影响比较结果。未变基、未强推。

唯一文本冲突在 `tests/golden/targets.rs:1428` 的 `picker_three_open` 预热分支：保留移植分支的固定时间输入，预热分别为 0.0 和 1.0 秒，正式帧为 2.0 秒；两帧预热的纹理创建和局部更新全部通过第 1456 行的 `merge_frame_textures` 合并。第 1342 行起的 P09 六帧预热、真实指针事件和嵌套时间子窗额外预热，以及第 1410 行起的关于页更新预热均保留。

将合并前本分支、同步的移植分支和合并结果的 `scenes.json` 按 `golden_targets()` 路径规则分别静态展开，得到下表。静态展开只读取 Git 和 JSON，不执行 Rust 测试或渲染。

| 集合 | 唯一目标数 | 与合并结果的关系 |
| --- | --- | --- |
| 合并前 `8e90e797` | 373 | 全部保留 |
| 移植分支 `3121d311` | 289 | 全部保留 |
| 两边并集及合并结果 | 373 | 缺失 0，额外 0，重复 0 |
| P09 相对移植分支新增 | 84 | 21 个状态乘四种主题 |

`tests/golden/scenes.json:287` 的两个 P09 组已包含完整清单，本轮无需改写。`crates/sleepy-app/tests/golden_targets_contract.rs:432` 保留 373 总数断言并补齐说明；第 477 行的 `p09_overlay_scenes_cover_material_motion_and_versioned_download_failure` 改为比较完整的 84 条路径，同时保留全局排序、唯一性和下载失败版本断言。该契约改动单独提交为 `48e4df4bd7ad08f7042ebc7a9c8b4a544fe2db3f`，未执行 Rust 测试。

两次合并没有改写 `render/dialog_shell.rs`、`render/edit_paint.rs`、`render/update_dialog.rs` 的 P09 内容。复核了共享材质接口、相关路由和截图预热，其它自动合并文件逐文件比较与 incoming 一致；相对 `3121d311` 的最终范围仍为 17 个文件，其中 Rust 文件 15 个。没有相对该基线的 PNG 增量，也没有新增 lint 压制属性。

合并三项静态检查的证据如下：

- `main.rs` 首轮为 22144 + (22144 - 22144) = 22144 行，第二轮为 22144 + (22154 - 22144) = 22154 行，符合双方净增量。
- `git diff --check` 及固定基线到 HEAD 的检查无空白错误，源码扫描无冲突标记。
- 对 15 个 Rust 增量文件检查顶层定义、相同顶层 use 和测试模块位置，没有发现重复或测试模块后仍有正式顶层代码。源码扫描依赖 rustfmt 缩进，不代替 Rust 解析和类型检查。

全部 PR 增量含测试已对照本机 registry 的 egui、epaint、emath、ecolor 和 egui-wgpu 0.38.0 源码静态复核。`egui/src/id.rs:91` 提供 `Id::unique`，第 101 行将 `Id::new` 标为弃用；当前增量文件没有 `Id::new` 调用。`egui/src/containers/scroll_area.rs:34` 的 `State.offset` 为私有字段，第 121 行提供 `clamped_offset()`；当前增量未读取该私有字段。`FontId::new` 和 `LayerId::new` 是不同的合法构造方法，没有机械替换。

同时核对了层变换和模态层 API、`ClippedShape::new` 的两个参数、`SeatFrameExecutor::for_component` 的九个参数、新日期网格参数及唯一调用、已移除 helper 的残留引用、纹理增量所有权和新增 import/helper 使用情况。`Shape::transform` 只变换 callback 外框，`render/dialog_shell.rs:556,719` 的最终屏幕矩形与外框逆变换仍相容；范围滑杆在 `render/edit_paint.rs:2722` 使用同一材质接口。更新弹窗及三个回归位置仍为 `render/update_dialog.rs:179,375,397,421`。这些检查未发现需要改写生产 API 的问题，不表示编译或 `clippy --all-targets -- -D warnings` 已通过。

本轮实际执行 `cargo fmt --all -- --check`、`git diff --check`、`git diff --check 3121d311f15724d1eb17b7a420b3b9f10841fcda..HEAD`、`python3 -B -m json.tool tests/golden/scenes.json`，并使用只读 Python 脚本展开目标集合、索引 0.38.0 方法定义、扫描新增源码及核对合并行数。未执行本机编译、clippy、Rust 测试或截图，线上检查结果未核实。
