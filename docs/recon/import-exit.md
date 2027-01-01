# 退出导入确认的固定基线核对

安卓基线为 `lingion/sleepy@b356e2349f2faa35fb760a9d76a66e573ba207dc`，
源码通过 GitHub contents API 读取。

## 可达条件

[JwImportActivity.kt:283](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/imports/JwImportActivity.kt#L283)
的 requestExit 首先在 isApplying 时忽略退出，再在 incomingDraftId 为空时直接 finish。
只有传入历史草稿 ID 的会话才进入退出归约器；归约器还要求 activeImport 为真才显示确认。
因此 activeImport 或 jw_import_exit 文案的存在都不能单独作为新导入需要弹窗的判据。
学校准入提示的尝试分支虽会设置 activeImport，也仍受 incomingDraftId 判据约束。

新建和加课的导航入口没有传草稿 ID，见
[SleepyNavHost.kt:243](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/nav/SleepyNavHost.kt#L243)。
桌面当前也没有历史草稿的启动参数或恢复入口。
本轮不对新导入增加固定安卓没有的退出弹窗，也不新增无法从生产入口到达的弹窗实现。

## 历史草稿会话的三个结果

[ExitDraftState.kt:52](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/imports/ExitDraftState.kt#L52)
和 [JwImportActivity.kt:613](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/imports/JwImportActivity.kt#L613)
共同定义以下行为。

| 操作 | 状态与持久化结果 |
| --- | --- |
| 继续导入 | 只隐藏确认框，保留当前导入会话，不存储或删除。 |
| 退出并保留草稿 | 有快照时保存或更新后退出；没有学校、无法形成快照时直接退出。 |
| 退出并删除草稿 | 删除当前 ID 后退出；没有 ID 时直接退出。 |
| 点击弹窗外部或返回 | 等同继续导入，见 ExitDraftState.kt 第 99 行。 |

确认框使用既有 DialogActionButtons，继续和保留使用 secondaryContainer，
删除使用 errorContainer。JwImportActivity.kt 第 1317 行才挂载它。
安卓的配置取消、预览关闭和选校返回调用 requestExit，
登录页无网页历史时先返回选校页，不能把这次返回等同于退出整个导入。

## 桌面的剩余差异与验证范围

`sleepy-jw/src/draft.rs` 已有纯退出归约器，尚没有历史草稿会话的宿主和弹窗。
因此历史会话的返回、窗口关闭、切页统一拦截及三个按钮的真实入口测试仍未实现。
新增这些兼容入口必须单独明确产品入口，不能从已有资源键推导出新导入的自动存草稿行为。
新教务确认的取消操作按照无草稿 ID 的 requestExit 结束当前导入子页，
普通文件确认的取消仍只收起预览。这避免把教务来源状态留在可继续使用的文件导入页。
该直接退出行为没有替代历史草稿会话的确认弹窗。

这里只做静态调用核对及新教务确认取消的最小接线，没有运行本地编译或测试，没有改动已有断言。
