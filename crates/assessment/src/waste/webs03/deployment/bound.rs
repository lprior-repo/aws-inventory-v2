//! Subject- and scope-bound storage pricing for the native webs03 consumer.
//!
//! The lower-level deployment adapter accepts an already resolved price. This
//! module is the production boundary: it validates the resource/scope and the
//! complete storage query, resolves the price from the supplied price index,
//! and only then calls the verified pure assessment core.

use inventory_core::inventory::{ResourceKey, ScopeKey};
use inventory_fleet_core::Partition;

use super::super::flux_core::STORAGE_SCALE;
use super::{
    DeploymentError, DeploymentInput, DeploymentOutput, StoragePriceBinding, StoragePriceEvidence,
    finding_for, storage_excess_price,
};
use crate::evidence::fact::ResourceScope;
use crate::prices::p01::{Currency, Unit};
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::p05::{StoragePricingError, StorageQuery, price_storage};
use crate::report::action_plan::{
    ActionPlanError, ActionPlanReport, ActionScheduleInput, MAX_ACTION_PLAN_ITEMS,
};
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
use crate::report::redaction::{RedactionError, RedactionPolicy, share_view};
use crate::waste::webs03::{
    Assessment, CheckId, DependencyScope, DeploymentEvidence, Exclusion, NotAssessedReason,
    Unpriced, assess,
};

#[derive(Debug, thiserror::Error)]
pub enum BoundStorageError {
    #[error(transparent)]
    Deployment(#[from] DeploymentError),
    #[error(transparent)]
    Pricing(#[from] StoragePricingError),
    #[error(transparent)]
    ActionPlan(#[from] ActionPlanError),
    #[error(transparent)]
    Redaction(#[from] RedactionError),
    #[error(transparent)]
    SavingsInput(#[from] SavingsInputError),
    #[error(transparent)]
    SavingsProjection(#[from] SavingsProjectionError),
    #[error("webs03 batch has {actual} observations, max {max}")]
    BatchTooLarge { actual: usize, max: usize },
    #[error("webs03 batch has {actual} action schedules, max {max}")]
    TooManyBatchSchedules { actual: usize, max: usize },
    #[error("webs03 batch output exceeds the supported {max}-byte limit")]
    BatchOutputTooLarge { max: usize },
    #[error("storage resource and scope do not describe the same EBS volume subject")]
    SubjectScopeMismatch,
    #[error(
        "storage price query does not describe the subject's gp3 region, service, and dimensions"
    )]
    PriceScopeMismatch,
    #[error(
        "storage price query provisioned quantity does not match the observed subject evidence"
    )]
    PriceQuantityMismatch,
    #[error("storage assessment output does not belong to the supplied subject, check, and scope")]
    OutputMismatch,
    #[error("storage price quote instant is incompatible with the observation instant")]
    PriceInstantMismatch,
    #[error("storage price effective interval does not cover the quote and observation instants")]
    PriceIntervalMismatch,
    #[error("storage assessment output does not preserve the supplied price source")]
    PriceSourceMismatch,
    #[error("storage assessment scope length does not fit the canonical encoding")]
    ScopeLengthOutOfRange,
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

fn hash_part(hash: &mut blake3::Hasher, value: &[u8]) -> Result<(), BoundStorageError> {
    let length =
        u64::try_from(value.len()).map_err(|_| BoundStorageError::ScopeLengthOutOfRange)?;
    hash.update(&length.to_le_bytes());
    hash.update(value);
    Ok(())
}

/// Bind the complete scope, including parent/branch/context, rather than
/// collapsing distinct scopes to their account/region/service prefix.
fn canonical_scope_id(scope: &ScopeKey) -> Result<[u8; 32], BoundStorageError> {
    let mut hash = blake3::Hasher::new();
    hash.update(b"aws-inventory/webs03/scope/v1\0");
    for part in [
        scope.account().as_str(),
        scope.region().as_str(),
        scope.service().as_str(),
        scope.operation().as_str(),
    ] {
        hash_part(&mut hash, part.as_bytes())?;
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
            hash_part(&mut hash, branch.as_bytes())?;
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
    Ok(*hash.finalize().as_bytes())
}

fn dimensions_match(dimensions: &[(&str, &str)], region: &str, usage_type: &str) -> bool {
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
    if !resource
        .kind
        .as_str()
        .eq_ignore_ascii_case("aws::ec2::volume")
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
    let observed =
        i64::try_from(input.observed_at_ms).map_err(|_| BoundStorageError::PriceInstantMismatch)?;
    let queried =
        instant_epoch_millis(queried_at).ok_or(BoundStorageError::PriceInstantMismatch)?;
    if queried > observed {
        return Err(BoundStorageError::PriceInstantMismatch);
    }
    // A quote published after the observation instant is not the price that
    // was in effect when the volume was measured.
    let start = instant_epoch_millis(interval.0).ok_or(BoundStorageError::PriceIntervalMismatch)?;
    let end = match interval.1 {
        Some(end) => {
            Some(instant_epoch_millis(end).ok_or(BoundStorageError::PriceIntervalMismatch)?)
        }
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
    let scope_id = canonical_scope_id(input.scope)?;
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
    let expected_scope = canonical_scope_id(input.scope)?;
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
    match (input.evidence.scope, finding.envelope().context().scope()) {
        (DependencyScope::Known, ResourceScope::Known(actual))
            if actual.as_bytes() == expected_scope.as_slice() => {}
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

/// Maximum observations accepted by one atomic webs03 report batch.
pub const MAX_WEBS03_BATCH: usize = 4096;
/// Aggregate schedule cap across a batch of independently published subjects.
pub const MAX_WEBS03_SCHEDULES: usize = 65_536;
/// Maximum aggregate CSV bytes returned from one batch call.
pub const MAX_WEBS03_BATCH_OUTPUT_BYTES: usize = 8_388_608;

/// Cost-free typed result for callers; priced amounts are available only in
/// the redaction- and consent-controlled savings CSV.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundStorageAssessment {
    Priced { excess: i128 },
    Unpriced { excess: i128, reason: Unpriced },
    BelowThreshold,
    Excluded(Exclusion),
    NotAssessed(NotAssessedReason),
}

/// Output for one distinct check and EBS volume, after publication through
/// the native action-plan and savings CSV consumers.
pub struct BoundStoragePublication<'a> {
    check: CheckId,
    assessment: Assessment,
    action_plan: ActionPlanReport,
    savings_csv: String,
}

impl BoundStoragePublication<'_> {
    pub const fn check(&self) -> CheckId {
        self.check
    }

    pub const fn assessment(&self) -> BoundStorageAssessment {
        match self.assessment {
            Assessment::Priced { excess, .. } => BoundStorageAssessment::Priced { excess },
            Assessment::Unpriced { excess, reason } => {
                BoundStorageAssessment::Unpriced { excess, reason }
            }
            Assessment::BelowThreshold => BoundStorageAssessment::BelowThreshold,
            Assessment::Excluded(reason) => BoundStorageAssessment::Excluded(reason),
            Assessment::NotAssessed(reason) => BoundStorageAssessment::NotAssessed(reason),
        }
    }

    pub fn action_plan(&self) -> &ActionPlanReport {
        &self.action_plan
    }

    pub fn savings_csv(&self) -> &str {
        &self.savings_csv
    }
}

/// Resolve and publish each distinct `(check ID, EBS volume)` through the
/// actual assessment view, action-plan and savings CSV consumers. Exact
/// duplicates collapse; newest observations win independent of input order;
/// conflicting same-time observations fail the whole batch. Classification
/// and current price binding are recomputed for the selected observation, so
/// rejected, active, or unpriced evidence cannot retain a former amount.
pub fn publish_bound_storage_batch<'a>(
    inputs: &[BoundStorageInput<'a>],
    index: Option<&PriceIndex>,
    schedules: &[ActionScheduleInput<'_>],
    redaction: &RedactionPolicy<'_>,
) -> Result<Vec<BoundStoragePublication<'a>>, BoundStorageError> {
    if inputs.len() > MAX_WEBS03_BATCH {
        return Err(BoundStorageError::BatchTooLarge {
            actual: inputs.len(),
            max: MAX_WEBS03_BATCH,
        });
    }
    if schedules.len() > MAX_WEBS03_SCHEDULES {
        return Err(BoundStorageError::TooManyBatchSchedules {
            actual: schedules.len(),
            max: MAX_WEBS03_SCHEDULES,
        });
    }
    let mut selected: Vec<&BoundStorageInput<'a>> = Vec::new();
    selected
        .try_reserve_exact(inputs.len())
        .map_err(|_| DeploymentError::Allocation)?;
    for input in inputs {
        let prior = selected
            .iter_mut()
            .find(|prior| prior.check == input.check && prior.resource == input.resource);
        match prior {
            Some(prior) if **prior == *input => {}
            Some(prior) if prior.observed_at_ms == input.observed_at_ms => {
                return Err(DeploymentError::ConflictingEvidence.into());
            }
            Some(prior) if input.observed_at_ms > prior.observed_at_ms => *prior = input,
            Some(_) => {}
            None => selected.push(input),
        }
    }
    selected.sort_unstable_by(|left, right| {
        crate::waste::webs03::check_id_str(left.check)
            .cmp(crate::waste::webs03::check_id_str(right.check))
            .then_with(|| left.resource.cmp(right.resource))
    });
    for input in &selected {
        validate_subject_and_query(input)?;
    }
    let mut matched_schedules = Vec::new();
    matched_schedules
        .try_reserve_exact(schedules.len())
        .map_err(|_| DeploymentError::Allocation)?;
    matched_schedules.resize(schedules.len(), false);

    let mut publications = Vec::new();
    publications
        .try_reserve_exact(selected.len())
        .map_err(|_| DeploymentError::Allocation)?;
    let mut output_bytes = 0usize;
    for input in selected {
        let output = evaluate_bound_storage(*input, index)?;
        let Some(finding) = output.finding() else {
            continue;
        };
        let Some(view) = output.publish(input.resource, input.scope)? else {
            continue;
        };
        let finding_view = view
            .findings()
            .find(|candidate| candidate.stable_id() == finding.stable_id())
            .ok_or(BoundStorageError::OutputMismatch)?;
        let amount = output.published_micros().map(format_usd_micros);
        let recommendation = SavingsRecommendationInput::new(
            finding_view,
            amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )?;
        let safe_report = share_view(&view, redaction)?;
        let savings_csv = encode_savings_csv(&view, &safe_report, &[recommendation])?;
        let matching_count = schedules
            .iter()
            .filter(|schedule| {
                schedule.finding_id() == finding.stable_id()
                    && schedule.resource() == input.resource
            })
            .count();
        if matching_count > MAX_ACTION_PLAN_ITEMS {
            return Err(ActionPlanError::TooManySchedules.into());
        }
        let mut matching_schedules = Vec::new();
        matching_schedules
            .try_reserve_exact(matching_count)
            .map_err(|_| DeploymentError::Allocation)?;
        for (index, schedule) in schedules.iter().enumerate() {
            if schedule.finding_id() == finding.stable_id() && schedule.resource() == input.resource
            {
                matching_schedules.push(*schedule);
                let matched = matched_schedules
                    .get_mut(index)
                    .ok_or(BoundStorageError::OutputMismatch)?;
                *matched = true;
            }
        }
        let action_plan = ActionPlanReport::from_view(&view, &matching_schedules)?;
        output_bytes = output_bytes
            .checked_add(savings_csv.len())
            .filter(|bytes| *bytes <= MAX_WEBS03_BATCH_OUTPUT_BYTES)
            .ok_or(BoundStorageError::BatchOutputTooLarge {
                max: MAX_WEBS03_BATCH_OUTPUT_BYTES,
            })?;
        publications.push(BoundStoragePublication {
            check: input.check,
            assessment: output.assessment(),
            action_plan,
            savings_csv,
        });
    }
    for (index, matched) in matched_schedules.iter().enumerate() {
        if !matched {
            let schedule = schedules
                .get(index)
                .ok_or(BoundStorageError::OutputMismatch)?;
            return Err(ActionPlanError::UnknownFinding {
                finding_id: schedule.finding_id(),
            }
            .into());
        }
    }
    Ok(publications)
}

fn format_usd_micros(amount: i128) -> String {
    let dollars = amount / 1_000_000;
    let micros = amount % 1_000_000;
    format!("{dollars}.{micros:06}")
}
