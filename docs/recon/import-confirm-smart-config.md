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

## 合并后的五项失败

合并提交 `9653128` 的 Linux 主程序测试为 345 项成功、5 项失败，Windows 为
342 项成功、同名 5 项失败。Windows 日志通过 GitHub jobs API 读取，来源为
[run 53103333401](https://github.com/lingion/sleepy-desktop/actions/runs/53103333401)，
Windows job 为 `164440952141`。以下修正未在本机编译或运行测试。

1. `shsmu_dated_capture_existing_table_binds_without_dialog` 等待新建课表的
   `import_preview`，与合并后统一设置的教务来源标记不相容。
   [JwImportActivity.kt:1143](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/imports/JwImportActivity.kt#L1143)
   以已有表日期绑定，
   [第 1246 行](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/imports/JwImportActivity.kt#L1246)
   将已有目标表送入 Preview，第 750 至 784 行显示更新差异确认。生产路由保留。
   测试改查 `pending_jw_update_confirm`，仍检查不弹日期框、目标编号，并增加
   2026-10-13 相对 2026-09-07 为第六周、确认前两张课表及课程不变和零通知。
2. `binding_existing_period_from_confirm_does_not_overwrite_its_config` 同时匹配
   `time_slot_rows` 区域标题和 `period_tables_tab` 按钮；两者中文均为“作息表”。
   egui 的 Text 图元本身不区分标题与按钮。测试改取与手动、自动模式同行的
   完整可见文字矩形，仍要求恰好一个候选，并保留绑定后原作息配置不变的断言。
3. `jw_auto_editor_changes_survive_frames_and_are_persisted`、
   `file_import_uses_live_auto_editor_and_keeps_android_default_config_column` 和
   `reopening_import_reseeds_smart_config_and_manual_mode` 由生产布局缺陷引起。
   两类自动分组数字框原来占满剩余宽度，随后仍追加 48 点删除按钮和 8 点间距。
   每组每 pass 多出 56 点；文件样本有一个课间组，教务样本还多一个时长组。
   egui 0.38.0 `scroll_area.rs:1291-1295` 将横向溢出计入滚动区宽度，
   `area.rs:518-555` 用旧尺寸居中，`area.rs:739` 又保存新内容尺寸，形成逐帧增长。
   确认、取消文案正确，但最终位于窗口左侧裁剪范围之外。

自动分组现在依据
[SmartPeriodEditor.kt:421](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/component/SmartPeriodEditor.kt#L421)
至 430 行采用至多 110 点数字框，并先扣除删除按钮与间距。若该处剩余宽度为 R，
分配为 min(110, max(0, R - 48 - 8))，不再向居中 Area 反馈额外宽度。

另外，旧高度预留只考虑标题和动作，却将表名、日期、周数及警告留在滚动区外。
确认框现将完整正文放入限高 360 点的滚动区，标题与动作保留在外；窗口不足时，
正文上限为窗口高度减 108 点。教务入口依据
[JwImportActivity.kt:869](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/imports/JwImportActivity.kt#L869)
至 875 行及 954 至 1084 行，文件入口保留
[ImportSheet.kt:1929](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/imports/ImportSheet.kt#L1929)
至 1950 行的内层 320 点编辑器滚动。文件入口的桌面动作仍固定在正文外；
安卓经典样式在第 1951 至 1954 行将动作放在外层滚动正文末尾，这是剩余布局差异。

字段与作息选项的点击先向实际模式按钮所属的裁剪区发送滚轮，露出目标后仍要求
完整可见且唯一。确认、取消沿用无需滚动的完整可见断言。新增回归从两种生产入口
进入自动模式并改为 50 分钟，在 1200×1800 和 800×600 视口中各连续检查 24 帧：
弹窗矩形应恒定且处于视口内，两项动作应完整可见，实际点击取消后不写入任何表。
两种来源的取消范围、混合时长、配置落库、绑定既有表和重开播种断言均保留。

静态走查同时覆盖主程序的 THU 通栏与字段顺序、日期新建和缺失目标、更新确认及
取消、导入退出与配置校验，以及后续集成程序中的 TimeSlotEditor 绘制和模型、
导入入口、预览链、接收器、预览文字与 THU 提示。主程序中的测试即使源码位置
靠后，也已经由原 CI 运行；Cargo 在主程序失败后停止，后续集成程序没有本轮结果。
新矩形断言和完整交互结果仍需线上核实。
