use crate::finance::cur_line::{
    BillingPeriod, CurField, CurLine, CurParseError, RawCurLine, parse_cur_line,
};
use crate::prices::p01::{Currency, DecimalScaled, Money, parse_decimal};
use decision::{RequiredFields, first_fault};
use inventory_core::inventory::AccountId;
use thiserror::Error;

mod decision;

pub use decision::{FieldState, RequiredField};
use reservation::ReservationArn;

pub const MAX_CUR2_ROWS: usize = 100_000;
pub const MAX_CUR2_IDENTITY_BYTES: usize = 4096;
pub const MAX_CUR2_AMOUNT_BYTES: usize = 128;
pub const MAX_CUR2_INTERVAL_BYTES: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cur2ExportRow<'a> {
    pub row_number: usize,
    pub line_item_type: Option<&'a str>,
    pub reservation_arn: Option<&'a str>,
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
    reservation_arn: Option<ReservationArn<'a>>,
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

    pub const fn reservation_arn(&self) -> Option<&'a str> {
        match self.reservation_arn {
            Some(arn) => Some(arn.as_str()),
            None => None,
        }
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
    InvalidValue {
        row_number: usize,
        field: RequiredField,
    },
    #[error("CUR2 row {row_number} has an invalid account ID in {field:?}")]
    InvalidAccount { row_number: usize, field: CurField },
    #[error("CUR2 row {row_number} has an invalid reservation ARN")]
    InvalidReservation { row_number: usize },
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

    let period = period_from_billing_period_start(
        row.row_number,
        present(row.bill_billing_period_start_date),
    )?;
    let interval = validate_usage_interval(
        row.row_number,
        present(row.usage_start),
        present(row.usage_end),
        present(row.line_item_type),
    )?;
    let usage_amount = parse_usage_amount(row.row_number, present(row.usage_amount))?;
    let normalized = normalized_line(row, period)?;
    let reservation_arn = match row.reservation_arn {
        None | Some("") => None,
        Some(arn) => Some(
            ReservationArn::parse(arn, normalized.region(), normalized.service()).ok_or(
                Cur2AdapterError::InvalidReservation {
                    row_number: row.row_number,
                },
            )?,
        ),
    };
    Ok(Cur2Line {
        row_number: row.row_number,
        line_item_type: present(row.line_item_type),
        reservation_arn,
        interval,
        usage_amount,
        normalized,
    })
}

mod reservation {
    use super::MAX_CUR2_IDENTITY_BYTES;
    use inventory_core::inventory::{AccountId, RegionId};

    #[repr(transparent)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) struct ReservationArn<'a>(&'a str);

    impl<'a> ReservationArn<'a> {
        pub(super) fn parse(arn: &'a str, row_region: &str, row_service: &str) -> Option<Self> {
            if arn.len() > MAX_CUR2_IDENTITY_BYTES {
                return None;
            }
            let mut parts = arn.strip_prefix("arn:")?.splitn(5, ':');
            let partition = parts.next()?;
            let service = parts.next()?;
            let region = parts.next()?;
            let account = parts.next()?;
            let resource = parts.next()?;
            if region != row_region
                || partition_for_region(region) != Some(partition)
                || !AccountId::is_valid(account)
                || !valid_resource(service, row_service, resource)
            {
                return None;
            }
            Some(Self(arn))
        }

        pub(super) const fn as_str(self) -> &'a str {
            self.0
        }
    }

    fn partition_for_region(region: &str) -> Option<&'static str> {
        if !RegionId::is_valid(region) {
            return None;
        }
        let (location, _) = region.rsplit_once('-')?;
        let (area, direction) = location.rsplit_once('-')?;
        if !matches!(
            direction,
            "central"
                | "east"
                | "west"
                | "north"
                | "northeast"
                | "northwest"
                | "south"
                | "southeast"
                | "southwest"
        ) {
            return None;
        }
        match area {
            "af" | "ap" | "ca" | "eu" | "il" | "me" | "mx" | "sa" | "us" => Some("aws"),
            "cn" => Some("aws-cn"),
            "us-gov" => Some("aws-us-gov"),
            "us-iso" => Some("aws-iso"),
            "us-isob" => Some("aws-iso-b"),
            "eu-isoe" => Some("aws-iso-e"),
            "us-isof" => Some("aws-iso-f"),
            "eusc-de" => Some("aws-eusc"),
            _ => None,
        }
    }

    fn valid_resource(arn_service: &str, row_service: &str, resource: &str) -> bool {
        match (arn_service, row_service) {
            (
                "ec2",
                "ec2"
                | "EC2"
                | "AmazonEC2"
                | "Amazon Elastic Compute Cloud"
                | "Amazon Elastic Compute Cloud - Compute",
            ) => {
                resource
                    .strip_prefix("reserved-instances/")
                    .is_some_and(ec2_id)
                    || resource
                        .strip_prefix("reserved-instance-exchange/riex-")
                        .is_some_and(ec2_exchange_id)
            }
            ("rds", "rds" | "AmazonRDS" | "Amazon Relational Database Service") => {
                resource.strip_prefix("ri:").is_some_and(named_id)
            }
            ("dynamodb", "dynamodb" | "AmazonDynamoDB" | "Amazon DynamoDB") => {
                !resource.is_empty()
            }
            ("elasticache", "elasticache" | "AmazonElastiCache" | "Amazon ElastiCache") => resource
                .strip_prefix("reserved-instance:")
                .is_some_and(named_id),
            ("redshift", "redshift" | "AmazonRedshift" | "Amazon Redshift") => {
                resource.strip_prefix("reservednode:").is_some_and(uuid)
            }
            (
                "es",
                "es" | "AmazonES" | "Amazon OpenSearch Service" | "Amazon Elasticsearch Service",
            ) => resource.strip_prefix("reservedInstance/").is_some_and(uuid),
            _ => false,
        }
    }

    fn ec2_id(id: &str) -> bool {
        match id.strip_prefix("ri-") {
            Some(hex) => (1..=17).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_hexdigit()),
            None => uuid(id),
        }
    }

    fn ec2_exchange_id(id: &str) -> bool {
        id.len() == 36
            && id.bytes().enumerate().all(|(index, byte)| match index {
                8 | 13 | 18 | 23 => byte == b'-',
                0..=7 => byte.is_ascii_alphanumeric(),
                _ => byte.is_ascii_hexdigit(),
            })
    }

    fn named_id(id: &str) -> bool {
        let Some((first, rest)) = id.as_bytes().split_first() else {
            return false;
        };
        first.is_ascii_alphanumeric()
            && rest.iter().try_fold(false, |hyphen, &byte| match byte {
                b'-' if !hyphen => Some(true),
                byte if byte.is_ascii_alphanumeric() => Some(false),
                _ => None,
            }) == Some(false)
    }

    fn uuid(id: &str) -> bool {
        id.len() == 36
            && id.bytes().enumerate().all(|(index, byte)| match index {
                8 | 13 | 18 | 23 => byte == b'-',
                _ => byte.is_ascii_hexdigit(),
            })
    }

    #[cfg(test)]
    mod tests {
        use super::ReservationArn;

        #[test]
        fn concrete_reservation_ids_keep_the_original_arn() {
            let cases: &[(&str, &[&str], &str)] = &[
                (
                    "us-east-1",
                    &[
                        "ec2",
                        "EC2",
                        "AmazonEC2",
                        "Amazon Elastic Compute Cloud",
                        "Amazon Elastic Compute Cloud - Compute",
                    ],
                    "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-123",
                ),
                (
                    "us-gov-west-1",
                    &["ec2"],
                    "arn:aws-us-gov:ec2:us-gov-west-1:123456789012:reserved-instances/\
                     438012d3-4052-4cc7-b2e3-8d3372e0e706",
                ),
                (
                    "eu-west-1",
                    &["ec2", "AmazonEC2"],
                    "arn:aws:ec2:eu-west-1:012345678901:reserved-instance-exchange/\\
                     riex-examplef-5d71-4215-886f-17a3f64ea972",
                ),
                (
                    "us-west-2",
                    &["rds", "AmazonRDS", "Amazon Relational Database Service"],
                    "arn:aws:rds:us-west-2:123456789012:ri:myreservedinstance",
                ),
                (
                    "cn-north-1",
                    &["elasticache", "AmazonElastiCache", "Amazon ElastiCache"],
                    "arn:aws-cn:elasticache:cn-north-1:123456789012:reserved-instance:\
                     ri-2017-03-27-08-33-25-582",
                ),
                (
                    "eu-west-1",
                    &["redshift", "AmazonRedshift", "Amazon Redshift"],
                    "arn:aws:redshift:eu-west-1:123456789012:reservednode:\
                     438012d3-4052-4cc7-b2e3-8d3372e0e706",
                ),
                (
                    "eu-central-1",
                    &[
                        "es",
                        "AmazonES",
                        "Amazon OpenSearch Service",
                        "Amazon Elasticsearch Service",
                    ],
                    "arn:aws:es:eu-central-1:123456789012:reservedInstance/\
                     438012d3-4052-4cc7-b2e3-8d3372e0e706",
                ),
            ];
            for &(region, services, arn) in cases {
                for &service in services {
                    assert_eq!(
                        ReservationArn::parse(arn, region, service).map(ReservationArn::as_str),
                        Some(arn),
                        "{service}: {arn}"
                    );
                }
            }
        }

        #[test]
        fn scoped_reservation_cannot_use_wildcards_or_cross_service_ids() {
            for (service, arn) in [
                (
                    "ec2",
                    "arn:aws:ec2:us-east-1:123456789012:reserved-instances/*",
                ),
                (
                    "ec2",
                    "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-xyz",
                ),
                (
                    "ec2",
                    "arn:aws:ec2:us-east-1:123456789012:reserved-instance-exchange/\\
                     riex-not-a-valid-exchange-id",
                ),
                ("rds", "arn:aws:rds:us-east-1:123456789012:ri:my?reservation"),
                (
                    "elasticache",
                    "arn:aws:elasticache:us-east-1:123456789012:reserved-instance:group/ri-123",
                ),
                (
                    "redshift",
                    "arn:aws:redshift:us-east-1:123456789012:reservednode:ri-123",
                ),
                ("es", "arn:aws:es:us-east-1:123456789012:reservedInstance/ri-123"),
                (
                    "ec2",
                    "arn:aws-cn:ec2:us-east-1:123456789012:reserved-instances/ri-123",
                ),
                (
                    "ec2",
                    "arn:aws:ec2:us-west-2:123456789012:reserved-instances/ri-123",
                ),
            ] {
                assert_eq!(
                    ReservationArn::parse(arn, "us-east-1", service),
                    None,
                    "{arn}"
                );
            }
        }
    }
}

fn exact_decimal(text: &str) -> &str {
    let Some((_, fraction)) = text.split_once('.') else {
        return text;
    };
    let Some(excess) = fraction.get(10..) else {
        return text;
    };
    if excess.bytes().all(|digit| digit == b'0') {
        text.strip_suffix(excess).unwrap_or(text)
    } else {
        text
    }
}

fn period_from_billing_period_start(
    row_number: usize,
    start: &str,
) -> Result<&str, Cur2AdapterError> {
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
    line_item_type: &str,
) -> Result<UsageInterval<'a>, Cur2AdapterError> {
    let start_value = parse_utc_timestamp(start).ok_or(Cur2AdapterError::InvalidValue {
        row_number,
        field: RequiredField::UsageStart,
    })?;
    let end_value = parse_utc_timestamp(end).ok_or(Cur2AdapterError::InvalidValue {
        row_number,
        field: RequiredField::UsageEnd,
    })?;
    if !end_value.is_after(start_value)
        && (matches!(
            line_item_type,
            "Usage" | "DiscountedUsage" | "SavingsPlanCoveredUsage"
        ) || start_value.is_after(end_value))
    {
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
        let self_clock = (
            self.year,
            self.month,
            self.day,
            self.hour,
            self.minute,
            self.second,
        );
        let other_clock = (
            other.year,
            other.month,
            other.day,
            other.hour,
            other.minute,
            other.second,
        );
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
        Some([b'.', .., b'Z']) => {
            let digits = value.get(20..)?.strip_suffix('Z')?;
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

fn parse_usage_amount(row_number: usize, amount: &str) -> Result<DecimalScaled, Cur2AdapterError> {
    parse_decimal(exact_decimal(amount)).map_err(|_| Cur2AdapterError::InvalidValue {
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
        amount: row.amount.map(exact_decimal),
        resource_id: decision::optional_resource(row.resource_id),
    };
    let line = parse_cur_line(&raw).map_err(|source| Cur2AdapterError::Normalization {
        row_number: row.row_number,
        source,
    })?;
    for (field, account) in [
        (CurField::PayerAccount, line.payer_account()),
        (CurField::UsageAccount, line.usage_account()),
    ] {
        if !AccountId::is_valid(account) {
            return Err(Cur2AdapterError::InvalidAccount {
                row_number: row.row_number,
                field,
            });
        }
    }
    Ok(line)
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

#[cfg(any(test, kani))]
fn valid<'a>(resource_id: Option<&'a str>) -> Cur2ExportRow<'a> {
    Cur2ExportRow {
        row_number: 91,
        line_item_type: Some("Usage"),
        reservation_arn: None,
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

#[cfg(test)]
mod tests {
    use super::{Cur2AdapterError, Cur2ExportRow, CurField, adapt_cur2_row, adapt_cur2_rows, valid};

    #[test]
    fn reservation_mismatch_rejects_row_and_batch_before_valid_replay() -> Result<(), Cur2AdapterError>
    {
        const EC2_ARN: &str = "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-123";
        const RDS_ARN: &str = "arn:aws:rds:us-east-1:123456789012:ri:myreservedinstance";
        let row = Cur2ExportRow {
            line_item_type: Some("Fee"),
            reservation_arn: Some(EC2_ARN),
            ..valid(None)
        };
        let first = adapt_cur2_row(&row)?;
        assert_eq!(first.reservation_arn(), Some(EC2_ARN));
        for (service, arn) in [
            ("AmazonEC2", RDS_ARN),
            ("AmazonS3", EC2_ARN),
            ("AmazonEC2x", EC2_ARN),
            ("amazonec2", EC2_ARN),
            ("AmazonEC2 ", EC2_ARN),
            ("EBS", EC2_ARN),
        ] {
            let invalid = Cur2ExportRow {
                row_number: 92,
                service: Some(service),
                reservation_arn: Some(arn),
                ..row
            };
            let expected = Cur2AdapterError::InvalidReservation { row_number: 92 };
            assert_eq!(adapt_cur2_row(&invalid), Err(expected), "{service}: {arn}");
            assert_eq!(adapt_cur2_rows(&[row, invalid]), Err(expected));
        }
        assert_eq!(adapt_cur2_rows(&[row])?.as_slice(), &[first]);
        Ok(())
    }

    #[test]
    fn invalid_accounts_reject_row_and_batch_with_the_affected_field() -> Result<(), Cur2AdapterError>
    {
        let row = Cur2ExportRow {
            usage_account: Some("012345678901"),
            ..valid(None)
        };
        let first = adapt_cur2_row(&row)?;
        assert_eq!(first.normalized().payer_account(), "123456789012");
        assert_eq!(first.normalized().usage_account(), "012345678901");
        for account in ["12345678901", "1234567890123", "1234567890é", "12345678901 "] {
            let row_number = 92;
            for (invalid, field) in [
                (
                    Cur2ExportRow {
                        row_number,
                        payer_account: Some(account),
                        ..row
                    },
                    CurField::PayerAccount,
                ),
                (
                    Cur2ExportRow {
                        row_number,
                        usage_account: Some(account),
                        ..row
                    },
                    CurField::UsageAccount,
                ),
            ] {
                let expected = Cur2AdapterError::InvalidAccount { row_number, field };
                assert_eq!(adapt_cur2_row(&invalid), Err(expected), "{account:?}");
                assert_eq!(adapt_cur2_rows(&[row, invalid]), Err(expected));
            }
        }
        assert_eq!(adapt_cur2_row(&row), Ok(first));
        Ok(())
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::{Cur2AdapterError, Cur2ExportRow, MAX_CUR2_IDENTITY_BYTES, adapt_cur2_row, valid};
    use crate::prices::p01::Currency;

    macro_rules! zeroes_8 {
        () => {
            "00000000"
        };
    }

    macro_rules! zeroes_64 {
        () => {
            concat!(
                zeroes_8!(),
                zeroes_8!(),
                zeroes_8!(),
                zeroes_8!(),
                zeroes_8!(),
                zeroes_8!(),
                zeroes_8!(),
                zeroes_8!()
            )
        };
    }

    macro_rules! zeroes_512 {
        () => {
            concat!(
                zeroes_64!(),
                zeroes_64!(),
                zeroes_64!(),
                zeroes_64!(),
                zeroes_64!(),
                zeroes_64!(),
                zeroes_64!(),
                zeroes_64!()
            )
        };
    }

    macro_rules! zeroes_4096 {
        () => {
            concat!(
                zeroes_512!(),
                zeroes_512!(),
                zeroes_512!(),
                zeroes_512!(),
                zeroes_512!(),
                zeroes_512!(),
                zeroes_512!(),
                zeroes_512!()
            )
        };
    }

    #[kani::proof]
    #[kani::unwind(80)]
    fn reservation_evidence_is_retained_or_rejected_at_the_row_boundary() {
        let choice: u8 = kani::any();
        let arn = match choice {
            0 => "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-123",
            1 => "arn:aws:ec2:us-east-1:123456789012:reserved-instances/*",
            2 => "arn:aws:rds:us-east-1:123456789012:ri:myreservation?",
            3 => "arn:aws-cn:ec2:us-east-1:123456789012:reserved-instances/ri-123",
            4 => "arn:aws:ec2:us-west-2:123456789012:reserved-instances/ri-123",
            5 => "arn:aws:ec2:us-east-1:123456789012:reserved-instances/not-a-reservation-id",
            6 | 7 => "arn:aws:rds:us-east-1:123456789012:ri:myreservedinstance",
            _ => "",
        };
        let row = Cur2ExportRow {
            line_item_type: Some("Fee"),
            reservation_arn: Some(arn),
            service: Some(if matches!(choice, 2 | 7) {
                "AmazonRDS"
            } else {
                "AmazonEC2"
            }),
            ..valid(None)
        };
        match choice {
            0 | 7 => assert_eq!(
                adapt_cur2_row(&row).map(|line| line.reservation_arn()),
                Ok(Some(arn))
            ),
            1..=6 => {
                const VALID_ARN: &str = "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-1";
                let valid_row = Cur2ExportRow {
                    reservation_arn: Some(VALID_ARN),
                    service: Some("AmazonEC2"),
                    ..row
                };
                let first = adapt_cur2_row(&valid_row);
                assert_eq!(first.map(|line| line.reservation_arn()), Ok(Some(VALID_ARN)));
                assert_eq!(
                    adapt_cur2_row(&row),
                    Err(Cur2AdapterError::InvalidReservation { row_number: 91 })
                );
                assert_eq!(adapt_cur2_row(&valid_row), first);
            }
            _ => assert_eq!(
                adapt_cur2_row(&row).map(|line| line.reservation_arn()),
                Ok(None)
            ),
        }
        kani::cover!(choice == 0, "concrete EC2 reservation is retained");
        kani::cover!(choice == 1, "wildcard resource is rejected");
        kani::cover!(choice == 2, "wildcard in a named ID is rejected");
        kani::cover!(choice == 3, "partition mismatch is rejected");
        kani::cover!(choice == 4, "row region mismatch is rejected");
        kani::cover!(choice == 5, "wrong EC2 ID grammar is rejected");
        kani::cover!(choice == 6, "valid RDS reservation cannot evidence an EC2 fee");
        kani::cover!(choice == 7, "valid RDS reservation is retained for an RDS fee");
        kani::cover!(choice == 8, "empty reservation is absence");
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
        kani::cover!(
            choice == 2,
            "resource immediately below the byte limit is retained"
        );
        kani::cover!(choice == 3, "maximum resource size is retained");
        kani::cover!(choice == 4, "one byte above resource limit is rejected");
    }
}
