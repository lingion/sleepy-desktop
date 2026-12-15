//! 往返 property(core-3 brief TDD 第 5 项): 导出 → 解析 → 再导出字节一致, 含 crc32。
//! 确定性 LCG 生成语料(种子固定, 无随机依赖); 覆盖别名/fixedDate/显式周集/ownTime/
//! P 区块/来源元数据/增补平面字符(UTF-16 排序分支)。
//!
//! 契约口径(与安卓算法逐字对齐后核出):
//! - 任意实体输入的 groupId 在首次 parse 时按 token/课名重新规范化, 首导出行序可能与
//!   二导出不同(安卓同样如此)。因此字节恒等式锁在规范化文档上:
//!   E(P(E(P(X)))) == E(P(X)), 且对已规范化输入 E(P(E)) == E, 整串含 z|chk=crc32。
//! - 多 token(≥2 个显式分组)时 token 按行序重编号, 行序按 uuid(table|token) 排序,
//!   u1>u2 时出现安卓同构的二周期(E3==E1, E2!=E1); 单独按预测锁死, 见 parity 测试。
//! - 语料名字不重复(无 token 路径), 保证规范化后恒等; token 路径由定向测试覆盖。
//!
//! 红绿验证: UTF-16 排序锚曾以 UTF-8 字节序变异体跑红(高 U+9AD8 与 😀 U+1F600 次序相反),
//! 恢复 kotlin_string_cmp 后绿; 详见 task-core-3-report.md。

use sleepy_core::format::native::AUTO_COLOR;
use sleepy_core::format::native_exporter::{export_file, PeriodTableExport};
use sleepy_core::format::native_parser::{parse, ParseResult};
use sleepy_core::model::Course;
use sleepy_core::time_table::DEFAULT_TIME_JSON;

/// 确定性 LCG(Numerical Recipes 参数), 语料可复现。
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[(self.next() as usize) % xs.len()]
    }
    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.next() as i32) % (hi - lo + 1)
    }
}

const NAME_POOL: &[&str] = &[
    "高等数学A",
    "大学英语",
    "数据结构",
    "体育",
    "物理实验",
    "Java实战",
    "电磁场",
    "影视鉴赏",
    "😀 Emoji 课",
    "𠮷野家实操",
    "A|B竖线课",
    "带\"引号课",
    "C:\\fs\\路径课",
    "多行\n备注课",
];
const TEXT_POOL: &[&str] = &[
    "",
    "张三",
    "A101",
    "带\\反斜杠",
    "A|B候选",
    "<frameset",
    "{花括号",
    "(圆括号",
    "制表\t符",
    "数据库",
    "Física",
];
const COLOR_POOL: &[&str] = &[
    AUTO_COLOR,
    "#FFEADDFF",
    "#FFF2C4DE",
    "#FF388E3C",
    "#80388E3C",
    "#f2c4de",
];
const SOURCE_POOL: &[&str] = &[
    "",
    "{\"url\":\"https://x.example/a?b=ｃ\"}",
    "{\"s\":\"ｙ全角\"}",
];

fn make_courses(rng: &mut Lcg, n: usize) -> Vec<Course> {
    // 名字无放回抽样 → 无同名多行 → 无 token 路径(规范化后字节恒等的前提)
    let mut idx: Vec<usize> = (0..NAME_POOL.len()).collect();
    let mut chosen = Vec::new();
    for _ in 0..n {
        let at = (rng.next() as usize) % idx.len();
        chosen.push(idx.remove(at));
    }
    chosen
        .into_iter()
        .map(|ni| {
            let name = NAME_POOL[ni].to_string();
            let start_node = rng.range(1, 10);
            let step = rng.range(1, 2);
            let start_week = rng.range(1, 20);
            let end_week = start_week + rng.range(0, 16);
            let week_type = *rng.pick(&[0, 1, 2, 3]);
            let selected = if week_type == 3 && rng.next().is_multiple_of(2) {
                let mut weeks: Vec<i32> = (start_week..=end_week)
                    .filter(|_| rng.next().is_multiple_of(3))
                    .collect();
                if weeks.is_empty() {
                    weeks.push(start_week);
                }
                sleepy_core::model::encode_selected_weeks(&weeks)
            } else {
                String::new()
            };
            let own_time = rng.next().is_multiple_of(3);
            let alias = rng
                .pick(&["", "别名", "A|B\\C组", "  ", "微积分"])
                .to_string();
            let fixed_date = if rng.next().is_multiple_of(4) {
                Some(format!(
                    "2026-{:02}-{:02}",
                    rng.range(1, 12),
                    rng.range(1, 28)
                ))
            } else {
                None
            };
            Course {
                group_id: format!("g{}", ni % 4 + 1),
                table_id: 1,
                course_name: name,
                teacher: rng.pick(TEXT_POOL).to_string(),
                room: rng.pick(TEXT_POOL).to_string(),
                note: rng.pick(TEXT_POOL).to_string(),
                alias,
                day: rng.range(1, 7),
                start_node,
                step,
                start_week,
                end_week,
                week_type,
                color: rng.pick(COLOR_POOL).to_string(),
                own_time,
                start_time: if own_time {
                    "19:00".into()
                } else {
                    String::new()
                },
                end_time: if own_time {
                    "21:30".into()
                } else {
                    String::new()
                },
                fixed_date,
                selected_weeks: selected,
                ..Course::default()
            }
        })
        .collect()
}

fn reexport(r: &ParseResult) -> String {
    let period = r.period_table.as_ref().map(|pt| PeriodTableExport {
        id: pt.source_id,
        name: pt.name.clone(),
        nodes_per_day: pt.nodes_per_day,
        time_json: pt.time_json.clone(),
    });
    export_file(
        &r.table_name,
        &r.start_date,
        r.max_week,
        r.nodes_per_day,
        &r.time_json,
        &r.courses,
        period.as_ref(),
        &r.import_source_json,
        &r.jw_school_source_json,
    )
}

fn parse_clean(doc: &str) -> ParseResult {
    let r = parse(doc, 1, AUTO_COLOR).unwrap_or_else(|e| panic!("reparse failed: {e}\ndoc={doc}"));
    assert!(
        r.warnings.is_empty(),
        "warnings={:?}\ndoc={doc}",
        r.warnings
    );
    assert!(
        r.dropped_lines.is_empty(),
        "dropped={:?}\ndoc={doc}",
        r.dropped_lines
    );
    r
}

#[test]
fn roundtrip_property_generated_corpus() {
    let mut rng = Lcg(20261212);
    for case in 0..300 {
        let courses = make_courses(&mut rng, (case % 7) + 1);
        let reach = courses
            .iter()
            .map(|c| c.start_node + c.step - 1)
            .max()
            .unwrap_or(0);
        let nodes_per_day = rng.range(12, 30).max(reach);
        let time_json = match case % 3 {
            0 => "",
            1 => DEFAULT_TIME_JSON,
            _ => {
                r#"[{"node":1,"start":"08:30","end":"09:15"},{"node":9,"start":"19:00","end":"19:45"}]"#
            }
        };
        let period = if case % 5 == 0 {
            Some(PeriodTableExport {
                id: 9,
                name: "共享作息".into(),
                nodes_per_day: 12,
                time_json: if case % 2 == 0 {
                    DEFAULT_TIME_JSON.into()
                } else {
                    r#"[{"node":1,"start":"09:00","end":"09:45"}]"#.into()
                },
            })
        } else {
            None
        };
        let table = *rng.pick(&["测试表", "t", "软件工程2026春", "带|竖线表", "😀表"]);
        let source = *rng.pick(SOURCE_POOL);
        let jw = *rng.pick(SOURCE_POOL);
        let e1 = export_file(
            table,
            "2026-03-02",
            rng.range(1, 60),
            nodes_per_day,
            time_json,
            &courses,
            period.as_ref(),
            source,
            jw,
        );
        // 规范化一次后锁字节恒等(含 crc32): E(P(E(P(X)))) == E(P(X))
        let p1 = parse_clean(&e1);
        let e2 = reexport(&p1);
        let p2 = parse_clean(&e2);
        let e3 = reexport(&p2);
        assert_eq!(e2, e3, "case {case}: 规范化后字节级往返不一致(含 crc32)");
        // 已规范化输入满足 brief 字面恒等式: E(P(E)) == E
        let p2b = parse_clean(&e2);
        assert_eq!(e2, reexport(&p2b), "case {case}: 规范化输入 E(P(E)) != E");
        // 字段保真: 课程数与逐课身份字段不变(首导出行序可与规范化行序不同, 按唯一课名对齐)
        assert_eq!(p1.courses.len(), p2.courses.len(), "case {case}");
        let mut a_list: Vec<&Course> = p1.courses.iter().collect();
        let mut b_list: Vec<&Course> = p2.courses.iter().collect();
        a_list.sort_by(|x, y| x.course_name.cmp(&y.course_name));
        b_list.sort_by(|x, y| x.course_name.cmp(&y.course_name));
        for (a, b) in a_list.iter().zip(b_list.iter()) {
            assert_eq!(
                (
                    a.course_name.as_str(),
                    a.day,
                    a.start_node,
                    a.step,
                    a.start_week,
                    a.end_week,
                    a.week_type
                ),
                (
                    b.course_name.as_str(),
                    b.day,
                    b.start_node,
                    b.step,
                    b.start_week,
                    b.end_week,
                    b.week_type
                ),
                "case {case} 字段漂移"
            );
        }
    }
}

/// 定向锚: 增补平面(U+1F600)与 BMP 私用/兼容区(U+FB00 ﬀ)的 UTF-16 排序分歧。
/// UTF-16: 😀 首单元 0xD83D < ﬀ 0xFB00 → 😀 在前; UTF-8 字节序: ﬀ(EF AC 80) < 😀(F0..) → ﬀ 在前。
/// 同组异名 → 无 token, 行序完全由 courseName 次序键决定, 直接锁导出行顺序。
#[test]
fn supplementary_plane_utf16_ordering_anchor() {
    let mk = |name: &str| Course {
        group_id: "gz".into(),
        table_id: 1,
        course_name: name.to_string(),
        day: 1,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        color: AUTO_COLOR.to_string(),
        ..Course::default()
    };
    let out = export_file(
        "排序表",
        "2026-03-02",
        20,
        12,
        "",
        &[mk("ﬀ课"), mk("😀课")],
        None,
        "",
        "",
    );
    let lines: Vec<&str> = out.lines().filter(|l| l.starts_with('C')).collect();
    assert_eq!(2, lines.len());
    assert!(
        lines[0].starts_with("C😀课"),
        "UTF-16 序: 😀(0xD83D) 必须在 ﬀ(0xFB00) 前: {lines:?}"
    );
    assert!(lines[1].starts_with("Cﬀ课"));
    // 规范化后整串字节恒等(含 crc32)
    let p1 = parse_clean(&out);
    let e2 = reexport(&p1);
    let p2 = parse_clean(&e2);
    assert_eq!(e2, reexport(&p2));
}

/// 安卓 byteLevel_roundTrip 的加强版: 规范化文档连 z|chk 行一起比(brief 要求含 crc32 字节一致)。
#[test]
fn byte_level_roundtrip_including_crc() {
    let courses = vec![
        Course {
            group_id: "g1".into(),
            table_id: 1,
            course_name: "高数".into(),
            teacher: "张三".into(),
            room: "A101".into(),
            day: 1,
            start_node: 1,
            step: 2,
            start_week: 1,
            end_week: 16,
            week_type: 0,
            color: "#FFEADDFF".into(),
            ..Course::default()
        },
        Course {
            group_id: "g2".into(),
            table_id: 1,
            course_name: "英语".into(),
            teacher: "李四".into(),
            room: "C301".into(),
            day: 2,
            start_node: 3,
            step: 2,
            start_week: 1,
            end_week: 15,
            week_type: 1,
            color: AUTO_COLOR.into(),
            ..Course::default()
        },
    ];
    let e1 = export_file(
        "测试表",
        "2026-03-02",
        20,
        12,
        DEFAULT_TIME_JSON,
        &courses,
        None,
        "",
        "",
    );
    let p1 = parse_clean(&e1);
    let e2 = reexport(&p1);
    let p2 = parse_clean(&e2);
    let e3 = reexport(&p2);
    assert_eq!(e2, e3, "含 crc32 的整串字节恒等");
    assert!(e2.contains("z|chk=crc32:"));
}

/// 同名异组多 token 的安卓同构行为锁: token 按行序重编号, 行序按 uuid(table|token) 排序。
/// u1<u2 → 稳定恒等; u1>u2 → 二周期(E3==E1 且 E2!=E1)。用运行时探针选表名, 不硬编码 uuid。
#[test]
fn same_name_multi_group_token_order_parity() {
    let probe = |table: &str, token: &str| -> String {
        let doc = format!("#sleepy-v1\nT{table}|2026-03-02|20|12\nC探针|1|1-2|1-16||||||{token}");
        parse_clean(&doc).courses[0].group_id.clone()
    };
    let candidates = [
        "t",
        "测试表",
        "软件工程2026春",
        "排序表",
        "甲",
        "乙",
        "丙",
        "丁",
    ];
    let stable_table = candidates
        .iter()
        .find(|t| probe(t, "1") < probe(t, "2"))
        .expect("应存在 u1<u2 表名");
    let cycle_table = candidates
        .iter()
        .find(|t| probe(t, "1") > probe(t, "2"))
        .expect("应存在 u1>u2 表名");

    let mk = |gid: &str, day: i32| Course {
        group_id: gid.into(),
        table_id: 1,
        course_name: "同名".into(),
        day,
        start_node: 1,
        step: 1,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        color: AUTO_COLOR.to_string(),
        ..Course::default()
    };
    let run = |table: &str| -> (String, String, String) {
        let e1 = export_file(
            table,
            "2026-03-02",
            20,
            12,
            "",
            &[mk("g1", 1), mk("g2", 2)],
            None,
            "",
            "",
        );
        let e2 = reexport(&parse_clean(&e1));
        let e3 = reexport(&parse_clean(&e2));
        (e1, e2, e3)
    };

    let (s1, s2, s3) = run(stable_table);
    assert_eq!(s1, s2, "u1<u2: 首导出即稳定(含 crc32)");
    assert_eq!(s2, s3);

    let (c1, c2, c3) = run(cycle_table);
    assert_ne!(c1, c2, "u1>u2: 二导出按 uuid 序翻转并重编 token(安卓同构)");
    assert_eq!(c1, c3, "u1>u2: 三导出回到首导出(二周期)");
    // 两种情形字段保真不变: 两条同名课异组不塌缩
    for doc in [&s1, &c1, &c2] {
        let r = parse_clean(doc);
        assert_eq!(2, r.courses.len());
        assert_ne!(r.courses[0].group_id, r.courses[1].group_id);
    }
}
