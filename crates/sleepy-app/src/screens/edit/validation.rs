//! 课程编辑批: AddCourseScreen 校验与边缘槽位暂存段直译(b356e2349)。
//! PendingEdgeInsert(:121-128) / EdgeSlotEdit(:132-136) / effectiveTimeJson fold(:315-323)
//! / validateCourseDraft(:1242-1300) / parseHm(:1302-1306) / minutesBetween(:1309-1313)。
//! Context.getString 折算为 render::strings::resolve_string + 位置占位填充。
//! 上游单点(只读消费): parse_time_slot_rows/max_standard_node/insert_edge_node/update_edge_node_times。

use chrono::NaiveTime;
use sleepy_core::format::{kotlin_is_blank, kotlin_trim};
use sleepy_core::time_table::{
    insert_edge_node, max_standard_node, parse_time_slot_rows, update_edge_node_times, EdgeClass,
};

use crate::render::strings::resolve_string;
use crate::screens::edit::meeting_block::MeetingBlockDraft;

/// PendingEdgeInsert(:121-128): 新建槽位暂存, 落库前不污染 timeJson。
#[derive(Debug, Clone, PartialEq)]
pub struct PendingEdgeInsert {
    pub edge_class: EdgeClass,
    pub node: i32,
    pub start: String,
    pub end: String,
    pub owner_block_id: i32,
}

/// EdgeSlotEdit(:132-136): 已有槽位默认时间编辑暂存。
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeSlotEdit {
    pub node: i32,
    pub start: String,
    pub end: String,
}

/// effectiveTimeJson(:315-323): 课表 timeJson + 暂存新建槽位 + 槽位时间编辑。
pub fn effective_time_json(
    base: &str,
    inserts: &[PendingEdgeInsert],
    edits: &[EdgeSlotEdit],
) -> String {
    let mut json = base.to_string();
    for ins in inserts {
        json = insert_edge_node(&json, ins.edge_class, &ins.start, &ins.end);
    }
    for edit in edits {
        json = update_edge_node_times(&json, edit.node, &edit.start, &edit.end);
    }
    json
}

/// ValidationIssue(:232-235): blockId=null 表示全局问题。
#[derive(Debug, Clone, PartialEq)]
pub struct ValidationIssue {
    pub block_id: Option<i32>,
    pub message: String,
}

/// java String.format 位置占位填充(%1$s/%1$d..), 按参数序替换。
fn fmt(key: &str, args: &[&str]) -> String {
    let mut s = resolve_string(key);
    for (i, arg) in args.iter().enumerate() {
        let n = i + 1;
        s = s
            .replace(&format!("%{n}$s"), arg)
            .replace(&format!("%{n}$d"), arg);
    }
    s
}

/// parseHm(:1302-1306): LocalTime.parse(trim) 失败 → None。
/// java.time.LocalTime.parse 严格两位补零(HH:mm / HH:mm:ss), chrono %H:%M 会收
/// 单位小时, 故先按定宽格式校验再解析, 与基线拒绝口径一致。
pub fn parse_hm(value: &str) -> Option<NaiveTime> {
    let v = kotlin_trim(value);
    let strict_hm = |s: &str| -> bool {
        let b = s.as_bytes();
        s.len() == 5
            && b[2] == b':'
            && b[0].is_ascii_digit()
            && b[1].is_ascii_digit()
            && b[3].is_ascii_digit()
            && b[4].is_ascii_digit()
    };
    let strict_hms = |s: &str| -> bool {
        let b = s.as_bytes();
        s.len() == 8
            && b[2] == b':'
            && b[5] == b':'
            && b[..2].iter().all(u8::is_ascii_digit)
            && b[3..5].iter().all(u8::is_ascii_digit)
            && b[6..8].iter().all(u8::is_ascii_digit)
    };
    if strict_hms(v) {
        NaiveTime::parse_from_str(v, "%H:%M:%S").ok()
    } else if strict_hm(v) {
        NaiveTime::parse_from_str(v, "%H:%M").ok()
    } else {
        None
    }
}

/// minutesBetween(:1309-1313): 起止分钟差, 解析失败 → None。
pub fn minutes_between(start: &str, end: &str) -> Option<i32> {
    use chrono::Timelike;
    let s = parse_hm(start)?;
    let e = parse_hm(end)?;
    Some((e.hour() * 60 + e.minute()) as i32 - (s.hour() * 60 + s.minute()) as i32)
}

/// validateCourseDraft(:1242-1300): 保存前校验, 返回问题列表(空 = 可保存)。
/// 重叠冲突不在此报, 由保存流程按实际日期确认。
pub fn validate_course_draft(
    course_name: &str,
    blocks: &[MeetingBlockDraft],
    start_week: i32,
    end_week: i32,
    time_json: &str,
) -> Vec<ValidationIssue> {
    let mut issues: Vec<ValidationIssue> = Vec::new();
    if kotlin_is_blank(course_name) {
        issues.push(ValidationIssue {
            block_id: None,
            message: resolve_string("course_name_empty"),
        });
    }
    if start_week <= 0 || end_week <= 0 {
        issues.push(ValidationIssue {
            block_id: None,
            message: resolve_string("week_must_be_positive"),
        });
    }
    let rows = parse_time_slot_rows(time_json);
    let max_std = max_standard_node(time_json);

    for (index, block) in blocks.iter().enumerate() {
        let n = (index + 1).to_string();
        let bid = Some(block.id);
        if block.days.is_empty() {
            issues.push(ValidationIssue {
                block_id: bid,
                message: fmt("slot_at_least_one_day", &[&n]),
            });
        }
        if block.start_week > block.end_week {
            issues.push(ValidationIssue {
                block_id: bid,
                message: fmt("slot_week_order", &[&n]),
            });
        }
        if block.week_type == 3 && block.selected_weeks.is_empty() {
            issues.push(ValidationIssue {
                block_id: bid,
                message: fmt("slot_weeks_required", &[&n]),
            });
        }
        if block.is_irregular_node {
            let row = rows
                .iter()
                .find(|r| r.node == block.selected_edge_node && r.edge_class.is_some());
            if row.is_none() {
                issues.push(ValidationIssue {
                    block_id: bid,
                    message: fmt("irregular_node_required", &[&n]),
                });
            }
        } else {
            if block.start_node < 1 {
                issues.push(ValidationIssue {
                    block_id: bid,
                    message: fmt("slot_start_node_positive", &[&n]),
                });
            }
            if block.step <= 0 {
                issues.push(ValidationIssue {
                    block_id: bid,
                    message: fmt("slot_step_positive", &[&n]),
                });
            }
            let end_node = block.start_node + block.step - 1;
            if end_node > max_std {
                issues.push(ValidationIssue {
                    block_id: bid,
                    message: fmt(
                        "slot_step_exceeds_max",
                        &[
                            &n,
                            &block.start_node.to_string(),
                            &end_node.to_string(),
                            &max_std.to_string(),
                        ],
                    ),
                });
            }
        }
        if block.is_irregular_time {
            let start = parse_hm(&block.start_time);
            let end = parse_hm(&block.end_time);
            match (start, end) {
                (Some(s), Some(e)) => {
                    if !(s < e) {
                        issues.push(ValidationIssue {
                            block_id: bid,
                            message: resolve_string("irregular_time_order"),
                        });
                    }
                }
                _ => {
                    issues.push(ValidationIssue {
                        block_id: bid,
                        message: resolve_string("irregular_time_format"),
                    });
                }
            }
        }
    }
    issues
}
