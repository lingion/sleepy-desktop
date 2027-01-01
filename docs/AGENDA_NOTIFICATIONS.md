# 议程时间与每日通知

安卓参照固定为 `b356e2349f2faa35fb760a9d76a66e573ba207dc`。
本次只读取该提交的 `DailyAgenda.kt` 与 `CourseNotificationScheduler.kt`。

## 已核实的差异

| 编号 | 安卓行为 | 桌面改动 |
| --- | --- | --- |
| G14C-164 | `DailyAgenda.kt:13-15` 直接插值 LocalTime | 议程行保留非零秒，零秒省略；小数秒按 Java 的三、六、九位格式显示。今日模型复用该行。 |
| G14C-165 | `DailyAgenda.kt:16-20` 直接插值开始时间 | 每日通知首课正文及展开行复用议程时间格式。课表网格格式不变。 |
| G14C-175 | `DailyAgenda.kt:85-86` 计算到下个本地日开始的实际时长，调度器 `:656` 设置超时 | 平台展示时通过同一时区的 Clock 将次日零点转成 epoch，再减当前 epoch。春季和秋季切换日分别允许二十三和二十五小时。今日摘要、明日预览及无课通知全部应用。 |

## 已读取的通知库能力

本机缓存为 `notify-rust 4.19.0` 和 `tauri-winrt-notification 0.8.1`。

Linux 的 `notify-rust/src/notification.rs:355-391` 接受毫秒超时，
`src/xdg/zbus_rs.rs:41` 将其交给桌面通知守护进程。只有每日渠道带此超时，
普通课前通知继续使用默认值。守护进程可以忽略请求或保留自己的历史副本，
应用不能保证清除所有桌面环境自行保存的通知历史。

Windows 的 `notify-rust/src/windows.rs:56-65` 只把超时映射为短或长横幅，
没有设置通知中心的绝对失效时间；该平台的 NotificationHandle 也没有 close。
`tauri-winrt-notification/src/lib.rs` 暴露点击回调，但没有失效时间或删除通知接口。
因此本次不把 Windows 的横幅时长当成午夜失效，也不向其传入伪装有效的毫秒超时。
Windows 午夜删除通知中心内容仍未实现，需要具备相应 Windows API 的后端。

## 验证状态

本机只执行格式和静态差异检查，不执行编译、Clippy、测试或真实系统通知。
新增回归用例覆盖时间精度、零秒省略、二十三和二十五小时日及午夜前一毫秒。
Windows 和 Linux 的编译、Clippy `-D warnings`、测试及真实点击行为均待线上验证。
