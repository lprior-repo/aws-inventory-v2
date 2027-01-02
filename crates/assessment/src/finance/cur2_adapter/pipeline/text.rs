#[cfg(inventory_verus)]
use crate::prices::p01::decision::decimal::{decimal_digits, digits};
use crate::prices::p01::decision::{date_valid, is_ascii_digit};
use core::cmp::Ordering;
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

use super::{RequiredField, UsageInterval};

#[cfg_attr(inventory_verus, verus_verify)]
struct Stamp {
    clock: u64,
    fraction_end: usize,
    month_start: bool,
}

#[cfg_attr(inventory_verus, verus_spec(period => ensures
    period.is_ok() == valid_billing_start(text),
    period.is_ok() ==> period.unwrap().spec_bytes() == text.spec_bytes().take(7),
    period.is_err() ==> period == Err(RequiredField::BillingPeriodStartDate),
))]
pub fn billing_period(text: &str) -> Result<&str, RequiredField> {
    let fault = RequiredField::BillingPeriodStartDate;
    let bytes = text.as_bytes();
    let stamp = timestamp(bytes).ok_or(fault)?;
    if !stamp.month_start || !in_range(bytes, 20, stamp.fraction_end, b'0', b'0') {
        return Err(fault);
    }
    prefix(text, 7).ok_or(fault)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures result == interval_result(interval, kind),))]
pub fn usage_interval(interval: UsageInterval<'_>, kind: &str) -> Result<(), RequiredField> {
    let start = interval.start.as_bytes();
    let end = interval.end.as_bytes();
    let first = timestamp(start).ok_or(RequiredField::UsageStart)?;
    let last = timestamp(end).ok_or(RequiredField::UsageEnd)?;
    let order = if first.clock < last.clock {
        Ordering::Less
    } else if first.clock > last.clock {
        Ordering::Greater
    } else {
        compare_fraction(start, first.fraction_end, end, last.fraction_end)
    };
    if matches!(order, Ordering::Greater)
        || (matches!(order, Ordering::Equal)
            && (kind == "Usage" || kind == "DiscountedUsage" || kind == "SavingsPlanCoveredUsage"))
    {
        return Err(RequiredField::UsageEnd);
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == stamp_result(bytes@),
    result.is_some() ==> 20 <= result.unwrap().fraction_end <= bytes.len() && bytes@[7] == 45,
))]
fn timestamp(bytes: &[u8]) -> Option<Stamp> {
    let len = bytes.len();
    if len < 20
        || at(bytes, 4) != b'-'
        || at(bytes, 7) != b'-'
        || at(bytes, 10) != b'T'
        || at(bytes, 13) != b':'
        || at(bytes, 16) != b':'
        || at(bytes, len.saturating_sub(1)) != b'Z'
    {
        return None;
    }
    let fraction_end = if len == 20 {
        20
    } else {
        let end = len.saturating_sub(1);
        if end <= 20 || at(bytes, 19) != b'.' || !in_range(bytes, 20, end, b'0', b'9') {
            return None;
        }
        end
    };
    let year = number(bytes, 0, 4)?;
    let month = u8::try_from(number(bytes, 5, 7)?).ok()?;
    let day = u8::try_from(number(bytes, 8, 10)?).ok()?;
    let hour = number(bytes, 11, 13)?;
    let minute = number(bytes, 14, 16)?;
    let second = number(bytes, 17, 19)?;
    if !date_valid(year, month, day) || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let date = clock_part(year, u16::from(month), u16::from(day));
    let time = clock_part(hour, minute, second);
    Some(Stamp {
        clock: date.checked_mul(1_000_000)?.checked_add(time)?,
        fraction_end,
        month_start: day == 1 && time == 0,
    })
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result as int == high as int * 10_000 + mid as int * 100 + low as int,
    result <= 663_000_000,
))]
fn clock_part(high: u16, mid: u16, low: u16) -> u64 {
    u64::from(high)
        .saturating_mul(10_000)
        .saturating_add(u64::from(mid).saturating_mul(100))
        .saturating_add(u64::from(low))
}

#[cfg_attr(inventory_verus, verus_spec(result =>
    requires lo < hi <= bytes.len(), hi - lo <= 4,
    ensures result.is_some() == decimal_digits(bytes@, lo as int, hi as int),
        result.is_some() ==> result.unwrap() as int == digits(bytes@, lo as int, hi as int)
            && result.unwrap() <= width_max(hi as int - lo as int),
))]
fn number(bytes: &[u8], lo: usize, hi: usize) -> Option<u16> {
    let mut i = lo;
    let mut value = 0u16;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            lo <= i <= hi <= bytes.len(), hi - lo <= 4,
            decimal_digits(bytes@, lo as int, i as int),
            value as int == digits(bytes@, lo as int, i as int),
            value <= width_max(i as int - lo as int),
        decreases hi - i,
    ))]
    while let Some(byte) = bytes.get(i).copied() {
        if i >= hi {
            break;
        }
        if !is_ascii_digit(byte) {
            #[cfg(inventory_verus)]
            proof! { assert(!decimal_digits(bytes@, lo as int, hi as int)); }
            return None;
        }
        let digit = byte.saturating_sub(b'0');
        #[cfg(inventory_verus)]
        proof! {
            assert forall|j: int| lo <= j < i as int + 1 implies 48 <= #[trigger] bytes@[j] <= 57 by {
                if j < i { assert(decimal_digits(bytes@, lo as int, i as int)); }
            }
            assert(10 * width_max(i as int - lo as int) + 9 == width_max(i as int + 1 - lo as int));
            assert(digits(bytes@, lo as int, i as int + 1) == value as int * 10 + digit as int);
        }
        value = value.checked_mul(10)?.checked_add(u16::from(digit))?;
        i = i.saturating_add(1);
    }
    Some(value)
}

#[cfg_attr(inventory_verus, verus_spec(order =>
    requires 20 <= left_end <= left.len(), 20 <= right_end <= right.len(),
    ensures order == fraction_order(left@, left_end as int, right@, right_end as int, 20),
))]
fn compare_fraction(left: &[u8], left_end: usize, right: &[u8], right_end: usize) -> Ordering {
    let end = if left_end < right_end {
        right_end
    } else {
        left_end
    };
    let fraction = if left_end < right_end { right } else { left };
    let mut i = 20;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            20 <= i <= end, left_end <= left.len(), right_end <= right.len(),
            end == max_end(left_end as int, right_end as int),
            end <= fraction.len(),
            fraction_order(left@, left_end as int, right@, right_end as int, 20)
                == fraction_order(left@, left_end as int, right@, right_end as int, i as int),
        decreases end as int - i as int,
    ))]
    while fraction.get(i).is_some() {
        if i >= end {
            break;
        }
        let lhs = if i < left_end { at(left, i) } else { b'0' };
        let rhs = if i < right_end { at(right, i) } else { b'0' };
        #[cfg(inventory_verus)]
        proof! { reveal_with_fuel(fraction_order, 2); }
        if lhs != rhs {
            return lhs.cmp(&rhs);
        }
        i = i.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! { reveal_with_fuel(fraction_order, 2); }
    Ordering::Equal
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures optional_exact_bytes(raw, result),))]
pub fn optional_exact_decimal(raw: Option<&str>) -> Option<&str> {
    Some(exact_decimal(raw?))
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.spec_bytes() == exact_bytes(text),
    result.spec_bytes().len() <= text.spec_bytes().len(),
))]
pub fn exact_decimal(text: &str) -> &str {
    let bytes = text.as_bytes();
    let point = decimal_point(bytes);
    let cut = point.saturating_add(11);
    #[cfg(inventory_verus)]
    proof! {
        first_point_unique(bytes@, point as int);
    }
    if cut >= bytes.len() || !in_range(bytes, cut, bytes.len(), b'0', b'0') {
        return text;
    }
    #[cfg(inventory_verus)]
    proof! { assert(bytes@[cut as int] == 48); }
    match prefix(text, cut) {
        Some(shortened) => shortened,
        None => text,
    }
}

#[cfg_attr(inventory_verus, verus_spec(point => ensures
    point <= bytes.len(),
    point < bytes.len() ==> bytes@[point as int] == 46,
    no_point_before(bytes@, point as int),
))]
fn decimal_point(bytes: &[u8]) -> usize {
    let mut i = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant i <= bytes.len(), no_point_before(bytes@, i as int),
        decreases bytes.len() - i,
    ))]
    while let Some(byte) = bytes.get(i).copied() {
        if byte == b'.' {
            return i;
        }
        #[cfg(inventory_verus)]
        proof! {
            assert forall|j: int| 0 <= j < i as int + 1 implies #[trigger] bytes@[j] != 46 by {
                if j < i { assert(no_point_before(bytes@, i as int)); }
            }
        }
        i = i.saturating_add(1);
    }
    i
}

#[cfg_attr(inventory_verus, verus_spec(result =>
    requires lo <= hi <= bytes.len(),
    ensures result == byte_range(bytes@, lo as int, hi as int, low, high),
))]
fn in_range(bytes: &[u8], lo: usize, hi: usize, low: u8, high: u8) -> bool {
    let mut i = lo;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant lo <= i <= hi <= bytes.len(), byte_range(bytes@, lo as int, i as int, low, high),
        decreases hi - i,
    ))]
    while let Some(byte) = bytes.get(i).copied() {
        if i >= hi {
            break;
        }
        if byte < low || byte > high {
            #[cfg(inventory_verus)]
            proof! { assert(!byte_range(bytes@, lo as int, hi as int, low, high)); }
            return false;
        }
        #[cfg(inventory_verus)]
        proof! {
            assert forall|j: int| lo <= j < i as int + 1 implies low <= #[trigger] bytes@[j] <= high by {
                if j < i { assert(byte_range(bytes@, lo as int, i as int, low, high)); }
            }
        }
        i = i.saturating_add(1);
    }
    true
}

#[cfg_attr(inventory_verus, verus_spec(value => ensures
    value == if i < bytes.len() { bytes@[i as int] } else { 0u8 },
))]
fn at(bytes: &[u8], i: usize) -> u8 {
    match bytes.get(i) {
        Some(&byte) => byte,
        None => 0,
    }
}

#[cfg_attr(inventory_verus, verus_spec(result =>
    requires end < text.spec_bytes().len(), text.spec_bytes()[end as int] < 128,
    ensures result.is_some() && result.unwrap().spec_bytes() == text.spec_bytes().take(end as int),
))]
fn prefix(text: &str, end: usize) -> Option<&str> {
    #[cfg(inventory_verus)]
    proof! {
        vstd::utf8::encode_utf8_valid_utf8(text@);
        vstd::utf8::is_char_boundary_iff_not_is_continuation_byte(text.spec_bytes(), end as int);
    }
    if !text.is_char_boundary(end) {
        return None;
    }
    Some(text.split_at(end).0)
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn optional_exact_bytes(raw: Option<&str>, exact: Option<&str>) -> bool {
        match (raw, exact) {
            (None, None) => true,
            (Some(raw), Some(exact)) => exact.spec_bytes() == exact_bytes(raw),
            _ => false,
        }
    }

    pub closed spec fn exact_bytes(text: &str) -> Seq<u8> {
        let bytes = text.spec_bytes();
        let point = choose|point: int| first_point(bytes, point);
        if point + 11 < bytes.len() && byte_range(bytes, point + 11, bytes.len() as int, 48, 48) {
            bytes.take(point + 11)
        } else {
            bytes
        }
    }

    spec fn no_point_before(bytes: Seq<u8>, i: int) -> bool {
        forall|j: int| 0 <= j < i ==> #[trigger] bytes[j] != 46
    }

    spec fn first_point(bytes: Seq<u8>, i: int) -> bool {
        0 <= i <= bytes.len() && (i < bytes.len() ==> bytes[i] == 46) && no_point_before(bytes, i)
    }

    proof fn first_point_unique(bytes: Seq<u8>, i: int)
        requires first_point(bytes, i),
        ensures (choose|point: int| first_point(bytes, point)) == i,
    {
        let point = choose|point: int| first_point(bytes, point);
        assert(first_point(bytes, point));
        if i < point {
            assert(no_point_before(bytes, point));
            assert(bytes[i] != 46);
        } else if point < i {
            assert(no_point_before(bytes, i));
            assert(bytes[point] != 46);
        }
    }

    spec fn byte_range(bytes: Seq<u8>, lo: int, hi: int, low: u8, high: u8) -> bool {
        forall|j: int| lo <= j < hi ==> low <= #[trigger] bytes[j] <= high
    }

    spec fn width_max(width: int) -> int {
        if width == 0 { 0 } else if width == 1 { 9 } else if width == 2 { 99 }
        else if width == 3 { 999 } else { 9999 }
    }

    spec fn date_ok(year: int, month: int, day: int) -> bool {
        1 <= year <= 9999 && 1 <= day && (
            ((month == 1 || month == 3 || month == 5 || month == 7 || month == 8 || month == 10 || month == 12) && day <= 31)
            || ((month == 4 || month == 6 || month == 9 || month == 11) && day <= 30)
            || (month == 2 && (day <= 28 || ((year % 400 == 0 || (year % 4 == 0 && year % 100 != 0)) && day <= 29)))
        )
    }

    spec fn stamp_result(bytes: Seq<u8>) -> Option<Stamp> {
        let n = bytes.len() as int;
        let year = digits(bytes, 0, 4);
        let month = digits(bytes, 5, 7);
        let day = digits(bytes, 8, 10);
        let hour = digits(bytes, 11, 13);
        let minute = digits(bytes, 14, 16);
        let second = digits(bytes, 17, 19);
        if n >= 20 && bytes[4] == 45 && bytes[7] == 45 && bytes[10] == 84
            && bytes[13] == 58 && bytes[16] == 58 && bytes[n - 1] == 90
            && (n == 20 || (n > 21 && bytes[19] == 46 && byte_range(bytes, 20, n - 1, 48, 57)))
            && decimal_digits(bytes, 0, 4) && decimal_digits(bytes, 5, 7)
            && decimal_digits(bytes, 8, 10) && decimal_digits(bytes, 11, 13)
            && decimal_digits(bytes, 14, 16) && decimal_digits(bytes, 17, 19)
            && date_ok(year, month, day) && hour <= 23 && minute <= 59 && second <= 59
        {
            let time = hour * 10000 + minute * 100 + second;
            let date = year * 10000 + month * 100 + day;
            Some(Stamp {
                clock: (date * 1000000 + time) as u64,
                fraction_end: if n == 20 { 20 } else { (n - 1) as usize },
                month_start: day == 1 && time == 0,
            })
        } else {
            None
        }
    }

    pub closed spec fn valid_billing_start(text: &str) -> bool {
        let bytes = text.spec_bytes();
        match stamp_result(bytes) {
            Some(stamp) => stamp.month_start && byte_range(bytes, 20, stamp.fraction_end as int, 48, 48),
            None => false,
        }
    }

    spec fn max_end(left: int, right: int) -> int {
        if left < right { right } else { left }
    }

    spec fn fraction_order(left: Seq<u8>, left_end: int, right: Seq<u8>, right_end: int, i: int) -> Ordering
        decreases max_end(left_end, right_end) - i,
    {
        if i >= max_end(left_end, right_end) {
            Ordering::Equal
        } else {
            let lhs = if i < left_end { left[i] } else { 48u8 };
            let rhs = if i < right_end { right[i] } else { 48u8 };
            if lhs < rhs { Ordering::Less }
            else if lhs > rhs { Ordering::Greater }
            else { fraction_order(left, left_end, right, right_end, i + 1) }
        }
    }

    pub closed spec fn interval_result(interval: UsageInterval<'_>, kind: &str) -> Result<(), RequiredField> {
        let left = interval.start.spec_bytes();
        let right = interval.end.spec_bytes();
        match (stamp_result(left), stamp_result(right)) {
            (None, _) => Err(RequiredField::UsageStart),
            (_, None) => Err(RequiredField::UsageEnd),
            (Some(first), Some(last)) => {
                let order = if first.clock < last.clock { Ordering::Less }
                    else if first.clock > last.clock { Ordering::Greater }
                    else { fraction_order(left, first.fraction_end as int, right, last.fraction_end as int, 20) };
                if order == Ordering::Greater || (order == Ordering::Equal &&
                    (kind@ == "Usage"@ || kind@ == "DiscountedUsage"@ || kind@ == "SavingsPlanCoveredUsage"@)) {
                    Err(RequiredField::UsageEnd)
                } else {
                    Ok(())
                }
            },
        }
    }
}
