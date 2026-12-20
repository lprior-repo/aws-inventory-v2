//! Subject- and scope-bound storage pricing for the native webs03 consumer.
//!
//! The lower-level deployment adapter accepts an already resolved price. This
//! module is the production boundary: it validates the resource/scope and the
//! complete storage query, resolves the price from the supplied price index,
//! and only then calls the verified pure assessment core.

use inventory_core::inventory::{ResourceKey, ScopeKey};
use inventory_fleet_core::Partition;

use super::{
    DeploymentError, DeploymentInput, DeploymentOutput, STORAGE_SCALE, StoragePriceBinding,
    StoragePriceEvidence, finding_for, storage_excess_price,
};
use crate::evidence::fact::ResourceScope;
use crate::prices::p01::{Currency, Unit};
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::p05::{StoragePricingError, StorageQuery, price_storage};
use crate::report::action_plan::{ActionPlanError, ActionPlanReport, ActionScheduleInput};
use crate::waste::webs03::{
    Assessment, CheckId, DependencyScope, DeploymentEvidence, Unpriced, assess,
};

#[derive(Debug, thiserror::Error)]
pub enum BoundStorageError {
    #[error(transparent)]
    Deployment(#[from] DeploymentError),
    #[error(transparent)]
    Pricing(#[from] StoragePricingError),
    #[error(transparent)]
    ActionPlan(#[from] ActionPlanError),
    #[error("storage resource and scope do not describe the same EBS volume subject")]
    SubjectScopeMismatch,
    #[error("storage price query does not describe the subject's gp3 region, service, and dimensions")]
    PriceScopeMismatch,
    #[error("storage price query provisioned quantity does not match the observed subject evidence")]
    PriceQuantityMismatch,
    #[error("storage assessment output does not belong to the supplied subject, check, and scope")]
    OutputMismatch,
    #[error("storage price quote instant is incompatible with the observation instant")]
    PriceInstantMismatch,
    #[error("storage price effective interval does not cover the quote and observation instants")]
    PriceIntervalMismatch,
    #[error("storage assessment output does not preserve the supplied price source")]
    PriceSourceMismatch,
}

/// All identity, observation, and pricing evidence required by the production
/// storage consumer. `query` is resolved against `index`; no caller-supplied
/// excess quantity or monthly amount is accepted here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundStorageInput<'a> {
    pub check: CheckId,
    pub resource: &'a ResourceKey,
    pub scope: &'a ScopeKey,
    pub evidence_source: &'a [u8],
    pub evidence_reference: [u8; 32],
    pub period: u64,
    pub observed_at_ms: u64,
    pub evidence: DeploymentEvidence,
    pub query: StorageQuery<'a>,
}

fn hash_part(hash: &mut blake3::Hasher, value: &[u8]) {
    hash.update(&(value.len() as u64).to_le_bytes());
    hash.update(value);
}

/// Bind the complete scope, including parent/branch/context, rather than
/// collapsing distinct scopes to their account/region/service prefix.
fn canonical_scope_id(scope: &ScopeKey) -> [u8; 32] {
    let mut hash = blake3::Hasher::new();
    hash.update(b"aws-inventory/webs03/scope/v1\0");
    for part in [
        scope.account().as_str(),
        scope.region().as_str(),
        scope.service().as_str(),
        scope.operation().as_str(),
    ] {
        hash_part(&mut hash, part.as_bytes());
    }
    match scope.parent() {
        Some(parent) => {
            hash.update(&[1]);
            hash.update(parent.digest().as_bytes());
        }
        None => {
            hash.update(&[0]);
        }
    }
    match scope.branch() {
        Some(branch) => {
            hash.update(&[1]);
            hash_part(&mut hash, branch.as_bytes());
        }
        None => {
            hash.update(&[0]);
        }
    }
    match scope.context() {
        Some(context) => {
            hash.update(&[1]);
            hash.update(context.as_bytes());
        }
        None => {
            hash.update(&[0]);
        }
    }
    *hash.finalize().as_bytes()
}

fn dimensions_match(
    dimensions: &[(&str, &str)],
    region: &str,
    usage_type: &str,
) -> bool {
    let has = |key: &str, value: &str| {
        dimensions
            .iter()
            .any(|(candidate, actual)| *candidate == key && *actual == value)
    };
    has("regionCode", region)
        && has("servicecode", "AmazonEC2")
        && has("volumeApiName", "gp3")
        && has("usagetype", usage_type)
}

fn validate_subject_and_query(input: &BoundStorageInput<'_>) -> Result<(), BoundStorageError> {
    let resource = input.resource;
    let scope = input.scope;
    if !resource.kind.as_str().eq_ignore_ascii_case("aws::ec2::volume")
        || &resource.account != scope.account()
        || &resource.region != scope.region()
        || scope.service().as_str() != "ec2"
        || scope.operation().as_str() != "DescribeVolumes"
    {
        return Err(BoundStorageError::SubjectScopeMismatch);
    }

    let query = input.query;
    if query.partition != Partition::Aws
        || query.region != scope.region()
        || query.service_code != "AmazonEC2"
        || query.currency != Currency::USD
        || query.capacity_usage_type != "EBS:VolumeUsage.gp3"
        || query.iops_usage_type != "EBS:VolumeP-IOPS.gp3"
        || query.throughput_usage_type != "EBS:VolumeP-Throughput.gp3"
        || !dimensions_match(
            query.capacity_dimensions,
            resource.region.as_str(),
            query.capacity_usage_type,
        )
        || !dimensions_match(
            query.iops_dimensions,
            resource.region.as_str(),
            query.iops_usage_type,
        )
        || !dimensions_match(
            query.throughput_dimensions,
            resource.region.as_str(),
            query.throughput_usage_type,
        )
    {
        return Err(BoundStorageError::PriceScopeMismatch);
    }

    let quantity = match input.check {
        CheckId::ExcessThroughput => query.provisioned_throughput,
        CheckId::ExcessIops => query.provisioned_iops,
    }
    .ok_or(BoundStorageError::PriceQuantityMismatch)?;
    let expected_unit = match input.check {
        CheckId::ExcessThroughput => Unit::MonthlyThroughput,
        CheckId::ExcessIops => Unit::MonthlyIOPS,
    };
    let scaled = quantity.amount().scaled_units();
    if quantity.unit() != expected_unit
        || scaled < 0
        || scaled.checked_rem(STORAGE_SCALE) != Some(0)
        || scaled.checked_div(STORAGE_SCALE) != Some(input.evidence.volume.provisioned)
    {
        return Err(BoundStorageError::PriceQuantityMismatch);
    }
    Ok(())
}

fn instant_epoch_millis(instant: PriceInstant) -> Option<i64> {
    let date = instant.date();
    if instant.second_of_day() >= 86_400 {
        return None;
    }
    let midnight = time::Date::from_calendar_date(
        i32::from(date.year()),
        time::Month::try_from(date.month()).ok()?,
        date.day(),
    )
    .ok()?
    .midnight()
    .assume_utc()
    .unix_timestamp();
    let second = i64::from(instant.second_of_day());
    midnight
        .checked_mul(1_000)?
        .checked_add(second.checked_mul(1_000)?)
}

fn validate_price_timing(
    input: &BoundStorageInput<'_>,
    queried_at: PriceInstant,
    interval: (PriceInstant, Option<PriceInstant>),
) -> Result<(), BoundStorageError> {
    if queried_at != input.query.at {
        return Err(BoundStorageError::PriceInstantMismatch);
    }
    let observed = i64::try_from(input.observed_at_ms)
        .map_err(|_| BoundStorageError::PriceInstantMismatch)?;
    let queried = instant_epoch_millis(queried_at)
        .ok_or(BoundStorageError::PriceInstantMismatch)?;
    if queried > observed {
        return Err(BoundStorageError::PriceInstantMismatch);
    }
    // A quote published after the observation instant is not the price that
    // was in effect when the volume was measured.
    let start = instant_epoch_millis(interval.0)
        .ok_or(BoundStorageError::PriceIntervalMismatch)?;
    let end = match interval.1 {
        Some(end) => Some(
            instant_epoch_millis(end).ok_or(BoundStorageError::PriceIntervalMismatch)?,
        ),
        None => None,
    };
    let contains = |at| start <= at && end.is_none_or(|end| at < end);
    if !contains(queried) || !contains(observed) {
        return Err(BoundStorageError::PriceIntervalMismatch);
    }
    Ok(())
}

/// Resolve and assess one actual EBS subject. An unavailable price is an
/// explicit unpriced result; malformed evidence and mismatched subject/scope
/// or quantity evidence are errors and never produce a finding.
pub fn evaluate_bound_storage<'a>(
    input: BoundStorageInput<'a>,
    index: Option<&PriceIndex>,
) -> Result<DeploymentOutput<'a>, BoundStorageError> {
    validate_subject_and_query(&input)?;
    let (price, price_evidence) = match index {
        None => (None, None),
        Some(index) => match price_storage(index, input.query) {
            Ok(storage) => {
                let evidence = StoragePriceEvidence {
                    source_sha256: *storage.source().source_sha256(),
                    source_partition: storage.source().partition(),
                    source_region: *storage.source().region(),
                    queried_at: input.query.at,
                    effective_interval: storage.effective_interval(),
                };
                validate_price_timing(&input, evidence.queried_at, evidence.effective_interval)?;
                let price = storage_excess_price(input.check, &storage)?;
                (Some(price), Some(evidence))
            }
            Err(StoragePricingError::Unknown(_)) => (None, None),
            Err(error) => return Err(BoundStorageError::Pricing(error)),
        },
    };
    let scope_id = canonical_scope_id(input.scope);
    let deployment = DeploymentInput {
        check: input.check,
        subject_key: input.resource.id.as_str().as_bytes(),
        evidence_source: input.evidence_source,
        scope_id: &scope_id,
        evidence_reference: input.evidence_reference,
        period: input.period,
        observed_at_ms: input.observed_at_ms,
        evidence: input.evidence,
        price,
    };
    let assessment = assess(input.check, input.evidence, price);
    let finding = finding_for(&deployment, assessment)?;
    Ok(DeploymentOutput {
        check: input.check,
        subject_key: input.resource.id.as_str().as_bytes(),
        assessment,
        finding,
        price_binding: Some(StoragePriceBinding {
            subject_key: input.resource.id.as_str().as_bytes(),
            scope_id,
            price: price_evidence,
        }),
    })
}

/// Publish a bound result through the real assessment view and action-plan
/// report consumer. Outputs from another subject, check, or scope are rejected.
pub(crate) fn bound_storage_action_plan(
    input: &BoundStorageInput<'_>,
    output: &DeploymentOutput<'_>,
    index: Option<&PriceIndex>,
    schedules: &[ActionScheduleInput<'_>],
) -> Result<Option<ActionPlanReport>, BoundStorageError> {
    // Revalidate the complete input at the consumer boundary as well.  An
    // output is not a capability to publish an arbitrary resource/scope pair.
    validate_subject_and_query(input)?;
    let subject = input.resource.id.as_str().as_bytes();
    if output.check != input.check || output.subject_key != subject {
        return Err(BoundStorageError::OutputMismatch);
    }
    let expected_scope = canonical_scope_id(input.scope);
    let Some(binding) = output.price_binding else {
        return Err(BoundStorageError::OutputMismatch);
    };
    if binding.subject_key != subject || binding.scope_id != expected_scope {
        return Err(BoundStorageError::OutputMismatch);
    }
    match binding.price {
        Some(evidence) => {
            let Some(index) = index else {
                return Err(BoundStorageError::PriceSourceMismatch);
            };
            if evidence.source_sha256 != *index.source_sha256()
                || evidence.source_partition != index.partition()
                || evidence.source_region != *index.region()
                || evidence.queried_at != input.query.at
            {
                return Err(BoundStorageError::PriceSourceMismatch);
            }
            validate_price_timing(input, evidence.queried_at, evidence.effective_interval)?;
            if matches!(
                output.assessment,
                Assessment::Unpriced {
                    reason: Unpriced::NoProvenRate,
                    ..
                }
            ) {
                return Err(BoundStorageError::OutputMismatch);
            }
        }
        None => {
            if matches!(output.assessment, Assessment::Priced { .. })
                || matches!(
                    output.assessment,
                    Assessment::Unpriced { reason, .. } if reason != Unpriced::NoProvenRate
                )
            {
                return Err(BoundStorageError::OutputMismatch);
            }
        }
    }
    let Some(finding) = output.finding.as_ref() else {
        return Ok(None);
    };
    if finding.subject_key() != subject
        || finding.envelope().observed_at_ms() != input.observed_at_ms
    {
        return Err(BoundStorageError::OutputMismatch);
    }
    match (
        input.evidence.scope,
        finding.envelope().context().scope(),
    ) {
        (DependencyScope::Known, ResourceScope::Known(actual))
            if actual.as_bytes() == &expected_scope[..] => {}
        (DependencyScope::Unknown, ResourceScope::Unknown) => {}
        _ => return Err(BoundStorageError::OutputMismatch),
    }
    let Some(view) = output.publish(input.resource, input.scope)? else {
        return Ok(None);
    };
    Ok(Some(ActionPlanReport::from_view(&view, schedules)?))
}

/// Resolve, assess, and publish one EBS subject through the real action-plan
/// consumer. This is the public production entry point: callers cannot supply
/// a price quantity, amount, or a previously resolved output.
pub fn publish_bound_storage<'a>(
    input: BoundStorageInput<'a>,
    index: Option<&PriceIndex>,
    schedules: &[ActionScheduleInput<'_>],
) -> Result<Option<ActionPlanReport>, BoundStorageError> {
    let output = evaluate_bound_storage(input, index)?;
    bound_storage_action_plan(&input, &output, index, schedules)
}
