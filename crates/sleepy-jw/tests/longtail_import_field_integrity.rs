//! ImportFieldIntegrity 携带面(brief 增补第 1 条): JwJzParser CourseFormTable 的
//! 节次备注 note 全链存活 —— generate → 草稿 codec 往返 → to_course_entities。
//! 基线 JwImportFieldIntegrityTest.kt(b356e2349)第 2 例
//! "course form section remark survives draft and entity mapping";
//! ViewModel 外壳属宿主面, 实体映射函数 to_course_entities 在本仓直接消费。
//! 归属链: jw-3 记档 → jw-4 移交 → sg-bridge 批 grep 确认 → jw-5 落地。

use sleepy_jw::catalog::School;
use sleepy_jw::draft::{to_course_entities, JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::parsers::jz;

#[test]
fn course_form_section_remark_survives_draft_and_entity_mapping() {
    let html = "<table class=\"CourseFormTable\"><tr><th>星期一</th></tr><tr>\
                <td rowspan=\"1\"><div>&nbsp;实验<br>1-2周<br>(第3-4节)(分组教学)<br>甲<br>A101</div></td>\
                </tr></table>";
    let courses = jz::generate(html);
    assert_eq!(1, courses.len(), "CourseFormTable 单格应解析出一门课");
    assert_eq!("分组教学", courses[0].note);
    assert_eq!("实验", courses[0].name);
    assert_eq!("甲", courses[0].teacher);
    assert_eq!("A101", courses[0].room);
    assert_eq!(
        (1, 3, 4),
        (courses[0].day, courses[0].start_node, courses[0].end_node)
    );
    assert_eq!((1, 2), (courses[0].start_week, courses[0].end_week));

    let snapshot = JwImportDraftSnapshot {
        school: School {
            sort_key: "T".into(),
            name: "字段回归".into(),
            ty: Some("jz".into()),
            ..Default::default()
        },
        courses: courses.clone(),
        ..Default::default()
    };
    let restored = JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot)).unwrap();
    assert_eq!(courses, restored.courses);
    assert_eq!("分组教学", restored.courses[0].note);

    // 基线 entities(): codec 往返后 toCourseEntities(…, 3L, "#FF123456")。
    let entities = to_course_entities(&restored.courses, 3, "#FF123456").unwrap();
    assert_eq!(1, entities.len());
    let entity = &entities[0];
    assert_eq!("分组教学", entity.note);
    assert_eq!("实验", entity.course_name);
    assert_eq!("甲", entity.teacher);
    assert_eq!("A101", entity.room);
    assert_eq!(1, entity.day);
    assert_eq!(3, entity.start_node);
    assert_eq!(2, entity.step);
    assert_eq!((1, 2), (entity.start_week, entity.end_week));
    assert_eq!(3, entity.table_id);
    assert_eq!("#FF123456", entity.color);
}
