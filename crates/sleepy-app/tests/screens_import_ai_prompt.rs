//! screens-5 AI 提示词逐字契约 (基线 b356e2349): zh-rCN 真源 values-zh-rCN/strings.xml:169
//! (AiPromptTextTest.kt:22 qualifiers=zh-rCN) + default 第二常量 values/strings.xml:176。
//! 安卓 AiPromptTextTest 4 用例对位 + 全文逐字节相等 + 字面转义序列锁定。

use sleepy_app::screens::import::ai_prompt::{
    decode_android_resource, AI_PROMPT_RESOURCE_RAW_DEFAULT, AI_PROMPT_RESOURCE_RAW_ZH_CN,
    AI_PROMPT_TEXT, AI_PROMPT_TEXT_DEFAULT,
};

#[test]
fn prompt_contains_no_leftover_xml_entities() {
    assert!(!AI_PROMPT_TEXT.contains("&lt;"));
    assert!(!AI_PROMPT_TEXT.contains("&gt;"));
    assert!(!AI_PROMPT_TEXT.contains("&amp;"));
}

#[test]
fn escape_list_shows_real_characters() {
    assert!(AI_PROMPT_TEXT.contains("| \\ \\\" < { ("));
}

#[test]
fn escape_instruction_keeps_literal_backslash_sequences() {
    assert!(AI_PROMPT_TEXT.contains("写成 \\n 两个字符"));
    assert!(AI_PROMPT_TEXT.contains("制表符写成 \\t\n"));
}

#[test]
fn prompt_starts_with_sleepy_v1_contract() {
    assert!(AI_PROMPT_TEXT.starts_with("任务："));
    assert!(AI_PROMPT_TEXT.contains("输出第一行必须是 #sleepy-v1"));
}

#[test]
fn prompt_is_byte_exact_to_zh_cn_baseline_resource() {
    // 控制器裁决: 中文运行时真源 = values-zh-rCN/strings.xml:169。
    assert_eq!(AI_PROMPT_RESOURCE_RAW_ZH_CN, BASELINE_RAW_ZH_CN);
    assert_eq!(AI_PROMPT_TEXT, decode_android_resource(BASELINE_RAW_ZH_CN));
}

#[test]
fn default_variant_is_preserved_byte_exact_as_second_constant() {
    assert_eq!(AI_PROMPT_RESOURCE_RAW_DEFAULT, BASELINE_RAW_DEFAULT);
    assert_eq!(
        AI_PROMPT_TEXT_DEFAULT,
        decode_android_resource(BASELINE_RAW_DEFAULT)
    );
}

#[test]
fn variants_differ_only_in_column_nine_wording() {
    // 唯一分叉: default「如晚课/非标准时间」 vs zh-rCN「如晚课/非常规时间」。
    assert_eq!(BASELINE_RAW_DEFAULT.matches("非标准时间").count(), 1);
    assert_eq!(BASELINE_RAW_ZH_CN.matches("非常规时间").count(), 1);
    assert!(!BASELINE_RAW_ZH_CN.contains("非标准时间"));
    assert_eq!(
        AI_PROMPT_TEXT_DEFAULT.replace("如晚课/非标准时间", "如晚课/非常规时间"),
        AI_PROMPT_TEXT
    );
}

#[test]
fn example_block_lists_ten_column_rows_verbatim() {
    assert!(AI_PROMPT_TEXT.contains("C高等数学A|1|1-2|1-16|张三|A101||||\n"));
    assert!(AI_PROMPT_TEXT.contains("C大学英语|2|3-4|1-15单|李四|C301||||\n"));
    assert!(AI_PROMPT_TEXT.contains("C数据结构|4|3-4|2-16双|王五|C302||||\n"));
    assert!(AI_PROMPT_TEXT.contains("C体育|4|5-6|3-4定||||||\n"));
    assert!(AI_PROMPT_TEXT.contains("CJava实战|3|9-10|1-16||机房|||19:00-21:30|\n"));
    assert!(AI_PROMPT_TEXT.contains("C影视鉴赏|7|6|10-16双||||||\n"));
    assert!(AI_PROMPT_TEXT.ends_with("C形势与政策|5|8-9|12-16||||||"));
    assert!(AI_PROMPT_TEXT.contains("固定 10 列、9 个竖线。没有内容的列留空，但竖线不能少。"));
}

#[test]
fn decoder_keeps_literal_backslash_n_and_t_pairs() {
    // 基线资源里 \\n = 两字符字面量 \n 给 AI 看; \n = 真实换行。
    let decoded = decode_android_resource(r"前\n中\\n后\\t尾\t制表");
    assert_eq!(decoded, "前\n中\\n后\\t尾\t制表");
    assert_eq!(decode_android_resource("&lt;x&gt;&amp;"), "<x>&");
}

/// values/strings.xml:176 元素内文原文 (冻结参照树逐字节复制, 未做任何转义还原)。
const BASELINE_RAW_DEFAULT: &str = r#"任务：把接下来发给你的课表截图（或文件内容），转换成 sleepy-v1 纯文本格式输出。除了转换结果，不要输出任何解释、问候、Markdown 代码围栏或多余文字。输出第一行必须是 #sleepy-v1。\n\n========== 一、格式规则 ==========\n\n第一行固定写：#sleepy-v1\n\n其余每行一条记录，用竖线 | 分隔列。三种行：\n\n1. T 行（表信息，可选，最多一行）：\nT表名|学期开始日期|总周数|每天节数\n· 学期开始日期格式 YYYY-MM-DD，必须是第 1 周的周一\n· 课表上明确写出才填，没写的信息留空；可以只写到有值的列，例如 T|2026-03-02\n· 课表完全没提这些就整个 T 行不要输出，禁止猜测\n\n2. N 行（每节课的上下课时间，可选，每节课一行）：\nN节号|开始时间|结束时间\n· 例如 N3|10:00|10:45\n· 只有课表明确给出每节课的时间表才输出；时间用 24 小时制 HH:mm，8:00 要写成 08:00\n· 课表没给时间表就不要输出任何 N 行\n\n3. C 行（课程，主体，每门课每出现一次写一行）：\nC课名|星期|节次|周次|教师|教室|颜色|备注|上课时间|组\n固定 10 列、9 个竖线。没有内容的列留空，但竖线不能少。各列填法：\n  第1列 课名：照抄课表原文，一字不改，任何语言都原样保留\n  第2列 星期：周一至周日分别写 1 2 3 4 5 6 7\n  第3列 节次：第3-4节写 3-4；单节第6节写 6\n  第4列 周次：见「二、周次规则」\n  第5列 教师：课表有就照抄，没有留空\n  第6列 教室：同上\n  第7列 颜色：恒留空\n  第8列 备注：课表上有备注或说明才写，否则留空\n  第9列 上课时间：仅当课表对该课明确标出具体钟点（如晚课/非标准时间）才写 HH:mm-HH:mm；这是该课的私有起止钟点，不并入作息表，所以不要为它写对应的 N 行\n  第10列 组：恒留空\n\n========== 二、周次规则 ==========\n\n先从课表提取这门课的上课周集合，再按顺序判断：\n1. 连续区间且不限奇偶 → 写 S-E，如 1-16\n2. 区间内全部是单周（课表写「单周」「奇数周」）→ 写 S-E单，如 1-15单\n3. 区间内全部是双周（「双周」「偶数周」）→ 写 S-E双，如 2-16双\n4. 零散周（如「1-8周，10周，12-16周」）→ 按连续段拆开，每段写一个独立的 C 行，课名、星期、节次等其余列原样照抄：\n   · 全周连续段写 S-E（如 1-8、12-16）\n   · 孤立单周写 S定（如 10定）\n   · 纯奇数连续段写 S-E单，纯偶数连续段写 S-E双\n   · 段内不连续又非纯奇偶的写 S-E定（如 6,7 两周写 6-7定）\n5. 课表完全没提周次 → 写 1-16\n\n========== 三、提取规则 ==========\n\n· 同一门课一周出现多次（不同天或不同节）→ 写多个 C 行，一个上课时刻一行，不要合并成一行\n· 节次必须从课表的「第 X 节」读出；若整张课表没有节次只有时间，把全天不重叠的时间段按先后编为第 1、2、3…节，并用这些时间输出对应的 N 行\n· 课名、教师、教室照抄原文；文本里若含 | \\ \\\" &lt; { ( 这几个字符，在每个字符前加一个 \\；文本内需要换行时写成 \\n 两个字符，制表符写成 \\t\n· 课表上没有的信息一律留空，禁止编造教师、教室、时间或周次\n\n========== 四、输出自检（在心里核对，不要输出清单） ==========\n\n· 第一行是 #sleepy-v1，除此之外没有任何多余文字，输出到最后一行记录为止\n· 每个 C 行恰好 9 个竖线、10 列\n· 星期是 1-7 的数字；时间小时两位（08:00 不是 8:00）\n· 周次列只出现 S-E、S-E单、S-E双、S-E定、S定 五种形态\n· 课名与课表原文一致；没有编造任何内容\n\n========== 五、示例输出 ==========\n\n#sleepy-v1\nT|2026-03-02\nN1|08:00|08:45\nN2|08:55|09:40\nN3|10:00|10:45\nN4|10:55|11:40\nN5|14:00|14:45\nN6|14:55|15:40\nN7|16:00|16:45\nN8|16:55|17:40\nN9|19:00|19:45\nN10|19:55|20:40\nC高等数学A|1|1-2|1-16|张三|A101||||\nC高等数学A|3|3-4|1-16|张三|A101||||\nC大学英语|2|3-4|1-15单|李四|C301||||\nC数据结构|4|3-4|2-16双|王五|C302||||\nC体育|4|5-6|3-4定||||||\nCJava实战|3|9-10|1-16||机房|||19:00-21:30|\nC影视鉴赏|7|6|10-16双||||||\nC形势与政策|5|8-9|1-8||||||\nC形势与政策|5|8-9|12-16||||||"#;

/// values-zh-rCN/strings.xml:169 元素内文原文 (冻结参照树逐字节复制; 基线
/// AiPromptTextTest.kt:22 qualifiers=zh-rCN, 中文运行时剪贴板即此变体)。
const BASELINE_RAW_ZH_CN: &str = r#"任务：把接下来发给你的课表截图（或文件内容），转换成 sleepy-v1 纯文本格式输出。除了转换结果，不要输出任何解释、问候、Markdown 代码围栏或多余文字。输出第一行必须是 #sleepy-v1。\n\n========== 一、格式规则 ==========\n\n第一行固定写：#sleepy-v1\n\n其余每行一条记录，用竖线 | 分隔列。三种行：\n\n1. T 行（表信息，可选，最多一行）：\nT表名|学期开始日期|总周数|每天节数\n· 学期开始日期格式 YYYY-MM-DD，必须是第 1 周的周一\n· 课表上明确写出才填，没写的信息留空；可以只写到有值的列，例如 T|2026-03-02\n· 课表完全没提这些就整个 T 行不要输出，禁止猜测\n\n2. N 行（每节课的上下课时间，可选，每节课一行）：\nN节号|开始时间|结束时间\n· 例如 N3|10:00|10:45\n· 只有课表明确给出每节课的时间表才输出；时间用 24 小时制 HH:mm，8:00 要写成 08:00\n· 课表没给时间表就不要输出任何 N 行\n\n3. C 行（课程，主体，每门课每出现一次写一行）：\nC课名|星期|节次|周次|教师|教室|颜色|备注|上课时间|组\n固定 10 列、9 个竖线。没有内容的列留空，但竖线不能少。各列填法：\n  第1列 课名：照抄课表原文，一字不改，任何语言都原样保留\n  第2列 星期：周一至周日分别写 1 2 3 4 5 6 7\n  第3列 节次：第3-4节写 3-4；单节第6节写 6\n  第4列 周次：见「二、周次规则」\n  第5列 教师：课表有就照抄，没有留空\n  第6列 教室：同上\n  第7列 颜色：恒留空\n  第8列 备注：课表上有备注或说明才写，否则留空\n  第9列 上课时间：仅当课表对该课明确标出具体钟点（如晚课/非常规时间）才写 HH:mm-HH:mm；这是该课的私有起止钟点，不并入作息表，所以不要为它写对应的 N 行\n  第10列 组：恒留空\n\n========== 二、周次规则 ==========\n\n先从课表提取这门课的上课周集合，再按顺序判断：\n1. 连续区间且不限奇偶 → 写 S-E，如 1-16\n2. 区间内全部是单周（课表写「单周」「奇数周」）→ 写 S-E单，如 1-15单\n3. 区间内全部是双周（「双周」「偶数周」）→ 写 S-E双，如 2-16双\n4. 零散周（如「1-8周，10周，12-16周」）→ 按连续段拆开，每段写一个独立的 C 行，课名、星期、节次等其余列原样照抄：\n   · 全周连续段写 S-E（如 1-8、12-16）\n   · 孤立单周写 S定（如 10定）\n   · 纯奇数连续段写 S-E单，纯偶数连续段写 S-E双\n   · 段内不连续又非纯奇偶的写 S-E定（如 6,7 两周写 6-7定）\n5. 课表完全没提周次 → 写 1-16\n\n========== 三、提取规则 ==========\n\n· 同一门课一周出现多次（不同天或不同节）→ 写多个 C 行，一个上课时刻一行，不要合并成一行\n· 节次必须从课表的「第 X 节」读出；若整张课表没有节次只有时间，把全天不重叠的时间段按先后编为第 1、2、3…节，并用这些时间输出对应的 N 行\n· 课名、教师、教室照抄原文；文本里若含 | \\ \\\" &lt; { ( 这几个字符，在每个字符前加一个 \\；文本内需要换行时写成 \\n 两个字符，制表符写成 \\t\n· 课表上没有的信息一律留空，禁止编造教师、教室、时间或周次\n\n========== 四、输出自检（在心里核对，不要输出清单） ==========\n\n· 第一行是 #sleepy-v1，除此之外没有任何多余文字，输出到最后一行记录为止\n· 每个 C 行恰好 9 个竖线、10 列\n· 星期是 1-7 的数字；时间小时两位（08:00 不是 8:00）\n· 周次列只出现 S-E、S-E单、S-E双、S-E定、S定 五种形态\n· 课名与课表原文一致；没有编造任何内容\n\n========== 五、示例输出 ==========\n\n#sleepy-v1\nT|2026-03-02\nN1|08:00|08:45\nN2|08:55|09:40\nN3|10:00|10:45\nN4|10:55|11:40\nN5|14:00|14:45\nN6|14:55|15:40\nN7|16:00|16:45\nN8|16:55|17:40\nN9|19:00|19:45\nN10|19:55|20:40\nC高等数学A|1|1-2|1-16|张三|A101||||\nC高等数学A|3|3-4|1-16|张三|A101||||\nC大学英语|2|3-4|1-15单|李四|C301||||\nC数据结构|4|3-4|2-16双|王五|C302||||\nC体育|4|5-6|3-4定||||||\nCJava实战|3|9-10|1-16||机房|||19:00-21:30|\nC影视鉴赏|7|6|10-16双||||||\nC形势与政策|5|8-9|1-8||||||\nC形势与政策|5|8-9|12-16||||||"#;
