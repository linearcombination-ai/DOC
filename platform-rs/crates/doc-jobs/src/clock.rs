//! The one clock the generated documents read: the "generated on" time of the HTML header and the copyright year of the title page (docx, PDF and
//! HTML), so the year follows the calendar and no template or writer fixes it. Tests inject a fixed time.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone)]
pub struct Clock(Arc<dyn Fn() -> SystemTime + Send + Sync>);

impl std::fmt::Debug for Clock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Clock({})", self.ctime())
    }
}

impl Clock {
    /// The system clock.
    pub fn system() -> Clock {
        Clock(Arc::new(SystemTime::now))
    }

    /// A clock that always says `secs` seconds after the Unix epoch (UTC).
    pub fn fixed(secs: u64) -> Clock {
        Clock(Arc::new(move || UNIX_EPOCH + std::time::Duration::from_secs(secs)))
    }

    /// A clock from a function (a test that moves time).
    pub fn from_fn(f: impl Fn() -> SystemTime + Send + Sync + 'static) -> Clock {
        Clock(Arc::new(f))
    }

    fn secs(&self) -> i64 {
        (self.0)().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64
    }

    /// The year of the generation date (UTC): the copyright year.
    pub fn year(&self) -> i32 {
        civil(self.secs()).0
    }

    /// The date and time (UTC) as `(year, month, day, hour, minute, second)`: what a "generated on" line prints.
    pub fn parts(&self) -> (i32, u32, u32, u32, u32, u32) {
        let secs = self.secs();
        let (y, m, d) = civil(secs);
        let rem = secs.rem_euclid(86_400);
        (y, m as u32, d as u32, (rem / 3600) as u32, (rem % 3600 / 60) as u32, (rem % 60) as u32)
    }

    /// `datetime.now().ctime()`: "Wed Nov 25 05:12:03 2026".
    pub fn ctime(&self) -> String {
        let secs = self.secs();
        let (y, m, d) = civil(secs);
        let days = secs.div_euclid(86_400);
        let rem = secs.rem_euclid(86_400);
        let wd = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][days.rem_euclid(7) as usize];
        let mon = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(m - 1) as usize];
        format!("{wd} {mon} {d:2} {:02}:{:02}:{:02} {y}", rem / 3600, rem % 3600 / 60, rem % 60)
    }
}

/// (year, month, day) of a Unix time (civil-from-days, Howard Hinnant).
fn civil(secs: i64) -> (i32, i64, i64) {
    let days = secs.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_year_follows_the_calendar() {
        assert_eq!(Clock::fixed(1_798_761_599).year(), 2026, "2026-12-31T23:59:59Z");
        assert_eq!(Clock::fixed(1_798_761_600).year(), 2027, "2027-01-01T00:00:00Z");
        assert_eq!(Clock::fixed(1_767_225_600).year(), 2026, "2026-01-01T00:00:00Z");
        assert_eq!(Clock::fixed(951_782_400).year(), 2000, "2000-02-29");
    }

    #[test]
    fn ctime_is_pythons() {
        assert_eq!(Clock::fixed(1_798_761_599).ctime(), "Thu Dec 31 23:59:59 2026");
        assert_eq!(Clock::fixed(1_798_761_600).ctime(), "Fri Jan  1 00:00:00 2027");
    }

    #[test]
    fn a_moving_clock_changes_the_year() {
        let t = Arc::new(std::sync::atomic::AtomicU64::new(1_798_761_599));
        let t2 = t.clone();
        let clock = Clock::from_fn(move || UNIX_EPOCH + std::time::Duration::from_secs(t2.load(std::sync::atomic::Ordering::SeqCst)));
        assert_eq!(clock.year(), 2026);
        t.store(1_798_761_600, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(clock.year(), 2027);
    }
}
