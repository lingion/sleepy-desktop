//! SmartPeriodConfig.kt(b356e2349, 180 行)1:1 移植: 智慧节次自动模式推导链。
//! derive → buildTimeJsonFromRows → parseTimeSlotRows 无损闭环(Ics28SmartPeriodBreakTest)。

use crate::time_table::TimeSlotRow;
use serde::{Deserialize, Serialize};

pub const LAST_MINUTE_OF_DAY: i32 = 23 * 60 + 59;
pub const MAX_PERIODS_PER_DAY: i32 = LAST_MINUTE_OF_DAY;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmartPeriodValidationError {
    StartTime,
    PeriodCount,
    Duration,
    ExceedsDay,
}

/// Break 模板(:144-154)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BreakOption {
    pub minutes: i32,
    #[serde(default)]
    pub is_long: bool,
    #[serde(default)]
    pub label: Option<String>,
}

impl BreakOption {
    /// displayLabel(:149-154): label 非空白优先, 否则 大课间/小课间 X 分钟。
    pub fn display_label(&self, _index: usize) -> String {
        if let Some(label) = &self.label {
            if !crate::format::kotlin_is_blank(label) {
                return label.clone();
            }
        }
        let prefix = if self.is_long {
            "大课间"
        } else {
            "小课间"
        };
        format!("{prefix} {} 分钟", self.minutes)
    }
}

/// DurationOption(:157-167)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DurationOption {
    pub minutes: i32,
    #[serde(default)]
    pub is_long: bool,
    #[serde(default)]
    pub label: Option<String>,
}

impl DurationOption {
    pub fn display_label(&self, _index: usize) -> String {
        if let Some(label) = &self.label {
            if !crate::format::kotlin_is_blank(label) {
                return label.clone();
            }
        }
        let prefix = if self.is_long {
            "长课时"
        } else {
            "短课时"
        };
        format!("{prefix} {} 分钟", self.minutes)
    }
}

fn default_start_time() -> String {
    "08:00".into()
}
fn default_period_minutes() -> i32 {
    45
}
fn default_total_periods() -> i32 {
    12
}

/// 智慧节次配置(:23-133)。第 i 节开始 = startTime + Σ之前节时长 + Σ之前课间。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartPeriodConfig {
    #[serde(default = "default_start_time")]
    pub start_time: String,
    #[serde(default = "default_period_minutes")]
    pub period_minutes: i32,
    #[serde(default = "default_total_periods")]
    pub total_periods: i32,
    #[serde(default)]
    pub breaks: Vec<BreakOption>,
    #[serde(default)]
    pub transition_assignments: Vec<Option<i32>>,
    #[serde(default)]
    pub durations: Vec<DurationOption>,
    #[serde(default)]
    pub period_assignments: Vec<Option<i32>>,
}

impl Default for SmartPeriodConfig {
    fn default() -> Self {
        Self {
            start_time: default_start_time(),
            period_minutes: default_period_minutes(),
            total_periods: default_total_periods(),
            breaks: Vec::new(),
            transition_assignments: Vec::new(),
            durations: Vec::new(),
            period_assignments: Vec::new(),
        }
    }
}

impl SmartPeriodConfig {
    /// startMinute(:124-127): 严格 "(?:[01]\d|2[0-3]):[0-5]\d"。
    fn start_minute(&self) -> Option<i32> {
        let s = self.start_time.as_bytes();
        if s.len() != 5 || s[2] != b':' {
            return None;
        }
        let hour_ok = (s[0] == b'0' || s[0] == b'1') && s[1].is_ascii_digit()
            || s[0] == b'2' && (b'0'..=b'3').contains(&s[1]);
        if !hour_ok || !(b'0'..=b'5').contains(&s[3]) || !s[4].is_ascii_digit() {
            return None;
        }
        Some(
            self.start_time[0..2].parse::<i32>().ok()? * 60
                + self.start_time[3..5].parse::<i32>().ok()?,
        )
    }

    /// effectivePeriodAssignments(:36-42): 长度 totalPeriods 钳 [0, MAX], 越界 → None。
    pub fn effective_period_assignments(&self) -> Vec<Option<i32>> {
        let n = self.total_periods.clamp(0, MAX_PERIODS_PER_DAY);
        let mut base: Vec<Option<i32>> = self
            .period_assignments
            .iter()
            .take(n as usize)
            .map(|v| v.filter(|&i| i >= 0 && (i as usize) < self.durations.len()))
            .collect();
        base.resize(n as usize, None);
        base
    }

    /// effectivePeriodMinutes(:45-49): 未分配用主课程时长。
    pub fn effective_period_minutes(&self) -> Vec<i32> {
        self.effective_period_assignments()
            .into_iter()
            .map(|index| match index {
                Some(i) if i >= 0 && (i as usize) < self.durations.len() => {
                    self.durations[i as usize].minutes
                }
                _ => self.period_minutes,
            })
            .collect()
    }

    /// effectiveAssignments(:56-62): 长度 max(0, totalPeriods-1), 越界 → None(0 分钟连续)。
    pub fn effective_assignments(&self) -> Vec<Option<i32>> {
        let n = (self.total_periods.clamp(0, MAX_PERIODS_PER_DAY) - 1).max(0);
        let mut base: Vec<Option<i32>> = self
            .transition_assignments
            .iter()
            .take(n as usize)
            .map(|v| v.filter(|&i| i >= 0 && (i as usize) < self.breaks.len()))
            .collect();
        base.resize(n as usize, None);
        base
    }

    /// effectiveTransitionMinutes(:68-75): null/越界 = 0 分钟。
    pub fn effective_transition_minutes(&self) -> Vec<i32> {
        self.effective_assignments()
            .into_iter()
            .map(|idx| match idx {
                Some(i) if i >= 0 && (i as usize) < self.breaks.len() => {
                    self.breaks[i as usize].minutes
                }
                _ => 0,
            })
            .collect()
    }

    /// validationError(:78-97): StartTime → PeriodCount → Duration → ExceedsDay;
    /// Long 累加防溢出, 越界分配在校验期即读原始 assignments。
    pub fn validation_error(&self) -> Option<SmartPeriodValidationError> {
        let Some(start) = self.start_minute() else {
            return Some(SmartPeriodValidationError::StartTime);
        };
        if !(1..=MAX_PERIODS_PER_DAY).contains(&self.total_periods) {
            return Some(SmartPeriodValidationError::PeriodCount);
        }
        if self.period_minutes < 1
            || self.durations.iter().any(|d| d.minutes < 1)
            || self.breaks.iter().any(|b| b.minutes < 0)
        {
            return Some(SmartPeriodValidationError::Duration);
        }
        let mut minute = start as i64;
        for index in 0..self.total_periods as usize {
            let duration = self
                .period_assignments
                .get(index)
                .and_then(|v| *v)
                .and_then(|i| {
                    if i >= 0 {
                        self.durations.get(i as usize)
                    } else {
                        None
                    }
                })
                .map(|d| d.minutes)
                .unwrap_or(self.period_minutes);
            minute += duration as i64;
            if minute > LAST_MINUTE_OF_DAY as i64 {
                return Some(SmartPeriodValidationError::ExceedsDay);
            }
            if index < self.total_periods as usize - 1 {
                minute += self
                    .transition_assignments
                    .get(index)
                    .and_then(|v| *v)
                    .and_then(|i| {
                        if i >= 0 {
                            self.breaks.get(i as usize)
                        } else {
                            None
                        }
                    })
                    .map(|b| b.minutes as i64)
                    .unwrap_or(0);
            }
        }
        None
    }

    /// derive(:100-122): 非法配置 → 空; 否则逐节递推(分钟滚动进位)。
    pub fn derive(&self) -> Vec<TimeSlotRow> {
        if self.validation_error().is_some() {
            return Vec::new();
        }
        let mut rows = Vec::new();
        let trans_mins = self.effective_transition_minutes();
        let period_mins = self.effective_period_minutes();
        let Some(first_minute) = self.start_minute() else {
            return Vec::new();
        };
        let mut cur_h = first_minute / 60;
        let mut cur_m = first_minute % 60;
        for i in 0..self.total_periods as usize {
            let start_str = format!("{cur_h:02}:{cur_m:02}");
            cur_m += period_mins[i];
            cur_h += cur_m / 60;
            cur_m %= 60;
            let end_str = format!("{cur_h:02}:{cur_m:02}");
            rows.push(TimeSlotRow {
                node: i as i32 + 1,
                start: start_str,
                end: end_str,
                edge_class: None,
            });
            if i < trans_mins.len() {
                cur_m += trans_mins[i];
                cur_h += cur_m / 60;
                cur_m %= 60;
            }
        }
        rows
    }
}

/// 删除一个 duration 分组后的分配重映射(:170-179):
/// 命中被删 → None; 大于被删索引 → 减 1; 其余原样。
pub fn remap_duration_assignments_after_deletion(
    assignments: &[Option<i32>],
    deleted_index: i32,
) -> Vec<Option<i32>> {
    assignments
        .iter()
        .map(|value| match *value {
            Some(v) if v == deleted_index => None,
            Some(v) if v > deleted_index => Some(v - 1),
            other => other,
        })
        .collect()
}
