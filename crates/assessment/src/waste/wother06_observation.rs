use super::{CheckId, Evidence, ResourceKind, Signal, SignalUnit, rule_for};
use crate::evidence::fact::{Eligibility, EvidenceContext, EvidenceReference, ResourceScope};
use crate::evidence::meter::{
    MetricUnit, ResourceEligibility as MeterEligibility, SampleOrigin, SeriesProvenance,
    SourceCompleteness,
};
use sha2::Digest;

const DAY_MS: u64 = 86_400_000;
const LOOKBACK_MS: u64 = 30 * DAY_MS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DailyMetricObservation {
    /// UTC day boundary for the daily aggregate.
    pub day_start_ms: u64,
    /// Signal value in thousandths of its declared unit.
    pub value_milli: i64,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ObservationError {
    #[error("observation window is not the policy's complete lookback interval")]
    InvalidWindow,
    #[error("daily observation count exceeds the bounded lookback")]
    TooManyDays,
    #[error("daily observations are duplicated, unordered, or outside the window")]
    InvalidDay,
    #[error("daily observation value is outside the signal's valid range")]
    InvalidValue,
    #[error("signal or unit does not match the selected check")]
    WrongSignal,
    #[error("meter series is not valid for this policy observation")]
    InvalidMeterEvidence,
}

fn evidence_for_daily_series(
    check: CheckId,
    source: &super::projection::ObservationProvenance<'_>,
    signal: Signal,
    unit: SignalUnit,
    protected: bool,
    observations: &[DailyMetricObservation],
) -> Result<Evidence, ObservationError> {
    let window_ms = source.window_end_ms.checked_sub(source.window_start_ms);
    if source.window_start_ms % DAY_MS != 0
        || !window_ms.is_some_and(|span| span == LOOKBACK_MS)
        || observations.is_empty()
    {
        return Err(ObservationError::InvalidWindow);
    }
    let rule = rule_for(check);
    if signal != rule.signal || unit != rule.unit {
        return Err(ObservationError::WrongSignal);
    }
    let max_value = maximum_daily_value(signal, source.window_start_ms, observations)?;
    let resource_kind = match source.resource.kind.as_str() {
        "AWS::AmazonMQ::Broker" => ResourceKind::AmazonMqBroker,
        "AWS::DocDB::DBCluster" => ResourceKind::DocumentDbCluster,
        _ => ResourceKind::Other,
    };
    let scope_matches = matches!(source.context.scope(), ResourceScope::Known(scope)
        if scope.as_bytes().strip_prefix(b"aws/") == Some(source.resource.account.as_str().as_bytes()))
        && source.context.eligibility() == Eligibility::Eligible;
    Ok(Evidence {
        kind: resource_kind,
        scope_matches,
        signal,
        unit,
        metric: rule.metric,
        observed_days: u16::try_from(observations.len())
            .map_err(|_| ObservationError::TooManyDays)?,
        window_complete: window_ms == Some(LOOKBACK_MS)
            && observations.len() == usize::from(rule.lookback_days),
        max_value,
        protected,
    })
}

fn maximum_daily_value(
    signal: Signal,
    window_start_ms: u64,
    observations: &[DailyMetricObservation],
) -> Result<Option<i64>, ObservationError> {
    if observations.len() > usize::from(super::LOOKBACK_DAYS) {
        return Err(ObservationError::TooManyDays);
    }
    let window_end_ms = window_start_ms
        .checked_add(LOOKBACK_MS)
        .ok_or(ObservationError::InvalidWindow)?;
    let mut prior_day = None;
    let mut max_value = None;
    for observation in observations {
        if observation.day_start_ms < window_start_ms
            || observation.day_start_ms >= window_end_ms
            || observation.day_start_ms % DAY_MS != 0
            || prior_day.is_some_and(|prior| observation.day_start_ms <= prior)
        {
            return Err(ObservationError::InvalidDay);
        }
        prior_day = Some(observation.day_start_ms);
        let normalized = match signal {
            Signal::Connections
                if observation.value_milli >= 0 && observation.value_milli % 1000 == 0 =>
            {
                observation.value_milli / 1000
            }
            Signal::CpuPercent if (0..=100_000).contains(&observation.value_milli) => {
                observation.value_milli / 1000
            }
            _ => return Err(ObservationError::InvalidValue),
        };
        max_value = Some(max_value.map_or(normalized, |prior: i64| prior.max(normalized)));
    }
    match (observations.len(), prior_day) {
        (0, _) => Err(ObservationError::InvalidDay),
        (count, Some(last_day)) if count == usize::from(super::LOOKBACK_DAYS) => {
            let expected_last = window_start_ms
                .checked_add(LOOKBACK_MS - DAY_MS)
                .ok_or(ObservationError::InvalidWindow)?;
            if observations.first().is_some_and(|first| first.day_start_ms == window_start_ms)
                && last_day == expected_last
            {
                Ok(max_value)
            } else {
                Err(ObservationError::InvalidDay)
            }
        }
        _ => Ok(max_value),
    }
}
/// Bind complete daily aggregates to validated AWS metric provenance and the matched resource.
pub fn evidence_from_daily_series<'a>(
    check: CheckId,
    provenance: &'a SeriesProvenance,
    resource: inventory_core::inventory::ResourceKey,
    period: u64,
    window_start_ms: u64,
    observed_at_ms: u64,
    confidence_permille: u16,
    cleanup_blocked: bool,
    observations: &[DailyMetricObservation],
) -> Result<(Evidence, super::projection::ObservationProvenance<'a>), ObservationError> {
    validate_daily_series(check, provenance, &resource, confidence_permille)?;
    let source = provenance_for_daily_series(
        provenance,
        resource,
        period,
        window_start_ms,
        observed_at_ms,
        confidence_permille,
        cleanup_blocked,
    )?;
    let rule = rule_for(check);
    let mut evidence = evidence_for_daily_series(
        check,
        &source,
        rule.signal,
        rule.unit,
        cleanup_blocked,
        observations,
    )?;
    evidence.window_complete &= provenance.completeness == SourceCompleteness::Complete;
    Ok((evidence, source))
}

fn provenance_matches_policy(
    check: CheckId,
    provenance: &SeriesProvenance,
    resource: &inventory_core::inventory::ResourceKey,
) -> bool {
    let expected_unit = match rule_for(check).signal {
        Signal::Connections => MetricUnit::Count,
        Signal::CpuPercent => MetricUnit::Percent,
    };
    let expected_kind = resource_kind(resource.kind.as_str());
    let (scope_valid, evidence_id_matches) = match (&provenance.scope, &provenance.eligibility) {
        (crate::evidence::meter::ResourceScope::Known { id }, MeterEligibility::Eligible) => {
            let matches = id == resource.id.as_str();
            (matches, matches)
        }
        (
            crate::evidence::meter::ResourceScope::Unknown { evidence_id, .. },
            MeterEligibility::Unknown {
                evidence_id: eligibility_id,
                ..
            },
        ) => {
            let matches = !evidence_id.is_empty() && evidence_id == eligibility_id;
            (matches, matches)
        }
        _ => (false, false),
    };
    let expected_metric = match check {
        CheckId::UnusedMqBroker => "cloudwatch:AWS/AmazonMQ:CurrentConnectionsCount:Maximum",
        CheckId::IdleDocumentDbCluster => "cloudwatch:AWS/DocDB:CPUUtilization:Maximum",
    };
    expected_kind == rule_for(check).kind
        && scope_valid
        && evidence_id_matches
        && provenance.source_id == expected_metric
        && provenance.metric_unit == expected_unit
        && matches!(provenance.origin, SampleOrigin::CloudWatchMetric { .. })
        && !provenance.source_id.is_empty()
        && !provenance.source_evidence_id.is_empty()
        && completeness_valid(&provenance.completeness)
}

fn resource_kind(kind: &str) -> ResourceKind {
    match kind {
        "AWS::AmazonMQ::Broker" => ResourceKind::AmazonMqBroker,
        "AWS::DocDB::DBCluster" => ResourceKind::DocumentDbCluster,
        _ => ResourceKind::Other,
    }
}

fn completeness_valid(completeness: &SourceCompleteness) -> bool {
    match completeness {
        SourceCompleteness::Complete => true,
        SourceCompleteness::Partial {
            explanation,
            evidence_id,
        }
        | SourceCompleteness::Unknown {
            explanation,
            evidence_id,
        } => !explanation.is_empty() && !evidence_id.is_empty(),
    }
}

fn validate_daily_series(
    check: CheckId,
    provenance: &SeriesProvenance,
    resource: &inventory_core::inventory::ResourceKey,
    confidence_permille: u16,
) -> Result<(), ObservationError> {
    if !provenance_matches_policy(check, provenance, resource)
        || !(1..=1000).contains(&confidence_permille)
    {
        return Err(ObservationError::InvalidMeterEvidence);
    }
    Ok(())
}


fn valid_metric_request(
    provenance: &SeriesProvenance,
    window_start_ms: u64,
    window_end_ms: u64,
    observed_at_ms: u64,
) -> bool {
    matches!(provenance.origin,
        SampleOrigin::CloudWatchMetric { requested_start_ms, requested_at_ms }
            if requested_start_ms >= 0
                && u64::try_from(requested_start_ms).is_ok_and(|start| start <= window_start_ms)
                && requested_at_ms >= 0
                && u64::try_from(requested_at_ms).is_ok_and(|requested| requested >= window_end_ms)
                && u64::try_from(requested_at_ms).is_ok_and(|requested| requested <= observed_at_ms))
}

fn observation_context(
    provenance: &SeriesProvenance,
    account: &str,
) -> Result<EvidenceContext, ObservationError> {
    match (&provenance.scope, &provenance.eligibility) {
        (crate::evidence::meter::ResourceScope::Known { .. }, MeterEligibility::Eligible) => {
            EvidenceContext::known(
                Eligibility::Eligible,
                format!("aws/{account}").as_bytes(),
            )
        }
        (
            crate::evidence::meter::ResourceScope::Unknown { .. },
            MeterEligibility::Unknown { .. },
        ) => Ok(EvidenceContext::unknown_scope(Eligibility::Unknown)),
        _ => Err(ObservationError::InvalidMeterEvidence),
    }
    .map_err(|_| ObservationError::InvalidMeterEvidence)
}

fn provenance_for_daily_series<'a>(
    provenance: &'a SeriesProvenance,
    resource: inventory_core::inventory::ResourceKey,
    period: u64,
    window_start_ms: u64,
    observed_at_ms: u64,
    confidence_permille: u16,
    cleanup_blocked: bool,
) -> Result<super::projection::ObservationProvenance<'a>, ObservationError> {
    let window_end_ms = window_start_ms
        .checked_add(LOOKBACK_MS)
        .ok_or(ObservationError::InvalidWindow)?;
    let request_valid = valid_metric_request(provenance, window_start_ms, window_end_ms, observed_at_ms);
    if period == 0
        || window_start_ms == 0
        || window_start_ms % DAY_MS != 0
        || observed_at_ms < window_end_ms
        || !request_valid
    {
        return Err(ObservationError::InvalidWindow);
    }
    let source_subject = resource.id.as_str().as_bytes();
    let context = observation_context(provenance, resource.account.as_str())?;
    let mut digest = sha2::Sha256::new();
    digest.update(provenance.source_id.as_bytes());
    digest.update([0]);
    digest.update(provenance.source_evidence_id.as_bytes());
    digest.update(resource.id.as_str().as_bytes());
    digest.update(period.to_be_bytes());
    digest.update(window_start_ms.to_be_bytes());
    digest.update(window_end_ms.to_be_bytes());
    let evidence_reference = EvidenceReference::from_bytes(digest.finalize().into());
    Ok(super::projection::ObservationProvenance {
        resource,
        evidence_source: provenance.source_id.as_bytes(),
        evidence_reference,
        period,
        source_subject,
        window_start_ms,
        window_end_ms,
        context,
        observed_at_ms,
        confidence_permille,
        cleanup_blocked,
    })
}
