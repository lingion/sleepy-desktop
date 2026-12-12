//! 教务导入管线纯逻辑层(Android v1.1.0 b356e2349 对位移植)。
//! CourseImportPolicy / NewTableImport / ImportSheet 预览与落库决策 /
//! TimeTableUtils 与 SmartPeriodConfig 的导入侧缺口。Room/Compose 对位为
//! trait 注入与纯决策函数。

pub mod import_policy;
pub mod new_table;
pub mod periods;
pub mod preview;
pub mod selection;
pub mod smart_config;
pub mod update;
