//! jw-shsmu-rebase 批: 确认页「修改开学日期 → 按日期采集课程平移」接线,
//! 对位 `JwImportActivity.kt:894-896`(起始日期下方提示行)与 `:969-979`
//! (确认时先 `rebase(courses, origin, 确认页填的开始日期)` 再导入)。
//!
//! 平移算法唯一真源是 `sleepy_jw::calendar::shsmu::rebase`(在
//! `sleepy_jw::course::Course` 上工作); 本文件只补平移之后紧接的
//! `toCourseEntities`(:969-979 同一调用序, 已在
//! `sleepy_jw::draft::to_course_entities` 落地)那一步转换, 把平移后的
//! 原始课程重新转换成 `sleepy_core::model::Course`——`ImportPreview`
//! 里的 `parse_result.courses` 是转换后的实体, `shsmu::rebase` 不认识
//! 这个类型, 不能直接套在它上面, 必须回到转换前的原始课程重算。

use sleepy_jw::course::Course as JwCourse;

/// 确认页「按日期采集且已绑定第一周」快照: 原始(未平移、未转换成
/// `sleepy_core::model::Course`)jw 课程与绑定起点(`yyyy-MM-dd`, 已对齐
/// 周一)。`ingest_jw_login_parsed` 落地后写入这份快照; 进入其他任何导入、
/// 取消导入、导入完成都要清掉。确认页每次点确认都从这份原始快照重算
/// 平移, 不会在 `self.import_preview` 已经平移过的课程上再平移一次
/// (连续点两次确认结果相同)。
#[derive(Debug, Clone, PartialEq)]
pub struct JwDatedRebaseState {
    pub origin: String,
    pub courses: Vec<JwCourse>,
}

/// 平移 + 重新装配成课程实体(对位 :969-979 `rebase` 紧接 `toCourseEntities`
/// 同一调用序)。两步出错都原样透传文案, 调用方写进 `confirm_error`、
/// 不导入, 课程不变。
pub fn rebase_dated_courses(
    courses: &[JwCourse],
    old_origin: &str,
    new_first_week_date: &str,
    table_id: i64,
    default_color: &str,
) -> Result<Vec<sleepy_core::model::Course>, String> {
    let rebased = sleepy_jw::calendar::shsmu::rebase(courses, old_origin, new_first_week_date)?;
    sleepy_jw::draft::to_course_entities(&rebased, table_id, default_color)
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLOR: &str = "#FF6750A4";

    fn course(day: i32, week: i32) -> JwCourse {
        JwCourse::new("课", "教1-101", "", day, 1, 2, week, week)
    }

    #[test]
    fn earlier_first_week_shifts_every_course_later() {
        // 原起点 2026-10-12(周一); 确认页改填 2026-10-05(早一周) → 所有
        // 课程周次 +1(:969-979 `ChronoUnit.WEEKS.between(next, old)` 同向)。
        let courses = vec![course(1, 3), course(3, 5)];
        let out = rebase_dated_courses(&courses, "2026-10-12", "2026-10-05", 0, COLOR).unwrap();
        assert_eq!(
            out.iter().map(|c| c.start_week).collect::<Vec<_>>(),
            vec![4, 6]
        );
        assert_eq!(
            out.iter().map(|c| c.end_week).collect::<Vec<_>>(),
            vec![4, 6]
        );
    }

    #[test]
    fn same_first_week_leaves_weeks_unchanged() {
        let courses = vec![course(1, 3)];
        let out = rebase_dated_courses(&courses, "2026-10-12", "2026-10-12", 0, COLOR).unwrap();
        assert_eq!(out[0].start_week, 3);
        assert_eq!(out[0].end_week, 3);
    }

    #[test]
    fn later_first_week_past_first_course_errors_without_changing_input() {
        let courses = vec![course(1, 1)];
        let before = courses.clone();
        let err = rebase_dated_courses(&courses, "2026-10-12", "2026-11-02", 0, COLOR);
        assert!(err.is_err());
        // 失败不改调用方传入的原始课程(调用方据此决定沿用旧快照)。
        assert_eq!(courses, before);
    }

    #[test]
    fn repeated_confirm_from_the_same_snapshot_is_idempotent() {
        let courses = vec![course(1, 3), course(5, 7)];
        let first = rebase_dated_courses(&courses, "2026-10-12", "2026-10-05", 0, COLOR).unwrap();
        let second = rebase_dated_courses(&courses, "2026-10-12", "2026-10-05", 0, COLOR).unwrap();
        assert_eq!(
            first
                .iter()
                .map(|c| (c.start_week, c.end_week))
                .collect::<Vec<_>>(),
            second
                .iter()
                .map(|c| (c.start_week, c.end_week))
                .collect::<Vec<_>>()
        );
    }
}
