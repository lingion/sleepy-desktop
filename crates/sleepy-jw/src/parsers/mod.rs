//! jw-3 头部六族解析器: zf_new / qz 系 / kingo_new / chaoxing / classic_eams / wisedu。
//! JwParser 基类(generateCourseList/confidence 静态锚/matchedFeatures)以
//! 每族自由函数 generate/confidence/matched_features 对位; 共享 Jsoup 语义
//! DOM 助手消费 sleepy-core compat::html(core-4 已收口, 禁重复翻译)。

pub mod ahmu;
pub mod aic;
pub mod banner;
pub mod bfa;
pub mod bjtu;
pub mod bjtu_capture;
pub mod bnuz;
pub mod boya_pp;
pub mod boya_pp_capture;
pub mod buaa;
pub mod buaa_capture;
pub mod ccibe;
pub mod cdut;
pub mod cf;
pub mod cf_new;
pub mod chaoxing;
pub mod chaoxing_share;
pub mod classic_eams;
pub mod cnu;
pub mod common;
pub mod cppu;
pub mod cqu;
pub mod cqu_capture;
pub mod ctgu;
pub mod cumtb;
pub mod declared_jz;
pub mod dhu;
pub mod eams5;
pub mod eams5_capture;
pub mod ecjtu;
pub mod fdu;
pub mod fdu_capture;
pub mod fstvc;
pub mod gdbh;
pub mod gdei;
pub mod gliet;
pub mod gzhuyjs;
pub mod hbmzu;
pub mod hit;
pub mod hnust;
pub mod hust;
pub mod jlu_post;
pub mod json_school_capture;
pub mod jxau;
pub mod jz;
pub mod kingo;
pub mod kingo_zx;
pub mod kingosoft;
pub mod kust;
pub mod kust_capture;
pub mod neu;
pub mod new_urp;
pub mod nua;
pub mod nuit;
pub mod nuit_capture;
pub mod nwpu_post;
pub mod nyist;
pub mod old_qz_super;
pub mod old_zf;
pub mod paged_school_capture;
pub mod peking;
pub mod postgrad_school;
pub mod qz;
pub mod qz_app;
pub mod qz_app_capture;
pub mod qz_ieas;
pub mod qz_modern;
pub mod qz_timetable;
pub mod ruc;
pub mod scau;
pub mod school_api_capture;
pub mod school_grid;
pub mod school_table;
pub mod scu;
pub mod sdu;
pub mod seig;
pub mod seu;
pub mod seu_capture;
pub mod sg_asset;
pub mod sg_bridge;
pub mod shcc;
pub mod shtu2024;
pub mod shuwei;
pub mod shuwei_new;
pub mod simc;
pub mod south_soft;
pub mod studip;
pub mod stum;
pub mod suda;
pub mod sues;
pub mod sues_capture;
pub mod thu;
pub mod thu_script;
pub mod ucas;
pub mod umooc;
pub mod undergrad_b;
pub mod undergrad_b_grid;
pub mod undergrad_c;
pub mod undergrad_clock;
pub mod undergrad_html;
pub mod undergrad_legacy;
pub mod undergrad_school;
pub mod urp;
pub mod ustc;
pub mod ustc_capture;
pub mod whut;
pub mod whut_capture;
pub mod wisedu;
pub mod xbellsoft;
pub mod xju;
pub mod yethan;
pub mod yethan_capture;
pub mod yl;
pub mod zf_class;
pub mod zf_new;
pub mod zf_variant;
pub mod zju;
pub mod zptc;
pub mod ztvtit;

use crate::course::Course;

/// JwQzParser(source).generateCourseList() 的 total 化接缝:
/// zf_new 第 5 路兜底捕获 JwParseException 返回空。
pub(crate) fn qz_generate_total(source: &str) -> Vec<Course> {
    qz::generate(qz::Variant::Base, source).unwrap_or_default()
}

/// JwQzParser("").convert(day, nodeCount, cellHtml, out) 接缝(variant table_tb 消费)。
pub(crate) fn qz_convert(day: i32, node_count: i32, cell_html: &str) -> Vec<Course> {
    qz::convert_base(day, node_count, cell_html)
}

/// JwOldZfParser(source).generateCourseList() 接缝 — jw-4 已落地老正方,
/// zf_variant 的 Table6/table6 重写产物交由 type=0 正式链消费
/// (重写已把 Table6 改名 Table1, variant 再入返回 None, 递归一层收敛)。
/// fix2 F6: 返回 Result, 重写通路的两处基线异常一路上抛进 registry
/// exception 字段(JwZfVariantHtml.kt:36-51 直调 generateCourseList)。
pub(crate) fn old_zf_generate(source: &str) -> Result<Vec<Course>, String> {
    old_zf::generate_result(source, 0)
}
