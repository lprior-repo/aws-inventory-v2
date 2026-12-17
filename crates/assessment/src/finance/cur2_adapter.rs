use crate::finance::cur_line::{BillingPeriod, CurLine, CurParseError, RawCurLine, parse_cur_line};
use crate::prices::p01::{Currency, DecimalScaled, Money, parse_decimal};
use decision::{RequiredFields, first_fault};
use thiserror::Error;

mod decision;
pub use decision::{FieldState, RequiredField};

pub const MAX_CUR2_ROWS: usize = 100_000;
pub const MAX_CUR2_IDENTITY_BYTES: usize = 4096;
pub const MAX_CUR2_AMOUNT_BYTES: usize = 128;
pub const MAX_CUR2_INTERVAL_BYTES: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cur2ExportRow<'a> {
    pub row_number: usize,
    pub line_item_type: Option<&'a str>,
    pub bill_billing_period_start_date: Option<&'a str>,
    pub payer_account: Option<&'a str>,
    pub usage_account: Option<&'a str>,
    pub region: Option<&'a str>,
    pub service: Option<&'a str>,
    pub usage: Option<&'a str>,
    pub usage_start: Option<&'a str>,
    pub usage_end: Option<&'a str>,
    pub usage_amount: Option<&'a str>,
    pub amount: Option<&'a str>,
    pub currency: Option<&'a str>,
    pub resource_id: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsageInterval<'a> {
    start: &'a str,
    end: &'a str,
}

impl<'a> UsageInterval<'a> {
    pub const fn start(self) -> &'a str {
        self.start
    }

    pub const fn end(self) -> &'a str {
        self.end
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cur2Line<'a> {
    row_number: usize,
    line_item_type: &'a str,
    interval: UsageInterval<'a>,
    usage_amount: DecimalScaled,
    normalized: CurLine<'a>,
}

impl<'a> Cur2Line<'a> {
    pub const fn row_number(self) -> usize {
        self.row_number
    }

    pub const fn line_item_type(self) -> &'a str {
        self.line_item_type
    }

    pub const fn usage_interval(self) -> UsageInterval<'a> {
        self.interval
    }

    pub const fn usage_amount(self) -> DecimalScaled {
        self.usage_amount
    }

    pub const fn normalized(&self) -> &CurLine<'a> {
        &self.normalized
    }

    pub const fn resource_id(&self) -> Option<&'a str> {
        self.normalized.resource_id()
    }

    pub const fn amount(self) -> Money {
        self.normalized.amount()
    }

    pub const fn currency(self) -> Currency {
        self.normalized.amount().currency()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum Cur2AdapterError {
    #[error("CUR2 export has more than {MAX_CUR2_ROWS} rows")]
    TooManyRows,
    #[error("could not reserve space for normalized CUR2 rows")]
    AllocationFailure,
    #[error("CUR2 row {row_number} has an invalid {field:?} field ({state:?})")]
    InvalidRequiredField {
        row_number: usize,
        field: RequiredField,
        state: FieldState,
    },
    #[error("CUR2 row {row_number} has an invalid {field:?} value")]
    InvalidValue { row_number: usize, field: RequiredField },
    #[error("CUR2 row {row_number} could not be normalized: {source}")]
    Normalization {
        row_number: usize,
        source: CurParseError,
    },
}

pub fn adapt_cur2_row<'a>(row: &Cur2ExportRow<'a>) -> Result<Cur2Line<'a>, Cur2AdapterError> {
    let fields = RequiredFields {
        line_item_type: classify(row.line_item_type, MAX_CUR2_IDENTITY_BYTES),
        billing_period_start_date: classify(
            row.bill_billing_period_start_date,
            MAX_CUR2_INTERVAL_BYTES,
        ),
        usage_start: classify(row.usage_start, MAX_CUR2_INTERVAL_BYTES),
        usage_end: classify(row.usage_end, MAX_CUR2_INTERVAL_BYTES),
        usage_amount: classify(row.usage_amount, MAX_CUR2_AMOUNT_BYTES),
        amount: classify(row.amount, MAX_CUR2_AMOUNT_BYTES),
        currency: classify(row.currency, 3),
    };
    if let Some(fault) = first_fault(row.row_number, fields) {
        return Err(Cur2AdapterError::InvalidRequiredField {
            row_number: fault.row_number,
            field: fault.field,
            state: fault.state,
        });
    }

    let usage_start = present(row.usage_start);
    let usage_end = present(row.usage_end);
    let interval = validate_usage_interval(row.row_number, usage_start, usage_end)?;
    let period = period_from_billing_period_start(
        row.row_number,
        present(row.bill_billing_period_start_date),
    )?;
    let usage_amount = parse_usage_amount(row.row_number, present(row.usage_amount))?;
    let normalized = normalized_line(row, period)?;
    Ok(Cur2Line {
        row_number: row.row_number,
        line_item_type: present(row.line_item_type),
        interval,
        usage_amount,
        normalized,
    })
}

fn period_from_billing_period_start<'a>(
    row_number: usize,
    start: &'a str,
) -> Result<&'a str, Cur2AdapterError> {
    let timestamp = parse_utc_timestamp(start).ok_or(Cur2AdapterError::InvalidValue {
        row_number,
        field: RequiredField::BillingPeriodStartDate,
    })?;
    if timestamp.day != 1
        || timestamp.hour != 0
        || timestamp.minute != 0
        || timestamp.second != 0
        || !timestamp.fractional.bytes().all(|digit| digit == b'0')
    {
        return Err(Cur2AdapterError::InvalidValue {
            row_number,
            field: RequiredField::BillingPeriodStartDate,
        });
    }
    let period = start.get(..7).ok_or(Cur2AdapterError::InvalidValue {
        row_number,
        field: RequiredField::BillingPeriodStartDate,
    })?;
    BillingPeriod::parse(period).map_err(|_| Cur2AdapterError::InvalidValue {
        row_number,
        field: RequiredField::BillingPeriodStartDate,
    })?;
    Ok(period)
}

fn validate_usage_interval<'a>(
    row_number: usize,
    start: &'a str,
    end: &'a str,
) -> Result<UsageInterval<'a>, Cur2AdapterError> {
    let start_value = parse_utc_timestamp(start).ok_or(Cur2AdapterError::InvalidValue {
        row_number,
        field: RequiredField::UsageStart,
    })?;
    let end_value = parse_utc_timestamp(end).ok_or(Cur2AdapterError::InvalidValue {
        row_number,
        field: RequiredField::UsageEnd,
    })?;
    if start_value.is_after(end_value) {
        return Err(Cur2AdapterError::InvalidValue {
            row_number,
            field: RequiredField::UsageEnd,
        });
    }
    Ok(UsageInterval { start, end })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct UtcTimestamp<'a> {
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
    fractional: &'a str,
}

impl UtcTimestamp<'_> {
    fn is_after(self, other: Self) -> bool {
        let self_clock = (self.year, self.month, self.day, self.hour, self.minute, self.second);
        let other_clock = (other.year, other.month, other.day, other.hour, other.minute, other.second);
        if self_clock != other_clock {
            return self_clock > other_clock;
        }
        for index in 0..self.fractional.len().max(other.fractional.len()) {
            let left = match self.fractional.as_bytes().get(index) {
                Some(digit) => *digit,
                None => b'0',
            };
            let right = match other.fractional.as_bytes().get(index) {
                Some(digit) => *digit,
                None => b'0',
            };
            if left != right {
                return left > right;
            }
        }
        false
    }
}

fn parse_utc_timestamp(value: &str) -> Option<UtcTimestamp<'_>> {
    let bytes = value.as_bytes();
    if bytes.len() < 20
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || bytes.get(10) != Some(&b'T')
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
    {
        return None;
    }
    let fractional = match bytes.get(19..) {
        Some([b'Z']) => "",
        Some(suffix) if suffix.first() == Some(&b'.') && suffix.last() == Some(&b'Z') => {
            let digits = value.get(20..value.len() - 1)?;
            if digits.is_empty() || !digits.bytes().all(|digit| digit.is_ascii_digit()) {
                return None;
            }
            digits
        }
        _ => return None,
    };
    let year = parse_timestamp_digits(bytes.get(0..4)?)?;
    let month = u8::try_from(parse_timestamp_digits(bytes.get(5..7)?)?).ok()?;
    let day = u8::try_from(parse_timestamp_digits(bytes.get(8..10)?)?).ok()?;
    let hour = u8::try_from(parse_timestamp_digits(bytes.get(11..13)?)?).ok()?;
    let minute = u8::try_from(parse_timestamp_digits(bytes.get(14..16)?)?).ok()?;
    let second = u8::try_from(parse_timestamp_digits(bytes.get(17..19)?)?).ok()?;
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 400 == 0 || (year % 4 == 0 && year % 100 != 0) => 29,
        2 => 28,
        _ => return None,
    };
    if year == 0 || day == 0 || day > days_in_month || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    Some(UtcTimestamp {
        year,
        month,
        day,
        hour,
        minute,
        second,
        fractional,
    })
}

fn parse_timestamp_digits(bytes: &[u8]) -> Option<u16> {
    if bytes.is_empty() {
        return None;
    }
    bytes.iter().try_fold(0_u16, |value, digit| {
        if !digit.is_ascii_digit() {
            return None;
        }
        value
            .checked_mul(10)?
            .checked_add(u16::from(digit.checked_sub(b'0')?))
    })
}

fn parse_usage_amount(
    row_number: usize,
    amount: &str,
) -> Result<DecimalScaled, Cur2AdapterError> {
    parse_decimal(amount).map_err(|_| Cur2AdapterError::InvalidValue {
        row_number,
        field: RequiredField::UsageAmount,
    })
}

fn normalized_line<'a>(
    row: &Cur2ExportRow<'a>,
    period: &'a str,
) -> Result<CurLine<'a>, Cur2AdapterError> {
    let currency = present(row.currency);
    Currency::parse(currency).map_err(|_| Cur2AdapterError::InvalidValue {
        row_number: row.row_number,
        field: RequiredField::Currency,
    })?;
    let raw = RawCurLine {
        payer_account: present(row.payer_account),
        usage_account: present(row.usage_account),
        region: present(row.region),
        service: present(row.service),
        usage: present(row.usage),
        period,
        currency,
        amount: row.amount,
        resource_id: row.resource_id.filter(|resource| !resource.is_empty()),
    };
    parse_cur_line(&raw).map_err(|source| Cur2AdapterError::Normalization {
        row_number: row.row_number,
        source,
    })
}

pub fn adapt_cur2_rows<'a>(
    rows: &[Cur2ExportRow<'a>],
) -> Result<Vec<Cur2Line<'a>>, Cur2AdapterError> {
    if rows.len() > MAX_CUR2_ROWS {
        return Err(Cur2AdapterError::TooManyRows);
    }
    let mut output = Vec::new();
    output
        .try_reserve_exact(rows.len())
        .map_err(|_| Cur2AdapterError::AllocationFailure)?;
    for row in rows {
        output.push(adapt_cur2_row(row)?);
    }
    Ok(output)
}

fn classify(value: Option<&str>, maximum: usize) -> FieldState {
    let (present, empty, bytes) = match value {
        None => (false, false, 0),
        Some(text) => (true, text.is_empty(), text.len()),
    };
    decision::classify_field(present, empty, bytes, maximum)
}

fn present(value: Option<&str>) -> &str {
    value.unwrap_or("")
}

#[cfg(kani)]
mod kani_proofs {
    use super::{Cur2AdapterError, Cur2ExportRow, MAX_CUR2_IDENTITY_BYTES, adapt_cur2_row};
    use crate::prices::p01::Currency;

    macro_rules! zeroes_8 {
        () => { "00000000" };
    }

    macro_rules! zeroes_64 {
        () => { concat!(zeroes_8!(), zeroes_8!(), zeroes_8!(), zeroes_8!(), zeroes_8!(), zeroes_8!(), zeroes_8!(), zeroes_8!()) };
    }

    macro_rules! zeroes_512 {
        () => { concat!(zeroes_64!(), zeroes_64!(), zeroes_64!(), zeroes_64!(), zeroes_64!(), zeroes_64!(), zeroes_64!(), zeroes_64!()) };
    }

    macro_rules! zeroes_4096 {
        () => { concat!(zeroes_512!(), zeroes_512!(), zeroes_512!(), zeroes_512!(), zeroes_512!(), zeroes_512!(), zeroes_512!(), zeroes_512!()) };
    }

    fn valid<'a>(resource_id: Option<&'a str>) -> Cur2ExportRow<'a> {
        Cur2ExportRow {
            row_number: 91,
            line_item_type: Some("Usage"),
            bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
            payer_account: Some("123456789012"),
            usage_account: Some("123456789012"),
            region: Some("us-east-1"),
            service: Some("AmazonEC2"),
            usage: Some("BoxUsage:m7i.large"),
            usage_start: Some("2026-01-05T12:00:00Z"),
            usage_end: Some("2026-01-05T13:00:00Z"),
            usage_amount: Some("1"),
            amount: Some("0.25"),
            currency: Some("USD"),
            resource_id,
        }
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn symbolic_optional_resource_is_retained_or_rejected_without_stale_line() {
        let choice: u8 = kani::any();
        kani::assume(choice < 5);
        let max_resource = zeroes_4096!();
        let over_resource = concat!(zeroes_4096!(), "0");
        let resource = match choice {
            0 => None,
            1 => Some(""),
            2 => Some(&max_resource[..MAX_CUR2_IDENTITY_BYTES - 1]),
            3 => Some(max_resource),
            _ => Some(over_resource),
        };
        let accepted = adapt_cur2_row(&valid(None));
        assert!(accepted.is_ok());
        assert_eq!(accepted.map(|line| line.resource_id()), Ok(None));
        let result = adapt_cur2_row(&valid(resource));
        match choice {
            0 | 1 => assert_eq!(
                result.as_ref().map(|line| (
                    line.row_number(),
                    line.line_item_type(),
                    line.usage_interval().start(),
                    line.usage_interval().end(),
                    line.usage_amount().scaled_units(),
                    line.amount().scaled_units(),
                    line.currency(),
                    line.resource_id(),
                )),
                Ok((
                    91,
                    "Usage",
                    "2026-01-05T12:00:00Z",
                    "2026-01-05T13:00:00Z",
                    10_000_000_000,
                    2_500_000_000,
                    Currency::USD,
                    None,
                ))
            ),
            2 => assert_eq!(
                result.as_ref().map(|line| (
                    line.row_number(),
                    line.amount().scaled_units(),
                    line.resource_id(),
                )),
                Ok((
                    91,
                    2_500_000_000,
                    Some(&max_resource[..MAX_CUR2_IDENTITY_BYTES - 1]),
                ))
            ),
            3 => assert_eq!(
                result.as_ref().map(|line| (
                    line.row_number(),
                    line.amount().scaled_units(),
                    line.resource_id(),
                )),
                Ok((91, 2_500_000_000, Some(max_resource)))
            ),
            _ => assert_eq!(
                result,
                Err(Cur2AdapterError::Normalization {
                    row_number: 91,
                    source: crate::finance::cur_line::CurParseError::FieldTooLong(
                        crate::finance::cur_line::CurField::ResourceId,
                    ),
                })
            ),
        }
        kani::cover!(choice == 0, "absent resource keeps the line");
        kani::cover!(choice == 1, "empty export resource remains unallocated");
        kani::cover!(choice == 2, "resource immediately below the byte limit is retained");
        kani::cover!(choice == 3, "maximum resource size is retained");
        kani::cover!(choice == 4, "one byte above resource limit is rejected");
    }
}
