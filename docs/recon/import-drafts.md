# 导入草稿的固定基线核对

安卓基线为 `lingion/sleepy@b356e2349f2faa35fb760a9d76a66e573ba207dc`。
本记录的安卓源码均通过 GitHub contents API 读取。

## 当前入口边界

固定基线没有在新导入中启用草稿箱。
[ImportDraftWiringContractTest.kt:10](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/test/java/com/lingion/sleepy/ui/screen/imports/ImportDraftWiringContractTest.kt#L10)
明确说明新导入绕过草稿、历史草稿仍可读取。
[SleepyNavHost.kt:243](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/nav/SleepyNavHost.kt#L243)
的新建入口和第 258 行的加课入口都打开 AddTableScreen；教务入口没有传 EXTRA_DRAFT_ID。
ImportSheet.kt 的 AddTableScreen、SchoolSelectScreen.kt 和 SleepyNavHost.kt
没有草稿列表、恢复按钮或删除按钮的调用。

桌面的 `screens/import/draft_box.rs` 是模型定义，生产路由没有调用它。
这与固定安卓入口不能构成草稿箱功能缺失的证据，因此本轮不新增列表入口、自动存草稿或个人数据持久化。
从真实列表执行保存、重开、恢复和删除的测试也没有可对位的安卓入口，未增加假入口来满足测试。

## 保留的历史草稿契约

- [JwImportActivity.kt:253](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/ui/screen/imports/JwImportActivity.kt#L253)
  的快照仅含学校、课程、节次、开始日期、周数及原始编辑文本、来源元数据、组合作息、适配器 ID、课表名称、智能作息配置和阶段。没有密码、Cookie、令牌或网页存储。
- 第 277 行的 checkpointDraft 只更新已经存在的 draftId，新导入不会自动创建草稿。
  第 624 行的保留草稿分支才会保存或更新；第 644 行删除指定草稿；第 291 行导入成功后删除当前草稿。
- [ImportDraftRepository.kt:17](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/data/repository/ImportDraftRepository.kt#L17)
  将载荷解码失败作为不存在处理；第 20 行以 UUID 和创建、更新时间保存；第 36 行更新时保留来源和创建时间。
- [ImportDraftDao.kt:29](https://github.com/lingion/sleepy/blob/b356e2349f2faa35fb760a9d76a66e573ba207dc/app/src/main/java/com/lingion/sleepy/data/dao/ImportDraftDao.kt#L29)
  按 updatedAt 倒序查询。DAO 和 Repository 都没有过期时间、数量上限或自动清理规则。
- JwImportActivity.kt 第 657 至 705 行只在收到 EXTRA_DRAFT_ID 时恢复。
  坏载荷显示 import_drafts_empty，不写正式课表；恢复作息默认选择本次自动建表。
  桌面 `sleepy-jw/src/draft.rs` 已有同版本校验和恢复模型，
  `sleepy-core` 保留 import_drafts 表，但桌面尚无历史草稿启动入口和持久化宿主。

此处保留的桌面差异是历史草稿的兼容启动入口，不能将它描述为已经实现的草稿箱。
没有运行本地编译或测试，也没有修改正式数据库、草稿表或已有断言。
