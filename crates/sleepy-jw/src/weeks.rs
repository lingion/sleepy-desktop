//! Week-set union and run splitting. Kotlin parity: JwCourseWeeks.kt +
//! JwUcasParser.splitWeekRuns (b356e2349). Insertion order of identical
//! arrangement groups is behavior (linkedMapOf), so IndexMap is mandatory.

use std::collections::BTreeSet;

use indexmap::IndexMap;

use crate::course::Course;

pub const TYPE_DEFAULT: i32 = 0;
pub const TYPE_ODD: i32 = 1;
pub const TYPE_EVEN: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeekRun {
    pub start_week: i32,
    pub end_week: i32,
    pub course_type: i32,
}

/// 任意周次集合 → 可表示周次段。步长 1 → 每周段; 步长 2 → 单/双周段;
/// 步长切换处断开, 缺口 > 2 也断开。单元素段 → 每周。
pub fn split_week_runs(weeks: &[i32]) -> Vec<WeekRun> {
    let sorted: Vec<i32> = {
        let set: BTreeSet<i32> = weeks.iter().copied().filter(|w| *w > 0).collect();
        set.into_iter().collect()
    };
    if sorted.is_empty() {
        return Vec::new();
    }
    let mut runs: Vec<WeekRun> = Vec::new();
    let mut run_start = 0i32;
    let mut prev = 0i32;
    let mut step = 0i32; // 0=未定, 1=每周, 2=单/双周
    let flush = |runs: &mut Vec<WeekRun>, run_start: i32, prev: i32, step: i32| {
        if run_start == 0 {
            return;
        }
        let course_type = if step == 2 {
            if run_start % 2 == 1 {
                TYPE_ODD
            } else {
                TYPE_EVEN
            }
        } else {
            TYPE_DEFAULT
        };
        runs.push(WeekRun {
            start_week: run_start,
            end_week: prev,
            course_type,
        });
    };
    for w in sorted {
        if run_start == 0 {
            run_start = w;
            prev = w;
            step = 0;
        } else if w == prev + 1 && step != 2 {
            prev = w;
            step = 1;
        } else if w == prev + 2 && step != 1 {
            prev = w;
            step = 2;
        } else {
            flush(&mut runs, run_start, prev, step);
            run_start = w;
            prev = w;
            step = 0;
        }
    }
    flush(&mut runs, run_start, prev, step);
    runs
}

/// Union only identical arrangements; different teachers, rooms, periods or
/// times remain distinct. Group key zeroes weeks and type, like Kotlin's
/// course.copy(startWeek = 1, endWeek = 1, type = 0).
pub fn merge_course_weeks(courses: &[Course]) -> Vec<Course> {
    #[derive(PartialEq, Eq, Hash, Clone)]
    struct Key {
        name: String,
        room: String,
        teacher: String,
        day: i32,
        start_node: i32,
        end_node: i32,
        start_time: String,
        end_time: String,
        credit_bits: u32,
        note: String,
    }
    let mut groups: IndexMap<Key, BTreeSet<i32>> = IndexMap::new();
    let mut templates: IndexMap<Key, Course> = IndexMap::new();
    for course in courses {
        if !(1..=366).contains(&course.start_week)
            || !(course.start_week..=366).contains(&course.end_week)
            || !(0..=2).contains(&course.course_type)
        {
            continue;
        }
        let key = Key {
            name: course.name.clone(),
            room: course.room.clone(),
            teacher: course.teacher.clone(),
            day: course.day,
            start_node: course.start_node,
            end_node: course.end_node,
            start_time: course.start_time.clone(),
            end_time: course.end_time.clone(),
            credit_bits: course.credit.to_bits(),
            note: course.note.clone(),
        };
        let weeks = groups.entry(key.clone()).or_default();
        for w in course.start_week..=course.end_week {
            if course.course_type == 0 || w % 2 == course.course_type % 2 {
                weeks.insert(w);
            }
        }
        templates.entry(key).or_insert_with(|| course.clone());
    }
    let mut out = Vec::new();
    for (key, weeks) in groups {
        let template = &templates[&key];
        let list: Vec<i32> = weeks.into_iter().collect();
        for run in split_week_runs(&list) {
            out.push(Course {
                start_week: run.start_week,
                end_week: run.end_week,
                course_type: run.course_type,
                ..template.clone()
            });
        }
    }
    out
}
