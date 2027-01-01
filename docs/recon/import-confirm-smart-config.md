# 确认导入的智能作息配置

安卓固定基线为 `b356e2349f2faa35fb760a9d76a66e573ba207dc`，源码通过 GitHub contents API 读取。

## 已确认的生产缺口

`screens/import/preview_chain.rs` 中的空 confirmed_smart_config_json 位于 cfg(test) 的
capture_roundtrips_through_commit_into_readable_courses 夹具，不是生产调用。
生产缺口在 ShellApp 的 handle_new_table_confirm：原请求使用默认空配置，
确认页也没有持有智能作息编辑会话。此外，新建教务抓取沿用空来源标记，
导致确认页按普通文件入口绘制。

## 安卓调用与本次接线

- [JwImportActivity.kt:1236](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/imports/JwImportActivity.kt#L1236)
  从导入节次推断智能配置，不能推断时只保留最简默认配置，初始仍为手动模式。
- [第 924 行](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/imports/JwImportActivity.kt#L924)
  将 rows、smartConfig 和两个变更回调交给共用 TimeSlotEditor。桌面通过
  route_seam/import_confirm.rs 复用现有管理页控件，并在导入会话中保留配置与编辑器状态。
- [第 1050 行](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/imports/JwImportActivity.kt#L1050)
  在教务确认时编码 configSmartConfig。桌面现在将同一份用户确认配置传给
  NewTableImportRequest，不在提交时重新推断、丢弃用户修改。
- [ImportSheet.kt:2149](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/imports/ImportSheet.kt#L2149)
  和第 2162 行分别写入新建作息表和课表。桌面复用已有 sleepy-jw 导入事务，
  同时写入两个 smartConfigJson 字段；绑定既有作息表时不修改该表。

普通文件入口也复用智能编辑器，但
[ImportSheet.kt:700](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/imports/ImportSheet.kt#L700)
的确认调用没有传 confirmedSmartConfigJson，保留第 2140 行的默认空串。
桌面保留这一范围，文件入口可编辑自动节次，配置列仍为空。
本次没有增加草稿字段、文案、存储实现或第三方依赖。

## 新增测试与静态推演

五个测试都经 ShellApp 的生产导入入口或登录解析回调，使用实际确认页和 SQLite。
点击位置从最后一帧完整可见的文字矩形取得，移动、按下、松开分帧。
新弹层和模式切换先等待稳定帧。依据是 egui 0.38.0 的
containers/area.rs 中 sizing_pass 使用不可见 UI，以及 context.rs 的交互快照使用上一 pass 部件。
这些测试没有在本机运行，以下结果仅为源码推演。

1. 混合节次为 45、45、30、45 分钟，间隔均为 10 分钟。确认后两张表应保存
   主时长 45、第三节使用 30 分钟分组的配置，派生行应与输入完全一致。
2. 在自动模式将主时长改为 50 后，四行应为 08:00 至 08:50、09:00 至 09:50、
   10:00 至 10:30、10:40 至 11:30。重绘与落库应保留 30 分钟分组和修改后的主时长。
3. 从作息表标签选择既有表后，应使用该表的节次导入，既有表的时间和智能配置不变。
4. 取消第一轮后重开另一轮 09:00 开始、每节 30 分钟的导入，应重新进入手动模式，
   第二轮配置不能沿用第一轮的 50 分钟编辑状态。
5. 普通文件入口的自动编辑应改变实际导入节次，同时保持安卓调用的空智能配置列。

历史草稿启动入口及退出确认的剩余差异分别记录在 import-drafts.md 和 import-exit.md。
真实窗口、平台输入、编译、测试和截图结果均等待线上验证。
