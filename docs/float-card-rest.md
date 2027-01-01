# 浮动课卡剩余行为核对

桌面起点为远端 `int/wave23` 的 `76f1ccac45f3fe8df87743408f9e2abe4fa4d5be`。安卓固定为 `b356e2349f2faa35fb760a9d76a66e573ba207dc`，以下安卓文件均通过该提交的 GitHub contents API 读取，没有使用本机安卓仓库。

## 一、跨周浮卡删除

旧差异仍在。基线 `FloatOccurrenceHandler::start_delete` 和 `resume_delete` 只有测试调用，浮卡只有调整入口。现在增加删除按钮和生产回答分派，菜单测量结果回写本地坐标的命中范围，防止按钮按下被当成空白点击。普通列按调整、删除横排，最右可见列按同一顺序竖排。

安卓依据：

- `app/src/main/java/com/lingion/sleepy/ui/screen/schedule/ScheduleScreen.kt:497-500` 使用 `originWeek` 删除起拖的那一次，`192-215` 在挂起期间串行处理，过期只提示。
- `app/src/main/java/com/lingion/sleepy/ui/component/CourseTableView.kt:1484-1517` 规定按钮顺序、末列竖排，以及删除菜单先 `dismiss` 再调用删除。取消确认后浮卡保持收起。
- `app/src/main/java/com/lingion/sleepy/ui/screen/schedule/FloatOccurrenceHandler.kt:135-150` 先读取快照并解析本次日期，确认后以空 replacement 删除。
- `app/src/main/res/values/occurrence_strings.xml:4-6,19` 提供“调整本次”“删除本次”“删除本次课程”和过期提示；`FloatOccurrenceHandler.kt:144-148` 提供课程名、显示日期和节次组成的确认正文与危险按钮。
- `app/src/main/java/com/lingion/sleepy/data/repository/ScheduleRepository.kt:786-818` 在事务内比较预期课程、课表、调休，捕获撤销后只移除来源日期那一次。

新测试使用真实内存 SQLite 和宿主入口，断言源周第三周删除后为零次、目标第五周仍为一次，其他周及其他课程不变。覆盖确认前零写入、取消或丢弃挂起状态后重新删除、并发修改拒绝、重复回答不重删，以及两轮撤销重做后不丢不重。egui 菜单测试回放真实按下和松开，并核对按钮顺序与命中坐标。

测试已编写，尚未执行；本机只运行格式化和静态差异检查，编译、clippy 和测试结果由 PR 的线上 CI 确认。

## 二、切换课表显示模式

旧差异已不存在。当前 `route_seam/schedule_page.rs::apply_view_mode_change` 已在值变化时清除浮卡和快加选区，生产切换器先调用该函数，再进入 Full 分支的提前返回。点当前模式保持原状态。

安卓依据是 `app/src/main/java/com/lingion/sleepy/ui/screen/schedule/ScheduleScreen.kt:180-186` 的两个 `LaunchedEffect(viewMode)`。本项不增加生产清理代码，仅增强已有双向切换测试：使用两张有课的真实内存 SQLite 课表，带着拖拽和待提交拉伸切换模式并绘制一帧，核对浮卡和选区消失、没有创建提交管线，两张表的课程与原表记录、数据通知计数、撤销重做状态均不变。

## 三、静止指针下的边缘预览和翻周

旧差异部分仍在。`host/float_gestures.rs` 已有五十毫秒步进，但 `main.rs` 只输入真实指针事件。没有移动事件时不再前进，也没有安排下一次计时重绘。

安卓依据为 `app/src/main/java/com/lingion/sleepy/ui/component/CourseTableView.kt:855-908`：宿主页按固定毫秒重采样，静止压边继续计时，离缘清零，每次换页重建计时；`app/src/main/java/com/lingion/sleepy/ui/component/EdgePeek.kt:45-48` 将阈值定为五百毫秒、步长定为五十毫秒。

现在没有指针事件时从 egui 输入读取当前位置、按键状态和 `time`，供长按与拖拽计时继续推进。等待长按和拖拽驻留都调用 `request_repaint_after`，离开边缘立即清掉预览和旧计时。延迟帧最多切换一次宿主页，新页从当前帧起重新计满五百毫秒，避免一次补算跨过多周。松手或浮卡消失后不再请求计时帧。

新增测试用 egui 的虚拟输入时间推进，静止帧不提供任何指针事件，覆盖长按浮起、预览进度、连续翻周、离缘再进入、重绘期限，以及延迟帧不会加速。宿主测试通过真实课表绘制得到命中快照，再调用生产输入入口，核对浮卡周号、显示周号和数据管线周号一起推进，课程、通知和撤销记录不变。未使用系统时钟或 sleep；测试运行仍待线上 CI。

## 四、网格内容层真实模糊

已接入真实模糊。`float_blur_radius_dp` 由生产网格绘制消费；课卡浮起且未拖拽时目标半径二十 dp，拖拽立即归零。

安卓依据：

- `app/src/main/java/com/lingion/sleepy/ui/component/FloatOccurrence.kt:297-315` 在浮起且不拖拽时取二十 dp，并以 `BlurEffect` 和 Clamp 边界过滤整个网格内容层。API 三十一以下不使用这个效果，遮罩透明度由 0.12 改为 0.35。
- `app/src/main/java/com/lingion/sleepy/ui/component/CourseTableView.kt:660-666` 仅在当前页等于浮卡宿主页时启用，进入拖拽立即归零，其他显隐变化沿用快速效果动画；`1015-1022` 将效果挂在带背景、表头、课程和滚动内容的网格 Column 上。
- 同文件 `1403-1422,1484-1517` 将浮卡、遮罩和菜单作为该 Column 的兄弟层，所以它们不进模糊纹理。网格背景、日期表头、节次列、课程和该 Column 内的选区都在内容层内。
- `app/src/main/java/com/lingion/sleepy/ui/screen/schedule/ScheduleScreen.kt:272-347` 的课表顶栏和模式切换器在网格之外。窗口背景、顶栏、切换器、底部导航和双栏另一侧均不属于上述 Column，不模糊。
- `app/src/main/java/com/lingion/sleepy/ui/theme/Theme.kt:165,203,617-626` 的默认明暗主题 scrim 都是黑色，主题安装 expressive motion scheme。`CourseTableView.kt:652,660-666,1410-1421` 使用 fastEffects 弹簧过渡半径和遮罩；拖拽时半径 snap、遮罩直接消失，其余收起有退出过渡。

半径换算：先将二十 dp 乘 egui 的 `pixels_per_point`，再调用已有的 `android_blur_radius_to_sigma`，得到 `sigma = 0.57735 × radius_px + 0.5`。密度为一时 sigma 为 12.047，密度为二时为 23.594，不能把十二点零四七直接乘密度。另独立核对了 AndroidX `AndroidRenderEffect.android.kt:203-207` 的直接传参，以及 AOSP Android 12 的 `libs/hwui/jni/RenderEffect.cpp:38-47` 和 `libs/hwui/utils/Blur.cpp:25-30` 的 HWUI 换算。Compose 的 radius 与本通道的高斯 sigma 不相等。

新增 `sleepy-glass::pipeline::neutral` 作为中性入口：只组织已有高斯核、uniform 和透传合成 shader，不含玻璃光学、振色、tint、边框或折射。高密度下按高斯方差可加拆成多个水平、垂直对，复用 `GlassPipeline::blur_pass`，保持全分辨率，不把超出 uniform 容量的半径截掉。未引入新依赖。

绘制顺序是不变量，生产路由和截图目标共用 `GridBlurCapture`：

```text
顶栏、模式切换器（范围外，清晰）
网格原始图元 -> 捕获 RT -> 现有水平/垂直高斯 -> 中性合成
                                                    |
                                              黑色遮罩 0.12
                                                    |
                                              清晰浮卡、菜单
导航条、另一栏（范围外，清晰）
```

捕获从共享网格绘制的第一笔实际背景矩形开始，到浮层绘制前结束。它读取真实矩形，不复制 padding 或节次几何算法。录制副本把底色补成矩形，高斯之后再裁圆角，与安卓 Column 的背景和效果层顺序一致，避免透明圆角卷进高斯后透出下方清晰网格。捕获器仍调用已有 `GlassHostState::render_capture`；浮卡保留独立的 Renderer 实例，避免同帧后续导航捕获上传的顶点和 uniform 覆写本次录制。字形图集完整上传给该实例，不窃取主渲染器的纹理增量。

三个 RT 均按本帧矩形和像素密度创建。捕获后立即从共享 targets 表移出，输出由本 callback 的 bind group 持有，不缓存旧周或旧尺寸的纹理。静止浮起与短暂退出过渡期间才录制；平时不分配 RT、不执行高斯。开始拖拽立即停止，收起后的过渡归零时释放捕获器；切周、切表、切显示模式、离开课表页会清动画作用域。缩放后的下一帧从新尺寸重建 RT。

只有实际 wgpu RenderState、中性管线和高斯均可用且尺寸不超设备限制时才注册模糊 callback。无渲染状态的逻辑环境、管线初始化失败或无法捕获的内容均保留原网格并使用黑色 0.35 遮罩；没有 GPU 的路径不取设备、不创建 RT、不 panic。遮罩是明确的低版本降级，不当作模糊结果。

新增契约覆盖宿主页与拖拽判据、过渡和重置、密度与 sigma、拆分方差、零半径不建计划、布局尺寸变化、无 GPU 降级、WGSL 校验与 uniform 布局、捕获排除顶栏以及网格、模糊、清晰浮卡和菜单的层序。测试已编写，未在本机运行。

截图宿主支持真实 wgpu callback，浮卡组包含三个沿用现有命名规则的目标：`shell/float_card/float_lifted/single_pane/` 下的 `classic_light.png`、`classic_dark.png` 与 `glass_dark.png`。均调用真实网格、浮卡和菜单绘制；经典主题也安装中性管线，菜单先量尺寸再拍。总目标数为 289，其中浮卡组为三张。未生成或修改基线 PNG，实际模糊、圆角、色彩和动画像素仍待线上 GPU 截图核实；没有把离散高斯声称为 Skia 内核的逐像素复刻。

### 目标配对与新增测试静态走查

`glass_frames_differ_from_classic_frames` 按明暗主题寻找同路径经典目标。原浮卡组只有 `classic_light` 和 `glass_dark`，因此在组装帧前就因缺少 `classic_dark` 失败。现在补齐该目标，目标集合和总数断言同步修改，保留原差异断言，不增加跳过规则。

静态推演：单栏画布为 412 × 915，`nav_dock=false`。`tests/golden/targets.rs::paint_shell_frame` 为经典深色传入经典样式和空 tier，为玻璃深色传入液态玻璃样式与 Full tier。两者都产生一个网格中性模糊 callback。`shell/nav.rs::decide_nav_form` 分别选择 `NavigationBar` 与 `GlassAttachedNavigationBar`；`render/nav.rs::show_bottom_nav` 对前者画实色矩形，对后者增加左右内缩八 dp、顶部圆角三十六 dp 的玻璃背板 callback。贴底导航高八十 dp，其载体为 `(0,835)..(412,915)`，玻璃背板为 `(8,835)..(404,915)`。因此两帧的 callback 数量和图元类型确实不同，结论不依赖 callback 对象地址；浮卡契约进一步锁定经典明暗均恰有一个 callback、玻璃至少两个。

本分支新增及增强的测试已逐项静态阅读：`main.rs` 内宿主删除与静止翻周测试、`route_seam/schedule_page.rs` 内切换模式零写入测试、`tests/float_grid_blur.rs`、`tests/host_float_gestures.rs`、`tests/render_float_host.rs`、`tests/golden_targets_contract.rs`，以及 `sleepy-glass/tests/neutral_blur_contract.rs`。菜单点击位置取稳定帧实际文字矩形，捕获层序只采正式帧，不把热身帧图形合并进断言；本轮未发现其他同类目标配对、数量或两帧取样问题。这是源码走查结论，测试尚未运行。

线上命令为 `cargo test --workspace`，首个失败的测试程序会阻止后续程序继续启动，同一程序内的其他测试不会仅因一个普通断言失败而全部跳过。本轮已知失败程序为 `golden_targets_contract`；按目标名排序，其后本分支改过的应用测试程序有 `host_float_gestures` 与 `render_float_host`，均已全文核对新增部分。源码清单中后续应用测试程序共 203 个：`holiday_policy_single_source`，`host_*` 27 个，`icons_parity`，`jw_*` 35 个，`packaging_contract`，`predicate_single_source`，`render_*` 43 个，`schedule_*` 8 个，`screens_*` 57 个，`shape_contract`，`shell_*` 4 个，`smoke`，`theme_*` 4 个，`type_scale_contract` 和 `widgets_*` 18 个；这些前缀均指 `crates/sleepy-app/tests/` 下的独立程序。其他 workspace 包及文档测试的实际执行范围未取得逐程序日志核实，不声称已经执行或通过。

## 任务要求与当前交付

| 要求 | 当前实现 | 验证状态 |
| --- | --- | --- |
| 跨周浮卡只删起拖那一次，取消、撤销和恢复不丢不重 | 已接生产菜单和状态机，补充真实数据层测试 | 待 CI 运行 |
| 切换模式后浮卡消失且不写数据 | 既有生产清理已存在，补强双向绘制和数据库断言 | 待 CI 运行 |
| 静止压边持续预览和翻页，离开清零 | 已接 egui 帧采样与定时重绘，补充虚拟时间和生产输入入口测试 | 待 CI 运行 |
| 宿主页网格真实模糊二十 dp，浮卡、菜单与导航保持清晰 | 已新增中性入口并复用捕获与高斯，增加截图目标 | 待 CI 编译、测试及 GPU 截图核实 |

本机仅执行 `cargo fmt --all` 和 `git diff --check` 等源码检查，没有执行编译、clippy 或测试，没有取得线上成功结果。受保护的编辑、导入、小组件、节假日对话框及占位路由文件均未修改，`render/pages.rs` 与 `render/conflict_paint.rs` 也未修改。
