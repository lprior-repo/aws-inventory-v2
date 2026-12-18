use crate::finance::commitment_charge::{CommitmentComponent, assess_commitment_charge};
use crate::finance::cur2_adapter::{Cur2Line, MAX_CUR2_INTERVAL_BYTES, MAX_CUR2_ROWS};
use crate::prices::p01::Money;
#[cfg(inventory_verus)]
use vstd::prelude::*;

mod decision;
mod summary;

pub use summary::{
    CommitmentSourceCoverage, CommitmentUtilizationSummary, CommitmentUtilizationSummaryError,
    UnknownChargeTotal, summarize_commitment_utilization,
};

pub const MAX_UTILIZATION_WINDOWS: usize = MAX_CUR2_ROWS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RiIdentity<'a> {
    region: RiRegionId<'a>,
    account: RiAccountId<'a>,
    service: RiService,
    resource_id: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiService {
    Ec2,
    Rds,
    ElastiCache,
    Redshift,
    OpenSearch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RiRegionId<'a>(&'a str);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RiAccountId<'a>(&'a str);

impl<'a> RiRegionId<'a> {
    pub const fn as_str(self) -> &'a str {
        self.0
    }
}

impl<'a> RiAccountId<'a> {
    pub const fn as_str(self) -> &'a str {
        self.0
    }
}

impl<'a> RiIdentity<'a> {
    pub fn parse(value: &'a str) -> Option<Self> {
        parse_ri_identity(value)
    }

    pub const fn region(self) -> RiRegionId<'a> {
        self.region
    }

    pub const fn account(self) -> RiAccountId<'a> {
        self.account
    }

    pub const fn service(self) -> RiService {
        self.service
    }

    pub const fn resource_id(self) -> &'a str {
        self.resource_id
    }

    pub fn from_cur2_line(line: &Cur2Line<'a>) -> Option<Self> {
        Self::parse(line.reservation_arn()?)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowCoverage {
    Complete,
    Partial,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UtilizationWindow<'a> {
    identity: Option<RiIdentity<'a>>,
    interval_start: &'a str,
    interval_end: &'a str,
    committed: Money,
    utilized: Money,
    coverage: WindowCoverage,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'a> UtilizationWindow<'a> {
    pub fn new(
        identity: &'a str,
        interval_start: &'a str,
        interval_end: &'a str,
        committed: Money,
        utilized: Money,
        coverage: WindowCoverage,
    ) -> Self {
        Self {
            identity: RiIdentity::parse(identity),
            interval_start,
            interval_end,
            committed,
            utilized,
            coverage,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(numerator: int, denominator: int))]
#[cfg_attr(flux, flux::invariant(0 <= numerator && numerator <= denominator))]
#[cfg_attr(flux, flux::invariant(0 < denominator))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExactRatio {
    #[cfg_attr(flux, flux::field(i128[numerator]))]
    numerator: i128,
    #[cfg_attr(flux, flux::field(i128[denominator]))]
    denominator: i128,
}

impl ExactRatio {
    pub const fn numerator(self) -> i128 {
        self.numerator
    }

    pub const fn denominator(self) -> i128 {
        self.denominator
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommitmentUtilization<'a> {
    identity: RiIdentity<'a>,
    interval_start: &'a str,
    interval_end: &'a str,
    commitment_charge: Money,
    committed: Money,
    utilized: Money,
    unused: Money,
    ratio: ExactRatio,
}

impl<'a> CommitmentUtilization<'a> {
    pub const fn identity(self) -> RiIdentity<'a> {
        self.identity
    }

    pub const fn interval_start(self) -> &'a str {
        self.interval_start
    }

    pub const fn interval_end(self) -> &'a str {
        self.interval_end
    }

    pub const fn commitment_charge(self) -> Money {
        self.commitment_charge
    }

    pub const fn committed(self) -> Money {
        self.committed
    }

    pub const fn utilized(self) -> Money {
        self.utilized
    }

    pub const fn unused(self) -> Money {
        self.unused
    }

    pub const fn ratio(self) -> ExactRatio {
        self.ratio
    }

    pub const fn coverage_qualified_amount(self) -> Money {
        self.utilized
    }

    pub const fn cur_reconciled_amount(self) -> Money {
        self.commitment_charge
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(charge: int, committed: int, utilized: int))]
#[cfg_attr(flux, flux::invariant(0 < charge))]
#[cfg_attr(flux, flux::invariant(0 <= committed))]
#[cfg_attr(flux, flux::invariant(0 <= utilized && utilized <= committed))]
#[cfg_attr(flux, flux::invariant(utilized <= charge))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartialCommitmentUtilization<'a> {
    identity: RiIdentity<'a>,
    interval_start: &'a str,
    interval_end: &'a str,
    #[cfg_attr(flux, flux::field(Money[charge]))]
    commitment_charge: Money,
    #[cfg_attr(flux, flux::field(Money[committed]))]
    observed_committed: Money,
    #[cfg_attr(flux, flux::field(Money[utilized]))]
    observed_utilized: Money,
}

impl<'a> PartialCommitmentUtilization<'a> {
    pub const fn identity(self) -> RiIdentity<'a> {
        self.identity
    }

    pub const fn interval_start(self) -> &'a str {
        self.interval_start
    }

    pub const fn interval_end(self) -> &'a str {
        self.interval_end
    }

    pub const fn commitment_charge(self) -> Money {
        self.commitment_charge
    }

    pub const fn observed_committed(self) -> Money {
        self.observed_committed
    }

    pub const fn observed_utilized(self) -> Money {
        self.observed_utilized
    }

    pub const fn coverage(self) -> WindowCoverage {
        WindowCoverage::Partial
    }

    pub const fn coverage_qualified_amount(self) -> Money {
        self.observed_utilized
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownUtilizationReason {
    TooManyWindows,
    MissingReservationIdentity,
    UnclassifiedCommitmentCharge,
    InvalidWindowIdentity,
    InvalidWindowInterval,
    MissingWindow,
    DuplicateWindows,
    MismatchedInterval,
    CurrencyMismatch,
    InvalidAmounts,
    ChargeDoesNotReconcile,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitmentUtilizationOutcome<'a> {
    #[cfg_attr(flux, flux::variant((CommitmentUtilization<'a>) -> CommitmentUtilizationOutcome[1]))]
    Complete(CommitmentUtilization<'a>),
    #[cfg_attr(flux, flux::variant((PartialCommitmentUtilization<'a>) -> CommitmentUtilizationOutcome[2]))]
    Partial(PartialCommitmentUtilization<'a>),
    #[cfg_attr(flux, flux::variant((UnknownUtilizationReason) -> CommitmentUtilizationOutcome[0]))]
    Unknown(UnknownUtilizationReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        CommitmentUtilizationOutcome::Complete(value) =>
            value.commitment_charge == charge.amount()
                && value.interval_start == charge.usage_interval().start()
                && value.interval_end == charge.usage_interval().end()
                && value.committed == charge.amount()
                && value.cur_reconciled_amount() == value.commitment_charge()
                && value.coverage_qualified_amount() == value.utilized()
                && value.utilized.scaled_units() as int + value.unused.scaled_units() as int
                    == value.committed.scaled_units() as int
                && value.ratio.numerator == value.utilized.scaled_units()
                && value.ratio.denominator == value.committed.scaled_units()
                && exists|index: int| 0 <= index < windows@.len()
                    && windows@[index].identity == Some(value.identity)
                    && windows@[index].interval_start == value.interval_start
                    && windows@[index].interval_end == value.interval_end
                    && windows@[index].coverage == WindowCoverage::Complete
                    && windows@[index].committed == value.committed
                    && windows@[index].utilized == value.utilized,
        CommitmentUtilizationOutcome::Partial(value) =>
            value.commitment_charge == charge.amount()
                && value.interval_start == charge.usage_interval().start()
                && value.interval_end == charge.usage_interval().end()
                && 0 <= value.observed_committed.scaled_units()
                && 0 <= value.observed_utilized.scaled_units()
                && value.observed_utilized.scaled_units() <= value.observed_committed.scaled_units()
                && value.observed_utilized.scaled_units() <= charge.amount().scaled_units()
                && value.coverage() == WindowCoverage::Partial
                && value.coverage_qualified_amount() == value.observed_utilized()
                && exists|index: int| 0 <= index < windows@.len()
                    && windows@[index].identity == Some(value.identity)
                    && windows@[index].interval_start == value.interval_start
                    && windows@[index].interval_end == value.interval_end
                    && windows@[index].coverage == WindowCoverage::Partial
                    && windows@[index].committed == value.observed_committed
                    && windows@[index].utilized == value.observed_utilized,
        CommitmentUtilizationOutcome::Unknown(_) => true,
    },
    windows@.len() == 0 ==> result == CommitmentUtilizationOutcome::Unknown(
        UnknownUtilizationReason::MissingWindow,
    ),
))]
pub fn assess_commitment_utilization<'a>(
    charge: &Cur2Line<'a>,
    windows: &[UtilizationWindow<'_>],
) -> CommitmentUtilizationOutcome<'a> {
    if windows.len() > MAX_UTILIZATION_WINDOWS {
        return unknown(UnknownUtilizationReason::TooManyWindows);
    }
    if windows.is_empty() {
        return unknown(UnknownUtilizationReason::MissingWindow);
    }
    let Some(identity) = RiIdentity::from_cur2_line(charge) else {
        return unknown(UnknownUtilizationReason::MissingReservationIdentity);
    };
    let Ok(charge_assessment) = assess_commitment_charge(charge, "No Upfront", None) else {
        return unknown(UnknownUtilizationReason::UnclassifiedCommitmentCharge);
    };
    if charge_assessment.component() != CommitmentComponent::CommitmentFee {
        return unknown(UnknownUtilizationReason::UnclassifiedCommitmentCharge);
    }
    let interval = charge.usage_interval();
    if !valid_interval_text(interval.start()) || !valid_interval_text(interval.end()) {
        return unknown(UnknownUtilizationReason::InvalidWindowInterval);
    }
    let window = match matching_window(identity, interval.start(), interval.end(), windows) {
        Ok(window) => window,
        Err(reason) => return unknown(reason),
    };
    match window.coverage {
        WindowCoverage::Complete => calculate(
            identity,
            interval.start(),
            interval.end(),
            charge.amount(),
            window,
        ),
        WindowCoverage::Partial => calculate_partial(
            identity,
            interval.start(),
            interval.end(),
            charge.amount(),
            window,
        ),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        CommitmentUtilizationOutcome::Partial(value) =>
            value.commitment_charge == charge
                && value.identity == identity
                && value.interval_start == interval_start
                && value.interval_end == interval_end
                && value.observed_committed == window.committed
                && value.observed_utilized == window.utilized
                && 0 <= value.observed_committed.scaled_units()
                && 0 <= value.observed_utilized.scaled_units()
                && value.observed_utilized.scaled_units() <= value.observed_committed.scaled_units()
                && value.observed_utilized.scaled_units() <= charge.scaled_units()
                && value.coverage() == WindowCoverage::Partial
                && value.coverage_qualified_amount() == window.utilized,
        CommitmentUtilizationOutcome::Unknown(_) => true,
        CommitmentUtilizationOutcome::Complete(_) => false,
    },
))]
fn calculate_partial<'a>(
    identity: RiIdentity<'a>,
    interval_start: &'a str,
    interval_end: &'a str,
    charge: Money,
    window: &UtilizationWindow<'_>,
) -> CommitmentUtilizationOutcome<'a> {
    if charge.currency() != window.committed.currency()
        || charge.currency() != window.utilized.currency()
    {
        return unknown(UnknownUtilizationReason::CurrencyMismatch);
    }
    let Some(amounts) = decision::partial_amounts(
        charge.scaled_units(),
        window.committed.scaled_units(),
        window.utilized.scaled_units(),
    ) else {
        return unknown(UnknownUtilizationReason::InvalidAmounts);
    };
    let currency = charge.currency();
    CommitmentUtilizationOutcome::Partial(PartialCommitmentUtilization {
        identity,
        interval_start,
        interval_end,
        commitment_charge: charge,
        observed_committed: Money::new(amounts.observed_committed, currency),
        observed_utilized: Money::new(amounts.observed_utilized, currency),
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        CommitmentUtilizationOutcome::Complete(value) =>
            value.identity == identity
                && value.interval_start == interval_start
                && value.interval_end == interval_end
                && value.commitment_charge == charge
                && value.committed == window.committed
                && value.utilized == window.utilized
                && value.cur_reconciled_amount() == charge
                && value.coverage_qualified_amount() == window.utilized
                && value.utilized.scaled_units() as int + value.unused.scaled_units() as int
                    == value.committed.scaled_units() as int
                && value.ratio.numerator == value.utilized.scaled_units()
                && value.ratio.denominator == value.committed.scaled_units(),
        CommitmentUtilizationOutcome::Unknown(_) => true,
        CommitmentUtilizationOutcome::Partial(_) => false,
    },
))]
fn calculate<'a>(
    identity: RiIdentity<'a>,
    interval_start: &'a str,
    interval_end: &'a str,
    charge: Money,
    window: &UtilizationWindow<'_>,
) -> CommitmentUtilizationOutcome<'a> {
    if charge.currency() != window.committed.currency()
        || charge.currency() != window.utilized.currency()
    {
        return unknown(UnknownUtilizationReason::CurrencyMismatch);
    }
    let Some(amounts) = decision::exact_amounts(
        charge.scaled_units(),
        window.committed.scaled_units(),
        window.utilized.scaled_units(),
        window.coverage == WindowCoverage::Complete,
    ) else {
        return unknown(
            if window.committed.scaled_units() <= 0
                || window.utilized.scaled_units() < 0
                || window.utilized.scaled_units() > window.committed.scaled_units()
            {
                UnknownUtilizationReason::InvalidAmounts
            } else {
                UnknownUtilizationReason::ChargeDoesNotReconcile
            },
        );
    };
    let currency = charge.currency();
    CommitmentUtilizationOutcome::Complete(CommitmentUtilization {
        identity,
        interval_start,
        interval_end,
        commitment_charge: charge,
        committed: Money::new(amounts.committed, currency),
        utilized: Money::new(amounts.utilized, currency),
        unused: Money::new(amounts.unused, currency),
        ratio: ExactRatio {
            numerator: amounts.utilized,
            denominator: amounts.committed,
        },
    })
}

fn unknown<'a>(reason: UnknownUtilizationReason) -> CommitmentUtilizationOutcome<'a> {
    CommitmentUtilizationOutcome::Unknown(reason)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result->Ok_0.identity == Some(identity)
        && result->Ok_0.interval_start == interval_start
        && result->Ok_0.interval_end == interval_end,
))]
fn matching_window<'window, 'data>(
    identity: RiIdentity<'_>,
    interval_start: &str,
    interval_end: &str,
    windows: &'window [UtilizationWindow<'data>],
) -> Result<&'window UtilizationWindow<'data>, UnknownUtilizationReason> {
    let mut identity_seen = false;
    let mut overlapping_window_seen = false;
    let mut exact_match = None;
    for window in windows {
        if !valid_interval_text(window.interval_start) || !valid_interval_text(window.interval_end)
        {
            return Err(UnknownUtilizationReason::InvalidWindowInterval);
        }
        let Some(window_identity) = window.identity else {
            return Err(UnknownUtilizationReason::InvalidWindowIdentity);
        };
        if window_identity != identity {
            continue;
        }
        identity_seen = true;
        let exact_interval = timestamp_cmp(window.interval_start, interval_start)
            == Some(core::cmp::Ordering::Equal)
            && timestamp_cmp(window.interval_end, interval_end) == Some(core::cmp::Ordering::Equal);
        let overlaps = intervals_overlap(
            window.interval_start,
            window.interval_end,
            interval_start,
            interval_end,
        )
        .ok_or(UnknownUtilizationReason::InvalidWindowInterval)?;
        if exact_interval || overlaps {
            if exact_match.is_some() || overlapping_window_seen {
                return Err(UnknownUtilizationReason::DuplicateWindows);
            }
            if exact_interval {
                exact_match = Some(window);
            } else {
                overlapping_window_seen = true;
            }
        }
    }
    if exact_match.is_some() && overlapping_window_seen {
        return Err(UnknownUtilizationReason::DuplicateWindows);
    }
    match exact_match {
        Some(window) => Ok(window),
        None if identity_seen => Err(UnknownUtilizationReason::MismatchedInterval),
        None => Err(UnknownUtilizationReason::MissingWindow),
    }
}

fn timestamp_cmp(left: &str, right: &str) -> Option<core::cmp::Ordering> {
    let left_bytes = left.as_bytes();
    let right_bytes = right.as_bytes();
    let base_order = left_bytes.get(..19)?.cmp(right_bytes.get(..19)?);
    if base_order != core::cmp::Ordering::Equal {
        return Some(base_order);
    }
    let left_fraction_end = left_bytes.len().checked_sub(1)?;
    let right_fraction_end = right_bytes.len().checked_sub(1)?;
    let left_fraction = if left_bytes.len() == 20 {
        left_bytes.get(19..19)?
    } else {
        left_bytes.get(20..left_fraction_end)?
    };
    let right_fraction = if right_bytes.len() == 20 {
        right_bytes.get(19..19)?
    } else {
        right_bytes.get(20..right_fraction_end)?
    };
    for index in 0..left_fraction.len().max(right_fraction.len()) {
        let left_digit = match left_fraction.get(index) {
            Some(digit) => *digit,
            None => b'0',
        };
        let right_digit = match right_fraction.get(index) {
            Some(digit) => *digit,
            None => b'0',
        };
        let order = left_digit.cmp(&right_digit);
        if order != core::cmp::Ordering::Equal {
            return Some(order);
        }
    }
    Some(core::cmp::Ordering::Equal)
}

#[cfg_attr(inventory_verus, verus_verify)]
fn intervals_overlap(
    left_start: &str,
    left_end: &str,
    right_start: &str,
    right_end: &str,
) -> Option<bool> {
    use core::cmp::Ordering;

    if timestamp_cmp(left_start, left_end)? != Ordering::Less
        || timestamp_cmp(right_start, right_end)? != Ordering::Less
    {
        return None;
    }
    Some(
        timestamp_cmp(left_start, right_end)? == Ordering::Less
            && timestamp_cmp(right_start, left_end)? == Ordering::Less,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
fn valid_interval_text(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 20
        || bytes.len() > MAX_CUR2_INTERVAL_BYTES
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || bytes.get(10) != Some(&b'T')
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
        || bytes.last() != Some(&b'Z')
    {
        return false;
    }
    let fractional = if bytes.len() == 20 {
        true
    } else if bytes.get(19) == Some(&b'.') && bytes.len() > 21 {
        let Some(fraction_end) = bytes.len().checked_sub(1) else {
            return false;
        };
        bytes
            .get(20..fraction_end)
            .is_some_and(|fraction| fraction.iter().all(u8::is_ascii_digit))
    } else {
        false
    };
    if !fractional
        || !bytes.get(..19).is_some_and(|prefix| {
            prefix
                .iter()
                .enumerate()
                .all(|(index, byte)| matches!(index, 4 | 7 | 10 | 13 | 16) || byte.is_ascii_digit())
        })
    {
        return false;
    }
    let Some(year) = decimal_component(bytes, 0, 4) else {
        return false;
    };
    let Some(month) = decimal_component(bytes, 5, 7) else {
        return false;
    };
    let Some(day) = decimal_component(bytes, 8, 10) else {
        return false;
    };
    let Some(hour) = decimal_component(bytes, 11, 13) else {
        return false;
    };
    let Some(minute) = decimal_component(bytes, 14, 16) else {
        return false;
    };
    let Some(second) = decimal_component(bytes, 17, 19) else {
        return false;
    };
    let Ok(month) = u8::try_from(month) else {
        return false;
    };
    let Ok(month) = time::Month::try_from(month) else {
        return false;
    };
    let Ok(day) = u8::try_from(day) else {
        return false;
    };
    time::Date::from_calendar_date(i32::from(year), month, day).is_ok()
        && hour <= 23
        && minute <= 59
        && second <= 59
}

fn decimal_component(bytes: &[u8], start: usize, end: usize) -> Option<u16> {
    bytes
        .get(start..end)?
        .iter()
        .try_fold(0_u16, |value, byte| {
            if !byte.is_ascii_digit() {
                return None;
            }
            value
                .checked_mul(10)?
                .checked_add(u16::from(byte.checked_sub(b'0')?))
        })
}

#[cfg_attr(inventory_verus, verus_verify)]
fn parse_ri_identity(value: &str) -> Option<RiIdentity<'_>> {
    if value.is_empty()
        || value.len() > crate::finance::cur2_adapter::MAX_CUR2_IDENTITY_BYTES
        || !value.bytes().all(|byte| (0x21..=0x7e).contains(&byte))
    {
        return None;
    }
    let body = value.strip_prefix("arn:")?;
    let mut parts = body.splitn(5, ':');
    let partition = parts.next()?;
    let service = parts.next()?;
    let region = parts.next()?;
    let account = parts.next()?;
    let resource = parts.next()?;
    if !inventory_core::inventory::RegionId::is_valid(region)
        || !inventory_core::inventory::AccountId::is_valid(account)
        || partition != partition_for_region(region)?
    {
        return None;
    }
    let (service, resource_id) = parse_reservation_resource(service, resource)?;
    Some(RiIdentity {
        region: RiRegionId(region),
        account: RiAccountId(account),
        service,
        resource_id,
    })
}

fn parse_reservation_resource<'a>(
    service: &str,
    resource: &'a str,
) -> Option<(RiService, &'a str)> {
    let (service, identifier) = match service {
        "ec2" => {
            let (kind, identifier) = resource.split_once('/')?;
            let valid = (kind == "reserved-instances" && valid_ec2_reservation_id(identifier))
                || (kind == "reserved-instance-exchange"
                    && identifier
                        .strip_prefix("riex-")
                        .is_some_and(valid_ec2_exchange_id));
            if !valid {
                return None;
            }
            (RiService::Ec2, identifier)
        }
        "rds" => (RiService::Rds, resource.strip_prefix("ri:")?),
        "elasticache" => (
            RiService::ElastiCache,
            resource.strip_prefix("reserved-instance:")?,
        ),
        "redshift" => (RiService::Redshift, resource.strip_prefix("reservednode:")?),
        "es" => (
            RiService::OpenSearch,
            resource.strip_prefix("reservedInstance/")?,
        ),
        _ => return None,
    };
    let valid = match service {
        RiService::Ec2 => {
            valid_ec2_reservation_id(identifier)
                || identifier
                    .strip_prefix("riex-")
                    .is_some_and(valid_ec2_exchange_id)
        }
        RiService::Rds | RiService::ElastiCache => valid_named_id(identifier),
        RiService::Redshift | RiService::OpenSearch => valid_uuid(identifier),
    };
    valid.then_some((service, identifier))
}

#[cfg_attr(inventory_verus, verus_verify)]
fn partition_for_region(region: &str) -> Option<&'static str> {
    use inventory_core::inventory::RegionId;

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

fn valid_ec2_reservation_id(value: &str) -> bool {
    match value.strip_prefix("ri-") {
        Some(hex) => {
            (1..=17).contains(&hex.len()) && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
        }
        None => valid_uuid(value),
    }
}

fn valid_ec2_exchange_id(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(index, byte)| match index {
            8 | 13 | 18 | 23 => byte == b'-',
            0..=7 => byte.is_ascii_alphanumeric(),
            _ => byte.is_ascii_hexdigit(),
        })
}

fn valid_uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(index, byte)| match index {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
}

fn valid_named_id(value: &str) -> bool {
    let Some(first) = value.bytes().next() else {
        return false;
    };
    let mut previous_hyphen = false;
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    for byte in value.bytes().skip(1) {
        if byte == b'-' {
            if previous_hyphen {
                return false;
            }
            previous_hyphen = true;
        } else if byte.is_ascii_alphanumeric() {
            previous_hyphen = false;
        } else {
            return false;
        }
    }
    !previous_hyphen
}
