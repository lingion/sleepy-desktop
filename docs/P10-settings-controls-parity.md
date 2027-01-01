# P10 设置页、菜单、滑杆与作息列表对齐记录

日期为 2027 年 1 月 1 日。工作分支为 `feat/settings-controls-parity`，PR 基线为 `int/wave24-next`。开始时已执行 `git fetch origin`，隔离工作树为 `/Users/lingion_k/sleepy-desktop-worktrees/settings-controls-parity`。本包起点为 `d0c63c63fd0679ab6db37985661a1e11c11dbb2c`，包含 PR 175 的公共玻璃材质入口。

安卓依据全部固定在 `b356e2349f2faa35fb760a9d76a66e573ba207dc`，通过 `gh api repos/lingion/sleepy/contents/...` 读取。下表桌面链接固定在代码提交 `557b73ca607fd111758054167c9251706e8bc743`，避免后续行号变化造成证据漂移。

本包完成条件是生产入口接线、每个逻辑条目有独立提交与回归源码、交付可供线上检查的截图场景。以下全部测试名称表示已加入源码，未表示执行成功。本机没有运行编译、构建、测试或截图渲染；没有引用任何 CI 成功结论。

## 逐条证据

G10-087 与 M-103 按同一个页面布局问题处理，其余条目各有独立主要提交。共十六个逻辑条目。

| 编号 | 安卓依据 | 桌面实现与实际行为 | 回归测试名称 | 主要提交 | 仍有的差异和未核实部分 |
| --- | --- | --- | --- | --- | --- |
| G08-042 | [SettingsCards.kt:318][a-mode]；[ScheduleDisplayGroups.kt:248][a-week] | [settings.rs:372][d-mode] 绘制单选、强调色与勾选；[display.rs:270][d-week-model] 只接受两个合法模式；[main.rs:8795][d-dispatch] 写回并持久化。双栏开关也读取、写回真实偏好。 | `mode_rows_select_and_write_back_with_real_pointer_events` | `63d4dfd0` | 未进行实际磁盘重启回读和实机点按验证。测试中的偏好后端为内存。 |
| G08-050 | [SettingsLayout.kt:289][a-footer]；[ScheduleDisplayScreen.kt:202][a-display]；[ScheduleDisplayGroups.kt:128][a-days]、[325][a-grid]、[400][a-holiday-group] | [settings.rs:277][d-footer] 提供资源化说明；[mine_schedule_display.rs:14][d-display-route] 在真实页面接入共享页脚、网格实验说明、节假日说明；[settings.rs:301][d-days] 把显示星期提示放在展开内容内，保存星期集合且保留最后一天。 | `display_help_is_visible_localized_text_in_all_resource_locales`；`visible_days_help_only_appears_inside_the_expanded_card` | `5ac12a27`；跟进 `b58a5c48` | 其他原有显示开关的本地状态未在本包全面迁移。界面语言数量问题见文案说明。 |
| G08-051 | [SettingsLayout.kt:315][a-rich]；[SettingsCards.kt:354][a-mode] | [settings.rs:262][d-row-inset] 用 UiStack 标签表示父级已有留白；富内容中的模式选项行为零内缩，裸组中仍为左右 16。标签作用域结束后恢复。 | `rich_parent_owns_padding_and_option_rows_do_not_double_inset` | `4e8cc1af` | 普通行原有左右 16 已存在，予以保留；没有为 CompositionLocal 名称另造一套模型。像素结果未核实。 |
| G08-052 | [ScheduleDisplayGroups.kt:49][a-display-group]；[SettingsLayout.kt:315][a-rich] | [settings.rs:348][d-rich] 使用玻璃左右 20、上下 16，普通左右及上下 16；[mine_schedule_display.rs:90][d-conflict] 接入冲突样式和对应参数；[display.rs:136][d-slider-model] 接通六个 typed getter、setter 和正确范围。 | `all_six_sliders_use_typed_prefs_ranges_and_release_quantization`；`conflict_style_switch_exposes_only_its_own_parameter_and_all_six_locales_have_labels` | `45416dbf` | 关于页原有富内容留白已存在，未重复修改。滑杆读数和保存源码已接线，运行结果待线上检查。 |
| G10-009 | [AboutScreen.kt:294][a-about]、[610][a-about-end] | [mine_about.rs:41][d-about] 为全页增加外侧左右 16、底部 16，并抵扣外壳已有 8；保留 [settings.rs:3344][d-about-top] 的 24 加 8 以及 [3599][d-about-end] 的最后 32。 | `about_preserves_existing_24_plus_8_and_32_end_spacer_with_one_outer_inset` | `1832f3e6` | 24 加 8 和末尾 32 在起点已实现，不再重复叠加。没有新做安卓顶栏高度。整页截图场景已加入，未渲染。 |
| G10-017 | [AppearanceScreen.kt:173][a-appearance] | [mine_appearance.rs:25][d-appearance] 包裹整个正文，左右 16、底部 16，顶部仅补 8，与外壳已有 8 合为 16。 | `appearance_page_has_16_sides_and_16_total_after_shell` | `d6050fd4` | 顶栏由外壳占位，未重复叠加。整页截图场景已加入，未渲染。 |
| G10-066 | [HolidaySettingsScreen.kt:257][a-holiday] | [mine_holiday.rs:243][d-holiday] 在卡片之外包裹整页；左右 16、底部 16，顶部与外壳相加为 16。原卡片内距保留。 | `holiday_page_owns_outer_16_without_reusing_card_padding` | `67211756` | 目前只有几何回归源码。节假日整页绑定 bin 中的 ShellApp，尚无可直接复用的 lib 整页截图入口，本包未复制一份假页面。 |
| G10-087、M-103 | [ReminderScreen.kt:574][a-reminder] | [mine_reminder.rs:208][d-reminder] 为整个提醒列表增加外侧留白，不把卡内 16 和卡间 12 计作页边距。顶部抵扣外壳已有 8。 | `reminder_page_insets_wrap_the_whole_list_once` | `767f33fa` | 两个编号是同一项。整页截图场景已加入，未渲染；平台通知能力差异未在本包改动。 |
| M-139 | [PeriodTablesScreen.kt:134][a-periods]、[214][a-period-action] | [manage.rs:695][d-periods] 将玻璃列表载体和新建动作接入共享材质；保留整行编辑、编辑图标、复制图标的动作优先级；普通主题保留原载体、内距和按钮分支。 | `period_glass_row_and_prominent_create_keep_separate_pointer_actions`；`classic_period_rows_keep_surface_container_and_have_no_gpu_callbacks` | `46989c01` | Medium 标题、Add 图标与玻璃整行编辑在起点已存在。Glasmio 库精确按钮高度和按压光学参数尚未独立核实。 |
| G11-031 | [GlassGestureOwnership.kt:48][a-slider] | [value_slider.rs:25][d-slider] 在拇指附近 24 范围按下时保持原值；横向位移按轨道宽度相对增量更新，独立保留未量化值，松手后量化。 | `near_thumb_press_preserves_value_and_drag_uses_relative_delta` | `bc7f3cf6` | 已补真实按下、移动、抬起事件源码。多指切换、系统触觉、RTL 方向未验证，未声称与安卓完全一致。 |
| G11-032 | [SegmentedSwitcher.kt:270][a-segmented]；[GlassGestureOwnership.kt:113][a-ownership] | [segmented.rs:586][d-segmented] 为玻璃整体座位注册 drag，各段使用 click_and_drag；[main.rs:8754][d-segment-dispatch] 的玻璃设置分派调用共享控件。 | `glass_segment_press_owns_vertical_drag_until_release_inside_scroll_area` | `62c5e1a3` | 测试用按下、纵移和松手检查父 ScrollArea 偏移。实际触屏和多指输入尚未验证。普通主题仍使用原分支。 |
| G11-033 | [GlassGestureOwnership.kt:65][a-slider] | [value_slider.rs:55][d-slider-gesture] 远离拇指按下只保存候选值，纯纵向拖离后松手不提交候选值；新手势重新记起点。 | `far_press_then_pure_vertical_drag_out_keeps_original_value`；`far_tap_commits_on_release_and_a_new_gesture_does_not_reuse_the_previous_origin` | `2f89dc27` | 本包使用逻辑距离 8 作为拖动阈值；安卓取设备 touchSlop，设备配置差异未核实。 |
| G11-070 | [GlassPopupMenu.kt:93][a-popup]、[158][a-popup-layer]；[GlassLanguageMenu.kt:475][a-menu-pressed] | [choice_menu.rs:2114][d-menu-scroll] 以 ScrollArea 同时处理滚动与裁剪命中；[settings.rs:1329][d-menu-lifecycle] 保留退场，按光学可见阈值移除；[choice_menu.rs:2066][d-menu-animation] 复用真实锚点缩放和透明度。 | `long_menu_scrolls_to_last_option_and_clips_hit_testing`；`spring_exit_keeps_output_until_removal_and_reaches_idle_geometry`；`popup_exit_removes_invisible_output_without_waiting_for_language_morph_path` | `67e39a0b`；跟进 `c6e023a7`、`803e60eb` | 过渡帧使用共享 CPU 材质，稳定帧按实际 GPU 档位。原因见材质说明。菜单进退场截图场景已加入，未渲染。 |
| G11-103 | [GlassLanguageMenu.kt:479][a-menu-pressed] | [choice_menu.rs:2114][d-menu-scroll] 用真实 Response 的 hover 或 held 绘制 onSurface 0.08 胶囊；关闭阶段不接受选择。 | `pressed_glass_row_keeps_08_capsule_until_release_and_closing_disables_input` | `93dd7b4c`；跟进 `54929187` | 没有套用通用菜单 28 横内距。按压断言使用越过行边界的短位移，避免把滚动取消当作 held。渲染结果未核实。 |
| G11-112 | [GlassOverlays.kt:205][a-menu-material] | [settings.rs:159][d-material] 统一经 SeatFrameExecutor::into_shape；[choice_menu.rs:2098][d-menu-carrier] 使用 Menu 角色。prepare 回调只报告已安装档位，不绘制另一套材质。 | `menu_carrier_uses_reported_gpu_tier_and_explicit_cpu_fallback`；`classic_menu_does_not_register_optical_callbacks`；`transient_popup_carrier_fades_through_the_shared_cpu_material` | `7e4559ec`；跟进 `c6e023a7` | 首次 prepare 前与透明过渡期间走明确 TintOnly，稳定后使用 Full 或 BlurVibrancy。真实 GPU 输出未验证。 |
| G11-126 | [GlasmioChromeBridge.kt:404][a-action]、[458][a-action-wrapper] | [settings.rs:1762][d-action] 的 tonal 走 Regular，默认强调动作走 Prominent；玻璃按压层为 onSurface 0.08，禁用态不响应。普通主题保留 40 高、16 圆角和原 secondaryContainer。 | `glass_action_press_survives_small_move_and_disabled_release_does_not_click`；`classic_tonal_action_retains_40_height_16_radius_and_secondary_fill` | `a23d9a65` | 玻璃按钮仍为 40 高。安卓委托 GlasmioButtonDefaults.LargeHeight，库数值及按压形变参数尚未获得独立依据，因此该项没有宣称完整像素对齐。 |

## 布局不变量

外观、节假日和提醒页使用同一留白计算，但各页分别在自己的生产接缝包裹正文。左右只加一次 16，外壳标题之后已经存在的 8 只补到 16。

```text
通用子页标题
已有外壳间距 8
+------------------------------------------+
| 追加顶部 8                               |
| 左 16 | 页面正文及其原有卡片 | 右 16      |
| 底部 16                                  |
+------------------------------------------+
```

关于页的外侧左右和底部为 16；内部原有顶部 24 加 8、末尾 32 保留，外壳多给的 8 在页面入口抵扣。

```text
通用子页标题
外壳 8 与页面入口负 8 抵消
+------------------------------------------+
| 原有 24 加 8                             |
| 左 16 | 关于页原有正文       | 右 16      |
| 原有最后一项之后 32                       |
| 页面外侧底部 16                          |
+------------------------------------------+
```

## 材质与普通主题

菜单载体、作息列表载体、公共动作按钮共用 [settings_material_shape][d-material]，最终只调用 PR 175 的 `SeatFrameExecutor::into_shape()`。载体绘制前捕获可见背景，剔除已有 Callback，避免把材质再次递归采样。

生产档位由 renderer prepare 中的 GlassHostState 报告；首次报告之前使用 TintOnly。离屏 Full 场景显式注入与安装管线一致的档位。egui 0.38 会变换自定义回调的 viewport，但普通 painter opacity 不会自动淡化 shader 输出，因此菜单过渡期间使用同一执行器的 CPU 材质，稳定态恢复报告的 GPU 档位。这是当前实现的明确差异。

普通主题的菜单走 Material 绘制，作息列表保留原 surfaceContainer 载体、16 内距和旧新建按钮分支，动作按钮保留原尺寸及配色。对应回归源码检查形状与回调数量，尚未有截图比较结果。

## 截图与回归交付

[scenes.json:498][d-scenes] 新增十四种组件及页面状态，组合经典明、经典暗、玻璃明、玻璃暗四种主题，共五十六个目标。包含模式选择、拖动后滑杆、按住的分段、按住与滚动后的菜单、菜单进退场、按住与禁用的动作、按住的作息行、展开星期卡，以及关于、外观、提醒整页。

[targets.rs:2098][d-scene-renderer] 调生产 renderer。按住、移动和滚轮通过 RawInput 进入；滑杆先按下再横移，菜单先滚动并让真实 ScrollArea 稳定，再捕获正式帧。菜单进退场使用真实 ChoiceMotion 和共享动画层。没有修改任何 PNG 基线。

新增 [golden_targets_contract.rs:12][t-scenes] 的 `p10_scenes_cover_live_controls_and_page_insets_in_four_themes`，锁定五十六个目标及生产绘制内容。所有 P10 无头帧经 [support/p10.rs:3][t-support] 显式释放未提交给渲染器的纹理增量，避免 egui 0.38 的析构断言。

独立复核后的跟进把截图契约进一步收紧为可见文字网格检查，背景矩形不能满足断言；先清理纹理增量，再断言内容，避免失败路径触发第二次析构异常。基线新增的两项截图回归也完整保留。

回归源码共十一份：

| 文件 | 覆盖内容 |
| --- | --- |
| [p10_mode_option.rs:11][t-mode] | 单选真实点击与 typed 偏好写回。 |
| [p10_slider_gestures.rs:42][t-slider] | 近拇指相对移动、纵向拖离、远处轻触与新手势。 |
| [p10_segmented_ownership.rs:8][t-segmented] | 分段按压期间父滚动区不抢占。 |
| [p10_menu_scroll.rs:8][t-menu] | 长菜单滚动、生命周期、按住高亮与关闭输入。 |
| [p10_rich_group.rs:8][t-rich] | 父级留白与裸组选项行内缩。 |
| [p10_display_sliders.rs:8][t-display-sliders] | 六参数读写、范围、量化和资源键。 |
| [p10_display_footer.rs:8][t-footer] | 说明真实绘制、语言资源和展开条件。 |
| [p10_page_insets.rs:29][t-insets] | 四个页面外侧留白及外壳抵扣。 |
| [p10_menu_material.rs:17][t-menu-material] | 档位、共享材质、普通主题与透明过渡。 |
| [p10_action_material.rs:9][t-action] | 动作按下、移动、松手、禁用及普通主题外观。 |
| [p10_period_material.rs:9][t-period] | 作息行与新建动作分离、普通主题载体。 |

## 文案与范围

新增产品文案均复用已有资源键，没有新增硬编码中文。现有 [LANGUAGE_OPTIONS][d-languages] 只列出简体中文、繁体中文、英语、日语、西班牙语五种界面语言。测试枚举 `zh`、`zh-CN`、`zh-TW`、`en`、`ja`、`es` 六个资源环境；其中 `zh` 和 `zh-CN` 同属简体中文，不能当作两种语言。本包没有擅自添加第六种界面语言。

`main.rs` 的改动仅在 `paint_display_row`。没有修改 `render/mod.rs`、`render/pages.rs`、`render/nav.rs`、`render/edit_paint.rs` 或各弹窗文件。页面行为没有扩展到本包之外的全部显示开关。

## 独立静态复核与基线同步

独立只读复核指出原分段事件测试没有开启鼠标内容拖动，默认 OnTouch 会使父滚动区不参与竞争。已在 `c59c47c8` 显式开启测试中的 DragScroll::Always，并加入空白座位对照，先要求相同事件使父滚动超过 50，再要求真实生产分段控件保持零滚动。生产 ScrollArea 的配置没有因此改变。

`2fb46059` 将语言测试改为 Drop 守卫，正常退出或断言异常退出都会恢复进入测试前的语言。上述修正经过源码复核和格式化，没有运行测试。

草稿 PR 创建时，基线已前进六个提交至 `fa1acb34`，GitHub 判为冲突。使用本地 merge 合入最新 `int/wave24-next`，保留双方历史，没有合并任何 PR。唯一冲突文件为 `crates/sleepy-app/tests/golden_targets_contract.rs`：保留 P10 的五十六场景检查，同时保留基线新增的更新弹窗可见文字检查和冲突选课纹理初始化检查。`targets.rs` 自动合并后同时保留 P10 的真实事件热身、更新弹窗热身和冲突选课首帧纹理。

基线自带的 PNG、compare 守卫和 PORT_STATUS 原样继承；它们相对最新基线没有差异。P10 没有重拍、覆盖或削弱基线。

合并验证三项均只做静态检查：

1. `main.rs` 合并前后均为 22204 行。新基线对该文件净增零行，符合 22204 加零。
2. `git diff --check` 与 `git diff --cached --check` 无输出，未解决冲突文件列表为空。
3. 顶层 `use` 重复扫描无输出。基线本次没有生产源码结构体变化，无需补新的构造字段。

## 实际验证与剩余工作

实际执行了 `cargo fmt --all`、`git diff --check` 和 JSON 静态读取，后者确认十四组件乘四主题为五十六目标。没有运行本机编译、测试或截图渲染。线上构建、测试、真实事件用例结果、GPU 画面和截图差异都仍待核实。

静态范围核对确认十二个生产源码文件均在本包文件域内；`main.rs` 的五处变更范围均在当前第 8701 至 8850 行的 `paint_display_row` 内。没有修改 PNG，隔离工作树没有 `target` 目录，待推送提交作者均为 `lingion <lingion@hrbeu.edu.cn>`。十四个复用资源键在五张语言表中均有条目。

除表中主要提交外，辅助提交如下。

| 提交 | 内容 |
| --- | --- |
| `5935f813` | 无头回归帧显式清理纹理增量。 |
| `4e212e47` | 页脚测试恢复语言状态，滑杆辅助函数去除重复借用。 |
| `557b73ca` | 新增五十六个截图目标及其回归契约。 |
| `59471506` | 原有二百八十九个目标的总量契约增加五十六，精确总量为三百四十五。 |
| `9f988f96` | 提醒页截图改用生产本地化摘要入口。 |

尚未完成的完整对齐部分为 Glasmio Large 按钮精确高度及按压形变、菜单过渡全程光学采样、第六种独立界面语言、节假日整页截图入口。多指、RTL 与系统触觉也没有验证证据。

[a-mode]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/component/SettingsCards.kt#L318-L369
[a-week]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/mine/ScheduleDisplayGroups.kt#L248-L287
[a-footer]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/component/SettingsLayout.kt#L289-L310
[a-display]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/mine/ScheduleDisplayScreen.kt#L202
[a-days]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/mine/ScheduleDisplayGroups.kt#L123-L145
[a-grid]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/mine/ScheduleDisplayGroups.kt#L325
[a-holiday-group]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/mine/ScheduleDisplayGroups.kt#L375-L420
[a-rich]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/component/SettingsLayout.kt#L315-L330
[a-display-group]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/mine/ScheduleDisplayGroups.kt#L49-L74
[a-about]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/mine/AboutScreen.kt#L294-L319
[a-about-end]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/mine/AboutScreen.kt#L610
[a-appearance]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/mine/AppearanceScreen.kt#L173-L177
[a-holiday]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/mine/HolidaySettingsScreen.kt#L257-L260
[a-reminder]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/mine/ReminderScreen.kt#L574-L578
[a-periods]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/mine/PeriodTablesScreen.kt#L134-L159
[a-period-action]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/mine/PeriodTablesScreen.kt#L214-L224
[a-slider]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/component/liquidglass/GlassGestureOwnership.kt#L48-L106
[a-segmented]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/component/SegmentedSwitcher.kt#L270
[a-ownership]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/component/liquidglass/GlassGestureOwnership.kt#L113-L125
[a-popup]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/component/liquidglass/GlassPopupMenu.kt#L93-L114
[a-popup-layer]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/component/liquidglass/GlassPopupMenu.kt#L158-L170
[a-menu-pressed]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/component/liquidglass/GlassLanguageMenu.kt#L475-L492
[a-menu-material]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/component/liquidglass/GlassOverlays.kt#L205-L247
[a-action]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/component/liquidglass/GlasmioChromeBridge.kt#L404-L453
[a-action-wrapper]: https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/component/liquidglass/GlasmioChromeBridge.kt#L458-L500

[d-mode]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/render/settings.rs#L372
[d-week-model]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/screens/mine/settings/display.rs#L270
[d-dispatch]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/main.rs#L8795
[d-footer]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/render/settings.rs#L277
[d-display-route]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/route_seam/mine_schedule_display.rs#L14
[d-days]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/render/settings.rs#L301
[d-row-inset]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/render/settings.rs#L262
[d-rich]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/render/settings.rs#L348
[d-conflict]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/route_seam/mine_schedule_display.rs#L90
[d-slider-model]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/screens/mine/settings/display.rs#L136
[d-about]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/route_seam/mine_about.rs#L41
[d-about-top]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/render/settings.rs#L3344
[d-about-end]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/render/settings.rs#L3599
[d-appearance]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/route_seam/mine_appearance.rs#L25
[d-holiday]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/route_seam/mine_holiday.rs#L243
[d-reminder]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/route_seam/mine_reminder.rs#L208
[d-periods]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/render/manage.rs#L695
[d-slider]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/render/value_slider.rs#L25
[d-slider-gesture]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/render/value_slider.rs#L55
[d-segmented]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/render/segmented.rs#L586
[d-segment-dispatch]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/main.rs#L8754
[d-menu-scroll]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/render/choice_menu.rs#L2114
[d-menu-lifecycle]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/render/settings.rs#L1329
[d-menu-animation]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/render/choice_menu.rs#L2066
[d-material]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/render/settings.rs#L159
[d-menu-carrier]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/render/choice_menu.rs#L2098
[d-action]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/render/settings.rs#L1762
[d-scenes]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/tests/golden/scenes.json#L498
[d-scene-renderer]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/tests/golden/targets.rs#L2098
[d-languages]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/src/screens/mine/settings/general.rs#L24
[t-scenes]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/tests/golden_targets_contract.rs#L12
[t-support]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/tests/support/p10.rs#L3
[t-mode]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/tests/p10_mode_option.rs#L11
[t-slider]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/tests/p10_slider_gestures.rs#L42
[t-segmented]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/tests/p10_segmented_ownership.rs#L8
[t-menu]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/tests/p10_menu_scroll.rs#L8
[t-rich]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/tests/p10_rich_group.rs#L8
[t-display-sliders]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/tests/p10_display_sliders.rs#L8
[t-footer]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/tests/p10_display_footer.rs#L8
[t-insets]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/tests/p10_page_insets.rs#L29
[t-menu-material]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/tests/p10_menu_material.rs#L17
[t-action]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/tests/p10_action_material.rs#L9
[t-period]: https://github.com/lingion/sleepy-desktop/blob/557b73ca607fd111758054167c9251706e8bc743/crates/sleepy-app/tests/p10_period_material.rs#L9
