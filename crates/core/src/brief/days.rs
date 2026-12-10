//! The working days left before a brief's deadline: Monday to Friday, public holidays not known, counted from today
//! (today counts while it is a working day) up to and including the deadline. Today is the date on the clock of the
//! board that shows it, in that machine's own time zone: a brief from another machine is sent as its date only.
use chrono::{Datelike, NaiveDate, TimeZone, Weekday};

/// A deadline this close, or past, is shown as a warning.
pub const SOON: i64 = 5;

/// Today's date on this machine's clock.
pub fn today() -> NaiveDate {
    chrono::Local.timestamp_millis_opt(crate::clock::now()).single().map(|d| d.date_naive()).unwrap_or_default()
}
fn working(d: NaiveDate) -> bool { !matches!(d.weekday(), Weekday::Sat | Weekday::Sun) }
/// The working days from `today` up to and including `deadline` (0 for a deadline already past, or on a weekend day
/// with no working day left before it).
pub fn left(today: NaiveDate, deadline: NaiveDate) -> i64 {
    if deadline < today { return 0; }
    let days = (deadline - today).num_days();
    let (weeks, rest) = (days / 7, days % 7);
    let mut n = weeks * 5;
    // Day by weekday from the last whole week: no date is added past the deadline, so none can overflow.
    let first = deadline - chrono::Duration::days(rest);
    for k in 0..=rest { if working(first + chrono::Duration::days(k)) { n += 1; } }
    n
}
/// Where a deadline stands today.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due { Past, Today, Left(i64) }
pub fn due(today: NaiveDate, deadline: NaiveDate) -> Due {
    if deadline < today { Due::Past } else if deadline == today { Due::Today } else { Due::Left(left(today, deadline)) }
}
/// Whether it is shown as a warning: past, or within `SOON` working days.
pub fn soon(d: Due) -> bool { match d { Due::Past | Due::Today => true, Due::Left(n) => n <= SOON } }
