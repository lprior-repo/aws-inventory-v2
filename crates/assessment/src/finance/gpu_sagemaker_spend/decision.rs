#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

use super::{
    GpuSageMakerSpend, GpuSageMakerSpendError, ServiceSpendTotal, SpendContribution,
    SpendEvidenceState, SpendGroup, SpendProduct, UnclassifiedSpendTotal,
};

use crate::finance::cur_line::BillingPeriod;
use crate::prices::p01::{Currency, DecimalScaled, Money, PriceError};
use core::cmp::Ordering;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(service: &str) -> u8[
    if service@ == "AmazonSageMaker"@ || service@ == "Amazon SageMaker"@ || service@ == "Amazon SageMaker AI"@ || service@ == "SageMaker"@ { 1 }
    else if service@ == "EC2"@ || service@ == "AmazonEC2"@ || service@ == "Amazon Elastic Compute Cloud"@ || service@ == "Amazon Elastic Compute Cloud - Compute"@ { 2 }
    else { 0 }
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == service_code_result(service),))]
fn service_code(service: &str) -> u8 {
    if service == "AmazonSageMaker"
        || service == "Amazon SageMaker"
        || service == "Amazon SageMaker AI"
        || service == "SageMaker"
    {
        1
    } else if service == "EC2"
        || service == "AmazonEC2"
        || service == "Amazon Elastic Compute Cloud"
        || service == "Amazon Elastic Compute Cloud - Compute"
    {
        2
    } else {
        0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(service_code: u8, eligible_line_item: bool, sagemaker_usage: bool, gpu_usage: bool) -> SpendProduct[
    if eligible_line_item && service_code == 1 && sagemaker_usage { 2 }
    else if eligible_line_item && service_code == 2 && gpu_usage { 1 }
    else { 0 }
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == product_code_result(service_code, eligible_line_item, sagemaker_usage, gpu_usage),))]
fn classify_codes(
    service_code: u8,
    eligible_line_item: bool,
    sagemaker_usage: bool,
    gpu_usage: bool,
) -> SpendProduct {
    if eligible_line_item && service_code == 1 && sagemaker_usage {
        SpendProduct::SageMaker
    } else if eligible_line_item && service_code == 2 && gpu_usage {
        SpendProduct::GpuInstance
    } else {
        SpendProduct::Unclassified
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(service: &str, line_item_type: &str, usage: &str) -> SpendProduct[
    if eligible_line_item(line_item_type) && service_code(service) == 1 && sagemaker_instance_usage(usage) { 2 }
    else if eligible_line_item(line_item_type) && service_code(service) == 2 && gpu_instance_usage(usage) { 1 }
    else { 0 }
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == product_code_result(service_code_result(service), eligible_line_item(line_item_type), sagemaker_instance_usage(usage), gpu_instance_usage(usage))
        && (service@ == "EC2"@ && line_item_type@ == "Usage"@ && usage@ == "mystery-BoxUsage:p5.48xlarge"@ ==> result == SpendProduct::Unclassified)
        && (service@ == "EC2"@ && line_item_type@ == "Usage"@ && usage@ == "USW2-BoxUsage:p5.48xlarge"@ ==> result == SpendProduct::GpuInstance),
))]
pub(super) fn classify_product(
    service: &str,
    line_item_type: &str,
    usage: &str,
) -> SpendProduct {
    classify_codes(
        service_code(service),
        eligible_line_item(line_item_type),
        sagemaker_instance_usage(usage),
        gpu_instance_usage(usage),
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(line_item_type: &str) -> bool[line_item_type == "Usage"@ || line_item_type == "DiscountedUsage"@ || line_item_type == "SavingsPlanCoveredUsage"@]))]
fn eligible_line_item(line_item_type: &str) -> bool {
    line_item_type == "Usage"
        || line_item_type == "DiscountedUsage"
        || line_item_type == "SavingsPlanCoveredUsage"
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(usage: &str) -> bool))]
fn sagemaker_instance_usage(usage: &str) -> bool {
    let Some(instance_type) = usage.strip_prefix("ml.") else {
        return false;
    };
    is_gpu_instance_type(instance_type)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(usage: &str) -> bool{v:
    (usage@ == "mystery-BoxUsage:p5.48xlarge"@ ==> !v)
        && (usage@ == "A1BC-BoxUsage:p5.48xlarge"@ ==> !v)
        && (usage@ == "USW2-BoxUsage:p5.48xlarge"@ ==> v)
}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (usage@ == "mystery-BoxUsage:p5.48xlarge"@ ==> !result)
        && (usage@ == "A1BC-BoxUsage:p5.48xlarge"@ ==> !result)
        && (usage@ == "USW2-BoxUsage:p5.48xlarge"@ ==> result),
))]
fn gpu_instance_usage(usage: &str) -> bool {
    let Some((usage_prefix, instance_type)) = usage.rsplit_once(':') else {
        return false;
    };
    let Some(usage_kind) = usage_prefix.rsplit('-').next() else {
        return false;
    };
    if usage_kind != "BoxUsage" && usage_kind != "SpotUsage" {
        return false;
    }
    let valid_prefix = if usage_prefix == usage_kind {
        true
    } else {
        let Some(region_prefix) = usage_prefix.strip_suffix(usage_kind) else {
            return false;
        };
        let Some(region) = region_prefix.strip_suffix('-') else {
            return false;
        };
        valid_usage_region(region)
    };
    valid_prefix && is_gpu_instance_type(instance_type)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(region: &str) -> bool{v:
    (region@ == "USW2"@ ==> v)
        && (region@ == "mystery"@ ==> !v)
        && (region@ == "A1BC"@ ==> !v)
}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (region@ == "USW2"@ ==> result)
        && (region@ == "mystery"@ ==> !result)
        && (region@ == "A1BC"@ ==> !result),
))]
fn valid_usage_region(region: &str) -> bool {
    let bytes = region.as_bytes();
    bytes.len() == 4
        && bytes.first().is_some_and(u8::is_ascii_uppercase)
        && bytes.get(1).is_some_and(u8::is_ascii_uppercase)
        && bytes.get(2).is_some_and(u8::is_ascii_uppercase)
        && bytes.get(3).is_some_and(u8::is_ascii_digit)
}

#[cfg_attr(inventory_verus, verus_verify)]
fn is_gpu_instance_type(instance_type: &str) -> bool {
    let Some((family, size)) = instance_type.split_once('.') else {
        return false;
    };
    is_gpu_instance_parts(family, size)
}

#[cfg_attr(inventory_verus, verus_verify)]
fn is_gpu_instance_parts(family: &str, size: &str) -> bool {
    let gpu_family = matches!(
        family,
        "p2" | "p3" | "p3dn" | "p4d" | "p4de" | "p5" | "p5e" | "p5en" | "p6-b200"
            | "g2" | "g3" | "g3s" | "g4ad" | "g4dn" | "g5" | "g5g" | "g6" | "g6e" | "gr6"
    );
    gpu_family && valid_gpu_size(size)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(size: &str) -> bool))]
fn valid_gpu_size(size: &str) -> bool {
    matches!(
        size,
        "xlarge" | "2xlarge" | "4xlarge" | "8xlarge" | "12xlarge" | "16xlarge"
            | "24xlarge" | "32xlarge" | "48xlarge" | "metal" | "12metal" | "24metal"
    )
}

pub(super) fn aggregate<'a>(
    line_count: usize,
    mut contributions: Vec<SpendContribution<'a>>,
) -> Result<GpuSageMakerSpend<'a>, GpuSageMakerSpendError> {
    contributions.sort_unstable_by(compare_contributions);
    let mut output = SpendOutput::reserve(contributions.len())?;
    for rows in contributions.chunk_by(|left, right| compare_group_key(left, right).is_eq()) {
        if let Some(first) = rows.first() {
            publish_group(&mut output, *first, rows)?;
        }
    }
    if output.service_total_carry != 0 {
        return Err(GpuSageMakerSpendError::Total(PriceError::Overflow));
    }
    Ok(output.finish(line_count))
}

struct SpendOutput<'a> {
    groups: Vec<SpendGroup<'a>>,
    service_totals: Vec<ServiceSpendTotal<'a>>,
    unclassified_totals: Vec<UnclassifiedSpendTotal<'a>>,
    recognized_lines: usize,
    unclassified_lines: usize,
    service_total_carry: i64,
}

impl<'a> SpendOutput<'a> {
    fn reserve(capacity: usize) -> Result<Self, GpuSageMakerSpendError> {
        let mut groups = Vec::new();
        groups
            .try_reserve_exact(capacity)
            .map_err(|_| GpuSageMakerSpendError::AllocationFailure)?;
        let mut service_totals = Vec::new();
        service_totals
            .try_reserve_exact(capacity)
            .map_err(|_| GpuSageMakerSpendError::AllocationFailure)?;
        let mut unclassified_totals = Vec::new();
        unclassified_totals
            .try_reserve_exact(capacity)
            .map_err(|_| GpuSageMakerSpendError::AllocationFailure)?;
        Ok(Self {
            groups,
            service_totals,
            unclassified_totals,
            recognized_lines: 0,
            unclassified_lines: 0,
            service_total_carry: 0,
        })
    }

    fn finish(self, line_count: usize) -> GpuSageMakerSpend<'a> {
        GpuSageMakerSpend {
            evidence_state: if self.unclassified_lines == 0 {
                SpendEvidenceState::Unverified
            } else {
                SpendEvidenceState::Partial
            },
            evidence: super::SpendCoverageEvidence {
                recognized_lines: self.recognized_lines,
                unclassified_lines: self.unclassified_lines,
                observed_lines: line_count,
            },
            line_count,
            groups: self.groups,
            service_totals: self.service_totals,
            unclassified_totals: self.unclassified_totals,
        }
    }
}

fn publish_group<'a>(
    output: &mut SpendOutput<'a>,
    first: SpendContribution<'a>,
    rows: &[SpendContribution<'a>],
) -> Result<(), GpuSageMakerSpendError> {
    let (amount, usage_amount) = sum_group(rows, first.currency)?;
    let line_count = rows.len();
    output.groups.push(SpendGroup {
        product: first.product,
        payer_account: first.payer_account,
        usage_account: first.usage_account,
        region: first.region,
        service: first.service,
        period: first.period,
        resource_id: first.resource_id,
        line_item_type: first.line_item_type,
        reservation_arn: first.reservation_arn,
        usage: first.usage,
        interval: first.interval,
        usage_amount,
        currency: first.currency,
        amount,
        line_count,
    });
    if first.product == SpendProduct::Unclassified {
        output.unclassified_lines = output
            .unclassified_lines
            .checked_add(line_count)
            .ok_or(GpuSageMakerSpendError::TooManyLines)?;
        output.unclassified_totals.push(unclassified_total(
            first,
            amount,
            usage_amount,
            line_count,
        ));
    } else {
        output.recognized_lines = output
            .recognized_lines
            .checked_add(line_count)
            .ok_or(GpuSageMakerSpendError::TooManyLines)?;
        include_service_total(output, first, amount, line_count)?;
    }
    Ok(())
}

#[derive(Default)]
struct SignedAccumulator {
    units: i128,
    carry: i64,
}

impl SignedAccumulator {
    fn add(&mut self, value: i128) -> Result<(), PriceError> {
        let (units, overflowed) = self.units.overflowing_add(value);
        if overflowed {
            self.carry = if value > 0 {
                self.carry.checked_add(1)
            } else {
                self.carry.checked_sub(1)
            }
            .ok_or(PriceError::Overflow)?;
        }
        self.units = units;
        Ok(())
    }

    fn finish_units(self) -> Result<i128, PriceError> {
        if self.carry == 0 {
            Ok(self.units)
        } else {
            Err(PriceError::Overflow)
        }
    }

    fn finish(self, currency: Currency) -> Result<Money, PriceError> {
        self.finish_units().map(|units| Money::new(units, currency))
    }
}

fn sum_group(
    rows: &[SpendContribution<'_>],
    currency: Currency,
) -> Result<(Money, DecimalScaled), GpuSageMakerSpendError> {
    let (total, usage_amount) = rows.iter().try_fold(
        (SignedAccumulator::default(), SignedAccumulator::default()),
        |(mut total, mut usage_amount), row| {
            total
                .add(row.amount.scaled_units())
                .map_err(GpuSageMakerSpendError::Total)?;
            usage_amount
                .add(row.usage_amount.scaled_units())
                .map_err(GpuSageMakerSpendError::Total)?;
            Ok::<_, GpuSageMakerSpendError>((total, usage_amount))
        },
    )?;
    let amount = total
        .finish(currency)
        .map_err(GpuSageMakerSpendError::Total)?;
    let usage_amount = usage_amount
        .finish_units()
        .map(DecimalScaled::from_scaled)
        .map_err(GpuSageMakerSpendError::Total)?;
    Ok((amount, usage_amount))
}

fn unclassified_total<'a>(
    contribution: SpendContribution<'a>,
    amount: Money,
    usage_amount: DecimalScaled,
    line_count: usize,
) -> UnclassifiedSpendTotal<'a> {
    UnclassifiedSpendTotal {
        service: contribution.service,
        payer_account: contribution.payer_account,
        usage_account: contribution.usage_account,
        region: contribution.region,
        period: contribution.period,
        resource_id: contribution.resource_id,
        line_item_type: contribution.line_item_type,
        reservation_arn: contribution.reservation_arn,
        usage: contribution.usage,
        interval: contribution.interval,
        usage_amount,
        currency: contribution.currency,
        amount,
        line_count,
    }
}

fn include_service_total<'a>(
    output: &mut SpendOutput<'a>,
    contribution: SpendContribution<'a>,
    amount: Money,
    line_count: usize,
) -> Result<(), GpuSageMakerSpendError> {
    if let Some(total) = output.service_totals.last_mut()
        && same_service_total(total, contribution)
    {
        let mut amount_total = SignedAccumulator {
            units: total.amount.scaled_units(),
            carry: output.service_total_carry,
        };
        amount_total
            .add(amount.scaled_units())
            .map_err(GpuSageMakerSpendError::Total)?;
        total.amount = Money::new(amount_total.units, contribution.currency);
        total.line_count = total
            .line_count
            .checked_add(line_count)
            .ok_or(GpuSageMakerSpendError::TooManyLines)?;
        output.service_total_carry = amount_total.carry;
        return Ok(());
    }
    if output.service_total_carry != 0 {
        return Err(GpuSageMakerSpendError::Total(PriceError::Overflow));
    }
    output.service_totals.push(ServiceSpendTotal {
        product: contribution.product,
        payer_account: contribution.payer_account,
        usage_account: contribution.usage_account,
        region: contribution.region,
        service: contribution.service,
        period: contribution.period,
        currency: contribution.currency,
        amount,
        line_count,
    });
    Ok(())
}

fn same_service_total(
    total: &ServiceSpendTotal<'_>,
    contribution: SpendContribution<'_>,
) -> bool {
    total.product == contribution.product
        && total.payer_account == contribution.payer_account
        && total.usage_account == contribution.usage_account
        && total.region == contribution.region
        && total.service == contribution.service
        && total.period.year() == contribution.period.year()
        && total.period.month() == contribution.period.month()
        && total.currency == contribution.currency
}

fn compare_contributions(left: &SpendContribution<'_>, right: &SpendContribution<'_>) -> Ordering {
    compare_group_key(left, right)
        .then_with(|| left.amount.scaled_units().cmp(&right.amount.scaled_units()))
        .then_with(|| left.usage_amount.scaled_units().cmp(&right.usage_amount.scaled_units()))
}

fn compare_group_key(left: &SpendContribution<'_>, right: &SpendContribution<'_>) -> Ordering {
    compare_service_key(left, right)
        .then_with(|| left.resource_id.cmp(&right.resource_id))
        .then_with(|| left.line_item_type.cmp(right.line_item_type))
        .then_with(|| left.reservation_arn.cmp(&right.reservation_arn))
        .then_with(|| left.usage.cmp(right.usage))
        .then_with(|| left.interval.start().cmp(right.interval.start()))
        .then_with(|| left.interval.end().cmp(right.interval.end()))
}

fn compare_service_key(
    left: &SpendContribution<'_>,
    right: &SpendContribution<'_>,
) -> Ordering {
    left.product
        .cmp(&right.product)
        .then_with(|| left.payer_account.cmp(right.payer_account))
        .then_with(|| left.usage_account.cmp(&right.usage_account))
        .then_with(|| left.region.cmp(right.region))
        .then_with(|| left.service.cmp(right.service))
        .then_with(|| compare_period(left.period, right.period))
        .then_with(|| left.currency.code().cmp(&right.currency.code()))
}

fn compare_period(left: BillingPeriod<'_>, right: BillingPeriod<'_>) -> Ordering {
    left.year()
        .cmp(&right.year())
        .then_with(|| left.month().cmp(&right.month()))
}

#[cfg(inventory_verus)]
verus! {
    closed spec fn service_code_result(service: &str) -> u8 {
        if service@ == "AmazonSageMaker"@ || service@ == "Amazon SageMaker"@
            || service@ == "Amazon SageMaker AI"@ || service@ == "SageMaker"@ { 1 }
        else if service@ == "EC2"@ || service@ == "AmazonEC2"@
            || service@ == "Amazon Elastic Compute Cloud"@
            || service@ == "Amazon Elastic Compute Cloud - Compute"@ { 2 }
        else { 0 }
    }

    proof fn classifier_distinguishes_recognized_and_unclassified_cases() {
        assert(classify_codes(2, true, false, true) == SpendProduct::GpuInstance);
        assert(classify_codes(1, true, true, false) == SpendProduct::SageMaker);
        assert(classify_codes(1, true, false, false) == SpendProduct::Unclassified);
        assert(classify_codes(2, true, false, false) == SpendProduct::Unclassified);
        assert(classify_codes(0, true, true, true) == SpendProduct::Unclassified);
        assert(classify_codes(1, false, true, false) == SpendProduct::Unclassified);
        assert(!gpu_instance_usage("mystery-BoxUsage:p5.48xlarge"));
        assert(!gpu_instance_usage("A1BC-BoxUsage:p5.48xlarge"));
        assert(!valid_usage_region("A1BC"));
        assert(valid_usage_region("USW2"));
        assert(gpu_instance_usage("USW2-BoxUsage:p5.48xlarge"));
        assert(classify_product("EC2", "Usage", "mystery-BoxUsage:p5.48xlarge")
            == SpendProduct::Unclassified);
        assert(classify_product("EC2", "Usage", "USW2-BoxUsage:p5.48xlarge")
            == SpendProduct::GpuInstance);
        assert(classify_product("EC2", "Usage", "A1BC-BoxUsage:p5.48xlarge")
            == SpendProduct::Unclassified);
    }

    closed spec fn product_code_result(
        service_code: u8,
        eligible_line_item: bool,
        sagemaker_usage: bool,
        gpu_usage: bool,
    ) -> SpendProduct {
        if eligible_line_item && service_code == 1 && sagemaker_usage { SpendProduct::SageMaker }
        else if eligible_line_item && service_code == 2 && gpu_usage { SpendProduct::GpuInstance }
        else { SpendProduct::Unclassified }
    }
}
