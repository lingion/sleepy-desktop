//! SmartPeriodConfig.kt(智慧节次配置/derive/validation) +
//! TimeTableUtils.inferSmartPeriodConfig(:376-439) +
//! TimeSlotEditor.resolveAutoPeriodConfig(:93-116) 导入侧对位。

use std::sync::LazyLock;

use chrono::{NaiveTime, Timelike};
use fancy_regex::Regex;
use serde::{Deserialize, Serialize};

use sleepy_core::time_table::TimeSlotRow;

pub const LAST_MINUTE_OF_DAY: i32 = 23 * 60 + 59;
pub const MAX_PERIODS_PER_DAY: i32 = LAST_MINUTE_OF_DAY;

/// BreakOption(SmartPeriodConfig.kt:172-184)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BreakOption {
    pub minutes: i32,
    #[serde(default)]
    pub is_long: bool,
    #[serde(default)]
    pub label: Option<String>,
}

/// DurationOption(:186-198)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DurationOption {
    pub minutes: i32,
    #[serde(default)]
    pub is_long: bool,
    #[serde(default)]
    pub label: Option<String>,
}

/// SmartPeriodConfig(:24-33)。序列化键名 = Kotlin kotlinx 字段名。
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
    pub transition_assignments: Vec<Option<usize>>,
    #[serde(default)]
    pub durations: Vec<DurationOption>,
    #[serde(default)]
    pub period_assignments: Vec<Option<usize>>,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmartPeriodValidationError {
    StartTime,
    PeriodCount,
    Duration,
    ExceedsDay,
}

impl SmartPeriodConfig {
    /// effectivePeriodAssignments(:38-46): 截断+越界置 null+补 null。
    pub fn effective_period_assignments(&self) -> Vec<Option<usize>> {
        let n = self.total_periods.clamp(0, MAX_PERIODS_PER_DAY) as usize;
        let mut out: Vec<Option<usize>> = self
            .period_assignments
            .iter()
            .take(n)
            .map(|v| v.filter(|i| *i < self.durations.len()))
            .collect();
        out.resize(n, None);
        out
    }

    /// effectivePeriodMinutes(:49-53)。
    pub fn effective_period_minutes(&self) -> Vec<i32> {
        self.effective_period_assignments()
            .iter()
            .map(|idx| {
                idx.filter(|i| *i < self.durations.len())
                    .map(|i| self.durations[i].minutes)
                    .unwrap_or(self.period_minutes)
            })
            .collect()
    }

    /// effectiveAssignments(:60-68)。
    pub fn effective_assignments(&self) -> Vec<Option<usize>> {
        let n = (self.total_periods.clamp(0, MAX_PERIODS_PER_DAY) - 1).max(0) as usize;
        let mut out: Vec<Option<usize>> = self
            .transition_assignments
            .iter()
            .take(n)
            .map(|v| v.filter(|i| *i < self.breaks.len()))
            .collect();
        out.resize(n, None);
        out
    }

    /// effectiveTransitionMinutes(:74-83)。
    pub fn effective_transition_minutes(&self) -> Vec<i32> {
        self.effective_assignments()
            .iter()
            .map(|idx| {
                idx.filter(|i| *i < self.breaks.len())
                    .map(|i| self.breaks[i].minutes)
                    .unwrap_or(0)
            })
            .collect()
    }

    /// validationError(:86-108): Long 累加防溢出。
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
                .copied()
                .flatten()
                .and_then(|i| self.durations.get(i))
                .map(|d| d.minutes)
                .unwrap_or(self.period_minutes);
            minute += duration as i64;
            if minute > LAST_MINUTE_OF_DAY as i64 {
                return Some(SmartPeriodValidationError::ExceedsDay);
            }
            if index + 1 < self.total_periods as usize {
                minute += self
                    .transition_assignments
                    .get(index)
                    .copied()
                    .flatten()
                    .and_then(|i| self.breaks.get(i))
                    .map(|b| b.minutes as i64)
                    .unwrap_or(0);
            }
        }
        None
    }

    /// derive(:111-131): 非法配置返回空, 不截断。
    pub fn derive(&self) -> Vec<TimeSlotRow> {
        if self.validation_error().is_some() {
            return Vec::new();
        }
        let mut rows = Vec::new();
        let trans_mins = self.effective_transition_minutes();
        let period_mins = self.effective_period_minutes();
        let Some(mut cur) = self.start_minute() else {
            return Vec::new();
        };
        for i in 0..self.total_periods as usize {
            let start_str = format!("{:02}:{:02}", cur / 60, cur % 60);
            cur += period_mins[i];
            let end_str = format!("{:02}:{:02}", cur / 60, cur % 60);
            rows.push(TimeSlotRow {
                node: (i + 1) as i32,
                start: start_str,
                end: end_str,
                edge_class: None,
            });
            if i < trans_mins.len() {
                cur += trans_mins[i];
            }
        }
        rows
    }

    fn start_minute(&self) -> Option<i32> {
        static RE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\A(?:[01][0-9]|2[0-3]):[0-5][0-9]\z").expect("start clock")
        });
        if !RE.is_match(&self.start_time).unwrap_or(false) {
            return None;
        }
        let h: i32 = self.start_time[0..2].parse().ok()?;
        let m: i32 = self.start_time[3..5].parse().ok()?;
        Some(h * 60 + m)
    }
}

fn parse_local_time_trimmed(raw: &str) -> Option<NaiveTime> {
    let t = raw.trim();
    NaiveTime::parse_from_str(t, "%H:%M:%S")
        .or_else(|_| NaiveTime::parse_from_str(t, "%H:%M"))
        .ok()
}

fn minutes_between(a: NaiveTime, b: NaiveTime) -> i32 {
    ((b.num_seconds_from_midnight() as i64 - a.num_seconds_from_midnight() as i64) / 60) as i32
}

/// TimeTableUtils.inferSmartPeriodConfig(:376-439)。
/// previous 按分钟承接既有分组标签; 边缘行排除; 非连续 1..N → None。
pub fn infer_smart_period_config(
    rows: &[TimeSlotRow],
    previous: Option<&SmartPeriodConfig>,
) -> Option<SmartPeriodConfig> {
    let mut standard: Vec<&TimeSlotRow> = rows.iter().filter(|r| r.edge_class.is_none()).collect();
    standard.sort_by_key(|r| r.node);
    if standard.is_empty() || standard[0].node != 1 {
        return None;
    }
    if !standard
        .iter()
        .enumerate()
        .all(|(i, r)| r.node == (i + 1) as i32)
    {
        return None;
    }
    struct Parsed {
        start: NaiveTime,
        end: NaiveTime,
        duration: i32,
    }
    let mut parsed = Vec::with_capacity(standard.len());
    for row in &standard {
        let start = parse_local_time_trimmed(&row.start)?;
        let end = parse_local_time_trimmed(&row.end)?;
        if end <= start {
            return None;
        }
        parsed.push(Parsed {
            start,
            end,
            duration: minutes_between(start, end),
        });
    }
    for i in 1..parsed.len() {
        if parsed[i].start < parsed[i - 1].end {
            return None;
        }
    }
    // mode: 计数最大, 平票取首次出现(values.indexOf)。
    let mode = |values: &[i32]| -> i32 {
        let mut best = values[0];
        let mut best_count = 0usize;
        let mut best_first = usize::MAX;
        for &v in values {
            let count = values.iter().filter(|x| **x == v).count();
            let first = values.iter().position(|x| *x == v).unwrap();
            if count > best_count || (count == best_count && first < best_first) {
                best = v;
                best_count = count;
                best_first = first;
            }
        }
        best
    };
    let durations_all: Vec<i32> = parsed.iter().map(|p| p.duration).collect();
    let primary_minutes = mode(&durations_all);
    let mut duration_minutes: Vec<i32> = Vec::new();
    for d in &durations_all {
        if *d != primary_minutes && !duration_minutes.contains(d) {
            duration_minutes.push(*d);
        }
    }
    let prev_dur: std::collections::HashMap<i32, &DurationOption> = previous
        .map(|p| p.durations.iter().map(|d| (d.minutes, d)).collect())
        .unwrap_or_default();
    let durations: Vec<DurationOption> = duration_minutes
        .iter()
        .map(|m| {
            prev_dur
                .get(m)
                .map(|d| (*d).clone())
                .unwrap_or(DurationOption {
                    minutes: *m,
                    is_long: *m > primary_minutes,
                    label: None,
                })
        })
        .collect();
    let duration_index: std::collections::HashMap<i32, usize> = durations
        .iter()
        .enumerate()
        .map(|(i, d)| (d.minutes, i))
        .collect();
    let period_assignments: Vec<Option<usize>> = parsed
        .iter()
        .map(|p| duration_index.get(&p.duration).copied())
        .collect();

    let transition_minutes: Vec<i32> = (1..parsed.len())
        .map(|i| minutes_between(parsed[i - 1].end, parsed[i].start))
        .collect();
    let mut break_minutes: Vec<i32> = Vec::new();
    for t in &transition_minutes {
        if *t > 0 && !break_minutes.contains(t) {
            break_minutes.push(*t);
        }
    }
    let prev_break: std::collections::HashMap<i32, &BreakOption> = previous
        .map(|p| p.breaks.iter().map(|b| (b.minutes, b)).collect())
        .unwrap_or_default();
    let min_break = break_minutes.iter().min().copied();
    let breaks: Vec<BreakOption> = break_minutes
        .iter()
        .map(|m| {
            prev_break
                .get(m)
                .map(|b| (*b).clone())
                .unwrap_or(BreakOption {
                    minutes: *m,
                    is_long: *m > min_break.unwrap_or(*m),
                    label: None,
                })
        })
        .collect();
    let break_index: std::collections::HashMap<i32, usize> = breaks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.minutes, i))
        .collect();
    let transition_assignments: Vec<Option<usize>> = transition_minutes
        .iter()
        .map(|t| break_index.get(t).copied())
        .collect();

    let first_start = parsed[0].start;
    Some(SmartPeriodConfig {
        start_time: format!("{:02}:{:02}", first_start.hour(), first_start.minute()),
        period_minutes: primary_minutes,
        total_periods: parsed.len() as i32,
        breaks,
        transition_assignments,
        durations,
        period_assignments,
    })
}

/// TimeSlotEditor.resolveAutoPeriodConfig(:93-116)。
pub fn resolve_auto_period_config(
    rows: &[TimeSlotRow],
    stored: Option<&SmartPeriodConfig>,
) -> Option<SmartPeriodConfig> {
    let mut standard: Vec<&TimeSlotRow> = rows.iter().filter(|r| r.edge_class.is_none()).collect();
    standard.sort_by_key(|r| r.node);
    let contiguous = !standard.is_empty()
        && standard[0].node == 1
        && standard
            .iter()
            .enumerate()
            .all(|(i, r)| r.node == (i + 1) as i32);
    if !contiguous {
        let owned: Vec<TimeSlotRow> = standard.into_iter().cloned().collect();
        return infer_smart_period_config(&owned, stored);
    }
    if let Some(stored) = stored {
        let derived = stored.derive();
        let matches = derived.len() == standard.len()
            && derived
                .iter()
                .zip(standard.iter())
                .all(|(d, s)| d.node == s.node && d.start == s.start && d.end == s.end);
        if matches {
            return Some(stored.clone());
        }
    }
    let owned: Vec<TimeSlotRow> = standard.into_iter().cloned().collect();
    infer_smart_period_config(&owned, stored)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_stored_start_is_rejected_before_derivation() {
        let rows = SmartPeriodConfig::default().derive();
        for start in ["24:00", "8:00", "08:60", ""] {
            let config: SmartPeriodConfig = serde_json::from_value(serde_json::json!({
                "startTime": start
            }))
            .unwrap();
            assert_eq!(
                config.validation_error(),
                Some(SmartPeriodValidationError::StartTime)
            );
            assert!(config.derive().is_empty());
            let inferred = resolve_auto_period_config(&rows, Some(&config)).unwrap();
            assert_eq!(inferred.derive(), rows);
        }
    }

    #[test]
    fn last_period_may_end_at_2359_but_not_midnight() {
        let mut config = SmartPeriodConfig {
            start_time: "23:14".into(),
            period_minutes: 45,
            total_periods: 1,
            ..SmartPeriodConfig::default()
        };
        assert_eq!(config.derive()[0].end, "23:59");
        config.period_minutes = 46;
        assert_eq!(
            config.validation_error(),
            Some(SmartPeriodValidationError::ExceedsDay)
        );
        assert!(config.derive().is_empty());
    }
}
