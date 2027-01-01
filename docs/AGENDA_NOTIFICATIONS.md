# 议程时间与每日通知

安卓参照固定为 `b356e2349f2faa35fb760a9d76a66e573ba207dc`。
核对文件包括 `DailyAgenda.kt`、`CourseNotificationScheduler.kt`、
`ui/screen/today/DailyAgendaActivity.kt` 和 `app/src/main/AndroidManifest.xml`。

## 已核实的差异

| 编号 | 安卓行为 | 桌面改动 |
| --- | --- | --- |
| G14C-164 | `DailyAgenda.kt:13-15` 直接插值 LocalTime | 议程行保留非零秒，零秒省略；小数秒按 Java 的三、六、九位格式显示。今日模型复用该行。 |
| G14C-165 | `DailyAgenda.kt:16-20` 直接插值开始时间 | 每日通知首课正文及展开行复用议程时间格式。课表网格格式不变。 |
| G14C-175 | `DailyAgenda.kt:85-86` 计算到下个本地日开始的实际时长，调度器 `:656` 设置超时 | 平台展示时通过同一时区的 Clock 将次日零点转成 epoch，再减当前 epoch。春季和秋季切换日分别允许二十三和二十五小时。今日摘要、明日预览及无课通知全部应用。 |
| M-083 | 调度器 `:657` 将 targetDate 传给 DailyAgendaActivity | 今日和明日通知均携带绝对日期，原生点击投递到有界收件槽，UI 消费后显示该日期。过期、已关闭及日期不匹配的动作不进入路由。 |

## 已读取的通知库能力

本机缓存为 `notify-rust 4.19.0` 和 `tauri-winrt-notification 0.8.1`。

### 平台接口核对

以下结论来自对应版本源码，尚未由本轮线上编译验证。

| 接口与源码位置 | 类型、特性与所有权 | 本分支使用方式 |
| --- | --- | --- |
| `notify-rust/src/timeout.rs:25,65-71` | `Milliseconds(u32)`；转换为 D-Bus 参数时直接 `as i32`，默认和永不过期分别为负一和零 | `timeout_ms` 使用 `u32`，饱和相减后限制在一至 `i32::MAX`，覆盖倒序时间及整数边界 |
| `src/xdg/zbus_rs.rs:41`、`src/xdg/dbus_rs.rs:37` | 两个后端最终都发送 `i32` | 不能把毫秒上限放宽到 `u32::MAX` |
| `src/xdg/mod.rs:183-196` | `wait_for_action_async(&self, F)` 返回 `Future<Output = ()>`；`F: FnOnce(&NotificationResponse)`；要求 `zbus`，dbus 后端不支持 | 工作区保留默认特性 `z`，它启用 `zbus`、`serde`、`async`，锁文件没有 dbus 后端；只在 Linux/XDG 配置下调用 |
| `src/xdg/mod.rs:229-240` | `close_async(&self)` 返回 `Future<Output = ()>`，同样要求 `zbus`；关闭错误由库内部忽略 | 等待 future 结束或取消、释放借用后，再借用同一 handle 关闭；关闭有两秒等待上限，不能把完成解释成守护进程已确认删除 |
| `src/xdg/mod.rs:71`、`src/xdg/zbus_rs/handle.rs:14-18` | handle 持有连接和通知副本；连接是 `zbus 6.6.0` 的可跨线程连接 | handle 按值移入等待线程，在线程内创建、轮询并销毁两个 future；future 本身不跨线程；接口测试约束 handle 的 `Send + 'static` 和两个 future 的返回值 |
| `tauri-winrt-notification/src/lib.rs:469-475` | `add_button(self, &str, &str) -> Toast`，复制文字和动作字符串 | 日期 URI 临时字符串在调用内复制，没有借用逃逸 |
| `src/lib.rs:485-493` | `on_activated(self, F) -> Self`，`F: Fn(Option<String>) -> Result<()> + Send + 'static`，Result 为库自己的别名 | `move` 捕获拥有数据的 Delivery，回调仅借用它并返回 `Ok(())`，没有 FnOnce 消耗或 UI 可变借用 |
| `src/lib.rs:751-783` | `show(&self) -> Result<()>`，注册的原生事件持有回调；Windows 依赖没有需要额外开启的可选 feature | 保持 builder 存活到同步 show 返回，错误转换为字符串；show 在既有通知发送线程执行 |
| `src/lib.rs:338-350,460` | `Toast::new` 默认开启系统声音，`sound(None)` 才静音 | 每日通知显式 `sound(None)`，保持 notify-rust 原来的声音行为 |

新增平台导入与调用分别由 `cfg(windows)` 和 Linux/XDG 的 cfg 限定，
不跨平台引用对方类型。未添加 lint allow。

Linux 的 `notify-rust/src/notification.rs:355-391` 接受毫秒超时，
`src/xdg/zbus_rs.rs:41` 将其交给桌面通知守护进程。只有每日渠道带此超时，
普通课前通知继续使用默认值。守护进程可以忽略请求或保留自己的历史副本，
应用不能保证清除所有桌面环境自行保存的通知历史。
Linux 同时使用异步动作等待。点击、关闭、午夜或同类通知替换都会结束等待，
然后对系统实际分配的通知 id 请求关闭。每条通知使用独立系统 id，避免旧监听
结束时误关替代通知。取消检查间隔为一百毫秒，关闭 IPC 等待上限为两秒，
守护进程不发送关闭信号也不会留下永久等待线程。单调时间上限保证回拨系统钟
不会无限延长等待；绝对时间检查保证跨过午夜后拒绝点击。

Windows 的 `notify-rust/src/windows.rs:56-65` 只把超时映射为短或长横幅，
没有设置通知中心的绝对失效时间；该平台的 NotificationHandle 也没有 close。
`tauri-winrt-notification/src/lib.rs` 暴露点击回调，但没有失效时间或删除通知接口。
因此本次不把 Windows 的横幅时长当成午夜失效，也不向其传入伪装有效的毫秒超时。
Windows 午夜删除通知中心内容仍未实现，需要具备相应 Windows API 的后端。

Windows 的 `notify-rust/src/windows.rs:111-132` 通过阻塞接收等待事件，
旧字符串等待还把正文点击映射为关闭。直接复用已经锁定的
`tauri-winrt-notification 0.8.1` 的 `on_activated`，接正文和携带日期 URI 的
动作按钮，不创建等待线程，不改变现有静音行为。午夜后旧 toast 仍可能可见，
但回调和 UI 接收端都会拒绝其过期点击。

## 点击落点和接线边界

安卓 `DailyAgendaActivity.kt:55-60` 使用 `PendingIntent.getActivity`，Intent
只设置日期 URI 和日期 extra，没有清除任务栈的标志。Manifest 的 `:344-347`
将它声明为独立 Activity，没有改变启动模式；`:55-61` 的 singleTask 属于
MainActivity。议程页 `:91` 的返回只调用自己的 finish，不操作 MainActivity
内的导航和编辑栈。不能把安卓行为解释为允许直接丢弃桌面正在编辑的页面。

桌面 `route_seam/nav_shell.rs:154` 的清栈发生在主壳绘制底栏切换时，
该绘制入口只在 `ShellFrameDecision::Main` 分支调用，子页全屏覆盖时不会
显示底栏。`main.rs` 的 `ingest_jw_login_parsed` 清栈则是教务解析成功后
显式转换成导入会话，抓取结果随后交给原来的预览链。这两处的前提都不适用
于任意时刻到达的通知点击，本次不修改它们。

落点使用现有“今日”页。它已经能按日期列出课程、处理调休、作息和课程详情，
是现有页面中最接近议程的页面。点击后选择该页、恢复主窗可见并请求聚焦；
日期传到 today_input 前即固定，读取对应日期的作息，禁止最近有课日自动改写。
回到今天或切换其他主页签后解除固定。后台回调只投递事件和请求重绘，
所有页面状态与主窗操作都在 UI 线程执行。

点击收件保留原来的绝对到期时间。收到有效点击后先恢复窗口，若任何栈层
包含新建未保存行、已修改的课表或课程、作息草稿、导入输入或确认态，或者
存在进行中的写入，就保留整个页面栈。用户保存或自行返回离开后，每帧重查，
逐层调用既有 `handle_subpage_esc`，继续复用 `handle_edit_table_back` 的
`discard_new_table`、`handle_period_edit_back` 的清理和原有返回守卫。
没有新增返回实现或确认弹窗。未修改的课程、课表和作息编辑器可以直接返回。

原生登录、选校、小组件和节假日编辑会话的完整草稿在各自 UI 或原生窗口内，
通知入口保守地等待用户自行离开这些页面。已打开的弹窗和快捷加课选区同样
保留，避免通知替用户作出尚未确认的选择。只保留最后一次有效点击，不增长
队列，也不创建等待线程。待处理期间每二百五十毫秒内重查一次，避免用户
本帧返回或保存后没有后续输入而不再处理；临近到期时按剩余时间重绘。
每次轮询和离开编辑页后均按原到期时间拒绝旧点击，过期清除待跳转动作，
保留编辑内容和页面原状。正在接收文字或输入法内容的字段也不会被跳过。

今日页仍遵循当前选中课表的范围，不新增 Android 那样的多表汇总独立议程页。
当通知汇总涉及其他课表时，需要在现有课表选择入口切换查看；这一差异仍在。
点击回流只覆盖应用进程仍在运行的场景，包括最小化或隐藏主窗。应用已退出时
从系统历史通知重新启动并传入日期，需要额外注册桌面激活协议，本次没有实现。

本轮 main.rs 仅追加待处理动作字段及默认值，共三行；导航实现和回归测试
位于 `route_seam/today_page/notification_navigation`。分发器和调度器原本完整传递
DesktopNotification，经原有生产链即可携带新增的 agenda_date，未改动它们的门控。

## egui 0.38 与新增调用复核

复核范围为 `bd416153` 和 `c58982b9` 新增的全部 Rust 代码与测试，
包括通知参数、动作收件、两个平台分支、main 状态接线、今日页接线、
通知导航及其测试和 `host_platform_surfaces.rs` 中的新增用例。
依赖版本以 Cargo.lock 和本机对应版本源码为准。

egui 0.38.0 不提供 `Context::wants_keyboard_input`。实际接口位于
`egui/src/context.rs:3521`，签名为 `egui_wants_keyboard_input(&self) -> bool`，
内部调用 `self.memory(|m| m.focused().is_some())`，用于判断 egui 是否正在接收
键盘输入。通知导航只改为这个现存名称，保留聚焦控件阻止跳转的原有守卫。

| 新增调用或类型 | 源码核对结果 |
| --- | --- |
| egui Context 的克隆与默认构造 | `context.rs:807-808,822` 提供 Clone 和 Default；收件槽持有克隆后的 Context，测试使用独立默认实例 |
| `Context::memory`、`Memory::top_modal_layer`、`Popup::is_any_open` | 分别位于 `context.rs:1304`、`memory/mod.rs:1071`、`containers/popup.rs:746`；只读借用，返回闭包结果、`Option<LayerId>` 和 bool，没有沿用旧 Memory 弹窗接口 |
| `Context::send_viewport_cmd`、`request_repaint_after` | `context.rs:4585,2198` 分别接受 ViewportCommand 和 Duration，返回单元；Visible(bool)、Minimized(bool)、Focus 均为现存公开枚举项 |
| chrono 0.4.46 的 `Local::now`、`timestamp_millis`、`NaiveDate::from_ymd_opt`、`pred_opt`、`and_hms_opt` | 分别返回本地 DateTime、i64、日期 Option、日期 Option 和 NaiveDateTime Option；默认特性启用本地时钟，测试与收件使用的类型一致 |
| serde_json 1.0.157 的 `to_string` | `ser.rs:2245` 接受 `&T` 且要求 Serialize，返回 `Result<String>`；SmartPeriodConfig 已实现 Serialize，未移动原表单 |
| 作息、课表和课程草稿比较 | PeriodEditState::new、CourseEditor::new/backfill 和时间行工具的参数匹配；被读取字段公开，表单、课程块及时间行具备 PartialEq，InitialCourseSlot 为 Copy；比较不会移出借用的编辑状态 |
| 忙碌及导入守卫 | BackupChain、FloatOccurrenceHandler 和 ImportEntryState 的查询均使用 `&self` 并返回 bool；弹窗、待存与选区字段的可见性满足调用 |
| ShellApp 状态与返回入口 | 新模块是 crate 根的后代模块，可以访问原有私有字段与方法；通知动作是 Copy，轮询后不保留 ShellApp 的借用；既有返回入口及三个 main 新增行均未再改动 |
| 导航测试的内存仓库和导入预览 | Repo、AppPrefs、JsonFilePrefs、SqliteDaos 的构造与连接借用匹配；CourseDao::insert 返回 i64，parse 返回 ParseResult 的 Result，create_import_preview 接受六个既有参数；非捕获时钟闭包可转换为 with_repo 要求的函数指针 |
| Linux 平台与接口测试 | 重新核对上方 notify-rust 表；Cargo.lock 的通知后端为 zbus 6.6.0，没有 dbus。异步接口测试与生产等待器使用相同 Linux/XDG cfg；handle 按值进入线程，两个借用 future 都在线程内销毁 |
| Windows 平台 | 重新核对 Toast::new/title/text2/duration/sound/add_button/on_activated/show；builder 拥有复制的字符串，回调捕获的 Delivery 只含自有日期、Arc 和 Instant，符合 Fn、Send 和静态生命周期约束；Windows 依赖只在对应 target 声明 |

以上实际调用的依赖接口没有 deprecated 标记；新增导入均有对应使用，
平台专用方法和异步类型测试没有跨 cfg 引用。本次未发现其他接口兼容问题，
未修改测试或断言，也未添加 lint allow。此处是源码静态核对记录，
不能代替双平台编译、Clippy 或测试结果。

## 合并移植分支的静态复核

本次将移植分支 `21c64a6c` 合入通知分支 `c9dc0656`，保留双方历史。
文本冲突只有 `desktop/agenda.rs` 和 `main.rs`。议程统一使用移植分支的
`format_local_time`，整分省略秒，其余由 chrono 的 NaiveTime 显示实现保留秒
和三、六、九位小数；双方新增的精度断言均保留。帧入口先更新 GPU 模糊尺寸
上限，随后轮询通知点击，两条处理路径都保留。

逐一对照合并后的定义复核本分支函数调用、字段和测试，包括今日输入与渲染、
课程和作息编辑器、原返回入口、导入预览、仓库构造器，以及通知构造、分发和
调度。提醒设置页沿用移植分支的 `show_reminder_page_with_table_card` 及其
闭包，测试通知继续带 `agenda_date: None`。未发现需要额外修改的调用点。

`main.rs` 行数满足 `19816 + 3073 - 732 = 22157`。本分支相关 Rust 文件
中的双方断言行全部保留，重复声明扫描未发现合并新增的重复项。
截图目标、场景和计数契约完整沿用移植分支；二百八十九张基线 PNG 的 Git
对象与文件模式均一致，没有生成或修改基线图。以上是静态核对，不代表编译、
测试或 Clippy 已通过。

## 验证状态

本机只执行格式和静态差异检查，不执行编译、Clippy、测试或真实系统通知。
新增回归用例覆盖时间精度、零秒省略、二十三和二十五小时日及午夜前一毫秒。
点击用例覆盖有课和无课、今日和明日、跨年绝对日期、错误动作、收件只消费一次、
到期边界、最近有课日不重定向，以及无关闭信号时取消等待。
本轮追加有符号 D-Bus 边界和异步接口类型契约，以及两种新建草稿的保留和
原返回清理、课程改动保留、父页草稿、未编辑时逐层返回、离开编辑后进入
目标日期、等待期间到期、作息写入和导入输入保护用例。既有断言保留。
Windows 和 Linux 的编译、Clippy `-D warnings`、测试及真实点击行为均待线上验证。
