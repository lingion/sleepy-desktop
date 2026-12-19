# core-7 对拍装置留档 (SleepyShareLinkCodec)

本目录是 share 模块的 JDK17/Kotlin 原语义探针源与产物留档。脚本 reproduce.sh 默认只打印复现命令(留档模式), 加 --run 才在本机编译执行。编译器实物路径与 classpath 细节见脚本头注; 审查方已用同一路径原样重编译 FullCodecProbe.kt, 输出与 fullcodec_output.txt 逐字节一致。

| 文件 | 用途 |
|---|---|
| FullCodecProbe.kt | 基线 SleepyShareLinkCodec 逐字复制(Kotlin trim/trimStart/Regex 全语义), 固定 IV 输出 4 组 token + Base64/提取探针 |
| fullcodec_output.txt | 上述探针产物; FULL_BODY_0..3 TOKEN 与 share_link_tests.rs 内联黄金向量一致 |
| RegexProbe.java | HASH_TOKEN_REGEX 裸 Java flag 边界探针(仅作对照; Kotlin IGNORE_CASE 含 UNICODE_CASE, 真语义以 Kotlin 探针为准) |
| CaseFoldProbe.java | 字面量 share 五字母的 UNICODE_CASE 折叠闭包枚举(仅 s 多 U+017F) |
| FixProbe2.java | 修复轮 1: [A-Za-z0-9_-] 全字符域额外闭包枚举(恰 U+0130 U+0131 U+017F U+212A)+ 提取整链 |
| EscProbe.java | 修复轮 1: ISO_8859_1 替换语义(非 Latin-1 → 0x3F)与错误消息 |
| SurProbe2.java | 代理对整体一个 '?', 孤代理各一个 '?'; Latin-1 域取原字节 |
| KProbe.java | 折叠命中后 group(1) 返回原文(不转写) |
| IntProbe.java | Integer.toString(byte,16) 负数格式: "-" + 绝对值 hex(0xFF→-1, 0x80→-80, 0xA5→-5b) |

对应测试: crates/sleepy-core/tests/share_link_tests.rs 的 kotlin_full_codec_fixed_iv_tokens_match_byte_for_byte、jdk_iso8859_1_replaces_non_latin1_with_question_mark、extract_capture_class_folds_unicode_case_like_kotlin、folded_capture_feeds_iso8859_1_replacement_on_decode。