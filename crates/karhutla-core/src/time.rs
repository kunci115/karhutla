use serde::{Deserialize, Serialize};

/// Minutes since 1970-01-01T00:00Z.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct UtcMinutes(pub i64);

impl UtcMinutes {
    /// `date` is `YYYY-MM-DD`; `hhmm` is 1 to 4 digits, as FIRMS writes it.
    pub fn parse(date: &str, hhmm: &str) -> Option<Self> {
        let mut parts = date.split('-');
        let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() || y.len() != 4 || m.len() != 2 || d.len() != 2 {
            return None;
        }
        let (y, m, d) = (digits(y)?, digits(m)?, digits(d)?);
        if !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) {
            return None;
        }
        if hhmm.len() > 4 {
            return None;
        }
        let t = digits(hhmm)?;
        let (hh, mm) = (t / 100, t % 100);
        if hh > 23 || mm > 59 {
            return None;
        }
        Some(Self(days_from_civil(y, m, d) * 1440 + hh * 60 + mm))
    }

    /// Days since 1970-01-01 (UTC).
    pub fn day(self) -> i64 {
        self.0.div_euclid(1440)
    }

    /// `(year, month, day, hour, minute)` in UTC.
    pub fn parts(self) -> (i64, i64, i64, i64, i64) {
        let (y, m, d) = civil_from_days(self.day());
        let rest = self.0.rem_euclid(1440);
        (y, m, d, rest / 60, rest % 60)
    }

    pub fn to_iso(self) -> String {
        let (y, m, d, hh, mm) = self.parts();
        format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}Z")
    }
}

fn digits(s: &str) -> Option<i64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

fn days_in_month(y: i64, m: i64) -> i64 {
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    match m {
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 31,
    }
}

// Civil-date arithmetic after Howard Hinnant's public-domain algorithms.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}
