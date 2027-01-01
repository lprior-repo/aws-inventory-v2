#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::{WireError, uses_gmt_wire_format, utc_seconds_to_millis};

#[cfg_attr(inventory_verus, verus_verify)]
const RFC3339_MAX_BYTES: usize = 256;
#[cfg_attr(inventory_verus, verus_verify)]
const DAYS_BEFORE_EPOCH: i64 = 719_528;
#[cfg_attr(inventory_verus, verus_verify)]
const WEEKDAY_EPOCH_BIAS: i64 = 7_000_003;

#[cfg_attr(inventory_verus, verus_verify)]
struct Components {
    day: i64,
    clock: i64,
    offset: i64,
    fraction: i64,
    exact: bool,
}

#[cfg(inventory_verus)]
verus! {
    spec fn at(s: Seq<u8>, i: int) -> u8 {
        if 0 <= i < s.len() { s[i] } else { 0 }
    }

    spec fn ascii_digit(b: u8) -> bool {
        b'0' <= b <= b'9'
    }

    spec fn number(b: u8) -> int {
        b as int - 48
    }

    spec fn pair(s: Seq<u8>, i: int) -> int {
        if ascii_digit(at(s, i)) && ascii_digit(at(s, i + 1)) {
            10 * number(at(s, i)) + number(at(s, i + 1))
        } else { -1 }
    }

    spec fn year(s: Seq<u8>, i: int) -> int {
        if pair(s, i) >= 0 && pair(s, i + 2) >= 0 {
            100 * pair(s, i) + pair(s, i + 2)
        } else { -1 }
    }

    spec fn triplet(s: Seq<u8>, i: int) -> (u8, u8, u8) {
        (at(s, i), at(s, i + 1), at(s, i + 2))
    }

    spec fn month_number(code: (u8, u8, u8)) -> u8 {
        match code {
            (b'J', b'a', b'n') => 1, (b'F', b'e', b'b') => 2,
            (b'M', b'a', b'r') => 3, (b'A', b'p', b'r') => 4,
            (b'M', b'a', b'y') => 5, (b'J', b'u', b'n') => 6,
            (b'J', b'u', b'l') => 7, (b'A', b'u', b'g') => 8,
            (b'S', b'e', b'p') => 9, (b'O', b'c', b't') => 10,
            (b'N', b'o', b'v') => 11, (b'D', b'e', b'c') => 12,
            _ => 0,
        }
    }

    spec fn leap(y: int) -> bool {
        y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
    }

    spec fn common_month(m: int) -> (int, int) {
        if m == 1 { (0, 31) } else if m == 2 { (31, 28) }
        else if m == 3 { (59, 31) } else if m == 4 { (90, 30) }
        else if m == 5 { (120, 31) } else if m == 6 { (151, 30) }
        else if m == 7 { (181, 31) } else if m == 8 { (212, 31) }
        else if m == 9 { (243, 30) } else if m == 10 { (273, 31) }
        else if m == 11 { (304, 30) } else if m == 12 { (334, 31) }
        else { (0, 0) }
    }

    spec fn civil_day(y: int, m: int, d: int) -> Option<int> {
        let (start, length) = common_month(m);
        let last = length + if m == 2 && leap(y) { 1int } else { 0int };
        if 0 <= y <= 9999 && 1 <= d <= last {
            let leaps_before = (y + 3) / 4 - (y + 99) / 100 + (y + 399) / 400;
            Some(365 * y + leaps_before + start + d - 1 - DAYS_BEFORE_EPOCH as int
                + if m > 2 && leap(y) { 1int } else { 0int })
        } else { None }
    }

    spec fn hours_minutes(s: Seq<u8>, i: int) -> int {
        let h = pair(s, i);
        let m = pair(s, i + 3);
        if at(s, i + 2) == b':' && 0 <= h < 24 && 0 <= m < 60 {
            h * 3600 + m * 60
        } else { -1 }
    }

    spec fn clock_seconds(s: Seq<u8>, i: int) -> int {
        let hm = hours_minutes(s, i);
        let sec = pair(s, i + 6);
        if at(s, i + 5) == b':' && hm >= 0 && 0 <= sec < 60 { hm + sec }
        else { -1 }
    }

    spec fn weekday(code: (u8, u8, u8)) -> i64 {
        match code {
            (b'M', b'o', b'n') => 0, (b'T', b'u', b'e') => 1,
            (b'W', b'e', b'd') => 2, (b'T', b'h', b'u') => 3,
            (b'F', b'r', b'i') => 4, (b'S', b'a', b't') => 5,
            (b'S', b'u', b'n') => 6,
            _ => (-1int) as i64,
        }
    }

    spec fn utc_weekday(day: int) -> int {
        (day + WEEKDAY_EPOCH_BIAS as int) % 7
    }

    spec fn gmt(s: Seq<u8>) -> Option<Components> {
        let k = if s.len() == 29 { 1int } else { 0int };
        let d = if k == 1 { pair(s, 5) }
            else if ascii_digit(at(s, 5)) { number(at(s, 5)) } else { -1 };
        let c = clock_seconds(s, 16 + k);
        if (s.len() == 28 || s.len() == 29) && at(s, 3) == b',' && at(s, 4) == b' '
            && at(s, 6 + k) == b' ' && at(s, 10 + k) == b' '
            && at(s, 15 + k) == b' ' && at(s, 24 + k) == b' '
            && triplet(s, 25 + k) == (b'G', b'M', b'T') && c >= 0
        {
            match civil_day(year(s, 11 + k), month_number(triplet(s, 7 + k)) as int, d) {
                Some(day) => if weekday(triplet(s, 0)) as int == utc_weekday(day) {
                    Some(Components {
                        day: day as i64, clock: c as i64, offset: 0, fraction: 0, exact: true,
                    })
                } else { None },
                None => None,
            }
        } else { None }
    }

    spec fn zone(s: Seq<u8>) -> Option<(usize, i64)> {
        if s.len() < 20 { None }
        else if at(s, s.len() - 1) == b'Z' || at(s, s.len() - 1) == b'z' {
            Some(((s.len() - 1) as usize, 0))
        } else if s.len() >= 25 {
            let i = s.len() - 6;
            let sign = at(s, i);
            let hm = hours_minutes(s, i + 1);
            if (sign == b'+' || sign == b'-') && hm >= 0 {
                Some((i as usize, (if sign == b'-' { -hm } else { hm }) as i64))
            } else { None }
        } else { None }
    }

    spec fn all_digits(s: Seq<u8>, from: int, to: int) -> bool {
        forall|i: int| from <= i < to ==> ascii_digit(#[trigger] at(s, i))
    }

    spec fn all_zero(s: Seq<u8>, from: int, to: int) -> bool {
        forall|i: int| from <= i < to ==> #[trigger] at(s, i) == b'0'
    }

    spec fn fraction_digit(s: Seq<u8>, i: int, end: int) -> int {
        if i >= end { 0 } else { number(at(s, i)) }
    }

    spec fn fraction(s: Seq<u8>, end: int) -> Option<(i64, bool)> {
        if end == 19 { Some((0, true)) }
        else if end >= 21 && at(s, 19) == b'.' && all_digits(s, 20, end) {
            Some(((fraction_digit(s, 20, end) * 100 + fraction_digit(s, 21, end) * 10
                   + fraction_digit(s, 22, end)) as i64, all_zero(s, 23, end)))
        } else { None }
    }

    spec fn rfc3339(s: Seq<u8>) -> Option<Components> {
        let c = clock_seconds(s, 11);
        if at(s, 4) != b'-' || at(s, 7) != b'-' || (at(s, 10) != b'T' && at(s, 10) != b't') || c < 0 {
            None
        } else {
            match (civil_day(year(s, 0), pair(s, 5), pair(s, 8)), zone(s)) {
                (Some(day), Some((end, offset))) => match fraction(s, end as int) {
                    Some((fraction, exact)) => Some(Components { day: day as i64, clock: c as i64, offset, fraction, exact }),
                    None => None,
                },
                _ => None,
            }
        }
    }

    spec fn utc_millis(stamp: Components) -> int {
        stamp.day as int * 86_400_000 + (stamp.clock as int - stamp.offset as int) * 1000
            + stamp.fraction as int
    }

    spec fn bounded(stamp: Components) -> bool {
        -1_000_000 <= stamp.day <= 4_000_000 && 0 <= stamp.clock < 86_400
            && -86_400 < stamp.offset < 86_400 && 0 <= stamp.fraction < 1000
    }

    pub closed spec fn decoded(s: Seq<u8>) -> Result<i64, WireError> {
        let uses_gmt = at(s, 3) == b',';
        if !uses_gmt && s.len() > RFC3339_MAX_BYTES { Err(WireError::TooLong) }
        else {
            match if uses_gmt { gmt(s) } else { rfc3339(s) } {
                None => Err(WireError::Invalid),
                Some(stamp) => {
                    let millis = utc_millis(stamp);
                    if !stamp.exact { Err(WireError::Precision) }
                    else if millis < 0 { Err(WireError::BeforeEpoch) }
                    else if millis > i64::MAX as int { Err(WireError::OutOfRange) }
                    else { Ok(millis as i64) }
                },
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == decoded(bytes@),
    match result { Ok(millis) => millis >= 0, Err(_) => true },
))]
pub fn decode(bytes: &[u8]) -> Result<i64, WireError> {
    #[cfg(inventory_verus)]
    proof! { reveal(decoded); }
    let stamp = if uses_gmt_wire_format(bytes) {
        parse_gmt(bytes)
    } else {
        if bytes.len() > RFC3339_MAX_BYTES {
            return Err(WireError::TooLong);
        }
        parse_rfc3339(bytes)
    }
    .ok_or(WireError::Invalid)?;
    if !stamp.exact {
        return Err(WireError::Precision);
    }
    let millis = normalize_utc(stamp).ok_or(WireError::OutOfRange)?;
    if millis < 0 {
        return Err(WireError::BeforeEpoch);
    }
    Ok(millis)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires bounded(stamp),
    ensures match result {
        Some(millis) => millis as int == utc_millis(stamp),
        None => false,
    },
))]
fn normalize_utc(stamp: Components) -> Option<i64> {
    let midnight = stamp.day.checked_mul(86_400)?;
    let local = midnight.checked_add(stamp.clock)?;
    let utc = local.checked_sub(stamp.offset)?;
    utc_seconds_to_millis(utc)?.checked_add(stamp.fraction)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == gmt(bytes@),
    match result { Some(stamp) => bounded(stamp), None => true },
))]
fn parse_gmt(bytes: &[u8]) -> Option<Components> {
    let k = match bytes.len() {
        28 => 0usize,
        29 => 1usize,
        _ => return None,
    };
    if byte(bytes, 3) != b','
        || byte(bytes, 4) != b' '
        || byte(bytes, 6usize.saturating_add(k)) != b' '
        || byte(bytes, 10usize.saturating_add(k)) != b' '
        || byte(bytes, 15usize.saturating_add(k)) != b' '
        || byte(bytes, 24usize.saturating_add(k)) != b' '
        || three(bytes, 25usize.saturating_add(k)) != (b'G', b'M', b'T')
    {
        return None;
    }
    let day = if k == 1 {
        read_pair(bytes, 5)?
    } else {
        digit(byte(bytes, 5))?
    };
    let year = read_year(bytes, 11usize.saturating_add(k))?;
    let month = read_month(three(bytes, 7usize.saturating_add(k)));
    let resolved_day = epoch_day(year, month, day)?;
    let expected = resolved_day
        .checked_add(WEEKDAY_EPOCH_BIAS)?
        .checked_rem(7)?;
    if read_weekday(three(bytes, 0)) != expected {
        return None;
    }
    let clock = read_clock(bytes, 16usize.saturating_add(k))?;
    Some(Components {
        day: resolved_day,
        clock,
        offset: 0,
        fraction: 0,
        exact: true,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires bytes@.len() <= RFC3339_MAX_BYTES,
    ensures result == rfc3339(bytes@),
        match result { Some(stamp) => bounded(stamp), None => true },
))]
fn parse_rfc3339(bytes: &[u8]) -> Option<Components> {
    let separator = byte(bytes, 10);
    if byte(bytes, 4) != b'-' || byte(bytes, 7) != b'-' || (separator != b'T' && separator != b't')
    {
        return None;
    }
    let year = read_year(bytes, 0)?;
    let month = read_pair(bytes, 5)?;
    let day = epoch_day(year, month, read_pair(bytes, 8)?)?;
    let clock = read_clock(bytes, 11)?;
    let (end, offset) = read_zone(bytes)?;
    let (fraction, exact) = read_fraction(bytes, end)?;
    Some(Components {
        day,
        clock,
        offset,
        fraction,
        exact,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires bytes@.len() <= RFC3339_MAX_BYTES,
    ensures result == zone(bytes@),
        match result {
            Some((end, offset)) => 19 <= end < bytes@.len() && -86_400 < offset < 86_400,
            None => true,
        },
))]
fn read_zone(bytes: &[u8]) -> Option<(usize, i64)> {
    if bytes.len() < 20 {
        return None;
    }
    let last = bytes.len().checked_sub(1)?;
    let suffix = byte(bytes, last);
    if suffix == b'Z' || suffix == b'z' {
        return Some((last, 0));
    }
    if bytes.len() < 25 {
        return None;
    }
    let end = bytes.len().checked_sub(6)?;
    let sign = byte(bytes, end);
    if sign != b'+' && sign != b'-' {
        return None;
    }
    let offset = read_hours_minutes(bytes, end.checked_add(1)?)?;
    let inner_offset = if sign == b'-' {
        0i64.checked_sub(offset)?
    } else {
        offset
    };
    Some((end, inner_offset))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires end <= bytes@.len(), end <= RFC3339_MAX_BYTES,
    ensures result == fraction(bytes@, end as int),
        match result { Some((value, _)) => 0 <= value < 1000, None => true },
))]
fn read_fraction(bytes: &[u8], end: usize) -> Option<(i64, bool)> {
    if end == 19 {
        return Some((0, true));
    }
    if end < 21 || byte(bytes, 19) != b'.' {
        return None;
    }
    let hundreds = fractional_digit(bytes, 20, end)?.checked_mul(100)?;
    let tens = fractional_digit(bytes, 21, end)?.checked_mul(10)?;
    let ones = fractional_digit(bytes, 22, end)?;
    let exact = fraction_tail(bytes, end)?;
    #[cfg(inventory_verus)]
    proof! {
        assert forall|i: int| 20 <= i < end implies ascii_digit(#[trigger] at(bytes@, i)) by {
            if i >= 23 { assert(ascii_digit(at(bytes@, i))); }
            else { assert(i == 20 || i == 21 || i == 22); }
        }
    }
    Some((hundreds.checked_add(tens)?.checked_add(ones)?, exact))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i >= end || ascii_digit(at(bytes@, i as int))),
    match result {
        Some(n) => 0 <= n <= 9 && n as int == fraction_digit(bytes@, i as int, end as int),
        None => true,
    },
))]
fn fractional_digit(bytes: &[u8], i: usize, end: usize) -> Option<i64> {
    if i >= end {
        Some(0)
    } else {
        Some(i64::from(digit(byte(bytes, i))?))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires end <= RFC3339_MAX_BYTES,
    ensures result.is_some() == all_digits(bytes@, 23, end as int),
        match result { Some(exact) => exact == all_zero(bytes@, 23, end as int), None => true },
))]
fn fraction_tail(bytes: &[u8], end: usize) -> Option<bool> {
    let mut i = 23usize;
    let mut exact = true;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant 23 <= i <= RFC3339_MAX_BYTES, i <= end || i == 23, end <= RFC3339_MAX_BYTES,
            all_digits(bytes@, 23, i as int), exact == all_zero(bytes@, 23, i as int),
        decreases if i < end { end - i } else { 0 },
    ))]
    while i < end {
        let current = byte(bytes, i);
        #[cfg(inventory_verus)]
        proof! {
            if !ascii_digit(at(bytes@, i as int)) {
                assert(!all_digits(bytes@, 23, end as int));
            }
        }
        digit(current)?;
        #[cfg(inventory_verus)]
        proof! {
            assert forall|j: int| 23 <= j < (i as int) + 1 implies ascii_digit(#[trigger] at(bytes@, j)) by {
                if j < i { assert(ascii_digit(at(bytes@, j))); }
            }
            assert((exact && current == b'0') == all_zero(bytes@, 23, (i as int) + 1)) by {
                assert(at(bytes@, i as int) == current);
                if exact && current == b'0' {
                    assert forall|j: int| 23 <= j < (i as int) + 1 implies #[trigger] at(bytes@, j) == b'0' by {
                        if j < i { assert(at(bytes@, j) == b'0'); }
                    }
                } else if current == b'0' {
                    let j = choose|j: int| 23 <= j < i && #[trigger] at(bytes@, j) != b'0';
                    assert(at(bytes@, j) != b'0');
                } else {
                    assert(at(bytes@, i as int) != b'0');
                }
            }
        }
        exact = exact && current == b'0';
        i = i.saturating_add(1);
    }
    Some(exact)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires 0 <= y <= 9999,
    ensures match result {
        Some(n) => civil_day(y as int, m as int, d as int) == Some(n as int) && -1_000_000 <= n <= 4_000_000,
        None => civil_day(y as int, m as int, d as int).is_none(),
    },
))]
fn epoch_day(y: i64, m: u8, d: u8) -> Option<i64> {
    let (start, length) = month_span(m);
    let leap = y.checked_rem(4)? == 0 && (y.checked_rem(100)? != 0 || y.checked_rem(400)? == 0);
    let last = if m == 2 && leap {
        length.checked_add(1)?
    } else {
        length
    };
    if d == 0 || d > last {
        return None;
    }
    let leaps_before = y
        .checked_add(3)?
        .checked_div(4)?
        .checked_sub(y.checked_add(99)?.checked_div(100)?)?
        .checked_add(y.checked_add(399)?.checked_div(400)?)?;
    let day = y
        .checked_mul(365)?
        .checked_add(leaps_before)?
        .checked_add(start)?
        .checked_add(i64::from(d).checked_sub(1)?)?
        .checked_sub(DAYS_BEFORE_EPOCH)?;
    day.checked_add(if m > 2 && leap { 1 } else { 0 })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result.0 as int, result.1 as int) == common_month(month as int),
    0 <= result.0 <= 334, result.1 <= 31,
))]
fn month_span(month: u8) -> (i64, u8) {
    match month {
        1 => (0, 31),
        2 => (31, 28),
        3 => (59, 31),
        4 => (90, 30),
        5 => (120, 31),
        6 => (151, 30),
        7 => (181, 31),
        8 => (212, 31),
        9 => (243, 30),
        10 => (273, 31),
        11 => (304, 30),
        12 => (334, 31),
        _ => (0, 0),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires i <= usize::MAX - 7,
    ensures match result {
        Some(n) => n as int == clock_seconds(bytes@, i as int) && 0 <= n < 86_400,
        None => clock_seconds(bytes@, i as int) == -1,
    },
))]
fn read_clock(bytes: &[u8], i: usize) -> Option<i64> {
    let hm = read_hours_minutes(bytes, i)?;
    if byte(bytes, i.checked_add(5)?) != b':' {
        return None;
    }
    let sec = read_pair(bytes, i.checked_add(6)?)?;
    if sec >= 60 {
        return None;
    }
    hm.checked_add(i64::from(sec))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires i <= usize::MAX - 4,
    ensures match result {
        Some(n) => n as int == hours_minutes(bytes@, i as int) && 0 <= n <= 86_340,
        None => hours_minutes(bytes@, i as int) == -1,
    },
))]
fn read_hours_minutes(bytes: &[u8], i: usize) -> Option<i64> {
    let hour = read_pair(bytes, i)?;
    if byte(bytes, i.checked_add(2)?) != b':' {
        return None;
    }
    let minute = read_pair(bytes, i.checked_add(3)?)?;
    if hour >= 24 || minute >= 60 {
        return None;
    }
    i64::from(hour)
        .checked_mul(3600)?
        .checked_add(i64::from(minute).checked_mul(60)?)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires i <= usize::MAX - 3,
    ensures match result {
        Some(n) => n as int == year(bytes@, i as int) && 0 <= n <= 9999,
        None => year(bytes@, i as int) == -1,
    },
))]
fn read_year(bytes: &[u8], i: usize) -> Option<i64> {
    let first = i64::from(read_pair(bytes, i)?);
    let second = i64::from(read_pair(bytes, i.checked_add(2)?)?);
    first.checked_mul(100)?.checked_add(second)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires i < usize::MAX,
    ensures match result {
        Some(n) => n as int == pair(bytes@, i as int) && n <= 99,
        None => pair(bytes@, i as int) == -1,
    },
))]
fn read_pair(bytes: &[u8], i: usize) -> Option<u8> {
    let tens = digit(byte(bytes, i))?;
    let ones = digit(byte(bytes, i.checked_add(1)?))?;
    tens.checked_mul(10)?.checked_add(ones)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == ascii_digit(value),
    match result { Some(n) => n as int == number(value) && n <= 9, None => true },
))]
fn digit(value: u8) -> Option<u8> {
    if value > b'9' {
        None
    } else {
        value.checked_sub(b'0')
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == at(bytes@, i as int)))]
fn byte(bytes: &[u8], i: usize) -> u8 {
    match bytes.get(i) {
        Some(b) => *b,
        None => 0,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires i <= usize::MAX - 2,
    ensures result == triplet(bytes@, i as int),
))]
fn three(bytes: &[u8], i: usize) -> (u8, u8, u8) {
    (
        byte(bytes, i),
        byte(bytes, i.saturating_add(1)),
        byte(bytes, i.saturating_add(2)),
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == month_number(code)))]
fn read_month(code: (u8, u8, u8)) -> u8 {
    match code {
        (b'J', b'a', b'n') => 1,
        (b'F', b'e', b'b') => 2,
        (b'M', b'a', b'r') => 3,
        (b'A', b'p', b'r') => 4,
        (b'M', b'a', b'y') => 5,
        (b'J', b'u', b'n') => 6,
        (b'J', b'u', b'l') => 7,
        (b'A', b'u', b'g') => 8,
        (b'S', b'e', b'p') => 9,
        (b'O', b'c', b't') => 10,
        (b'N', b'o', b'v') => 11,
        (b'D', b'e', b'c') => 12,
        _ => 0,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == weekday(code)))]
fn read_weekday(code: (u8, u8, u8)) -> i64 {
    match code {
        (b'M', b'o', b'n') => 0,
        (b'T', b'u', b'e') => 1,
        (b'W', b'e', b'd') => 2,
        (b'T', b'h', b'u') => 3,
        (b'F', b'r', b'i') => 4,
        (b'S', b'a', b't') => 5,
        (b'S', b'u', b'n') => 6,
        _ => -1,
    }
}
