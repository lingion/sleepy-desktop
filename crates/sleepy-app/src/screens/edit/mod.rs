//! 课程编辑域(course-edit 批): AddCourseScreen / OccurrenceEditor / FloatOccurrenceHandler
//! 纯逻辑与状态机直译。真源 task-course-edit-brief.md; 行号一律冻结基线 b356e2349。
//! 本层禁 GUI/GPU, 全部纯内存可测; 绘制面消费 render/edit_paint.rs。

pub mod color_picker;
pub mod course_editor;
pub mod course_occurrence;
pub mod float_occurrence;
pub mod meeting_block;
pub mod occurrence_editor;
pub mod row_key_differ;
pub mod same_name;
pub mod save_dialogs;
pub mod validation;
