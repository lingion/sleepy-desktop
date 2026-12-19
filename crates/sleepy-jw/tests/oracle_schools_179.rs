//! jw-5 oracle: Schools179CrossValidationTest.kt(b356e2349)19 测试逐字搬入。
//! 179 校交叉验证回归: 死链/私网禁现、35 校新 host、12 校 re-typed、更名与
//! 转设、僵尸条目禁复活、总量闸 357/352、QDC/TJU/JXSTNU/jlbtc/hbsm/ysu/
//! gdmu/gzhmu/nbcc/nankai/UCAS 实采钉死。纯 schools.json 事实断言,
//! 消费 crate assets(vendored byte-identical 由 shared_catalog 测试互锁)。

use serde_json::Value;
use sleepy_jw::catalog;

const SCHOOLS_JSON: &str = include_str!("../assets/schools.json");

fn entries() -> Vec<(String, Value)> {
    let arr: Value = serde_json::from_str(SCHOOLS_JSON).expect("schools.json");
    arr.as_array()
        .expect("array")
        .iter()
        .map(|o| {
            (
                o.get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                o.clone(),
            )
        })
        .collect()
}

fn entry_of(name: &str) -> Option<Value> {
    entries()
        .into_iter()
        .find(|(n, _)| n == name)
        .map(|(_, o)| o)
}

fn opt_str(o: &Value, key: &str) -> String {
    o.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

fn aliases(o: &Value) -> Vec<String> {
    o.get("aliases")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .map(|v| v.as_str().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default()
}

fn schools() -> Vec<catalog::School> {
    catalog::parse_schools_json(SCHOOLS_JSON).expect("parseSchoolsJson")
}

// ---- 1. 已出售/已废弃域永不再入清单 ----

// 基线: caie-org sold domain must never appear。
#[test]
fn caie_org_sold_domain_must_never_appear() {
    // caie.org 已过期待售, 真域是 caie.edu.cn
    assert!(!SCHOOLS_JSON.contains("caie.org/"));
}

// 基线: private RFC1918 urls must never appear。
#[test]
fn private_rfc1918_urls_must_never_appear() {
    let re =
        fancy_regex::Regex::new(r"https?://(10\.|172\.(1[6-9]|2\d|3[01])\.|192\.168\.)").unwrap();
    let hits: Vec<String> = re
        .find_iter(SCHOOLS_JSON)
        .filter_map(|m| m.ok())
        .map(|m| m.as_str().to_string())
        .collect();
    assert!(
        hits.is_empty(),
        "schools.json 含 RFC1918 私网地址: {hits:?}"
    );
}

// ---- 2. WHUT 同型翻车校的入口钉死 ----

// 基线: dead-entry schools must point at verified new hosts (35 校)。
#[test]
fn dead_entry_schools_point_at_verified_new_hosts() {
    let must_contain: &[(&str, &str)] = &[
        ("郑州大学西亚斯国际学院", "jwxt.sias.edu.cn"),
        ("徐州医科大学", "jwpt.xzhmu.edu.cn"),
        ("徐州幼儿师范高等专科学校", "jwgl.xzyz.edu.cn"),
        ("浙江农林大学", "jwxt.zafu.edu.cn"),
        ("浙江财经大学", "jwxt.zufe.edu.cn"),
        ("齐鲁工业大学", "jw.qlu.edu.cn"),
        ("南宁师范大学", "jw.nnnu.edu.cn"),
        ("南昌大学", "jwpt.ncu.edu.cn"),
        ("南京师范大学中北学院", "zbjw.nnudy.edu.cn"),
        ("辽宁工业大学", "jwglxt.lnut.edu.cn"),
        ("西安外事学院", "jwxt.xaiu.edu.cn"),
        ("西南民族大学", "jwglxt/xtgl/login_slogin.html"),
        ("中国矿业大学徐海学院", "jwxt.cumtxh.cn"),
        ("成都理工大学工程技术学院", "jwgl.cdutetc.cn"),
        ("长春大学", "jwxt.ccu.edu.cn"),
        ("杭州电子科技大学", "newjw.hdu.edu.cn"),
        ("广东海洋大学", "jw.gdou.edu.cn"),
        ("湖南城市学院", "rzpt.hncu.edu.cn"),
        ("嘉兴南湖学院", "jwzx.jxnhu.edu.cn"),
        ("济南大学", "jwgl.ujn.edu.cn"),
        ("江苏工程职业技术学院", "jw.jcet.edu.cn"),
        ("青岛科技大学", "jwglxt.qust.edu.cn"),
        ("湖南科技大学", "kdjw.hnust.edu.cn"),
        ("湖南科技大学潇湘学院", "xxjw.hnust.edu.cn"),
        ("四川大学", "zhjw.scu.edu.cn"),
        ("潍坊学院", "jw.wfu.edu.cn"),
        ("重庆交通大学", "jwgln.cqjtu.edu.cn"),
        ("福建师范大学", "jwglxt.fjnu.edu.cn/jwglxt/"),
        ("河南工程学院", "jwgl.haue.edu.cn"),
        ("四川轻化工大学", "jwgl.suse.edu.cn"),
        ("苏州科技大学天平学院", "tpjw-n.usts.edu.cn"),
        ("山西工程技术学院", "xsjw.sxit.edu.cn"),
        ("湖北医药学院", "https://jw.hbmu.edu.cn"),
        ("山东第二医科大学", "jwgl.sdsmu.edu.cn"),
        ("哈尔滨商业大学", "jw.hrbcu.edu.cn"),
    ];
    let mut bad: Vec<(String, String)> = Vec::new();
    for &(name, frag) in must_contain {
        match entry_of(name) {
            None => bad.push((name.to_string(), "(条目缺失)".to_string())),
            Some(e) => {
                let url = opt_str(&e, "url");
                if !url.contains(frag) {
                    bad.push((name.to_string(), url));
                }
            }
        }
    }
    assert_eq!(0, bad.len(), "入口未指向验证过的新 host: {bad:?}");
}

// ---- 3. 协议 type 与实测系统指纹一致 ----

// 基线: re-typed schools must carry verified protocol types (12 校)。
#[test]
fn re_typed_schools_carry_verified_protocol_types() {
    let expect_type: &[(&str, &str)] = &[
        ("郑州大学西亚斯国际学院", "classic_eams"),
        ("郑州航空工业管理学院", "classic_eams"),
        ("西安建筑科技大学", "classic_eams"),
        ("齐鲁工业大学", "zf_new"),
        ("浙江万里学院", "zf_new"),
        ("湖南城市学院", "qz"),
        ("华南农业大学", "qz"),
        ("潍坊学院", "qz"),
        ("渭南师范学院", "zf_new"),
        ("茂名职业技术学院", "zf_new"),
        ("西安外事学院", "zf_new"),
        ("辽宁工业大学", "zf_new"),
    ];
    let mut bad: Vec<(String, String)> = Vec::new();
    for &(name, ty) in expect_type {
        match entry_of(name) {
            None => bad.push((name.to_string(), format!("(条目缺失,期望 {ty})"))),
            Some(e) => {
                let actual = opt_str(&e, "type");
                if actual != ty {
                    bad.push((name.to_string(), format!("{actual} (期望 {ty})")));
                }
            }
        }
    }
    assert_eq!(0, bad.len(), "协议 type 与实测指纹不符: {bad:?}");
}

// ---- 4. 更名与转设 ----

// 基线: renamed schools must use new official names。
#[test]
fn renamed_schools_use_new_official_names() {
    assert!(entry_of("山东第二医科大学").is_some());
    assert!(entry_of("嘉兴南湖学院").is_some());
    assert!(entry_of("信阳师范大学").is_some());
    for old in [
        "滨州医学院",
        "潍坊医学院",
        "嘉兴学院南湖学院",
        "信阳师范学院",
    ] {
        assert!(
            entries().iter().all(|(n, _)| n != old),
            "旧校名 '{old}' 不应残留"
        );
    }
    let xinyang = entry_of("信阳师范大学").expect("信阳师范大学");
    assert!(
        aliases(&xinyang).iter().any(|a| a == "信阳师院"),
        "更名兼容靠 aliases"
    );
}

// 基线: Binzhou and Weifang medical schools remain distinct after renaming。
#[test]
fn binzhou_weifang_medical_distinct_after_renaming() {
    let list = schools();
    let binzhou: Vec<&catalog::School> = list.iter().filter(|s| s.name == "山东医药大学").collect();
    let weifang: Vec<&catalog::School> = list
        .iter()
        .filter(|s| s.name == "山东第二医科大学")
        .collect();
    assert_eq!(1, binzhou.len(), "山东医药大学 single");
    assert_eq!(1, weifang.len(), "山东第二医科大学 single");
    let binzhou = binzhou[0];
    let weifang = weifang[0];
    assert_ne!(binzhou.stable_key(), weifang.stable_key());
    assert_eq!("http://jwgl.sdsmu.edu.cn/jwglxt", weifang.url);
    assert_eq!(Some("zf_new"), weifang.ty.as_deref());
    assert!(weifang.is_supported());
    assert!(
        !weifang.aliases.iter().any(|a| a == "滨州医学院"),
        "滨州医学院不得归入潍坊医学院别名"
    );
    assert!(
        !binzhou.aliases.iter().any(|a| a == "潍坊医学院"),
        "潍坊医学院不得归入滨州医学院别名"
    );
}

// ---- 5. 已删除的僵尸条目不得复活 ----

// 基线: removed zombie entries must stay deleted。
#[test]
fn removed_zombie_entries_stay_deleted() {
    let zombies = [
        "广西大学行健文理学院",
        "广东环境保护工程职业学院",
        "广西师范学院",
    ];
    let hits: Vec<String> = entries()
        .into_iter()
        .filter(|(_, o)| {
            let status = catalog::normalize_status(Some(&opt_str(o, "status")));
            status == catalog::STATUS_SUPPORTED || status == catalog::STATUS_GRAD_SUPPORTED
        })
        .map(|(n, _)| n)
        .filter(|n| zombies.contains(&n.as_str()))
        .collect();
    assert!(hits.is_empty(), "僵尸条目不应存在: {hits:?}");
}

// ---- 6. 总量闸 ----

// 基线: supported school count includes verified additions (357/352)。
#[test]
fn supported_school_count_includes_verified_additions() {
    let list = schools();
    let supported: Vec<&catalog::School> = list.iter().filter(|s| s.is_supported()).collect();
    assert_eq!(357, supported.len());
    let excluded = [
        "青岛大学",
        "南通理工学院（2023届及之后）",
        "江西科技师范大学",
        "同济大学 - 研究生",
        "青岛城市学院",
    ];
    assert_eq!(
        352,
        supported
            .iter()
            .filter(|s| !excluded.contains(&s.name.as_str()))
            .count()
    );
    let qd: Vec<&&catalog::School> = supported.iter().filter(|s| s.name == "青岛大学").collect();
    assert_eq!(1, qd.len());
    assert_eq!(Some("sg_asset"), qd[0].ty.as_deref());
    let nt: Vec<&&catalog::School> = supported
        .iter()
        .filter(|s| s.name == "南通理工学院（2023届及之后）")
        .collect();
    assert_eq!(1, nt.len());
    assert_eq!(Some("zf_new"), nt[0].ty.as_deref());
}

// 基线: QDC entry is supported after 2026-11-27 import report。
#[test]
fn qdc_entry_supported_after_import_report() {
    let hits: Vec<catalog::School> = schools()
        .into_iter()
        .filter(|s| s.catalog_id == "moe:4137013378")
        .collect();
    assert_eq!(1, hits.len());
    let school = &hits[0];
    assert_eq!("青岛城市学院", school.name);
    assert_eq!(catalog::STATUS_SUPPORTED, school.status);
    assert_eq!(Some("zf_new"), school.ty.as_deref());
    assert_eq!(
        "http://jwgl.qdc.edu.cn/jwglxt/xtgl/login_slogin.html",
        school.url
    );
    assert!(school.is_supported());
    assert!(school.can_import());
    assert!(!school.is_unverified());
    assert!(!school.enable_fetch);
}

// 基线: TJU graduate entry is grad_supported after 2026-11-25 import report。
#[test]
fn tju_graduate_entry_grad_supported() {
    let hits: Vec<catalog::School> = schools()
        .into_iter()
        .filter(|s| s.catalog_id == "wakeup:fd1f929ef2d8152a969e")
        .collect();
    assert_eq!(1, hits.len());
    let school = &hits[0];
    assert_eq!("同济大学 - 研究生", school.name);
    assert_eq!(catalog::STATUS_GRAD_SUPPORTED, school.status);
    assert_eq!(Some("tju"), school.ty.as_deref());
    assert_eq!("https://1.tongji.edu.cn/", school.url);
    assert!(school.is_supported());
    assert!(school.is_grad());
    assert!(school.can_import());
    assert!(!school.is_unverified());
    assert!(!school.enable_fetch);
}

// 基线: JXSTNU reported entry is supported without changing import configuration。
#[test]
fn jxstnu_reported_entry_supported() {
    let hits: Vec<catalog::School> = schools()
        .into_iter()
        .filter(|s| s.catalog_id == "moe:4136011318")
        .collect();
    assert_eq!(1, hits.len());
    let school = &hits[0];
    assert_eq!("江西科技师范大学", school.name);
    assert_eq!(catalog::STATUS_SUPPORTED, school.status);
    assert_eq!(Some("zf_new"), school.ty.as_deref());
    assert_eq!(
        "https://cas-jxstnu-edu-cn-s.atrust.jxstnu.edu.cn/lyuapServer/login",
        school.url
    );
    assert!(school.is_supported());
    assert!(school.can_import());
    assert!(!school.is_unverified());
    assert!(!school.enable_fetch);
}

// 基线: jlbtc entry pinned to chaoxing collector evidence。
#[test]
fn jlbtc_entry_pinned_to_chaoxing_evidence() {
    let e = entry_of("吉林工商学院").expect("吉林工商学院 条目缺失");
    assert!(
        opt_str(&e, "url").contains("jwxt.jlbtc.edu.cn"),
        "入口应为 jwxt.jlbtc.edu.cn"
    );
    assert_eq!(
        "chaoxing",
        opt_str(&e, "type"),
        "应为 chaoxing (Powered by ChaoXing 采集包实锤)"
    );
}

// 基线: hbsm entry pinned to collector evidence。
#[test]
fn hbsm_entry_pinned_to_collector_evidence() {
    let e = entry_of("湖北商贸学院").expect("湖北商贸学院 条目缺失");
    assert!(
        opt_str(&e, "url").contains("jwxt.hbc.edu.cn"),
        "入口应为 jwxt.hbc.edu.cn"
    );
    assert_eq!(
        "zf_new",
        opt_str(&e, "type"),
        "应为 zf_new (kbList JSON 采集包实锤)"
    );
    assert_eq!(
        "hubeishangmaoxueyuan",
        opt_str(&e, "sortKeyFull"),
        "sortKeyFull 应为全拼"
    );
    assert!(
        aliases(&e).iter().any(|a| a == "hbc.edu.cn"),
        "至少含 hbc.edu.cn 别名"
    );
}

// 基线: ysu entry pinned to collector and replay evidence。
#[test]
fn ysu_entry_pinned_to_collector_and_replay_evidence() {
    let e = entry_of("燕山大学").expect("燕山大学 条目缺失");
    let url = opt_str(&e, "url");
    assert!(
        url.contains("cer.ysu.edu.cn/authserver/login"),
        "入口应为 cer.ysu.edu.cn 统一身份认证"
    );
    assert!(
        url.contains("yjsxt.ysu.edu.cn%2Fapi%2FcasLogin%2Fysu"),
        "service 应回调 yjsxt casLogin"
    );
    assert_eq!(
        "boya_pp",
        opt_str(&e, "type"),
        "应为 boya_pp (博雅研究生平台实锤)"
    );
    assert_eq!(
        "grad_supported",
        opt_str(&e, "status"),
        "应为 grad_supported (研究生入口)"
    );
}

// ---- 7. 实采包钉死 ----

// 基线: gdmu entry pinned to collector evidence。
#[test]
fn gdmu_entry_pinned_to_collector_evidence() {
    let e = entry_of("广东医科大学").expect("广东医科大学 条目缺失");
    assert!(
        opt_str(&e, "url").contains("jw.gdmu.edu.cn"),
        "广东医科大学 入口应为 jw.gdmu.edu.cn"
    );
    assert_eq!(
        "zf_new",
        opt_str(&e, "type"),
        "广东医科大学 应为 zf_new (zftal-ui-v5 + /kbcx/ 菜单实锤)"
    );
}

// 基线: gzhmu entry pinned to official qz evidence。
#[test]
fn gzhmu_entry_pinned_to_official_qz_evidence() {
    let e = entry_of("广州医科大学").expect("广州医科大学 条目缺失");
    assert!(
        opt_str(&e, "url").contains("/jsxsd"),
        "广州医科大学 入口应含 /jsxsd"
    );
    assert_eq!(
        "qz",
        opt_str(&e, "type"),
        "广州医科大学 应为 qz (官方通知'强智教务管理系统'+jsxsd 路径)"
    );
}

// ---- 7a. NBCC 协议改判+学生回传裁决钉死 ----

// 基线: nbcc entry pinned。
#[test]
fn nbcc_entry_pinned() {
    let hits: Vec<(String, Value)> = entries()
        .into_iter()
        .filter(|(_, o)| opt_str(o, "catalogId") == "moe:4133012645")
        .collect();
    assert_eq!(
        1,
        hits.len(),
        "catalogId moe:4133012645 必须唯一定位 NBCC 条目"
    );
    let e = &hits[0].1;
    assert_eq!("宁波城市职业技术学院", opt_str(e, "name"), "校名对位");
    assert_eq!(
        "classic_eams",
        opt_str(e, "type"),
        "应为 classic_eams (TaskActivity 指纹+Dart 参数体双源实锤)"
    );
    assert!(
        e.get("enableFetch")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        "enableFetch 必须为 true (形态B 抓取链开关)"
    );
    assert_eq!(
        "supported",
        opt_str(e, "status"),
        "status 已 verify (2026-10-26 实测 146 门课导入成功)"
    );
    assert_eq!(
        "https://webvpn.nbcc.edu.cn/login",
        opt_str(e, "url"),
        "url 裁决已定: 钉死 Q1 门户 /login"
    );
}

// ---- 7b. 南开大学 classic_eams 形态B 开闸钉死 ----

// 基线: nankai entry pinned。
#[test]
fn nankai_entry_pinned() {
    let hits: Vec<(String, Value)> = entries()
        .into_iter()
        .filter(|(_, o)| opt_str(o, "catalogId") == "N_南开大学")
        .collect();
    assert_eq!(1, hits.len(), "catalogId N_南开大学 必须唯一定位南开条目");
    let e = &hits[0].1;
    assert_eq!("南开大学", opt_str(e, "name"), "校名对位");
    assert_eq!(
        "classic_eams",
        opt_str(e, "type"),
        "应为 classic_eams (三源端点共识+TaskActivity 同族互证)"
    );
    assert_eq!(
        "supported",
        opt_str(e, "status"),
        "status 显式钉 supported (真机回传裁决)"
    );
    assert!(
        e.get("enableFetch")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        "enableFetch 必须为 true (形态B 抓取链开关)"
    );
    assert_eq!(
        "https://eamis.nankai.edu.cn/",
        opt_str(e, "url"),
        "url 钉死 eamis 根"
    );
}

// ---- 8. UCAS 入口钉死 ----

// 基线: UCAS entry URL must point at SEP auth gateway (not xkgo schedule)。
#[test]
fn ucas_entry_url_points_at_sep_auth_gateway() {
    let e = entry_of("中国科学院大学").expect("中国科学院大学 条目缺失");
    let url = opt_str(&e, "url");
    assert!(
        url.starts_with("https://sep.ucas.ac.cn/"),
        "UCAS 入口应指向 SEP 门户根: {url}"
    );
    assert!(
        !url.contains("xkgo.ucas.ac.cn"),
        "UCAS 入口禁指向 xkgo 课表 URL: {url}"
    );
}
