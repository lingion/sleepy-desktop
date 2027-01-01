# 导出入口与分享交付

安卓依据固定为 b356e2349f2faa35fb760a9d76a66e573ba207dc，仅通过 GitHub contents API 读取。

## 管理页入口

ManagementPage.kt 第 166 至 170 行的“备份与导出”卡片调用 onExportRequested。MainActivity.kt 第 355 行将它接到 navigator.openExport。桌面同一卡片现打开 Subpage::Export；返回只弹出该子页，管理标签与当前课表保持不变。原先误接的是备份恢复页。

回归测试位于 route_seam/export_entry_tests.rs，实际点击管理卡片和子页返回按钮，并检查没有改写课表数据。未在本机执行测试。

## ICS 的导出目标

ExportScreen.kt 第 430 行按 table.id 读取调休映射。桌面在点击 ICS 后按导出目标 id 从偏好读取，不再消费主页 pipeline 的缓存。测试让主页周一课调到周六，导出目标周一课调到周日，从管理卡片打开页面、选择目标并点击 ICS，检查课程和日期均来自目标，主页选择与缓存不变。

## 网页链接的两种入口

ExportScreen.kt 第 295 至 314 行的整页导出先取 hydratedTable，再传入目标绑定的 PeriodTableExport。桌面复用 core 的 encode_schedule_link，传入目标的有效时间和绑定作息表。回归测试从管理卡进入、选择另一张课表并生成真实链接，使用现有解码器检查 P 区块的 id、名称、节点与时间，以及兼容作息时间。

ShareScheduleSheet.kt 第 75 至 82 行的顶栏快捷入口没有传 periodTable。桌面保留这一差异；测试从顶栏分享图标进入，解码后检查没有 P 区块，并核对完整原始正文。

## 顶栏快捷分享的交付

ShareScheduleSheet.kt 第 69 至 140 行将网页链接、Sleepy 原生格式和分享文本交给 shareText。ExportScreen.kt 第 722 至 735 行用 ACTION_SEND 和 EXTRA_TEXT 分享纯文本，不生成原生格式文件。ShareScheduleSheet.kt 第 146 至 184 行的 WakeUp JSON 与 ICS 则交给 exportAndShare；ExportScreen.kt 第 637 至 670 行落盘后用 ACTION_SEND 和 EXTRA_STREAM 交付文件。

桌面快捷入口将前三项复制到系统剪贴板，并显示“已复制”或失败原因。egui 的剪贴板命令没有错误回执，当前 eframe 又没有启用 clipboard 后端，因此新增 arboard 的文本后端，按需连接并持有到应用退出。初始化失败允许再次点击重试；逻辑测试注入写入器，不访问系统剪贴板。

JSON 复用 CalendarSave 的保存窗口、路径校验和 create_new 写入，成功提示完整路径，失败保留请求供重试，取消不写文件。ICS 的事件数、空日历禁用与保存行为保持原有规则。真实顶栏入口测试覆盖三种文本的实际交付、成功与失败提示上屏、复制失败重试，以及 JSON 已有文件保护、取消和重新保存。系统剪贴板和文件窗口的实际平台效果留给线上或用户环境核对，未在本机运行测试。

## 小爱课程表的协议与桌面限制

安卓 app/src/main/java/com/lingion/sleepy/ui/screen/mine/ExportScreen.kt 第 746 至 783 行先拦截空课程，再调用 XiaoaiPresetData.build，最后通过 ACTION_VIEW 打开深链。没有处理应用时显示 export_xiaoai_not_installed，安全异常时显示 export_failed，成功交给应用后才显示 export_xiaoai_launched。第 786 至 792 行将缺失节次时间与其他数据错误分别转成提示。

app/src/main/java/com/lingion/sleepy/data/parser/XiaoaiPresetData.kt 第 49 至 62 行的目标是 voiceassist://aiweb/?source=sleepy&flag=268468224，附加分别经 UTF-8 URL 编码的 url 和 presetData。url 的值是 https://i.ai.mi.com/h5/precache/ai-schedule/。第 68 至 95 行生成双层 JSON：外层 importData 的值是内层 JSON 字符串，内层包含 isV2、errorCode、schoolName、parserRes.courseInfos、timerRes、feedbackId、source、status、id 和 t。

第 132 至 150 行将课程名称、教师、教室、星期、展开后的周次与节次传给 courseInfos。第 74 行优先使用绑定作息时间，第 189 至 210 行的 timerRes 含总周数、开学日、周首与周末标志、三时段节数和各节起止时间；第 216 至 229 行用 13:00 和 18:00 划分时段，第 240 至 244 行将开学日按 UTC+8 零点转换成毫秒字符串。第 98 至 126 行在跳转前验证节次时间与周次范围。

桌面已有 host/external_open.rs 的 ExternalOpener，底层为 open::that_detached；它负责把 URI 或路径交给操作系统。现有 share 模块没有 XiaoaiPresetData 编码器。业务 JSON 可由现有 serde_json 与 chrono 表达，端到端接入仍卡在接收宿主和导入结果的确认。本次检查了三条可复用路径：

1. 原样发送 voiceassist 深链。现有 ExternalOpener 可发起系统打开请求，但源码没有桌面端小爱接收宿主，也没有与 Android ActivityNotFoundException 对等的导入反馈。各桌面系统是否存在用户自装协议处理器及其处理结果未核实。
2. 用浏览器打开目标 H5。安卓把 presetData 放在 voiceassist 的参数中，由应用内页面接收；固定版本源码没有证明普通 HTTPS 查询参数能够替代这条通道，H5 脱离小爱宿主是否支持导入未核实。
3. 复用现有文本或文件交付，把 presetData 复制或保存给用户。该机制可以传递字节，但现有桌面接口没有将它送入手机小爱导入页并完成确认的通道，不能据此报告导入可用。

因此保留入口的显式未实现提示，不拉起一个未经证实能导入的浏览器页面，也不显示已启动小爱的成功提示。真实管理卡片入口测试点击小爱项，检查提示上屏、无外链调用、无待导出内容且数据不变。没有在桌面或手机上实际唤起小爱，也没有核实三端协议处理器和 H5 的独立浏览器能力。系统日历继续沿用已决定的 ICS 替代方式。
