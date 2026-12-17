//! 间隔重复：简化版 SM-2，三个评分。

use serde::{Deserialize, Serialize};
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Grade {
    /// 不认识
    Again,
    /// 模糊
    Hard,
    /// 认识
    Good,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Schedule {
    pub ease: f64,
    pub interval_days: u32,
    pub repetitions: u32,
    /// RFC 3339 UTC
    pub due_at: String,
}

const MIN_EASE: f64 = 1.3;
/// 不认识的词过这么久再出现
const RETRY: Duration = Duration::minutes(10);
const MAX_DAYS: u32 = 365;

pub fn schedule(
    ease: f64,
    interval_days: u32,
    repetitions: u32,
    grade: Grade,
    now: OffsetDateTime,
) -> Schedule {
    let (ease, days, repetitions) = match grade {
        Grade::Again => (ease - 0.2, 0, 0),
        Grade::Hard => (
            ease - 0.15,
            ((f64::from(interval_days) * 1.2).round() as u32).max(1),
            repetitions + 1,
        ),
        Grade::Good => {
            let days = match repetitions {
                0 => 1,
                1 => 3,
                _ => (f64::from(interval_days) * ease).round() as u32,
            };
            (ease, days, repetitions + 1)
        }
    };
    let days = days.min(MAX_DAYS);
    let wait = if days == 0 {
        RETRY
    } else {
        Duration::days(days.into())
    };
    let due = now + wait;
    Schedule {
        ease: ease.max(MIN_EASE),
        interval_days: days,
        repetitions,
        due_at: due
            .replace_nanosecond(0)
            .unwrap_or(due)
            .format(&Rfc3339)
            .expect("RFC 3339"),
    }
}
