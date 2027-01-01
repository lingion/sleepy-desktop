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
