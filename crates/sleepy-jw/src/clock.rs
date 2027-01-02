//! Business clock. Kotlin parity: util/AppClock.kt (b356e2349) — every
//! business "now" reads a java.time.Clock fixed to Asia/Shanghai with a pure
//! in-memory offset. The desktop port keeps the offset hook; batch jw-0 only
//! needs the zone semantics (nwpu_post season tables, calendar fallbacks).

use std::sync::atomic::{AtomicI64, Ordering};

use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, Utc};

/// System.currentTimeMillis() + offsetMs, the AppClock.millis() contract.
static OFFSET_MS: AtomicI64 = AtomicI64::new(0);

pub fn set_offset_ms(offset: i64) {
    OFFSET_MS.store(offset, Ordering::Relaxed);
}

pub fn offset_ms() -> i64 {
    OFFSET_MS.load(Ordering::Relaxed)
}

/// Asia/Shanghai has been a fixed UTC+8 since 1991; the business zone uses no
/// DST and no historical transitions for any date the import path handles.
pub fn now_business() -> DateTime<FixedOffset> {
    let millis = Utc::now().timestamp_millis() + offset_ms();
    let zone = FixedOffset::east_opt(8 * 3600).expect("UTC+8");
    DateTime::from_timestamp_millis(millis)
        .expect("in-range clock")
        .with_timezone(&zone)
}

/// LocalDate.now(AppClock).
pub fn today() -> NaiveDate {
    now_business().date_naive()
}

/// util/DateUtils.mondayOf: previousOrSame(DayOfWeek.MONDAY).
pub fn monday_of(date: NaiveDate) -> NaiveDate {
    let back = date.weekday().num_days_from_monday();
    date - chrono::Duration::days(back as i64)
}
