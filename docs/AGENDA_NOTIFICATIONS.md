# 议程时间与每日通知

安卓参照固定为 `b356e2349f2faa35fb760a9d76a66e573ba207dc`。
本次只读取该提交的 `DailyAgenda.kt` 与 `CourseNotificationScheduler.kt`。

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

落点使用现有“今日”页。它已经能按日期列出课程、处理调休、作息和课程详情，
是现有页面中最接近议程的页面。点击后选择该页、恢复主窗可见并请求聚焦；
日期传到 today_input 前即固定，读取对应日期的作息，禁止最近有课日自动改写。
回到今天或切换其他主页签后解除固定。后台回调只投递事件和请求重绘，
所有页面状态与主窗操作都在 UI 线程执行。

今日页仍遵循当前选中课表的范围，不新增 Android 那样的多表汇总独立议程页。
当通知汇总涉及其他课表时，需要在现有课表选择入口切换查看；这一差异仍在。
点击回流只覆盖应用进程仍在运行的场景，包括最小化或隐藏主窗。应用已退出时
从系统历史通知重新启动并传入日期，需要额外注册桌面激活协议，本次没有实现。

main.rs 只增加日期字段、默认值、今日输入接线与每帧接收入口，
新增十五行、删除五行；没有剩余主窗接线。分发器和调度器原本完整传递
DesktopNotification，经原有生产链即可携带新增的 agenda_date，未改动它们的门控。

## 验证状态

本机只执行格式和静态差异检查，不执行编译、Clippy、测试或真实系统通知。
新增回归用例覆盖时间精度、零秒省略、二十三和二十五小时日及午夜前一毫秒。
点击用例覆盖有课和无课、今日和明日、跨年绝对日期、错误动作、收件只消费一次、
到期边界、最近有课日不重定向，以及无关闭信号时取消等待。
Windows 和 Linux 的编译、Clippy `-D warnings`、测试及真实点击行为均待线上验证。
