//! Calendar formatting for Smithy timestamps: ISO 8601 and IMF-fixdate. Parsing lives in the
//! oracle, which is kept independent of this module.

const MICROS: i64 = 1_000_000;
const DAY_SECS: i64 = 86_400;
const DAY_NAMES: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Days since 1970-01-01 of a proleptic Gregorian date (H. Hinnant's algorithm).
#[cfg(test)]
pub(crate) fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Proleptic Gregorian `(year, month, day)` of a day count since 1970-01-01.
pub(crate) fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Broken-down UTC time.
struct Civil {
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
    micro: i64,
    weekday: usize,
}

fn civil(micros: i64) -> Civil {
    let secs = micros.div_euclid(MICROS);
    let days = secs.div_euclid(DAY_SECS);
    let rem = secs.rem_euclid(DAY_SECS);
    let (year, month, day) = civil_from_days(days);
    Civil {
        year,
        month,
        day,
        hour: rem / 3600,
        minute: rem % 3600 / 60,
        second: rem % 60,
        micro: micros.rem_euclid(MICROS),
        weekday: usize::try_from((days + 4).rem_euclid(7)).unwrap_or(0),
    }
}

/// ISO 8601 UTC with `Z`, e.g. `2024-03-05T07:08:09.123Z`. The fraction is omitted when zero.
pub(crate) fn format_iso(micros: i64) -> String {
    let c = civil(micros);
    let mut s = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        c.year, c.month, c.day, c.hour, c.minute, c.second
    );
    if c.micro != 0 && c.micro % 1000 == 0 {
        s.push_str(&format!(".{:03}", c.micro / 1000));
    } else if c.micro != 0 {
        s.push_str(&format!(".{:06}", c.micro));
    }
    s.push('Z');
    s
}

/// IMF-fixdate, e.g. `Tue, 05 Mar 2024 07:08:09 GMT` (second precision).
pub(crate) fn format_imf(micros: i64) -> String {
    let c = civil(micros);
    let day_name = DAY_NAMES.get(c.weekday).copied().unwrap_or("Sun");
    let month_name = usize::try_from(c.month - 1)
        .ok()
        .and_then(|i| MONTH_NAMES.get(i))
        .copied()
        .unwrap_or("Jan");
    format!(
        "{day_name}, {:02} {month_name} {:04} {:02}:{:02}:{:02} GMT",
        c.day, c.year, c.hour, c.minute, c.second
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_instants() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        // 1709622489 is 2024-03-05T07:08:09Z.
        let micros = 1_709_622_489_000_000;
        assert_eq!(format_iso(micros), "2024-03-05T07:08:09Z");
        assert_eq!(format_imf(micros), "Tue, 05 Mar 2024 07:08:09 GMT");
        assert_eq!(
            format_imf(1_600_000_000_000_000),
            "Sun, 13 Sep 2020 12:26:40 GMT"
        );
        assert_eq!(
            format_iso(1_709_622_489_123_000),
            "2024-03-05T07:08:09.123Z"
        );
    }
}
