# jw-long-tail 跨仓核验 — 范围文档

## 背景

`docs/parity-ledger.json` 中 `jw-long-tail` 条目(domain: jw)记录的 android_evidence 为:
"9 参数化行映射 + 研究生院 + 约 50 单校 + JwWakeUpCompatParsers",rust_target 指向
`sleepy-jw/src/parsers`,test 字段要求"声明型守卫 + WakeUp 分享码向量",当前 status
仍为 pending。

本轮核验的限制条件:只许读 Rust 侧代码与本仓文档,禁止触碰 `/Users/lingion_k/sleepy`
(Android 源树),因为该目录当前被另一个 Concord 会话独占。因此下面"现状"部分的全部
结论都以 Rust 侧现存产物(parsers 目录、registry.rs、各测试文件里转述 Android 基线
行为的中文注释)为证据源,没有直接读取 Android 源码做逐条确认,凡是需要对照 Android
真实类名或用例内容才能坐实的地方,都在正文里原样标出"未核实",不代为补全。

## 现状

按 android_evidence 的四个子项逐一核对 Rust 侧证据。

1. 九个参数化行映射文件。`src/parsers/` 下存在九个"单文件多校、以 protocol 字符串
   参数化分发"的声明式文件:school_table(六协议)、school_grid(四)、undergrad_b
   (六)、undergrad_b_grid(四)、undergrad_c(十)、undergrad_clock(二)、
   undergrad_html(五)、undergrad_legacy(二)、undergrad_school(六)。这九个文件
   里的全部协议键都已出现在 registry.rs 的 IMPLEMENTED_KEYS(182 项)里,并各自对应
   crate::parsers 下的真实 generate 调用,不是占位。但 registry_guards.rs 头部注释
   明确写着只移植了 JwQzSchoolRowMappingTest.kt 的用例三和用例四(候选排除、目录声明
   行约定),用例一和用例二在 Rust 测试里没有找到对应内容,这是目前能确认的具体缺口。

2. 研究生院。postgrad_school.rs(622 行基线直译)文件头声明十四个协议(xjtu_post、
   uestc_post、bfa_post、gdbyxy、cupl_post、ysu_post、whu_post、hrbeu_post、
   shtu_post、ustc_post、xauat_post、zju_post、csv、shuwei_old),核对 generate 与
   confidence 的分发逻辑后,十四项全部已实现。registry.rs 的 IMPLEMENTED_KEYS 里还
   多出一个文件头没提到的 shtu_post_2024(对应 JwShtu2024Parser 与 shtu2024.rs),
   相当于实际覆盖了十五个研究生院协议,超过文件头声明的十四个。这一子项没有发现代码
   层面的缺口。

3. 约五十所单校。按文件名统计,src/parsers/ 下独立单校文件约五十九个(ahmu、aic、
   bfa、bjtu……直到 zju、zptc、ztvtit),全部已出现在 IMPLEMENTED_KEYS 中并对应真实
   generate 调用,数量上超过 android_evidence 估计的约五十所。但 Rust 仓库里没有任何
   一份文件把"这约五十到五十九所学校"列成独立清单,这份枚举目前只能靠手工用
   catalog::FACTORY_KEYS(182 项)减去上面九个参数化行映射文件的协议键、再减去十四或
   十五个研究生院协议键反推得到,没有落地成可复用的制品。如果核验标准要求有一份显式
   的单校清单而不只是代码能跑,这个缺口依然成立。

4. JwWakeUpCompatParsers。sleepy-core/src/wakeup/compat/mod.rs 头部注释写明"按类拆分
   移植"(对应 JwWakeUpCompatParsers.kt,1422 行基线),入口 parse 函数完整复刻了
   JSON 对象或数组、到 JZ JSON、到 JZ super SPA、到 JZ native 九路链、到 markers 表格
   兜底的整条链路,二十二个子模块(chaoxing、classic、cumtb、ecupl_script、jz、
   kingo、shuwei、south_soft、suda、umooc、xbellsoft、xju、yl 等)均已存在。配套测试
   wakeup_compat_tests.rs(九十二个测试函数)、wakeup_share_import_regression_tests.rs、
   wakeup_invariant_remainder.rs,以及另外的 crypto 与 protocol 两套测试都已存在且
   规模可观。这一子项没有发现代码或测试层面的缺口。

额外发现一,属于文档滞后,不是代码缺口:registry.rs 模块头注释仍写着"未移植解析器以
stub(恒空、零置信)占位,缺口键表 factory_gap_keys 供联动闸与报告消费",但按当前代码
实际状态推算,factory_gap_keys 的逻辑是 FACTORY_KEYS 的 182 项减去 IMPLEMENTED_KEYS
的 182 项,应当返回空集。说明这段模块注释与当前实现进度之间存在滞后,docs/parity-
ledger.json 里 jw-long-tail 的 status 为 pending,也可能同样滞后于 Rust 侧的实际
进度。建议由负责这个条目的人工复核后再决定是否更新 status,本轮核验不直接改写。

额外发现二,来自 Rust 测试文件的自述,本轮没有逐条独立核实:registry_guards.rs 头部
注释称 JwParserRegistryTest.kt 原十四个用例里,五条已逐条移植,另外九条"fixture 依赖"
用例被记档给 jw-2、jw-3 批次,尚未移植。这九条具体对应什么内容,本轮没有核对,只是
转述该文件自身的记录。另外,sleepy-jw/tests/fixtures 下真实的网页或 JSON 黄金样本
总数只有九个文件,相对一百八十二个已接线的工厂键来说覆盖率很低,说明绝大多数单校、
参数化行映射、研究生院协议目前只有声明式守卫(类型分发、候选排除断言)覆盖,缺少
逐校的真实网页输出比对。这跟 ledger test 字段要求的"声明型守卫 + WakeUp 分享码向量"
相比,声明型守卫部分已经具备,但更深的逐校真实样本回归依然薄弱。

## 本次范围

本次只完成跨仓只读核验与本文档撰写,不修改 registry.rs,不新增测试,不改动
docs/parity-ledger.json 的 status 字段,不触碰 Android 源树。具体产出包括:列出以上
四个子项逐项的证据链与残留缺口;新建本目录下的 scope.md,也就是本文件;通过结构化
输出字段返回缺口清单,供后续人工决定是否推进 jw-2、jw-3 批次或更新 ledger 状态。

如果要继续推进,建议下一步按以下顺序处理:第一,为 JwQzSchoolRowMappingTest.kt 的
用例一和用例二补齐 Rust 测试;第二,把 JwParserRegistryTest.kt 里记档的九条 fixture
依赖用例逐条核对并移植;第三,扩充 tests/fixtures 下真实网页黄金样本的覆盖面;第四,
以上几项核验通过之后,再更新 docs/parity-ledger.json 里 jw-long-tail 的 status 字段。
