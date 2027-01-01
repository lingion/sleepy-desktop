# P07 页面外壳、顶栏和周切换交付记录

本包分别提交了十五个编号的实现和回归。历史胶囊、异周收层、普通换周入口、视图切换器及主标签过渡已接入生产调用。固定子页、课程编辑顶栏、子页过渡及浮卡贴边换周的主程序转发仍需 P00 接入。整页玻璃退场合成、第六语言和真正的 SemiBold 600 字体尚未完成。

本机只做源码、格式和提交静态检查，未编译、未运行测试、未渲染截图。下文测试名表示已编写的回归，不表示通过。线上结果由集成方查看。

## 基础与边界

- 工作树：`/Users/lingion_k/sleepy-desktop-worktrees/page-shell-parity`；分支：`feat/page-shell-parity`；PR base：`int/wave24-next`。
- 开始工作前已执行 `git fetch origin`。开始点 `d0c63c63` 包含公共玻璃材质入口。
- 安卓冻结提交：`b356e2349f2faa35fb760a9d76a66e573ba207dc`。下文安卓路径都从 `app/src/main/java/com/lingion/sleepy/` 开始，行号来自该冻结提交。读取使用规定的 `gh api repos/lingion/sleepy/contents/<路径>?ref=<冻结提交> -H 'Accept: application/vnd.github.raw'`。
- 桌面业务路径前缀为 `crates/sleepy-app/src/`。修改限于 `render/pages.rs`、`render/subpage_shell.rs`、`route_seam/schedule_page.rs`、`screens/schedule/float_drag.rs` 和 `route_seam/nav_shell.rs:175` 起的 `paint_pane` 过渡段。
- 没改 `main.rs`、`render/mod.rs`、`nav.rs`、设置各页、`render/edit_paint.rs`、各弹窗，以及导航清栈与返回逻辑。没有修改基线图片。

下文十五项保留初次交付 `bc6663e1` 的源码行号和状态。PR 184 合并移植分支后的当前证据见文末补充；补充覆盖同一事项的旧描述。以下未另写路径的回归均在 `crates/sleepy-app/tests/p07_page_shell.rs`。

## 逐项证据与结果

### G13H-095 历史胶囊与保留缩放按钮

- 安卓：`ui/screen/schedule/ScheduleScreen.kt:736` 至 744，Check 顺序排在历史胶囊之后。
- 桌面：`render/pages.rs:3503`，绘完胶囊推进完整 65dp 槽位；退出期间保留布局预算。
- 提交：`37fb7f41`。回归：`p07_history_keep_hit_regions_follow_capsule_at_every_width`（955 行），三种宽度下真实按下、移动、抬起；截图 `p07_history_keep`。
- 差异：本项未发现额外源码缺口。未核实：窄窗实际像素、系统字体度量和真实交互；回归未运行。

### G13H-145 异周浮层与边缘落点

- 安卓：`ui/screen/schedule/ScheduleWeekPager.kt:42` 至 54，拖卡保留，chipPending 等 selected 与 settled 周一致，再清标志；普通异周收层。
- 桌面：`screens/schedule/float_drag.rs:366` 的 `sync_settled_week`，`route_seam/schedule_page.rs:259` 附近逐帧消费；dismiss 同时清 chip_pending。
- 提交：`07a6b8f8`。回归：`p07_manual_week_change_dismisses_old_float`、`p07_edge_drop_waits_for_selected_and_settled_to_agree`、`p07_drag_keeps_float_across_week_then_dismisses_after_release`（137、144、159 行）；截图 `p07_other_week`。
- 差异：贴边换周的主程序转发仍待 P00。未核实：真实拖卡到相邻周的整条链路；回归未运行。

### G13H-057 稳定周与 300 毫秒翻页

- 安卓：`ui/screen/schedule/ScheduleWeekPager.kt:16` 明确 `tween(300)`，29 至 37 观察实际翻页和稳定页。桌面采用 Compose 默认 FastOutSlowIn，cubic Bézier (0.4, 0, 0.2, 1)。
- 桌面：`render/pages.rs:3035` 的曲线及 WeekPager，3136 行 `show_week_pager`；`route_seam/schedule_page.rs:52` 发目标，61 行只在稳定后提交管线，372 行起实际绘制可见页。顶栏、周选择器、回当前周均已消费目标入口。
- 快速请求从当前可见位置续播，以最后目标为准；横向拖动可反向，释放吸附最近周；纯纵向移动不启动翻周。换表、学期开始日期、最大周或外部稳定周改变会重建会话。顶栏显示目标周，管线、详情、快加保留稳定周。
- 提交：`ac6c23a7`；方向修正 `545fee0d`。回归：`p07_week_tween_samples_start_middle_end_and_keeps_settled_models`、`p07_rapid_requests_continue_from_current_position_and_last_target_wins`、`p07_vertical_pointer_drag_does_not_start_week_page_motion`、`p07_pointer_drag_can_reverse_and_release_back_to_original_page`（18、34、69、95 行）；bin 回归 `p07_pager_commits_models_only_at_rest_and_cancels_on_semester_switch` 位于 `route_seam/schedule_page.rs:1660`。截图 `p07_week_start/middle/end`。
- 差异：主程序贴边事件仍直接提交周，P00 接线前该入口仍瞬时换周；释放采用最近周吸附，未移植 Compose 速度 fling。运动中的正文暂停输入，安卓同阶段输入未实测。未核实：真实拖动、帧时间和全部回归结果。

### G13H-038 视图切换器

- 安卓：`ui/component/SegmentedSwitcher.kt:183` 至 198 的受控值与反向请求，217 至 270 的镜片、文本与几何；`ui/screen/schedule/ScheduleScreen.kt:335` 至 347 为真实入口。
- 桌面：`render/pages.rs:1882` 的 `show_view_switcher_material`；经典与玻璃各用自身弹簧，镜片经公共材质入口绘制，文本按逐字覆盖率插色；父级确认前也可反向请求。原先已一致的高度和内外距保留。`route_seam/schedule_page.rs:397` 传真实材质档位。
- 提交：`6c8491c2`；目标变化当帧计时修正 `1fe4ee6b`。回归：`p07_segment_pointer_reversal_dispatches_latest_request_before_parent_ack`、`p07_segment_fixed_clock_moves_lens_between_resting_seats`（876、898 行）；截图 `p07_switch_middle`。
- 差异：现有字体只有 Regular、Medium、Bold；选中文字由 Bold 改为已有 Medium 映射，真正 SemiBold 600 缺字体资源。未核实：GPU 镜片像素、字重和手感；回归未运行。

### G11-024 玻璃按钮前景按压透明度

- 安卓：`ui/component/liquidglass/GlassButtons.kt:142` 至 148、201 至 202；`GlassControlModifier.kt:281` 至 290 只淡化前景。
- 桌面：`render/subpage_shell.rs:357` 的公共弹簧、388 行 lift、404 行前景 alpha；`render/pages.rs:3210` 起顶栏动作消费。玻璃前景从 1 到 0.5 后恢复，材质座不随之变透明，经典颜色分支保留。
- 提交：`19b456ae`；按下当帧计时修正 `2637a3bc`。回归：`p07_glass_foreground_alpha_follows_lift_and_recovers_after_pointer_release`（783 行），真实按下、移动、抬起与固定时间；截图 `p07_action_held`。
- 差异：只迁移本包外壳消费者，其他设置或弹窗动作不在文件归属内。未核实：GPU 前景 alpha 与输入时延；回归未运行。

### G11-127 周次胶囊整体按压

- 安卓：`ui/component/liquidglass/GlasmioChromeBridge.kt:505` 至 527，目标 1.08，dampingRatio 0.72、stiffness 420；420 是刚度。
- 桌面：`render/subpage_shell.rs:409` 的 `schedule_capsule_scale`，`render/pages.rs:3558` 起文字与玻璃座使用同一整组变换。
- 提交：`fe6d7058`。回归：`p07_capsule_spring_scales_whole_group_and_returns_after_release`（747 行），真实按下、抬起与恢复；截图 `p07_week_held`。
- 差异：没有移植安卓原生触觉反馈。未核实：GPU callback 在缩放时的内部采样坐标；回归未运行。

### M-129 管理页查看全部反馈

- 安卓：`ui/screen/manage/ManagementPage.kt:127` 至 140 使用 TextButton，137 行使用资源文案；静止态本来可以透明。
- 桌面：`render/pages.rs:1600` 的 `manage_current_table_card`，按住时显示 10% primary 状态层，保留原动作和触达区。
- 提交：`4f53c498`。回归：`p07_manage_view_all_shows_state_layer_only_while_pressed_and_keeps_action`（700 行），真实按下、移动、抬起；截图 `p07_manage_held`。
- 差异：使用确定的按住状态层，没有复刻 Compose ripple 扩散波纹。未核实：实际交互和主题像素；回归未运行。

### G11-063 整条顶栏玻璃背板

- 安卓：`ui/component/liquidglass/GlassTopAppBar.kt:99` 至 120，RectangleShape 和整条 glassSurfaceBackground。
- 桌面：`render/subpage_shell.rs:419` 的 `paint_chrome_material` 统一调用 `SeatFrameExecutor::for_component(...).into_shape()`；510 行 `paint_topbar_backing` 与 `render/pages.rs:3312` 为实际消费者。普通主题不进入玻璃材质分支。
- 提交：`830ec827`。回归：`p07_whole_topbar_material_is_glass_only_and_precedes_foreground`（667 行），检查整条回调先于前景、经典无该回调；历史、按住、滚动场景复用此画法。
- 差异：课程编辑和其他子页背板需随 P00 固定外壳接线生效。未核实：GPU 折射、场景采样和经典完整截图比较；回归未运行。

### G11-064 实际滚动偏移

- 安卓：`ui/component/liquidglass/GlassTopAppBar.kt:69` 至 93；`ui/component/SleepySubpageScaffold.kt:50` 至 58 的 pinned/nestedScroll。
- 桌面：`render/subpage_shell.rs:449` 的配色和 602 行 `show_pinned_subpage`，直接消费 `ScrollArea.state.offset.y`。经典 background 切 surfaceContainer；玻璃未重叠透明，重叠后浅色 alpha 0.65、深色 0.72。
- 提交：`51ac032d`。回归：`p07_scroll_overlap_selects_real_container_roles_for_both_themes`、`p07_subpage_topbar_stays_fixed_when_body_scrolls_and_reports_offset`（586、612 行），使用真实滚轮；截图 `p07_subpage_scrolled`。
- 差异：组件由回归和截图消费，生产主分派未接。桌面以实际偏移大于 0.01dp 判重叠，安卓使用 overlappedFraction 大于 0.01，极小滚动阈值不同。未核实：主分派整合和实际滚动提升；回归未运行。

### G11-065 顶栏竖向渐隐

- 安卓：`ui/component/liquidglass/GlassTopAppBar.kt:102` 至 112，停靠点 0、0.72、1，中间点保留 78% alpha。
- 桌面：`render/subpage_shell.rs:545` 的 `topbar_fade_mesh` 只在玻璃分支绘三段网格，经典保持实色矩形。
- 提交：`cc063c02`。回归：`p07_topbar_fade_has_android_three_vertical_stops`（571 行）；截图复用 `p07_subpage_scrolled`。
- 差异：生产子页需 P00 接外壳；课表顶栏目前没有可消费的正文竖向偏移。未核实：GPU 混合后的底边像素；回归未运行。

### G11-066 顶栏颜色跨帧过渡

- 安卓：`ui/component/liquidglass/GlassTopAppBar.kt:94` 至 98 使用 defaultEffectsSpec；`ui/theme/Theme.kt:619` 至 623 选择 expressive MotionScheme。
- 桌面：`render/subpage_shell.rs:473` 的 `TopbarColorMotion` 与 510 行消费者保存跨帧颜色，在 Oklab 插值；目标变化当帧保留当前色。采用临界阻尼、刚度 1600。
- 提交：`de40d4d2`。回归：`p07_topbar_color_fixed_time_has_start_middle_end_and_continuous_reversal`（555 行）；截图 `p07_subpage_color_middle`。
- 差异：反向时保留当前色，但重置进度速度，尚未完整对应 Compose 颜色速度保留；生产子页需 P00 接线。未核实：冻结 Material3 1.5.0-beta02 的确切令牌，当前数值来自官方 AndroidX 当前源码；回归未运行。

### G11-131 固定标题与返回键

- 安卓：`ui/component/SleepySubpageScaffold.kt:34` 至 35、50 至 58、65 至 85，固定顶栏、单行省略和返回热区。
- 桌面：`render/subpage_shell.rs:602` 的固定外壳与 796 行 `show_subpage_header_scrolled`，标题和返回不随正文滚动，标题使用剩余宽度单行省略；玻璃返回 44dp、经典 48dp。
- 提交：`11ce126f`。回归：`p07_pinned_back_hit_target_survives_scroll_and_title_is_one_line`（494 行），实际滚轮后再按下、移动、抬起；截图复用滚动子页。
- 差异：`main.rs:5247` 的旧分派未迁移，生产仍可画正文内联头。未核实：各页返回业务与既有独立外壳的整合；回归未运行。

### M-190 课程编辑专属顶栏

- 安卓：`ui/screen/edit/AddCourseScreen.kt:701` 至 719，专属 TopAppBar、返回与配色。
- 既有实现：主分派已有新建、编辑、简版标题和返回，未重复增加编辑器正文或标题业务。新增 `render/subpage_shell.rs:570` 的 `course_editor_title_key`、580 行 `show_course_editor_scaffold`，统一固定外壳和玻璃独立返回材质座。
- 提交：`de6fd968`。回归：`p07_course_editor_uses_shared_chrome_and_title_keys_for_every_mode_and_locale`（449 行），三模式、现有五语、经典和玻璃。复用 `occurrence_add_title`、`create_course`、`edit_course`；截图 `p07_course_new/edit/quick`。
- 差异：生产编辑分派待 P00，第六语言缺失。未核实：完整编辑器滚动、保存返回和可访问性树；回归未运行。

### M-046 主标签入场

- 安卓：`ui/component/TabPage.kt:31` 至 50，首次不动，后续只绘新树，从 scale 0.97、Y 8dp 入场且不淡入；`ui/component/SleepyMotion.kt:40` 提供 0.97。
- 桌面：`render/subpage_shell.rs:69` 的姿态、293 行 `show_tab_content`，生产在 `route_seam/nav_shell.rs:175` 至 210 消费。双栏槽位独立，右侧切换不重播左课表；连续切换以最后键重新入场，只执行新正文。
- 提交：`9ff10f5f`。回归：`p07_tab_entry_fixed_clock_starts_rises_and_settles_without_fading`、`p07_pointer_tab_changes_draw_one_new_tree_and_latest_key_wins`、`p07_nested_tab_week_content_keeps_native_click_and_wheel_routing`（363、422、179 行）；截图 `p07_tab_start/middle/end`。
- 差异：运动正文输入冻结；fastSpatial 采用 damping 0.6、stiffness 800，冻结 beta02 令牌数值未核实。未核实：真实帧率、组合缩放和 callback 内部采样；回归未运行。

### M-047 子页推进与返回

- 安卓：`ui/nav/SleepyNavHost.kt:183` 至 185、219 至 222 消费 `ui/nav/SleepyMaterialTransition.kt:34` 至 71；`ui/component/SleepyMotion.kt:70` 至 86 定义进出场。采用实际代码中的 0.97，没有采用导航旧注释中的 0.92。
- 桌面：`render/subpage_shell.rs:80` 出页姿态，108 行快照与纹理保留，192 行 `show_subpage_transition`。推进和返回共用缩放；入页不淡入，出页缩回并淡出。只执行当前路由正文，旧页回放静态快照；快速返回丢弃更早退场页，新目标保持不透明。
- 提交：`3d521df0`。回归：`p07_push_and_pop_use_symmetric_fixed_time_content_poses`、`p07_subpage_snapshot_is_inert_and_rapid_pop_restores_opaque_target`、`p07_outgoing_snapshot_retains_image_until_exit_finishes`（241、264、317 行）；截图 `p07_push_start/middle/end`、`p07_pop_start/middle/end`。
- 差异：主分派外围未接；egui 自定义 GPU callback 不接受 Painter opacity，整页玻璃退场淡出仍需公共合成层支持，当前只有普通文字和网格快照会淡出，这是已知未完成项。快速反向采用丢弃更早快照规则，未移植 predictive back 连续手势；运动正文暂停输入。
- 未核实：callback 内部采样坐标、玻璃进退场像素、冻结 Material3 fastSpatial/fastEffects 数值和全部回归结果。

## P00 主程序接线

以下位置只读定位；集成行号变化时以函数名为准。

1. `main.rs:4742` 的 `GestureEffect::WeekBumped(_)` 仍从 `self.float_state.week` 读取周后直接 `self.apply_week_bump(week)`。应改为 `route_seam::schedule_page::request_schedule_week(self, ui.ctx(), week)`。`main.rs:1683` 附近的 `apply_week_bump` 留给稳定提交点调用。
2. `main.rs:5247` 的 `paint_subpage` 和 5290 行后 `paint_subpage_body`：普通子页正文放进 `show_pinned_subpage`，编辑页使用 `show_course_editor_scaffold`。移走旧内联标题、箭头和重复 ScrollArea，保留原返回业务。已经自带固定头的页面继续走既有分派，避免双层头或双层滚动。
3. 在主页面与子页面完整分派外围，每帧调用 `show_subpage_transition(ui, slot, target, background, closure)`。slot 固定；target 包含路由实例和栈深；主页也有固定 root key。只在子页内部调用会漏掉 pop 目标页。该接线不改变原清栈与返回判断。

共享函数均已在 `render::subpage_shell` 公开，不需要新增模块；边缘换周入口位于已有 `route_seam::schedule_page`。

固定外壳位置不变量：头高 64dp，正文水平各 16dp；返回和标题不随正文滚动，标题只使用返回键后的剩余宽度。

```text
+----------------------------------------------------+
| fixed top bar: 64                                  |
| [back: 44 glass / 48 classic]  one-line title       |
+----------------------------------------------------+
| 16 | scrollable body                          | 16 |
|    | classic: starts below the fixed top bar  |    |
|    | glass: scrolls behind the top bar        |    |
|    |        initial body padding is 64       |    |
+----------------------------------------------------+
```

## 回归、截图和验证

动画回归使用固定时钟检查起点、中点、终点；手势回归发送真实 egui PointerButton、PointerMoved 和抬起事件，滚动回归发送 MouseWheel。浮卡周同步另有纯状态回归。

`tests/golden/scenes.json:365` 的 `p07_page_shell` 有 22 种状态乘单、双栏乘四主题，共 176 个；浮卡组再追加三个异周目标，新增共 179 个。保留原 289 个，当前总数契约为 468。只添加场景，不改基线 PNG。

过渡先在 0 和 0.5 秒预热旧页，再在 1 秒提交目标变化；pop 另预热到 2 秒并在 3 秒返回。镜片先在 0.01 秒提交目标再在 0.04 秒拍中点；按住和滚动也先预热再发真实事件。`tests/golden/targets.rs:1527` 的 `merge_frame_textures` 按纹理编号保留完整上传和后续局部增量顺序；原选课弹窗两次预热丢掉首帧纹理的路径也已修正。

新增契约：`crates/sleepy-app/tests/golden_targets_contract.rs:47` 的 `p07_screenshot_targets_preserve_all_page_shell_states_and_themes`，102 行 `p07_transition_frames_include_the_warmup_font_atlas`，141 行 `p07_other_week_scene_has_no_active_grid_blur`；原三个活跃浮卡模糊目标断言保留。`tests/golden/targets.rs` 的 `same_texture_keeps_warmup_before_frame_updates` 锁定同纹理跨帧增量顺序。

实际本机验证只有：

- `rustfmt --edition 2021 --check`，覆盖本包八个 Rust 文件，无格式差异。
- `git diff --check d0c63c63..HEAD`，无空白错误。
- 静态检查整个提交范围的修改路径，未改禁改业务文件和基线图片。
- 静态解析场景 JSON，核对状态数和现有语言选项；推送前检查全部新增提交作者、自动关闭关键词和协作者尾注。

没有运行 cargo build、cargo check、cargo clippy、cargo test、golden 渲染或截图比较；没有本分支 CI 成功结果，未检查 PR 审查状态，新增回归没有红绿执行证据。

## 要求与实际行为核对

| 用户原话 | 实现行为与交付状态 |
| --- | --- |
| 先修历史胶囊与内容重叠、异周浮层显示这两处行为问题。 | 前两个独立提交分别处理，均附回归与场景；行为待线上验证。 |
| 翻页动画结束后才更新依赖周次的内容 | 普通入口已接 300 毫秒动画，连续目标、反向、换学期有明确规则；贴边转发待 P00。 |
| 课程编辑页的专属顶栏也由本包外壳提供。 | 外壳与场景已补，主标签已接；子页和编辑主分派未接，玻璃整页退场合成未完成。 |
| 玻璃材质走 PR 175 的 SeatFrameExecutor::into_shape() 统一入口，普通主题外观不得因此改变。 | 新增材质都经 SeatFrameExecutor::into_shape；经典不进入玻璃材质分支，尚无像素比较。 |
| 文案一律走资源键，六种语言齐全，不写死中文。 | 新增产品文案均复用资源键。实际 screens/mine/settings/general.rs:24 与资源表只有 zh-CN、zh-TW、en、ja、es 五语；第六语言未定义，六语要求未完成。未越界改设置或资源生成器。 |
| 逐条独立提交，各带回归测试 | 十五个编号分别提交；另有五个独立静态修正提交。真实事件与固定时间输入已编写，测试未运行。 |

其余缺口为 SemiBold 600、颜色反向速度完整保留、冻结 Material3 1.5.0-beta02 数值和 GPU callback 采样验证。当前 defaultEffects 为 damping 1/stiffness 1600，fastEffects 为 damping 1/stiffness 3800，fastSpatial 为 damping 0.6/stiffness 800；数值来自官方 AndroidX 当前源码，不作为冻结二进制已经核实的结论。

后续独立修正提交：`1fe4ee6b`（切换器起始帧）、`2637a3bc`（按压起始帧）、`545fee0d`（翻周方向）、`39e7167f`（截图与预热契约）、`79045faa`（egui 0.38 标识接口）。

## PR 184 合并与静态核对补充

本轮从 `bc6663e1653ff0ea9ab062787737d2df09cdc1e6` 开始，在原分支和原工作树执行 `git fetch origin`，合入 `origin/feat/desktop-port` 的 `3121d311f15724d1eb17b7a420b3b9f10841fcda`。PR base 为 `feat/desktop-port`。合并提交 `ad8964fa` 保留双亲，没有变基或改写已有提交。

### 冲突取舍与截图清单

只有 `tests/golden/targets.rs` 发生文本冲突。合并结果保留双方分支的场景与预热行为：

- `targets.rs:1416` 的选课弹窗采用移植分支的固定时间：0 秒测量，1 秒稳定，2 秒采集；两次预热的纹理增量都保留。
- `targets.rs:1353` 起保留 P07 状态预热，1432 行起的切换器目标变化帧、1455 行起的页面过渡预热，以及按住和滚动事件都保留。
- `targets.rs:1343` 的两个更新弹窗预热分支保留。`merge_frame_textures` 在 1533 行按编号保留每帧完整上传和局部更新的先后顺序。
- 基线图片全部采用移植分支版本。没有生成、手工修改或替换基线图；当前 `tests/golden/baselines` 与上述移植提交完全相同。

静态解析 JSON 和目标生成器，并用 `git ls-tree` 核对基线，得到：

| 清单 | 数量 | ID 集合结果 |
| --- | ---: | --- |
| 移植分支截图目标 | 289 | 全部保留，全部已有基线 |
| P07 新目标 | 179 | 与移植基线 ID 集合不相交，全部没有基线 |
| 合并后目标 | 468 | 468 个唯一 ID，等于双方目标并集 |
| 合并后基线 PNG | 289 | 与移植分支树一致 |

总数由 `golden_targets_contract.rs` 的总数断言锁定，每张基线须有对应目标，370 行保留 `p07_page_shell` 场景组。`golden_targets_contract.rs:120` 检查 P07 完整状态和主题集合及总数，177 行的 `merged_target_ids_preserve_port_baselines_and_p07_additions` 检查基线 ID 与 P07 ID 的不相交并集。原有截图目标和回调数量断言保留。

### 子页标题栏档位

独立提交 `6ec8fc3f` 删除隐式使用 Full 的 `show_subpage_header`。保留的 `render/subpage_shell.rs:779` 的 `show_subpage_header_material` 必须显式接收 `Option<PipelineTier>`，并在 789 行的滚动版本继续原样转发。

- `route_seam/header_settings.rs:26` 和 `route_seam/custom_theme_editor.rs:89` 传入实际 `app.glass_tier`。字段名和类型已按 `main.rs:844` 核对，为 `Option<PipelineTier>`。
- 同文件原 886 行附近的调用现为 `subpage_shell.rs:880`。其外层 `paint_subpage_shell` 在 873 行增加必传档位参数；唯一截图消费者 `tests/golden/targets.rs:2068` 也显式传入夹具档位。截图的 Full 是固定场景配置，生产消费者取应用状态。
- `subpage_shell.rs:431` 的共享执行器构造保留调用者传入的 tier，绘制继续经 `SeatFrameExecutor::into_shape()`。
- 新回归 `subpage_chrome_executor_keeps_explicit_fallback_tiers` 位于 `subpage_shell.rs:891`，分别断言 BlurVibrancy 与 TintOnly 的执行器档位等于请求值且不等于 Full，并检查 TintOnly 没有 GPU 回调。测试尚未运行，低档机器的实际绘制没有核实。

已用仓库全量调用搜索确认，没有旧 `show_subpage_header(` 调用者；`paint_subpage_shell` 的定义和唯一消费者签名一致。

### 本分支增量的静态核对

以下第三方源码均来自本机指定 registry 的 0.38.0 版本，只读源码，没有执行编译、测试或渲染。

| 检查项 | 当前代码和源码依据 | 结果或修正 |
| --- | --- | --- |
| 滚动状态可见性 | `egui/src/containers/scroll_area.rs:34` 的 offset 私有，121 行的 `clamped_offset()` 公开 | `bc7c144d` 改 `subpage_shell.rs:667`、675 和 `p07_page_shell.rs:214`，读有效范围内偏移，避免回弹被当成正文重叠 |
| UI 作用域与变换 | `egui/src/ui.rs:376`、2443、3017；`egui/src/id.rs:91` | `scope_id`、`scope_builder`、`with_visual_transform`、`Id::unique` 的可见性和签名一致；本分支新增调用未使用弃用的 `Ui::id` 或 `Id::new` |
| 绘图列表与快照 | `egui/src/context.rs:1328`、1334；`egui/src/layers.rs:121`、165、209；`epaint/src/lib.rs:128`、166 | `graphics`、`graphics_mut`、`next_idx`、`mutate_shape`、`all_entries` 和快照变换均为公开接口；使用的 ClippedShape 字段公开 |
| 纹理引用寿命 | `epaint/src/texture_handle.rs:59`；`epaint/src/textures.rs:88`、107 | `retain` 后创建快照 TextureHandle，随快照销毁释放；现有图片寿命回归保留，未运行 |
| 手势和帧接口 | `egui/src/context.rs:978`、1663；`egui/src/response.rs:471`、511、523、534、624、673 | `run_ui`、`read_response`、drag 系列和按住状态接口公开，签名及返回值与调用一致；关键接口附近没有弃用标记 |
| 结构体构造 | `TextWrapping`、`Vertex`、`TSTransform`、`ThemeResolution`、`ConflictPaintConfig`、`FloatLift`、`ScheduleDateContext` 及新增页面状态 | 对照完整字段定义核对，未发现新增漏字段；RawInput、CourseFloatState 夹具用默认值补齐其余字段 |
| 材质签名与消费处 | `SeatFrameExecutor::new`、`for_component`、`into_shape`；两个生产标题栏与截图外壳 | 参数顺序、Option 档位和返回类型已核对；档位修正见上一节 |
| 稳定整周分派 | `route_seam/schedule_page.rs:434` | `6dd40840` 让稳定页恢复调用 `app.paint_full_week_page`，运动页仍按可见周绘制，避免原私有方法失去调用；没有修改 main.rs |
| 可变绑定警告 | `p07_page_shell.rs:789` | `97b83077` 去掉没有可变捕获的帧闭包绑定上的 mut，保留事件和断言 |
| 直接返回集合 | `p07_page_shell.rs:297`；`.github/workflows/ci.yml:117` | `e92b5c70` 在清理前移后直接返回颜色集合，避免多余绑定；CI 配置检查 all-targets 并拒绝警告，未在本机执行 clippy |
| FullOutput 丢弃 | `epaint/src/textures.rs:329`、335 | `2438bf18` 将六个 P07 回归的清理前移到断言与解包前，其他新增帧输出也有显式清理 |
| 截图契约丢弃纹理 | `golden_targets_contract.rs:106`、256、279 | `2f72e67d` 先取图集上传存在性，再清理纹理增量，最后断言；截图预热的增量仍合并后交给渲染器 |

与上述修正对应、仍保留的回归包括：

- `p07_nested_tab_week_content_keeps_native_click_and_wheel_routing`、`p07_subpage_topbar_stays_fixed_when_body_scrolls_and_reports_offset`。
- `p07_glass_foreground_alpha_follows_lift_and_recovers_after_pointer_release`，继续使用真实按下、移动、抬起及固定时间。
- `p07_pager_commits_models_only_at_rest_and_cancels_on_semester_switch`，以及 `row_scale_syncs_to_new_table_on_first_frame_full_view`。
- `p07_transition_frames_include_the_warmup_font_atlas`、`p07_other_week_scene_has_no_active_grid_blur`、`lifted_float_card_targets_include_a_real_blur_callback` 和 `same_texture_keeps_warmup_before_frame_updates`。

以上回归均未在本机运行，没有红绿执行证据。静态比对不能证明编译成功，也不能替代 CI 的 `-D warnings` 检查。

### 实际验证与交接范围

合并验证三项结果：

1. `main.rs` 合并前 22144 行，移植分支相对已核对合并基点的净增量为 10 行，合并后 22154 行；当前文件与移植提交逐字节一致。
2. `git diff --check origin/feat/desktop-port..HEAD`、`git diff --check bc6663e1..HEAD` 和 `git ls-files -u` 均无输出；修改文件没有遗留冲突标记。
3. 逐文件扫描顶层 use 和函数名。P07 修改文件没有重复项；main.rs 的两个 `instance_backend` 分别由 `cfg(unix)`、`cfg(windows)` 控制，属于移植分支已有互斥定义。

另已实际执行十个改动 Rust 文件的 `rustfmt --edition 2021 --check`，无格式差异；执行 `git diff --exit-code origin/feat/desktop-port -- crates/sleepy-app/src/main.rs tests/golden/baselines`，无差异。推送前扫描待推送提交的自动关闭关键词与协作者尾注，并核对本轮提交作者。没有执行 cargo build、check、clippy、test，也没有执行 golden 渲染或截图比较。

本轮独立提交为 `ad8964fa`（合并和目标集合）、`6ec8fc3f`（实际档位）、`bc7c144d`（公开滚动接口）、`97b83077`（可变绑定）、`2438bf18`（FullOutput 清理）、`2f72e67d`（截图契约清理）、`6dd40840`（稳定整周分派）、`e92b5c70`（直接返回颜色集合）。报告另作独立文档提交。

线上检查和 PR 审查结果未核查。179 个新目标仍没有基线图。本轮没有补接原报告中的 P00 主程序入口，也没有完成整页玻璃退场合成、第六语言、SemiBold 600 或冻结 Material3 依赖数值核验；这些原有缺口继续保留，不因本轮静态修正视为完成。
