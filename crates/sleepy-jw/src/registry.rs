//! JwParserRegistry.kt：按 TYPE_PRIORITY 插入顺序运行已注册的解析器，
//! 追加受支持的声明类型，应用声明守卫后按置信度、课数和优先数裁决。
//! 工厂键集见 catalog::FACTORY_KEYS，factory_gap_keys 用于核对接线覆盖。

use std::sync::LazyLock;

use indexmap::IndexMap;

use crate::catalog::FACTORY_KEYS;
use crate::course::Course;

// JwParserRegistry.kt:297 的 take(60) 只计算消息正文。边界切断代理对时
// 用替换字符表示 Rust String 无法保存的孤立代理单元。
fn brief_message(message: &str) -> String {
    String::from_utf16_lossy(&message.encode_utf16().take(60).collect::<Vec<_>>())
}

fn zf_exception(message: &str) -> String {
    match message.split_once(": ") {
        Some((class, body)) => format!("{class}: {}", brief_message(body)),
        None => brief_message(message),
    }
}

/// ParserAttempt(JwParserRegistry.kt:10-17)。
#[derive(Debug, Clone, PartialEq)]
pub struct ParserAttempt {
    pub parser_name: String,
    pub ty: Option<String>,
    pub course_count: usize,
    pub confidence: i32,
    pub matched_features: Vec<String>,
    pub exception: Option<String>,
}

/// 一次解析产出(runCatching 各段合并后的快照)。
#[derive(Debug, Clone, Default)]
pub struct ParserOutput {
    pub courses: Vec<Course>,
    pub confidence: i32,
    pub matched_features: Vec<String>,
    pub exception: Option<String>,
}

/// TYPE_PRIORITY(:19-73): linkedMapOf 插入序即平票裁决序。55 项, 值照抄基线。
pub fn type_priority() -> &'static IndexMap<&'static str, i32> {
    static PRIORITY: LazyLock<IndexMap<&'static str, i32>> = LazyLock::new(|| {
        IndexMap::from([
            ("kingo_new", 8),
            ("jz", 9),
            ("south_soft", 10),
            ("login_chaoxing", 11),
            ("shuwei_json", 12),
            ("umooc", 13),
            ("yl", 13),
            ("suda_post", 13),
            ("cumtb", 14),
            ("xju_post", 15),
            ("ecupl", 16),
            ("ecupl_script", 17),
            ("ecupl_super", 18),
            ("new_urp_super", 16),
            ("thu", 16),
            ("nwpu_post", 16),
            ("wisedu", 20),
            ("cqu", 25),
            ("chaoxing", 26),
            ("boya_pp", 27),
            ("eams5", 28),
            ("classic_eams", 29),
            ("nuit", 30),
            ("kust", 31),
            ("pku", 30),
            ("seu", 32),
            ("zju", 33),
            ("ustc", 34),
            ("scu", 35),
            ("neu", 36),
            ("bjtu", 37),
            ("yethan", 38),
            ("bnuz", 40),
            ("cf_new", 45),
            ("cf", 50),
            ("hnust", 60),
            ("hniu", 65),
            ("zf", 70),
            ("zf_1", 75),
            ("urp", 80),
            ("urp_new", 85),
            ("zf_new", 90),
            ("qz", 100),
            ("qz_crazy", 110),
            ("qz_br", 120),
            ("qz_with_node", 130),
            ("qz_ieas", 140),
            ("qz_app", 141),
            ("ucas", 142),
            ("qz_old", 145),
            ("kingo_zx", 205),
            ("scau", 200),
            ("sg_asset", 210),
            ("banner", 220),
            ("studip", 230),
        ])
    });
    &PRIORITY
}

/// FACTORIES 诊断名表(nameForDiag 对位; zf 带 type 后缀, hnust 待 jw-3 真参)。
/// 顺序与 FACTORY_KEYS 一致, 联动闸锁两表逐键相等。
pub const FACTORY_DIAG_NAMES: [(&str, &str); 184] = [
    ("shuwei_m", "JwShuweiParser"),
    ("xatu_shuwei", "JwShuweiParser"),
    ("sias_shuwei", "JwShuweiParser"),
    ("snut_shuwei", "JwShuweiParser"),
    ("uestc_shuwei", "JwShuweiParser"),
    ("hunnu_shuwei", "JwShuweiParser"),
    ("xsyu_shuwei", "JwShuweiParser"),
    ("nwpu", "JwEams5Parser"),
    ("jmu", "JwEams5Parser"),
    ("shuwei_new", "JwEams5Parser"),
    ("ahnu", "JwCumtbParser"),
    ("hfu", "JwCumtbParser"),
    ("huat", "JwUndergradBHtmlParser"),
    ("seu_2017", "JwUndergradBHtmlParser"),
    ("shu2024", "JwUndergradBHtmlParser"),
    ("tju", "JwUndergradBHtmlParser"),
    ("hqu", "JwUndergradBHtmlParser"),
    ("changzhou", "JwUndergradBHtmlParser"),
    ("sicnu", "JwUndergradBGridParser"),
    ("nuist", "JwUndergradBGridParser"),
    ("sit", "JwUndergradBGridParser"),
    ("sysu", "JwUndergradBGridParser"),
    ("sues", "JwSuesParser"),
    ("jz_1", "JwDeclaredJinZhiParser"),
    ("jz_x", "JwDeclaredJinZhiParser"),
    ("wist", "JwDeclaredJinZhiParser"),
    ("xmu", "JwDeclaredJinZhiParser"),
    ("swjtu_post", "JwDeclaredJinZhiParser"),
    ("kg_zx", "JwKingoZxParser"),
    ("hbut", "JwSchoolTableParser"),
    ("hnjm", "JwSchoolTableParser"),
    ("lz", "JwSchoolTableParser"),
    ("nau", "JwSchoolTableParser"),
    ("nju", "JwSchoolTableParser"),
    ("cqupt", "JwSchoolTableParser"),
    ("xhtd", "JwUndergradCParser"),
    ("xytc", "JwUndergradCParser"),
    ("cidp", "JwUndergradCParser"),
    ("sdpei", "JwUndergradCParser"),
    ("shu", "JwUndergradCParser"),
    ("jmpt", "JwUndergradCParser"),
    ("lngd", "JwUndergradCParser"),
    ("vatuu", "JwUndergradCParser"),
    ("yzzy", "JwUndergradCParser"),
    ("hit", "JwHitParser"),
    ("buaa", "JwBuaaParser"),
    ("gxic", "JwSchoolGridParser"),
    ("gxnu", "JwSchoolGridParser"),
    ("jxnu", "JwSchoolGridParser"),
    ("nnutc", "JwSchoolGridParser"),
    ("shsmu", "JwUndergradClockParser"),
    ("ygu", "JwUndergradClockParser"),
    ("xjtu_post", "JwPostgradSchoolParser"),
    ("uestc_post", "JwPostgradSchoolParser"),
    ("bfa_post", "JwPostgradSchoolParser"),
    ("gdbyxy", "JwPostgradSchoolParser"),
    ("cupl_post", "JwPostgradSchoolParser"),
    ("ysu_post", "JwPostgradSchoolParser"),
    ("whu_post", "JwPostgradSchoolParser"),
    ("hrbeu_post", "JwPostgradSchoolParser"),
    ("shtu_post", "JwPostgradSchoolParser"),
    ("ustc_post", "JwPostgradSchoolParser"),
    ("xauat_post", "JwPostgradSchoolParser"),
    ("zju_post", "JwPostgradSchoolParser"),
    ("csv", "JwPostgradSchoolParser"),
    ("shuwei_old", "JwPostgradSchoolParser"),
    ("jnu", "JwUndergradLegacyParser"),
    ("swust", "JwUndergradLegacyParser"),
    ("jmucy", "JwUndergradHtmlParser"),
    ("nuaajc", "JwUndergradHtmlParser"),
    ("qmu", "JwUndergradHtmlParser"),
    ("javtc", "JwUndergradHtmlParser"),
    ("hitsz", "JwUndergradHtmlParser"),
    ("kingo_new", "JwKingoParser"),
    ("kingo_zx", "JwKingoZxParser"),
    ("jz", "JwJzParser"),
    ("south_soft", "JwSouthSoftParser"),
    ("login_chaoxing", "JwChaoxingLegacyParser"),
    ("shuwei_json", "JwShuweiParser"),
    ("umooc", "JwUmoocParser"),
    ("yl", "JwYlParser"),
    ("suda_post", "JwSudaParser"),
    ("cumtb", "JwCumtbParser"),
    ("xju_post", "JwXjuParser"),
    ("ecupl", "JwEcuplParser"),
    ("ecupl_script", "JwEcuplScriptParser"),
    ("ecupl_super", "JwEcuplSuperParser"),
    ("new_urp_super", "JwNewUrpSuperParser"),
    ("thu", "JwThuparser"),
    ("nwpu_post", "JwNwpuPostParser"),
    ("wisedu", "JwWiseduParser"),
    ("whut", "JwWhutParser"),
    ("cqu", "JwCquParser"),
    ("chaoxing", "JwChaoxingParser"),
    ("boya_pp", "JwBoyaPpParser"),
    ("eams5", "JwEams5Parser"),
    ("classic_eams", "JwClassicEamsParser"),
    ("nuit", "JwNuitParser"),
    ("kust", "JwKustParser"),
    ("seu", "JwSeuParser"),
    ("zju", "JwZjuParser"),
    ("ustc", "JwUstcParser"),
    ("scu", "JwScuParser"),
    ("neu", "JwNeuParser"),
    ("bjtu", "JwBjtuParser"),
    ("yethan", "JwYethanParser"),
    ("urp_new", "JwNewUrpParser"),
    ("urp_new_ajax", "JwNewUrpParser"),
    ("zf_new", "JwNewZfParser"),
    ("zf", "JwOldZfParser(type=0)"),
    ("zf_1", "JwOldZfParser(type=1)"),
    ("zf_cls", "JwZfClassParser"),
    ("urp", "JwUrpParser"),
    ("qz", "JwQzParser"),
    ("qz_2017", "JwQzParser"),
    ("qz_2024", "JwQzParser"),
    ("qz_fspt", "JwQzFsptParser"),
    ("qz_ustb", "JwQzUstbParser"),
    ("qz_crazy", "JwQzCrazyParser"),
    ("qz_br", "JwQzBrParser"),
    ("qz_with_node", "JwQzWithNodeParser"),
    ("qz_single_node", "JwQzSchoolParser"),
    ("qz_njust", "JwQzSchoolParser"),
    ("qz_wit", "JwQzSchoolParser"),
    ("qz_ecust", "JwQzSchoolParser"),
    ("qz_ahut", "JwQzSchoolParser"),
    ("qz_bjfu", "JwQzSchoolParser"),
    ("simc", "JwSimcParser"),
    ("shtu_post_2024", "JwShtu2024Parser"),
    ("ruc", "JwRucParser"),
    ("bfa", "JwBfaParser"),
    ("hust", "JwHustParser"),
    ("aic", "JwAicParser"),
    ("hbmzu", "JwHbmzuParser"),
    ("nua", "JwNuaParser"),
    ("stum", "JwStumParser"),
    ("ahmu", "JwAhmuParser"),
    ("gdei", "JwGdeiParser"),
    ("jlu_post", "JwJluPostParser"),
    ("ccibe", "JwCcibeParser"),
    ("cppu", "JwCppuParser"),
    ("shcc", "JwShccParser"),
    ("fstvc", "JwFstvcParser"),
    ("gdbh", "JwGdbhParser"),
    ("gliet", "JwGlietParser"),
    ("cnu", "JwCnuParser"),
    ("login_xbellsoft", "JwXbellsoftParser"),
    ("cdut", "JwCdutParser"),
    ("gzhuyjs", "JwGzhuyjsParser"),
    ("dhu", "JwDhuParser"),
    ("ecjtu", "JwEcjtuParser"),
    ("zptc", "JwZptcParser"),
    ("ctgu", "JwCtguParser"),
    ("nyist", "JwNyistParser"),
    ("jxau", "JwJxauParser"),
    ("fdu", "JwFduParser"),
    ("ztvtit", "JwZtvtitParser"),
    ("sdu", "JwSduParser"),
    ("seig", "JwSeigParser"),
    ("kingosoft", "JwKingosoftParser"),
    ("chaoxing_share", "JwChaoxingShareParser"),
    ("qz_old", "JwOldQzParser"),
    ("jlict_qz_old", "JwOldQzSuperParser"),
    ("ccut_qz_old", "JwOldQzSuperParser"),
    ("ccsu_qz_old", "JwOldQzSuperParser"),
    ("qz_app", "JwQzAppParser"),
    ("qz_ieas", "JwQzIeasParser"),
    ("ucas", "JwUcasParser"),
    ("cf_new", "JwCfNewParser"),
    ("cf", "JwChengFangParser"),
    ("pku", "JwPekingParser"),
    ("bnuz", "JwBnuzParser"),
    ("hnust", "JwHnustParser(oldQzType=-1)"),
    ("hniu", "JwHniuparser"),
    ("sustech", "JwUndergradSchoolParser"),
    ("uic", "JwUndergradSchoolParser"),
    ("cityu", "JwUndergradSchoolParser"),
    ("stu", "JwUndergradSchoolParser"),
    ("nfu", "JwUndergradSchoolParser"),
    ("scau", "JwScauParser"),
    ("sg_asset", "JwSgAssetParser"),
    ("jw_home", "JwHomeParser"),
    ("banner", "JwBannerParser"),
    ("studip", "JwStudIpParser"),
];

/// 已接线真解析器(jw-0 已交付且 confidence 真值可用)。
/// ecupl classic 的 confidence/matchedFeatures 缺口归 jw-3(控制器裁决),
/// 故 ecupl 键整体留在 stub; ecupl_super 的 matchedFeatures 缺口(安卓
/// Super 类不在本批范围)按 runCatching.getOrDefault(emptyList) 语义以
/// 空列表占位并记档, ecupl_script 已接 script::matched_features 真值。
fn run_implemented(ty: &str, html: &str) -> Option<ParserOutput> {
    match ty {
        "ecupl_script" => Some(ParserOutput {
            courses: crate::ecupl::script::generate(html),
            confidence: crate::ecupl::script::confidence(html),
            matched_features: crate::ecupl::script::matched_features(html),
            exception: None,
        }),
        "ecupl_super" => Some(ParserOutput {
            courses: crate::ecupl::annual::super_generate(html),
            confidence: crate::ecupl::annual::confidence(html),
            matched_features: Vec::new(),
            exception: None,
        }),
        // jw_home 登记型: 恒空、恒零置信、无特征(JwHomeParser.kt)。
        "jw_home" => Some(ParserOutput::default()),
        // jw-3 zf_new 族。
        "zf_new" => Some(ParserOutput {
            courses: crate::parsers::zf_new::generate(html),
            confidence: crate::parsers::zf_new::confidence(html),
            matched_features: crate::parsers::zf_new::matched_features(html),
            exception: None,
        }),
        // fix2 F6: zf_cls 与 zf 同走 Table6/table6 重写通路, 老正方异常
        // 经 parse_class_result 透出(前 60 字, 消息已含 Kotlin simpleName)。
        "zf_cls" => Some(match crate::parsers::zf_class::generate_result(html) {
            Ok(courses) => ParserOutput {
                courses,
                confidence: crate::parsers::zf_class::confidence(html),
                matched_features: crate::parsers::zf_class::matched_features(html),
                exception: None,
            },
            Err(message) => {
                let brief = zf_exception(&message);
                ParserOutput {
                    courses: Vec::new(),
                    confidence: crate::parsers::zf_class::confidence(html),
                    matched_features: crate::parsers::zf_class::matched_features(html),
                    exception: Some(brief),
                }
            }
        }),
        // jw-3 qz 系 HTML 14 键: generate Err(NoTable) 对位 JwParseException,
        // attempt.parserName 恒 JwQzParser、type 恒 qz(基线 attempts 构造)。
        // jw-3 qz_app: JSON 协议; 解析失败映射基线 runCatching 异常出口
        // (kotlinx JsonDecodingException; 消息只取前 60 个 UTF-16 单元)。
        "qz_app" => Some(match crate::parsers::qz_app::generate(html) {
            Ok(courses) => ParserOutput {
                courses,
                confidence: crate::parsers::qz_app::confidence(html),
                matched_features: crate::parsers::qz_app::matched_features(html),
                exception: None,
            },
            Err(message) => {
                let brief = brief_message(&message);
                ParserOutput {
                    courses: Vec::new(),
                    confidence: crate::parsers::qz_app::confidence(html),
                    matched_features: crate::parsers::qz_app::matched_features(html),
                    exception: Some(format!("JsonDecodingException: {brief}")),
                }
            }
        }),
        "qz_ieas" => Some(ParserOutput {
            courses: crate::parsers::qz_ieas::generate(html),
            confidence: crate::parsers::qz_ieas::confidence(html),
            matched_features: crate::parsers::qz_ieas::matched_features(html),
            exception: None,
        }),
        // jw-3 hnust: 工厂恒默认 oldQzType=-1(现代协议不按可见性过滤)。
        "hnust" => Some(ParserOutput {
            courses: crate::parsers::hnust::generate(html, -1),
            confidence: crate::parsers::hnust::confidence(html),
            matched_features: crate::parsers::hnust::matched_features(html),
            exception: None,
        }),
        // jw-3 老强智四键: qz_old 纯委托(declaredForm=None), 三个声明变体各锁形态;
        // confidence 基线违约(调 generate)按基线保留, 报告记档。
        ty if crate::parsers::old_qz_super::form_for_key(ty).is_some() => {
            let form = crate::parsers::old_qz_super::form_for_key(ty).expect("old qz form");
            Some(ParserOutput {
                courses: crate::parsers::old_qz_super::generate(html, form),
                confidence: crate::parsers::old_qz_super::confidence(html, form),
                matched_features: crate::parsers::old_qz_super::matched_features(html),
                exception: None,
            })
        }
        ty if crate::parsers::qz::variant_for_key(ty).is_some() => {
            let variant = crate::parsers::qz::variant_for_key(ty).expect("qz variant");
            Some(match crate::parsers::qz::generate(variant, html) {
                Ok(courses) => ParserOutput {
                    courses,
                    confidence: crate::parsers::qz::confidence(variant, html),
                    matched_features: crate::parsers::qz::matched_features(variant, html),
                    exception: None,
                },
                Err(no_table) => ParserOutput {
                    courses: Vec::new(),
                    confidence: no_table.confidence,
                    matched_features: no_table.matched_features,
                    exception: no_table.exception.map(str::to_string),
                },
            })
        }
        // jw-3 kingo 族: kingo_new = JwKingoParser(消费 core-4 compat kingo 三链,
        // 全链失败 Err 对位基线 IllegalStateException, registry 映射
        // "${simpleName}: ${message.take(60)}"); kingo_zx/kg_zx = JwKingoZxParser,
        // kingosoft = JwKingosoftParser(数组位置 = 学期周)。
        "kingo_new" => Some(match crate::parsers::kingo::generate(html) {
            Ok(courses) => ParserOutput {
                courses,
                confidence: crate::parsers::kingo::confidence(html),
                matched_features: crate::parsers::kingo::matched_features(html),
                exception: None,
            },
            Err(message) => {
                let brief = brief_message(&message);
                ParserOutput {
                    courses: Vec::new(),
                    confidence: crate::parsers::kingo::confidence(html),
                    matched_features: crate::parsers::kingo::matched_features(html),
                    exception: Some(format!("IllegalStateException: {brief}")),
                }
            }
        }),
        "kingo_zx" | "kg_zx" => Some(ParserOutput {
            courses: crate::parsers::kingo_zx::generate(html),
            confidence: crate::parsers::kingo_zx::confidence(html),
            matched_features: crate::parsers::kingo_zx::matched_features(html),
            exception: None,
        }),
        "kingosoft" => Some(ParserOutput {
            courses: crate::parsers::kingosoft::generate(html),
            confidence: crate::parsers::kingosoft::confidence(html),
            matched_features: crate::parsers::kingosoft::matched_features(html),
            exception: None,
        }),
        // jw-3 chaoxing 族: chaoxing = JwChaoxingParser(基类 confidence 0,
        // matchedFeatures 空); login_chaoxing = JwChaoxingLegacyParser(消费
        // core compat::chaoxing, markers 静态锚); chaoxing_share =
        // JwChaoxingShareParser(LessonArray, mergeCourseWeeks 共享单点)。
        "chaoxing" => Some(ParserOutput {
            courses: crate::parsers::chaoxing::generate(html),
            confidence: 0,
            matched_features: Vec::new(),
            exception: None,
        }),
        "login_chaoxing" => Some(ParserOutput {
            courses: crate::parsers::chaoxing::legacy_generate(html),
            confidence: crate::parsers::chaoxing::legacy_confidence(html),
            matched_features: crate::parsers::chaoxing::legacy_matched_features(html),
            exception: None,
        }),
        "chaoxing_share" => Some(ParserOutput {
            courses: crate::parsers::chaoxing_share::generate(html),
            confidence: 0,
            matched_features: Vec::new(),
            exception: None,
        }),
        // jw-3 classic_eams 族: classic_eams = JwClassicEamsParser(生成面复用
        // ecupl::classic 含 newActivity 分叉, 静态锚单点同文件);
        // eams5/nwpu/jmu/shuwei_new = JwEams5Parser(三形态优先序)。
        "classic_eams" => Some(ParserOutput {
            courses: crate::parsers::classic_eams::generate(html),
            confidence: crate::parsers::classic_eams::confidence(html),
            matched_features: crate::parsers::classic_eams::matched_features(html),
            exception: None,
        }),
        "eams5" | "nwpu" | "jmu" | "shuwei_new" => Some(ParserOutput {
            courses: crate::parsers::eams5::generate(html),
            confidence: crate::parsers::eams5::confidence(html),
            matched_features: crate::parsers::eams5::matched_features(html),
            exception: None,
        }),
        // jw-3 wisedu 族: wisedu = JwWiseduParser(xskcb 单路径直通);
        // whut = JwWhutParser(legacyTable 优先 + 三别名 + 动态节次映射);
        // nuit = JwNuitParser(datas 数组 classDateAndPlace 串)。
        "wisedu" => Some(ParserOutput {
            courses: crate::parsers::wisedu::generate(html),
            confidence: crate::parsers::wisedu::confidence(html),
            matched_features: crate::parsers::wisedu::matched_features(html),
            exception: None,
        }),
        "whut" => Some(ParserOutput {
            courses: crate::parsers::whut::generate(html),
            confidence: crate::parsers::whut::confidence(html),
            matched_features: crate::parsers::whut::matched_features(html),
            exception: None,
        }),
        "nuit" => Some(ParserOutput {
            courses: crate::parsers::nuit::generate(html),
            confidence: crate::parsers::nuit::confidence(html),
            matched_features: crate::parsers::nuit::matched_features(html),
            exception: None,
        }),
        // jw-4 老正方两键: JwOldZfParser(type=0/1)。fix1 F6: 两个基线异常点
        // (split[4] 越界 / "节/" 串首 substring(-1,0))映射 Err, 按 cf_new 先例
        // 输出 exception(消息已含 Kotlin simpleName, 只取前 60 字), 零课程。
        "zf" | "zf_1" => {
            let ty = if ty == "zf_1" { 1 } else { 0 };
            Some(match crate::parsers::old_zf::generate_result(html, ty) {
                Ok(courses) => ParserOutput {
                    courses,
                    confidence: crate::parsers::old_zf::confidence(html),
                    matched_features: crate::parsers::old_zf::matched_features(html),
                    exception: None,
                },
                Err(message) => {
                    let exception = zf_exception(&message);
                    ParserOutput {
                        courses: Vec::new(),
                        confidence: crate::parsers::old_zf::confidence(html),
                        matched_features: crate::parsers::old_zf::matched_features(html),
                        exception: Some(exception),
                    }
                }
            })
        }
        // jw-4 URP 族: urp_new_ajax 与 urp_new 同工厂(JwNewUrpParser)。
        "urp_new" | "urp_new_ajax" => Some(ParserOutput {
            courses: crate::parsers::new_urp::generate(html),
            confidence: crate::parsers::new_urp::confidence(html),
            matched_features: crate::parsers::new_urp::matched_features(html),
            exception: None,
        }),
        "new_urp_super" => Some(ParserOutput {
            courses: crate::parsers::new_urp::super_generate(html),
            confidence: crate::parsers::new_urp::confidence_super(html),
            matched_features: crate::parsers::new_urp::features_super(html),
            exception: None,
        }),
        // jw-4 CF 族: cf_new 的 requestedWeeks 校验失败 = 基线 require
        // IllegalArgumentException, 只取消息前 60 字。
        "cf_new" => Some(match crate::parsers::cf_new::generate(html) {
            Ok(courses) => ParserOutput {
                courses,
                confidence: crate::parsers::cf_new::confidence(html),
                matched_features: crate::parsers::cf_new::matched_features(html),
                exception: None,
            },
            Err(message) => {
                let brief = brief_message(&message);
                ParserOutput {
                    courses: Vec::new(),
                    confidence: crate::parsers::cf_new::confidence(html),
                    matched_features: crate::parsers::cf_new::matched_features(html),
                    exception: Some(format!("IllegalArgumentException: {brief}")),
                }
            }
        }),
        "cf" => Some(ParserOutput {
            courses: crate::parsers::cf::generate(html),
            confidence: crate::parsers::cf::confidence(html),
            matched_features: crate::parsers::cf::matched_features(html),
            exception: None,
        }),
        // jw-4 sg_asset 族: 拾光桥接课程 JSON(纯字符串协议, 无脚本执行)。
        "sg_asset" => Some(ParserOutput {
            courses: crate::parsers::sg_asset::generate(html),
            confidence: crate::parsers::sg_asset::confidence(html),
            matched_features: crate::parsers::sg_asset::matched_features(html),
            exception: None,
        }),
        "banner" => Some(ParserOutput {
            courses: crate::parsers::banner::generate(html),
            confidence: crate::parsers::banner::confidence(html),
            matched_features: crate::parsers::banner::matched_features(html),
            exception: None,
        }),
        "studip" => Some(ParserOutput {
            courses: crate::parsers::studip::generate(html),
            confidence: crate::parsers::studip::confidence(html),
            matched_features: crate::parsers::studip::matched_features(html),
            exception: None,
        }),
        // jw-4 shuwei 族: 八源别名 + shuwei_json 同工厂 JwShuweiParser
        // (解析本体 core compat::shuwei, confidence/features 走 marker 语义)。
        "shuwei_m" | "shuwei_json" | "xatu_shuwei" | "sias_shuwei" | "snut_shuwei"
        | "uestc_shuwei" | "hunnu_shuwei" | "xsyu_shuwei" => Some(ParserOutput {
            courses: crate::parsers::shuwei::generate(html),
            confidence: crate::parsers::shuwei::confidence(html),
            matched_features: crate::parsers::shuwei::matched_features(html),
            exception: None,
        }),
        "urp" => Some(ParserOutput {
            courses: crate::parsers::urp::generate(html),
            confidence: crate::parsers::urp::confidence(html),
            matched_features: crate::parsers::urp::matched_features(html),
            exception: None,
        }),
        // jw-5 cumtb 族: cumtb/ahnu/hfu 同工厂 JwCumtbParser(解析本体
        // core compat::cumtb, confidence/features 走 marker 语义;
        // ahnu/hfu 属 DECLARED_ONLY_TYPES, 守卫已在 select_best_with)。
        "cumtb" | "ahnu" | "hfu" => Some(ParserOutput {
            courses: crate::parsers::cumtb::generate(html),
            confidence: crate::parsers::cumtb::confidence(html),
            matched_features: crate::parsers::cumtb::matched_features(html),
            exception: None,
        }),
        // jw-5 south_soft 族: JwSouthSoftParser(解析本体 core compat::south_soft)。
        "south_soft" => Some(ParserOutput {
            courses: crate::parsers::south_soft::generate(html),
            confidence: crate::parsers::south_soft::confidence(html),
            matched_features: crate::parsers::south_soft::matched_features(html),
            exception: None,
        }),
        // jw-5 umooc 族: JwUmoocParser(generate 无回退, 声明守卫特判在 select_best_with)。
        "umooc" => Some(ParserOutput {
            courses: crate::parsers::umooc::generate(html),
            confidence: crate::parsers::umooc::confidence(html),
            matched_features: crate::parsers::umooc::matched_features(html),
            exception: None,
        }),
        // jw-5 yl/suda 族: JwYlParser(generate 空回退 markers 链) /
        // JwSudaParser(suda_post 单键, DataGrid1/MainWork_DataGrid1 网格)。
        "yl" => Some(ParserOutput {
            courses: crate::parsers::yl::generate(html),
            confidence: crate::parsers::yl::confidence(html),
            matched_features: crate::parsers::yl::matched_features(html),
            exception: None,
        }),
        "suda_post" => Some(ParserOutput {
            courses: crate::parsers::suda::generate(html),
            confidence: crate::parsers::suda::confidence(html),
            matched_features: crate::parsers::suda::matched_features(html),
            exception: None,
        }),
        // jw-5 jz 族: JwJzParser(generate=父类 markers 链, nativeFeatures
        // 静态锚只影响 confidence/features)。基线 WakeUpCompat.parse 传播
        // parseJzNativeChain 的 IllegalStateException(message 逐行 "路名: 消息",
        // 只取前 60 字); core-4 total parse 不传播, 此处走 parse_checked 出口。
        "jz" => Some(match crate::parsers::jz::generate_result(html) {
            Ok(courses) => ParserOutput {
                courses,
                confidence: crate::parsers::jz::confidence(html),
                matched_features: crate::parsers::jz::matched_features(html),
                exception: None,
            },
            Err(message) => {
                let brief = brief_message(&message);
                ParserOutput {
                    courses: Vec::new(),
                    confidence: crate::parsers::jz::confidence(html),
                    matched_features: crate::parsers::jz::matched_features(html),
                    exception: Some(format!("IllegalStateException: {brief}")),
                }
            }
        }),
        // jw-5 DeclaredJinZhi 五键: JwDeclaredJinZhiParser 声明路由
        // (jz_1→parseJzHtml / jz_x→parseJzX / wist→parseJzWist / xmu→parseJzXmu /
        // swjtu_post→parseJzNativeChain), confidence/features 基类默认 0/空。
        // 异常类名: jz_1/jz_x = NumberFormatException(.toInt() 溢出),
        // swjtu_post = IllegalStateException(native 链聚合), wist/xmu total。
        "jz_1" | "jz_x" | "wist" | "xmu" | "swjtu_post" => {
            Some(match crate::parsers::declared_jz::generate(ty, html) {
                Ok(courses) => ParserOutput {
                    courses,
                    confidence: crate::parsers::declared_jz::confidence(ty, html),
                    matched_features: crate::parsers::declared_jz::matched_features(ty, html),
                    exception: None,
                },
                Err(message) => {
                    let brief = brief_message(&message);
                    let class = if ty == "swjtu_post" {
                        "IllegalStateException"
                    } else {
                        "NumberFormatException"
                    };
                    ParserOutput {
                        courses: Vec::new(),
                        confidence: crate::parsers::declared_jz::confidence(ty, html),
                        matched_features: crate::parsers::declared_jz::matched_features(ty, html),
                        exception: Some(format!("{class}: {brief}")),
                    }
                }
            })
        }
        // jw-5 UndergradBHtml 族: JwUndergradBHtmlParser 六键(基类 0/空)。
        "huat" | "seu_2017" | "shu2024" | "tju" | "hqu" | "changzhou" => Some(ParserOutput {
            courses: crate::parsers::undergrad_b::generate(html, ty),
            confidence: crate::parsers::undergrad_b::confidence(html),
            matched_features: crate::parsers::undergrad_b::matched_features(html),
            exception: None,
        }),
        // jw-5 UndergradBGrid 族: JwUndergradBGridParser 四键(共用 BHtml
        // companion weeks/endNode/valid; 基类 0/空)。
        "sicnu" | "nuist" | "sit" | "sysu" => Some(ParserOutput {
            courses: crate::parsers::undergrad_b_grid::generate(html, ty),
            confidence: crate::parsers::undergrad_b_grid::confidence(html),
            matched_features: crate::parsers::undergrad_b_grid::matched_features(html),
            exception: None,
        }),
        // jw-5 undergrad_legacy 族: JwUndergradLegacyParser(jnu 第二文档捕获 +
        // 相邻同课合并 / swust 末七列物理行号; 两键均在 DECLARED_ONLY_TYPES)。
        "jnu" | "swust" => Some(ParserOutput {
            courses: crate::parsers::undergrad_legacy::generate(html, ty),
            confidence: crate::parsers::undergrad_legacy::confidence(html),
            matched_features: crate::parsers::undergrad_legacy::matched_features(html),
            exception: None,
        }),
        // jw-5 UndergradC 族: JwUndergradCParser 九布局(confidence 锚 100/0,
        // distinct() 全序去重; 基类以外的 matchedFeatures 为空)。
        "xhtd" | "xytc" | "cidp" | "sdpei" | "shu" | "jmpt" | "lngd" | "vatuu" | "yzzy" => {
            Some(ParserOutput {
                courses: crate::parsers::undergrad_c::generate(html, ty),
                confidence: crate::parsers::undergrad_c::confidence(html, ty),
                matched_features: crate::parsers::undergrad_c::matched_features(html),
                exception: None,
            })
        }
        // cqu 双路由(:170-173): 以 < 开头且含 print-schedule-table 才是
        // JwUndergradCParser(layout=cqu); 其余归 JwCquParser(JSON, jw-5 修复轮落地)。
        "cqu" => {
            if crate::script::grammar::kotlin_trim_start(html).starts_with('<')
                && html.contains("print-schedule-table")
            {
                Some(ParserOutput {
                    courses: crate::parsers::undergrad_c::generate(html, "cqu"),
                    confidence: crate::parsers::undergrad_c::confidence(html, "cqu"),
                    matched_features: crate::parsers::undergrad_c::matched_features(html),
                    exception: None,
                })
            } else {
                Some(ParserOutput {
                    courses: crate::parsers::cqu::generate(html),
                    confidence: crate::parsers::cqu::confidence(html),
                    matched_features: crate::parsers::cqu::matched_features(html),
                    exception: None,
                })
            }
        }
        // jw-5 UndergradClock 族: JwUndergradClockParser(shsmu/ygu, 基类
        // confidence=0/matchedFeatures 空, JSON 面日期与楼栋钟表)。
        "shsmu" | "ygu" => Some(ParserOutput {
            courses: crate::parsers::undergrad_clock::generate(html, ty),
            confidence: crate::parsers::undergrad_clock::confidence(html),
            matched_features: crate::parsers::undergrad_clock::matched_features(html),
            exception: None,
        }),
        // jw-5 SchoolTable 族: JwSchoolTableParser 六协议
        // (hbut/hnjm/lz/nau/nju/cqupt), 尾过滤含 type in 0..2。
        "hbut" | "hnjm" | "lz" | "nau" | "nju" | "cqupt" => Some(ParserOutput {
            courses: crate::parsers::school_table::generate(html, ty),
            confidence: crate::parsers::school_table::confidence(html),
            matched_features: crate::parsers::school_table::matched_features(html),
            exception: None,
        }),
        // jw-5 UndergradHtml 族: JwUndergradHtmlParser 五协议
        // (jmucy/nuaajc/qmu/javtc/hitsz), 候选表多重集一致性走
        // table_candidates 单点, 基类 confidence=0/matchedFeatures 空。
        "jmucy" | "nuaajc" | "qmu" | "javtc" | "hitsz" => Some(ParserOutput {
            courses: crate::parsers::undergrad_html::generate(html, ty),
            confidence: crate::parsers::undergrad_html::confidence(html),
            matched_features: crate::parsers::undergrad_html::matched_features(html),
            exception: None,
        }),
        // jw-5 UndergradSchool 族: JwUndergradSchoolParser 六协议
        // (hniu/sustech/uic/cityu/stu/nfu), 统一尾过滤, 私有 range 闸 366。
        // hniu 例外: JwHniuparser(:13-19) 覆写 confidence/features
        // (lowercase 含 bordercolordark="#ffffff" → 100 + 锚, 否则 0/空),
        // generate 委托不变。
        "hniu" | "sustech" | "uic" | "cityu" | "stu" | "nfu" => {
            let hniu_anchor =
                ty == "hniu" && html.to_lowercase().contains("bordercolordark=\"#ffffff\"");
            Some(ParserOutput {
                courses: crate::parsers::undergrad_school::generate(html, ty),
                confidence: if hniu_anchor {
                    100
                } else {
                    crate::parsers::undergrad_school::confidence(html)
                },
                matched_features: if hniu_anchor {
                    vec!["bordercolordark=#FFFFFF".to_string()]
                } else {
                    crate::parsers::undergrad_school::matched_features(html)
                },
                exception: None,
            })
        }
        // jw-5 SchoolGrid 族: JwSchoolGridParser 四协议(gxic/gxnu/jxnu/nnutc),
        // 统一尾过滤, 基类 confidence=0/matchedFeatures 空。
        "gxic" | "gxnu" | "jxnu" | "nnutc" => Some(ParserOutput {
            courses: crate::parsers::school_grid::generate(html, ty),
            confidence: crate::parsers::school_grid::confidence(html),
            matched_features: crate::parsers::school_grid::matched_features(html),
            exception: None,
        }),
        // jw-5 xju_post 族: JwXjuParser(contentParent_dgData 命中不回退)。
        "xju_post" => Some(ParserOutput {
            courses: crate::parsers::xju::generate(html),
            confidence: crate::parsers::xju::confidence(html),
            matched_features: crate::parsers::xju::matched_features(html),
            exception: None,
        }),
        // jw-5 PostgradSchool 族: JwPostgradSchoolParser 十四协议
        // (研究生院 11 键 + xauat_post/csv/shuwei_old), htmlTypes 非空即
        // 置信 100, 否则协议特征探测; matchedFeatures = postgrad/{protocol}。
        "xjtu_post" | "uestc_post" | "bfa_post" | "gdbyxy" | "cupl_post" | "ysu_post"
        | "whu_post" | "hrbeu_post" | "shtu_post" | "ustc_post" | "xauat_post" | "zju_post"
        | "csv" | "shuwei_old" => Some(ParserOutput {
            courses: crate::parsers::postgrad_school::generate(html, ty),
            confidence: crate::parsers::postgrad_school::confidence(html, ty),
            matched_features: crate::parsers::postgrad_school::matched_features(html, ty),
            exception: None,
        }),
        // jw-5 Sues 族: JwSuesParser(south-soft activities JSON,
        // 教室相关第 3..5 节钟表修正), 基类 confidence=0/matchedFeatures 空。
        "sues" => Some(ParserOutput {
            courses: crate::parsers::sues::generate(html),
            confidence: 0,
            matched_features: Vec::new(),
            exception: None,
        }),
        // jw-5 长尾小校 AhmuGdeiJlu 组。
        "ahmu" => Some(ParserOutput {
            courses: crate::parsers::ahmu::generate(html),
            confidence: crate::parsers::ahmu::confidence(html),
            matched_features: crate::parsers::ahmu::matched_features(html),
            exception: None,
        }),
        "gdei" => Some(ParserOutput {
            courses: crate::parsers::gdei::generate(html),
            confidence: crate::parsers::gdei::confidence(html),
            matched_features: crate::parsers::gdei::matched_features(html),
            exception: None,
        }),
        "jlu_post" => Some(ParserOutput {
            courses: crate::parsers::jlu_post::generate(html),
            confidence: crate::parsers::jlu_post::confidence(html),
            matched_features: crate::parsers::jlu_post::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾小校 FstvcGdbhGliet 组。
        "fstvc" => Some(ParserOutput {
            courses: crate::parsers::fstvc::generate(html),
            confidence: crate::parsers::fstvc::confidence(html),
            matched_features: crate::parsers::fstvc::matched_features(html),
            exception: None,
        }),
        "gdbh" => Some(ParserOutput {
            courses: crate::parsers::gdbh::generate(html),
            confidence: crate::parsers::gdbh::confidence(html),
            matched_features: crate::parsers::gdbh::matched_features(html),
            exception: None,
        }),
        "gliet" => Some(ParserOutput {
            courses: crate::parsers::gliet::generate(html),
            confidence: crate::parsers::gliet::confidence(html),
            matched_features: crate::parsers::gliet::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾小校 BfaFduZtvtit 组。
        "bfa" => Some(ParserOutput {
            courses: crate::parsers::bfa::generate(html),
            confidence: crate::parsers::bfa::confidence(html),
            matched_features: crate::parsers::bfa::matched_features(html),
            exception: None,
        }),
        "fdu" => Some(ParserOutput {
            courses: crate::parsers::fdu::generate(html),
            confidence: crate::parsers::fdu::confidence(html),
            matched_features: crate::parsers::fdu::matched_features(html),
            exception: None,
        }),
        "ztvtit" => Some(ParserOutput {
            courses: crate::parsers::ztvtit::generate(html),
            confidence: crate::parsers::ztvtit::confidence(html),
            matched_features: crate::parsers::ztvtit::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾小校 Sdu 组。
        "sdu" => Some(ParserOutput {
            courses: crate::parsers::sdu::generate(html),
            confidence: crate::parsers::sdu::confidence(html),
            matched_features: crate::parsers::sdu::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾小校 Shtu2024 组: core parse_jz_post 单点 + 13 节钟表。
        "shtu_post_2024" => Some(ParserOutput {
            courses: crate::parsers::shtu2024::generate(html),
            confidence: crate::parsers::shtu2024::confidence(html),
            matched_features: crate::parsers::shtu2024::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾小校 DhuEcjtu 组: legacyDhuEcjtuRows 共享占位图。
        "dhu" => Some(ParserOutput {
            courses: crate::parsers::dhu::generate(html),
            confidence: crate::parsers::dhu::confidence(html),
            matched_features: crate::parsers::dhu::matched_features(html),
            exception: None,
        }),
        "ecjtu" => Some(ParserOutput {
            courses: crate::parsers::ecjtu::generate(html),
            confidence: crate::parsers::ecjtu::confidence(html),
            matched_features: crate::parsers::ecjtu::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾小校 HbmzuNuaStum 组。
        "hbmzu" => Some(ParserOutput {
            courses: crate::parsers::hbmzu::generate(html),
            confidence: crate::parsers::hbmzu::confidence(html),
            matched_features: crate::parsers::hbmzu::matched_features(html),
            exception: None,
        }),
        "nua" => Some(ParserOutput {
            courses: crate::parsers::nua::generate(html),
            confidence: crate::parsers::nua::confidence(html),
            matched_features: crate::parsers::nua::matched_features(html),
            exception: None,
        }),
        "stum" => Some(ParserOutput {
            courses: crate::parsers::stum::generate(html),
            confidence: crate::parsers::stum::confidence(html),
            matched_features: crate::parsers::stum::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾小校 NyistJxau 组。
        "nyist" => Some(ParserOutput {
            courses: crate::parsers::nyist::generate(html),
            confidence: crate::parsers::nyist::confidence(html),
            matched_features: crate::parsers::nyist::matched_features(html),
            exception: None,
        }),
        "jxau" => Some(ParserOutput {
            courses: crate::parsers::jxau::generate(html),
            confidence: crate::parsers::jxau::confidence(html),
            matched_features: crate::parsers::jxau::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾小校 CcibeCppuShcc 组: ccibe/cppu 基线异常经 Err 透出,
        // 消息已含 "simpleName: 前60字"(基线 registry 同口径), 直透。
        "ccibe" => Some(match crate::parsers::ccibe::generate_result(html) {
            Ok(courses) => ParserOutput {
                courses,
                confidence: crate::parsers::ccibe::confidence(html),
                matched_features: crate::parsers::ccibe::matched_features(html),
                exception: None,
            },
            Err(message) => ParserOutput {
                courses: Vec::new(),
                confidence: crate::parsers::ccibe::confidence(html),
                matched_features: crate::parsers::ccibe::matched_features(html),
                exception: Some(message),
            },
        }),
        "cppu" => Some(match crate::parsers::cppu::generate_result(html) {
            Ok(courses) => ParserOutput {
                courses,
                confidence: crate::parsers::cppu::confidence(html),
                matched_features: crate::parsers::cppu::matched_features(html),
                exception: None,
            },
            Err(message) => ParserOutput {
                courses: Vec::new(),
                confidence: crate::parsers::cppu::confidence(html),
                matched_features: crate::parsers::cppu::matched_features(html),
                exception: Some(message),
            },
        }),
        "shcc" => Some(ParserOutput {
            courses: crate::parsers::shcc::generate(html),
            confidence: crate::parsers::shcc::confidence(html),
            matched_features: crate::parsers::shcc::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾小校 CdutGzhuyjs 组。
        "cdut" => Some(ParserOutput {
            courses: crate::parsers::cdut::generate(html),
            confidence: crate::parsers::cdut::confidence(html),
            matched_features: crate::parsers::cdut::matched_features(html),
            exception: None,
        }),
        "gzhuyjs" => Some(ParserOutput {
            courses: crate::parsers::gzhuyjs::generate(html),
            confidence: crate::parsers::gzhuyjs::confidence(html),
            matched_features: crate::parsers::gzhuyjs::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾小校 ZptcCtgu 组。
        "zptc" => Some(ParserOutput {
            courses: crate::parsers::zptc::generate(html),
            confidence: crate::parsers::zptc::confidence(html),
            matched_features: crate::parsers::zptc::matched_features(html),
            exception: None,
        }),
        "ctgu" => Some(ParserOutput {
            courses: crate::parsers::ctgu::generate(html),
            confidence: crate::parsers::ctgu::confidence(html),
            matched_features: crate::parsers::ctgu::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾小校 HustAic 组: aic 基线异常经 Err 透出,
        // 消息已含 "simpleName: 前60字"(基线 registry 同口径), 直透。
        "hust" => Some(ParserOutput {
            courses: crate::parsers::hust::generate(html),
            confidence: crate::parsers::hust::confidence(html),
            matched_features: crate::parsers::hust::matched_features(html),
            exception: None,
        }),
        "aic" => Some(match crate::parsers::aic::generate_result(html) {
            Ok(courses) => ParserOutput {
                courses,
                confidence: crate::parsers::aic::confidence(html),
                matched_features: crate::parsers::aic::matched_features(html),
                exception: None,
            },
            Err(message) => ParserOutput {
                courses: Vec::new(),
                confidence: crate::parsers::aic::confidence(html),
                matched_features: crate::parsers::aic::matched_features(html),
                exception: Some(message),
            },
        }),
        // jw-5 长尾小校 RucCnuSeigXbellsoft 组。
        "ruc" => Some(ParserOutput {
            courses: crate::parsers::ruc::generate(html),
            confidence: crate::parsers::ruc::confidence(html),
            matched_features: crate::parsers::ruc::matched_features(html),
            exception: None,
        }),
        "cnu" => Some(ParserOutput {
            courses: crate::parsers::cnu::generate(html),
            confidence: crate::parsers::cnu::confidence(html),
            matched_features: crate::parsers::cnu::matched_features(html),
            exception: None,
        }),
        "seig" => Some(ParserOutput {
            courses: crate::parsers::seig::generate(html),
            confidence: crate::parsers::seig::confidence(html),
            matched_features: crate::parsers::seig::matched_features(html),
            exception: None,
        }),
        "login_xbellsoft" => Some(ParserOutput {
            courses: crate::parsers::xbellsoft::generate(html),
            confidence: crate::parsers::xbellsoft::confidence(html),
            matched_features: crate::parsers::xbellsoft::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾 SimcKustZju 组。
        "simc" => Some(ParserOutput {
            courses: crate::parsers::simc::generate(html),
            confidence: crate::parsers::simc::confidence(html),
            matched_features: crate::parsers::simc::matched_features(html),
            exception: None,
        }),
        "kust" => Some(ParserOutput {
            courses: crate::parsers::kust::generate(html),
            confidence: crate::parsers::kust::confidence(html),
            matched_features: crate::parsers::kust::matched_features(html),
            exception: None,
        }),
        "zju" => Some(ParserOutput {
            courses: crate::parsers::zju::generate(html),
            confidence: crate::parsers::zju::confidence(html),
            matched_features: crate::parsers::zju::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾 YethanPku 组。
        "yethan" => Some(ParserOutput {
            courses: crate::parsers::yethan::generate(html),
            confidence: crate::parsers::yethan::confidence(html),
            matched_features: crate::parsers::yethan::matched_features(html),
            exception: None,
        }),
        "pku" => Some(ParserOutput {
            courses: crate::parsers::peking::generate(html),
            confidence: crate::parsers::peking::confidence(html),
            matched_features: crate::parsers::peking::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾 BnuzEcupl 组(ecupl 主解析器 annual 分支已译, 本批接线)。
        "bnuz" => Some(ParserOutput {
            courses: crate::parsers::bnuz::generate(html),
            confidence: crate::parsers::bnuz::confidence(html),
            matched_features: crate::parsers::bnuz::matched_features(html),
            exception: None,
        }),
        "ecupl" => Some(ParserOutput {
            courses: crate::ecupl::annual::generate(html),
            confidence: crate::ecupl::annual::confidence(html),
            matched_features: crate::ecupl::annual::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾 UstcScu 组。
        "ustc" => Some(ParserOutput {
            courses: crate::parsers::ustc::generate(html),
            confidence: crate::parsers::ustc::confidence(html),
            matched_features: crate::parsers::ustc::matched_features(html),
            exception: None,
        }),
        "scu" => Some(ParserOutput {
            courses: crate::parsers::scu::generate(html),
            confidence: crate::parsers::scu::confidence(html),
            matched_features: crate::parsers::scu::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾 HitBuaa 组(基类 confidence/features 恒 0/空)。
        "hit" => Some(ParserOutput {
            courses: crate::parsers::hit::generate(html),
            confidence: crate::parsers::hit::confidence(html),
            matched_features: crate::parsers::hit::matched_features(html),
            exception: None,
        }),
        "buaa" => Some(ParserOutput {
            courses: crate::parsers::buaa::generate(html),
            confidence: crate::parsers::buaa::confidence(html),
            matched_features: crate::parsers::buaa::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾 THU 组(壳 + 脚本记录解析器)。
        "thu" => Some(ParserOutput {
            courses: crate::parsers::thu::generate(html),
            confidence: crate::parsers::thu::confidence(html),
            matched_features: crate::parsers::thu::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾 SEU 组。
        "seu" => Some(ParserOutput {
            courses: crate::parsers::seu::generate(html),
            confidence: crate::parsers::seu::confidence(html),
            matched_features: crate::parsers::seu::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾 NwpuBoya 组。
        "nwpu_post" => Some(ParserOutput {
            courses: crate::parsers::nwpu_post::generate(html),
            confidence: crate::parsers::nwpu_post::confidence(html),
            matched_features: crate::parsers::nwpu_post::matched_features(html),
            exception: None,
        }),
        "boya_pp" => Some(ParserOutput {
            courses: crate::parsers::boya_pp::generate(html),
            confidence: crate::parsers::boya_pp::confidence(html),
            matched_features: crate::parsers::boya_pp::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾 NEU 组(含 BUAA byxt cellDetail 复用形态)。
        "neu" => Some(ParserOutput {
            courses: crate::parsers::neu::generate(html),
            confidence: crate::parsers::neu::confidence(html),
            matched_features: crate::parsers::neu::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾 BJTU 组(组合源双端点裁决)。
        "bjtu" => Some(ParserOutput {
            courses: crate::parsers::bjtu::generate(html),
            confidence: crate::parsers::bjtu::confidence(html),
            matched_features: crate::parsers::bjtu::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾 SCAU 组(Element UI/显式节次/主路径/降级配对/老索引五策略)。
        "scau" => Some(ParserOutput {
            courses: crate::parsers::scau::generate(html),
            confidence: crate::parsers::scau::confidence(html),
            matched_features: crate::parsers::scau::matched_features(html),
            exception: None,
        }),
        // jw-5 长尾 UCAS 组(JSON 位图/详情面板/网格 enrich 三路径)。
        "ucas" => Some(ParserOutput {
            courses: crate::parsers::ucas::generate(html),
            confidence: crate::parsers::ucas::confidence(html),
            matched_features: crate::parsers::ucas::matched_features(html),
            exception: None,
        }),
        _ => None,
    }
}

/// stub 阶段已实现键(联动闸: 实现数 + 缺口数 = 184)。
pub const IMPLEMENTED_KEYS: [&str; 184] = [
    "ecupl_script",
    "ecupl_super",
    "jw_home",
    "zf_new",
    "zf_cls",
    "zf",
    "zf_1",
    "urp",
    "urp_new",
    "urp_new_ajax",
    "new_urp_super",
    "cf",
    "cf_new",
    "sg_asset",
    "shuwei_m",
    "shuwei_json",
    "xatu_shuwei",
    "sias_shuwei",
    "snut_shuwei",
    "uestc_shuwei",
    "hunnu_shuwei",
    "xsyu_shuwei",
    "qz",
    "qz_2017",
    "qz_2024",
    "qz_crazy",
    "qz_br",
    "qz_with_node",
    "qz_single_node",
    "qz_njust",
    "qz_wit",
    "qz_ecust",
    "qz_ahut",
    "qz_bjfu",
    "qz_fspt",
    "qz_ustb",
    "qz_app",
    "qz_ieas",
    "qz_old",
    "jlict_qz_old",
    "ccut_qz_old",
    "ccsu_qz_old",
    "hnust",
    "kingo_new",
    "kingo_zx",
    "kg_zx",
    "kingosoft",
    "chaoxing",
    "login_chaoxing",
    "chaoxing_share",
    "classic_eams",
    "eams5",
    "nwpu",
    "jmu",
    "shuwei_new",
    "wisedu",
    "whut",
    "nuit",
    "cumtb",
    "ahnu",
    "hfu",
    "south_soft",
    "umooc",
    "yl",
    "suda_post",
    "jz",
    "xju_post",
    "jz_1",
    "jz_x",
    "wist",
    "xmu",
    "swjtu_post",
    "jnu",
    "swust",
    "huat",
    "seu_2017",
    "shu2024",
    "tju",
    "hqu",
    "changzhou",
    "sicnu",
    "nuist",
    "sit",
    "sysu",
    "xhtd",
    "xytc",
    "cidp",
    "sdpei",
    "shu",
    "cqu",
    "jmpt",
    "lngd",
    "vatuu",
    "yzzy",
    "shsmu",
    "ygu",
    "gxic",
    "gxnu",
    "jxnu",
    "nnutc",
    "hbut",
    "hnjm",
    "lz",
    "nau",
    "nju",
    "cqupt",
    "jmucy",
    "nuaajc",
    "qmu",
    "javtc",
    "hitsz",
    "hniu",
    "sustech",
    "uic",
    "cityu",
    "stu",
    "nfu",
    "xjtu_post",
    "uestc_post",
    "bfa_post",
    "gdbyxy",
    "cupl_post",
    "ysu_post",
    "whu_post",
    "hrbeu_post",
    "shtu_post",
    "ustc_post",
    "xauat_post",
    "zju_post",
    "csv",
    "shuwei_old",
    "sues",
    "ahmu",
    "gdei",
    "jlu_post",
    "fstvc",
    "gdbh",
    "gliet",
    "bfa",
    "fdu",
    "ztvtit",
    "sdu",
    "shtu_post_2024",
    "dhu",
    "ecjtu",
    "hbmzu",
    "nua",
    "stum",
    "nyist",
    "jxau",
    "ccibe",
    "cppu",
    "shcc",
    "cdut",
    "gzhuyjs",
    "zptc",
    "ctgu",
    "hust",
    "aic",
    "ruc",
    "cnu",
    "seig",
    "login_xbellsoft",
    "simc",
    "kust",
    "zju",
    "yethan",
    "pku",
    "ustc",
    "scu",
    "bnuz",
    "ecupl",
    "seu",
    "thu",
    "hit",
    "buaa",
    "nwpu_post",
    "boya_pp",
    "neu",
    "bjtu",
    "ucas",
    "scau",
    "banner",
    "studip",
];

/// 缺口键表: FACTORY_KEYS 中未接线真解析器的键(归 jw-2/jw-3)。
pub fn factory_gap_keys() -> Vec<&'static str> {
    FACTORY_KEYS
        .iter()
        .copied()
        .filter(|k| !IMPLEMENTED_KEYS.contains(k))
        .collect()
}

/// 默认工厂运行器: 已实现键走真解析, 其余恒空 stub。
pub fn run_factory(ty: &str, html: &str) -> ParserOutput {
    run_implemented(ty, html).unwrap_or_default()
}

/// allCandidates(:270-271): TYPE_PRIORITY.keys 序, jw_home 刻意不在其中。
pub fn candidate_types() -> Vec<&'static str> {
    type_priority().keys().copied().collect()
}

/// supports(:276): 仅注册检查, 不构造解析器。
pub fn supports(ty: Option<&str>) -> bool {
    crate::catalog::supports(ty)
}

/// parserFor(:273-274): 未注册键报「协议 $type 暂不支持」。
pub fn parser_for(ty: &str, html: &str) -> Result<ParserOutput, String> {
    if !supports(Some(ty)) {
        return Err(format!("协议 {ty} 暂不支持"));
    }
    Ok(run_factory(ty, html))
}

/// QZ_HTML_TYPES(:322-327), 14 项。
pub const QZ_HTML_TYPES: [&str; 14] = [
    "qz_2017",
    "qz_2024",
    "qz_fspt",
    "qz_ustb",
    "qz",
    "qz_crazy",
    "qz_br",
    "qz_with_node",
    "qz_single_node",
    "qz_njust",
    "qz_wit",
    "qz_ecust",
    "qz_ahut",
    "qz_bjfu",
];

/// DECLARED_ONLY_TYPES(:329-358), 133 项。空结果不得回退通用行。
pub const DECLARED_ONLY_TYPES: [&str; 133] = [
    "thu",
    "shuwei_m",
    "xatu_shuwei",
    "sias_shuwei",
    "snut_shuwei",
    "uestc_shuwei",
    "hunnu_shuwei",
    "xsyu_shuwei",
    "nwpu",
    "jmu",
    "shuwei_new",
    "ahnu",
    "hfu",
    "bnuz",
    "huat",
    "seu_2017",
    "shu2024",
    "tju",
    "hqu",
    "changzhou",
    "sicnu",
    "nuist",
    "sit",
    "sysu",
    "sues",
    "pku",
    "jz_1",
    "jz_x",
    "wist",
    "xmu",
    "swjtu_post",
    "kg_zx",
    "hbut",
    "hnjm",
    "lz",
    "nau",
    "nju",
    "cqupt",
    "xhtd",
    "xytc",
    "cidp",
    "sdpei",
    "shu",
    "jmpt",
    "lngd",
    "vatuu",
    "yzzy",
    "cqu",
    "hit",
    "buaa",
    "gxic",
    "gxnu",
    "jxnu",
    "nnutc",
    "shsmu",
    "ygu",
    "xjtu_post",
    "uestc_post",
    "bfa_post",
    "gdbyxy",
    "cupl_post",
    "ysu_post",
    "whu_post",
    "hrbeu_post",
    "shtu_post",
    "ustc_post",
    "xauat_post",
    "zju_post",
    "csv",
    "shuwei_old",
    "jnu",
    "swust",
    "qz_2017",
    "qz_2024",
    "qz_fspt",
    "qz_ustb",
    "zf_cls",
    "jmucy",
    "nuaajc",
    "qmu",
    "javtc",
    "hitsz",
    "hniu",
    "sustech",
    "uic",
    "cityu",
    "stu",
    "nfu",
    "nyist",
    "jxau",
    "fstvc",
    "gdbh",
    "gliet",
    "cnu",
    "login_xbellsoft",
    "cdut",
    "gzhuyjs",
    "dhu",
    "ecjtu",
    "zptc",
    "ctgu",
    "ccibe",
    "cppu",
    "shcc",
    "ahmu",
    "gdei",
    "jlu_post",
    "hbmzu",
    "nua",
    "stum",
    "hust",
    "aic",
    "bfa",
    "fdu",
    "ztvtit",
    "ucas",
    "ruc",
    "sdu",
    "seig",
    "shtu_post_2024",
    "kingosoft",
    "jlict_qz_old",
    "ccut_qz_old",
    "ccsu_qz_old",
    "urp_new_ajax",
    "simc",
    "chaoxing_share",
    "qz_single_node",
    "qz_njust",
    "qz_wit",
    "qz_ecust",
    "qz_ahut",
    "qz_bjfu",
];

/// JwQzModernHtml.features(JwQzModernHtml.kt:8-17)。
/// parse2024/parse2017 依赖 JwQzParser.convert(jw-3), 本批只落 features。
pub fn qz_modern_features(html: &str) -> Vec<String> {
    use crate::html::{select, select_first, text};
    let doc = scraper::Html::parse_document(html);
    let mut features = Vec::new();
    if select_first(
        &doc,
        "td[name=kbDataTd] li.qz-toolitiplists .qz-tooltipContent-title",
    )
    .is_some()
    {
        features.push("qz-2024-tooltip".to_string());
    }
    let header = select_first(&doc, ".el-table__header")
        .map(text)
        .unwrap_or_default();
    static WEEKDAY: LazyLock<fancy_regex::Regex> =
        LazyLock::new(|| fancy_regex::Regex::new(r"星期[一二三四五六日天]").expect("weekday"));
    let mut days: Vec<String> = Vec::new();
    for m in WEEKDAY.find_iter(&header).flatten() {
        let normalized = m.as_str().replace('天', "日");
        if !days.contains(&normalized) {
            days.push(normalized);
        }
    }
    let centered = select(&doc, ".el-table__body .cell[style]")
        .iter()
        .any(|el| {
            el.value()
                .attr("style")
                .unwrap_or("")
                .replace(' ', "")
                .contains("text-align:center")
        });
    if days.len() == 7 && centered {
        features.push("qz-2017-element-table".to_string());
    }
    features
}

/// QZ modern 守卫(:309-318): features 非空或 kbtable/timetable title 命中。
fn modern_qz_page(html: &str) -> bool {
    use crate::html::select;
    if !qz_modern_features(html).is_empty() {
        return true;
    }
    let doc = scraper::Html::parse_document(html);
    let titles = [
        "老师",
        "教师",
        "教室",
        "上课地点",
        "周次",
        "节次",
        "周次(节次)",
        "选课人数",
    ];
    select(
        &doc,
        "table#kbtable .kbcontent [title], table#kbtable .kbcontent1 [title], \
         table#timetable .kbcontent [title], table#timetable .kbcontent1 [title]",
    )
    .iter()
    .any(|el| titles.contains(&el.value().attr("title").unwrap_or("")))
}

struct Row {
    ty: Option<String>,
    attempt: ParserAttempt,
    result: Vec<Course>,
}

fn diag_name(ty: &str, html: &str) -> String {
    if ty == "cqu" {
        // JwCquParser 工厂条件分支(:174-177)。
        if html.trim_start().starts_with('<') && html.contains("print-schedule-table") {
            return "JwUndergradCParser".to_string();
        }
        return "JwCquParser".to_string();
    }
    FACTORY_DIAG_NAMES
        .iter()
        .find(|(k, _)| *k == ty)
        .map(|(_, n)| n.to_string())
        .unwrap_or_else(|| "JwParser".to_string())
}

/// adjudicate(:360-365): 两段 maxWithOrNull。Kotlin 平票保留先出现者,
/// Rust max_by 平票保留后者 — 必须手写严格大于折叠。
fn adjudicate(rows: &[Row]) -> Vec<Course> {
    let priority = |ty: &Option<String>| -> i32 {
        ty.as_deref()
            .and_then(|t| type_priority().get(t).copied())
            .unwrap_or(999)
    };
    let mut best: Option<&Row> = None;
    for row in rows
        .iter()
        .filter(|r| !r.result.is_empty() && r.attempt.confidence >= 80)
    {
        let better = match best {
            None => true,
            Some(b) => {
                row.attempt.confidence > b.attempt.confidence
                    || (row.attempt.confidence == b.attempt.confidence
                        && priority(&row.ty) > priority(&b.ty))
            }
        };
        if better {
            best = Some(row);
        }
    }
    if let Some(b) = best {
        return b.result.clone();
    }
    let mut best: Option<&Row> = None;
    for row in rows.iter().filter(|r| !r.result.is_empty()) {
        let better = match best {
            None => true,
            Some(b) => {
                row.result.len() > b.result.len()
                    || (row.result.len() == b.result.len()
                        && (row.attempt.confidence < b.attempt.confidence
                            || (row.attempt.confidence == b.attempt.confidence
                                && priority(&row.ty) > priority(&b.ty))))
            }
        };
        if better {
            best = Some(row);
        }
    }
    best.map(|b| b.result.clone()).unwrap_or_default()
}

/// selectBest(:281-320)可注入运行器版本(守卫/裁决契约测试用)。
pub fn select_best_with<F>(
    html: &str,
    declared_type: Option<&str>,
    run: F,
) -> (Vec<Course>, Vec<ParserAttempt>)
where
    F: Fn(&str, &str) -> ParserOutput,
{
    let mut candidates: Vec<&str> = candidate_types();
    if let Some(declared) = declared_type {
        if !candidates.contains(&declared) && supports(Some(declared)) {
            candidates.push(declared);
        }
    }
    let rows: Vec<Row> = candidates
        .into_iter()
        .map(|ty| {
            let out = run(ty, html);
            let attempt = ParserAttempt {
                parser_name: diag_name(ty, html),
                ty: Some(ty.to_string()),
                course_count: out.courses.len(),
                confidence: out.confidence,
                matched_features: out.matched_features.clone(),
                exception: out.exception.clone(),
            };
            Row {
                ty: Some(ty.to_string()),
                attempt,
                result: out.courses,
            }
        })
        .collect();
    let attempts: Vec<ParserAttempt> = rows.iter().map(|r| r.attempt.clone()).collect();
    // DECLARED_ONLY 守卫(:303-308): 声明变体空结果不得回退通用行。
    let declared_only = declared_type
        .map(|d| DECLARED_ONLY_TYPES.contains(&d))
        .unwrap_or(false)
        || declared_type == Some("umooc")
        || (declared_type == Some("cf_new") && html.contains("\"requestedWeeks\""));
    if declared_only {
        let result = rows
            .iter()
            .find(|r| r.ty.as_deref() == declared_type)
            .map(|r| r.result.clone())
            .unwrap_or_default();
        return (result, attempts);
    }
    // QZ modern 守卫(:309-318)。
    let eligible: Vec<&Row> = if modern_qz_page(html) {
        rows.iter()
            .filter(|r| {
                r.ty.as_deref()
                    .map(|t| QZ_HTML_TYPES.contains(&t))
                    .unwrap_or(false)
            })
            .collect()
    } else {
        rows.iter().collect()
    };
    let declared = eligible
        .iter()
        .find(|r| r.ty.as_deref() == declared_type)
        .map(|r| r.result.clone())
        .unwrap_or_default();
    let owned: Vec<Row> = eligible
        .into_iter()
        .map(|r| Row {
            ty: r.ty.clone(),
            attempt: r.attempt.clone(),
            result: r.result.clone(),
        })
        .collect();
    let best = if !declared.is_empty() {
        declared
    } else {
        adjudicate(&owned)
    };
    (best, attempts)
}

/// selectBest 生产入口: 运行注册工厂。
pub fn select_best(html: &str, declared_type: Option<&str>) -> (Vec<Course>, Vec<ParserAttempt>) {
    select_best_with(html, declared_type, run_factory)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exception_body_uses_sixty_utf16_units() {
        let prefix = "课".repeat(58);
        assert_eq!(
            brief_message(&format!("{prefix}𠮷末")),
            format!("{prefix}𠮷")
        );
        assert_eq!(
            zf_exception(&format!("Error: {prefix}甲𠮷末")),
            format!("Error: {prefix}甲�")
        );
    }

    #[test]
    fn unknown_priority_defaults_to_999_and_exact_ties_keep_first() {
        let row = |ty: &str, confidence| Row {
            ty: Some(ty.into()),
            attempt: ParserAttempt {
                parser_name: ty.into(),
                ty: Some(ty.into()),
                course_count: 1,
                confidence,
                matched_features: vec![],
                exception: None,
            },
            result: vec![Course::new(ty, "", "", 1, 1, 2, 1, 2)],
        };
        for score in [79, 80] {
            let rows = [
                row("zf", score),
                row("unknown1", score),
                row("unknown2", score),
            ];
            assert_eq!(adjudicate(&rows), rows[1].result);
        }
    }
}
