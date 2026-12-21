//! Native production adapter for the verified webs03 pure core.
//!
//! This module intentionally contains no classification or pricing arithmetic.
//! It translates [`Assessment`] into the repository's real `Finding` and
//! `AssessmentView` boundary. Unknown and unpriced outcomes remain explicit
//! absent-amount findings; active and excluded outcomes publish nothing.

use inventory_core::inventory::{Region, ResourceKey, ScopeKey};
use inventory_fleet_core::Partition;

use super::{
    Assessment, AwsSource, CheckId, DependencyScope, DeploymentEvidence, ExcessPrice,
    NotAssessedReason, VolumeKind, assess, published_micros, rule_for,
};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, FactError,
    Finding, ReasonCode, ResourceScope,
};
use crate::evidence::status::SectionStatus;
use crate::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, ScopeOutcomeEvidence, SectionInput, ViewBuilder, ViewError,
};
use crate::prices::p01::{Currency, Unit};
use crate::prices::p02::PriceInstant;
use crate::prices::p03::TieredPrice;
use crate::prices::p05::StoragePrice;

mod bound;
pub use bound::*;

// DecimalScaled and Money use 10^10 units; report amounts use USD micros.
const STORAGE_SCALE: i128 = 10_000_000_000;
const STORAGE_MICROS_SCALE: i128 = 10_000;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DeploymentError {
    #[error(transparent)]
    Fact(#[from] FactError),
    #[error(transparent)]
    View(#[from] ViewError),
    #[error("priced excess does not fit the report's unsigned micros representation")]
    AmountOutOfRange,
    #[error("deployed assessment output allocation failed")]
    Allocation,
    #[error("conflicting deployed evidence has the same subject, check, and observation timestamp")]
    ConflictingEvidence,
    #[error("storage component unit does not match the selected EBS check")]
    PricingUnitMismatch,
    #[error("storage component currency is not USD")]
    PricingCurrencyMismatch,
    #[error("storage component quantity overflowed")]
    PricingQuantityOverflow,
    #[error("storage component quantity is not an integral IOPS/throughput value")]
    PricingFractionalQuantity,
    #[error("storage component amount cannot be represented exactly as USD micros")]
    PricingFractionalMicros,
    #[error("storage component contains a negative quantity or amount")]
    InvalidPricingAmount,
}

/// All caller-supplied identity and observation metadata needed by the real
/// finding consumer. Classification itself remains the pure [`assess`] call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeploymentInput<'a> {
    pub check: CheckId,
    pub subject_key: &'a [u8],
    pub evidence_source: &'a [u8],
    pub scope_id: &'a [u8],
    pub evidence_reference: [u8; 32],
    pub period: u64,
    pub observed_at_ms: u64,
    pub evidence: DeploymentEvidence,
    pub price: Option<ExcessPrice>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StoragePriceEvidence {
    pub source_sha256: [u8; 32],
    pub source_partition: Partition,
    pub source_region: Region,
    pub queried_at: PriceInstant,
    pub effective_interval: (PriceInstant, Option<PriceInstant>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StoragePriceBinding<'a> {
    pub subject_key: &'a [u8],
    pub scope_id: [u8; 32],
    // `None` is an explicit unavailable quote, not a static provenance claim.
    pub price: Option<StoragePriceEvidence>,
}

#[derive(Clone, Copy, Debug)]
pub struct DeploymentOutput<'a> {
    check: CheckId,
    subject_key: &'a [u8],
    assessment: Assessment,
    finding: Option<Finding>,
    // Only the bound storage resolver can create this evidence token.  The
    // action-plan consumer rejects quantity-only/low-level outputs.
    price_binding: Option<StoragePriceBinding<'a>>,
}

impl DeploymentOutput<'_> {
    pub fn check(&self) -> CheckId {
        self.check
    }

    pub fn subject_key(&self) -> &[u8] {
        self.subject_key
    }

    pub fn assessment(&self) -> Assessment {
        self.assessment
    }

    pub fn finding(&self) -> Option<&Finding> {
        self.finding.as_ref()
    }

    pub fn published_micros(&self) -> Option<i128> {
        published_micros(self.assessment)
    }

    /// Publish this result through the same `AssessmentView` consumed by action
    /// planning and reports. `None` means no match/no cleanup guidance.
    ///
    /// This is crate-private so a caller cannot bypass the subject/scope-bound
    /// resolver with a quantity-only `DeploymentOutput`.
    pub(crate) fn publish<'a>(
        &'a self,
        resource: &'a ResourceKey,
        scope: &'a ScopeKey,
    ) -> Result<Option<AssessmentView<'a>>, DeploymentError> {
        let Some(finding) = &self.finding else {
            return Ok(None);
        };
        let context = finding.envelope().context();
        let source = finding.evidence_source();
        let observed = matches!(
            self.assessment,
            Assessment::Priced { .. } | Assessment::Unpriced { .. }
        );
        let coverage = [ResourceCoverageEvidence::new(
            resource,
            context.eligibility(),
            observed,
            source,
        )];
        let links = [(resource, source)];
        let bindings = [FindingResourceBinding::new(finding, resource)];
        let findings = [finding];
        let eligible_resources = if context.eligibility() == Eligibility::Eligible {
            ResourceDenominator::Known {
                eligible: 1,
                observed: if observed { 1 } else { 0 },
            }
        } else {
            ResourceDenominator::Unknown
        };
        let status = match self.assessment {
            Assessment::Priced { .. } => SectionStatus::Complete,
            Assessment::Unpriced { .. } => SectionStatus::Partial,
            Assessment::NotAssessed(_) => SectionStatus::Unknown,
            Assessment::BelowThreshold | Assessment::Excluded(_) => return Ok(None),
        };
        let default_resources = if context.eligibility() == Eligibility::Eligible {
            ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            }
        } else {
            ResourceDenominator::Unknown
        };
        let mut builder = ViewBuilder::new();
        match context.scope() {
            ResourceScope::Known(_) => {
                let outcomes = [ScopeOutcomeEvidence::new(
                    scope,
                    inventory_core::inventory::ScopeOutcome::Complete,
                    source,
                )];
                builder.add_section_with_finding_resources(
                    SectionInput {
                        id: self.check.as_str(),
                        status,
                        findings: &findings,
                        eligible_resources,
                        default_resources,
                        resource_coverage: &coverage,
                        expected_scopes: ScopeDenominator::Known { expected: 1 },
                        scope_outcomes: &outcomes,
                        source_links: &links,
                        scope_explanations: &[],
                        observed_at_ms: finding.envelope().observed_at_ms(),
                    },
                    &bindings,
                )?;
            }
            ResourceScope::Unknown => {
                builder.add_section_with_finding_resources(
                    SectionInput {
                        id: self.check.as_str(),
                        status,
                        findings: &findings,
                        eligible_resources,
                        default_resources,
                        resource_coverage: &coverage,
                        expected_scopes: ScopeDenominator::Unknown,
                        scope_outcomes: &[],
                        source_links: &links,
                        scope_explanations: &[],
                        observed_at_ms: finding.envelope().observed_at_ms(),
                    },
                    &bindings,
                )?;
            }
        }
        Ok(Some(builder.finish()))
    }
}

fn context_for(input: &DeploymentInput<'_>) -> Result<EvidenceContext, FactError> {
    let rule = rule_for(input.check);
    let evidence = input.evidence;
    let eligible = evidence.kind == Some(VolumeKind::Gp3)
        && evidence.config_source == Some(AwsSource::Config)
        && evidence.metric_source == Some(AwsSource::CloudWatch)
        && evidence.unit == Some(rule.unit);
    let eligibility = if eligible {
        Eligibility::Eligible
    } else {
        Eligibility::Unknown
    };
    match evidence.scope {
        DependencyScope::Known => EvidenceContext::known(eligibility, input.scope_id),
        DependencyScope::Unknown => Ok(EvidenceContext::unknown_scope(Eligibility::Unknown)),
    }
}

fn finding_for(
    input: &DeploymentInput<'_>,
    assessment: Assessment,
) -> Result<Option<Finding>, DeploymentError> {
    let (coverage, reason, basis, confidence) = match assessment {
        Assessment::Priced { monthly_micros, .. } => {
            let usd_micros = u64::try_from(monthly_micros)
                .map_err(|_| DeploymentError::AmountOutOfRange)?;
            (
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Gross { usd_micros },
                1000,
            )
        }
        Assessment::Unpriced { .. } => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
            0,
        ),
        Assessment::NotAssessed(_) => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
            0,
        ),
        Assessment::BelowThreshold | Assessment::Excluded(_) => return Ok(None),
    };
    let envelope = Envelope::new(
        context_for(input)?,
        coverage,
        reason,
        input.observed_at_ms,
        confidence,
        basis,
    )?;
    Ok(Some(Finding::new(
        input.check.as_str().as_bytes(),
        b"1",
        input.subject_key,
        input.evidence_source,
        EvidenceReference::from_bytes(input.evidence_reference),
        input.period,
        envelope,
    )?))
}

/// Join exactly one component of a real `price_storage` result to the pure
/// core. Capacity and the other excess component are deliberately excluded.
pub(crate) fn storage_excess_price(
    check: CheckId,
    storage: &StoragePrice<'_>,
) -> Result<ExcessPrice, DeploymentError> {
    let component = match check {
        CheckId::ExcessThroughput => storage.excess_throughput(),
        CheckId::ExcessIops => storage.excess_iops(),
    };
    component_price(check, component)
}

fn component_price(
    check: CheckId,
    component: &TieredPrice<'_>,
) -> Result<ExcessPrice, DeploymentError> {
    let expected_unit = match check {
        CheckId::ExcessThroughput => Unit::MonthlyThroughput,
        CheckId::ExcessIops => Unit::MonthlyIOPS,
    };
    if component.unit() != expected_unit {
        return Err(DeploymentError::PricingUnitMismatch);
    }
    if component.total().currency() != Currency::USD {
        return Err(DeploymentError::PricingCurrencyMismatch);
    }
    let mut scaled_quantity = 0_i128;
    for charge in component.charges() {
        scaled_quantity = scaled_quantity
            .checked_add(charge.quantity().scaled_units())
            .ok_or(DeploymentError::PricingQuantityOverflow)?;
    }
    let scaled_amount = component.total().scaled_units();
    if scaled_quantity < 0 || scaled_amount < 0 {
        return Err(DeploymentError::InvalidPricingAmount);
    }
    if scaled_quantity.checked_rem(STORAGE_SCALE) != Some(0) {
        return Err(DeploymentError::PricingFractionalQuantity);
    }
    if scaled_amount.checked_rem(STORAGE_MICROS_SCALE) != Some(0) {
        return Err(DeploymentError::PricingFractionalMicros);
    }
    Ok(ExcessPrice {
        priced_quantity: scaled_quantity
            .checked_div(STORAGE_SCALE)
            .ok_or(DeploymentError::PricingQuantityOverflow)?,
        monthly_micros: scaled_amount
            .checked_div(STORAGE_MICROS_SCALE)
            .ok_or(DeploymentError::AmountOutOfRange)?,
    })
}

/// Low-level adapter for an already resolved `StoragePrice`.
///
/// Production callers must use [`evaluate_bound_storage`], which binds the
/// price query to the actual resource and scope before resolving the price.
/// `None` is an explicit unpriced assessment; malformed or inconsistent
/// storage prices fail closed without publication.
pub(crate) fn evaluate_storage_deployed<'a>(
    mut input: DeploymentInput<'a>,
    storage: Option<&StoragePrice<'_>>,
) -> Result<DeploymentOutput<'a>, DeploymentError> {
    input.price = storage
        .map(|price| storage_excess_price(input.check, price))
        .transpose()?;
    evaluate_deployed(input)
}

/// Evaluate one deployed volume through the pure core and the real finding
/// consumer. There is no retained state, so an adverse call cannot inherit a
/// prior successful amount.
pub(crate) fn evaluate_deployed<'a>(
    input: DeploymentInput<'a>,
) -> Result<DeploymentOutput<'a>, DeploymentError> {
    let assessment = assess(input.check, input.evidence, input.price);
    let finding = finding_for(&input, assessment)?;
    Ok(DeploymentOutput {
        check: input.check,
        subject_key: input.subject_key,
        assessment,
        finding,
        price_binding: None,
    })
}

/// Evaluate an observation batch with at most one output per
/// `(stable check ID, subject key)`. Exact duplicates collapse and the newest
/// observation wins regardless of input order. Different records for the same
/// subject, check, and timestamp are rejected rather than resolved by array
/// order, so conflicting evidence cannot publish stale or partial savings.
pub(crate) fn evaluate_deployed_batch<'a>(
    inputs: &[DeploymentInput<'a>],
) -> Result<Vec<DeploymentOutput<'a>>, DeploymentError> {
    let mut versioned: Vec<(DeploymentInput<'a>, DeploymentOutput<'a>)> = Vec::new();
    versioned
        .try_reserve_exact(inputs.len())
        .map_err(|_| DeploymentError::Allocation)?;
    for input in inputs {
        let output = evaluate_deployed(*input)?;
        if let Some((prior, prior_output)) = versioned.iter_mut().find(|entry| {
            entry.0.check == input.check && entry.0.subject_key == input.subject_key
        }) {
            if *prior == *input {
                continue;
            }
            if prior.observed_at_ms == input.observed_at_ms {
                return Err(DeploymentError::ConflictingEvidence);
            }
            if input.observed_at_ms > prior.observed_at_ms {
                *prior = *input;
                *prior_output = output;
            }
        } else {
            versioned.push((*input, output));
        }
    }
    Ok(versioned.into_iter().map(|(_, output)| output).collect())
}

#[cfg(test)]
mod tests {
    use inventory_core::inventory::{
        AccountId, Kind, OperationId, Region, ResourceId, ServiceId,
    };

    use super::*;
    use crate::evidence::fact::NextAction;
    use crate::waste::webs03::{
        AwsSource, DependencyScope, ProtectionStatus, RetentionStatus, VolumeEvidence,
    };

    fn evidence(check: CheckId, provisioned: i128, observed: Option<i128>) -> DeploymentEvidence {
        DeploymentEvidence {
            volume: VolumeEvidence {
                provisioned,
                max_observed: observed,
                lookback_days: Some(30),
            },
            kind: Some(VolumeKind::Gp3),
            config_source: Some(AwsSource::Config),
            metric_source: Some(AwsSource::CloudWatch),
            unit: Some(rule_for(check).unit),
            scope: DependencyScope::Known,
            protection: ProtectionStatus::Unprotected,
            retention: RetentionStatus::None,
        }
    }

    fn input<'a>(check: CheckId, evidence: DeploymentEvidence, price: Option<ExcessPrice>) -> DeploymentInput<'a> {
        DeploymentInput {
            check,
            subject_key: b"vol-0123456789abcdef0",
            evidence_source: b"inventory://ebs/vol-0123456789abcdef0",
            scope_id: b"123456789012/us-east-1/ec2/DescribeVolumes",
            evidence_reference: [7; 32],
            period: 30,
            observed_at_ms: 1_700_000_000_000,
            evidence,
            price,
        }
    }

    fn later(mut input: DeploymentInput<'_>) -> DeploymentInput<'_> {
        input.observed_at_ms = input.observed_at_ms.saturating_add(1);
        input
    }

    fn resource() -> ResourceKey {
        ResourceKey {
            account: AccountId::parse("123456789012").unwrap(),
            region: Region::parse("us-east-1").unwrap(),
            kind: Kind::parse("AWS::EC2::Volume").unwrap(),
            id: ResourceId::parse("vol-0123456789abcdef0").unwrap(),
        }
    }

    fn scope() -> ScopeKey {
        ScopeKey::new(
            AccountId::parse("123456789012").unwrap(),
            Region::parse("us-east-1").unwrap(),
            ServiceId::parse("ec2").unwrap(),
            OperationId::parse("DescribeVolumes").unwrap(),
            None,
        )
        .unwrap()
    }

    #[test]
    fn accepted_ids_keep_their_own_amount_through_the_report_view() {
        let resource = resource();
        let scope = scope();
        for (check, provisioned, observed, quantity, amount) in [
            (CheckId::ExcessThroughput, 500, 120, 375, 2625),
            (CheckId::ExcessIops, 5000, 2900, 2000, 8000),
        ] {
            let output = evaluate_deployed(input(
                check,
                evidence(check, provisioned, Some(observed)),
                Some(ExcessPrice {
                    priced_quantity: quantity,
                    monthly_micros: amount,
                }),
            ))
            .unwrap();
            assert_eq!(output.published_micros(), Some(amount));
            let finding = output.finding.as_ref().unwrap();
            assert_eq!(finding.rule_id(), check.as_str().as_bytes());
            assert_eq!(finding.envelope().amount_basis(), AmountBasis::Gross { usd_micros: amount as u64 });
            assert_eq!(finding.envelope().next_action(), NextAction::Assess);
            let view = output.publish(&resource, &scope).unwrap().unwrap();
            let published: Vec<_> = view.findings().collect();
            assert_eq!(published.len(), 1);
            assert_eq!(published[0].stable_id(), finding.stable_id());
            assert_eq!(published[0].amount_basis(), AmountBasis::Gross { usd_micros: amount as u64 });
        }
    }

    #[test]
    fn unpriced_and_unknown_are_absent_not_zero() {
        let resource = resource();
        let scope = scope();
        let check = CheckId::ExcessThroughput;
        let unpriced = evaluate_deployed(input(check, evidence(check, 500, Some(120)), None)).unwrap();
        assert!(matches!(unpriced.assessment, Assessment::Unpriced { .. }));
        assert_eq!(unpriced.published_micros(), None);
        assert_eq!(unpriced.finding.as_ref().unwrap().envelope().amount_basis(), AmountBasis::Absent);
        assert_eq!(unpriced.finding.as_ref().unwrap().envelope().coverage_class(), CoverageClass::NoCoverage);
        assert_eq!(unpriced.finding.as_ref().unwrap().envelope().next_action(), NextAction::CollectMissing);
        let unpriced_view = unpriced.publish(&resource, &scope).unwrap().unwrap();
        let unpriced_section = unpriced_view.section(check.as_str()).unwrap();
        assert_eq!(unpriced_section.status(), SectionStatus::Partial);
        assert_eq!(unpriced_section.observed_resources(), Some(1));
        assert!(unpriced_section.resource_coverage()[0].observed());
        assert_eq!(unpriced_section.findings()[0].amount_basis(), AmountBasis::Absent);

        let missing = DeploymentEvidence {
            volume: VolumeEvidence {
                max_observed: None,
                ..evidence(check, 500, Some(120)).volume
            },
            ..evidence(check, 500, Some(120))
        };
        let unknown = evaluate_deployed(input(
            check,
            missing,
            Some(ExcessPrice { priced_quantity: 375, monthly_micros: 2625 }),
        ))
        .unwrap();
        assert_eq!(unknown.assessment, Assessment::NotAssessed(NotAssessedReason::MissingObservation));
        assert_eq!(unknown.published_micros(), None);
        assert_eq!(unknown.finding.as_ref().unwrap().envelope().amount_basis(), AmountBasis::Absent);
        let unknown_view = unknown.publish(&resource, &scope).unwrap().unwrap();
        let unknown_section = unknown_view.section(check.as_str()).unwrap();
        assert_eq!(unknown_section.status(), SectionStatus::Unknown);
        assert_eq!(unknown_section.observed_resources(), Some(0));
        assert!(!unknown_section.resource_coverage()[0].observed());
        assert_eq!(unknown_section.findings()[0].amount_basis(), AmountBasis::Absent);
    }

    #[test]
    fn duplicate_and_adverse_observations_leave_one_current_result() {
        let resource = resource();
        let scope = scope();
        let check = CheckId::ExcessThroughput;
        let valid = input(
            check,
            evidence(check, 500, Some(120)),
            Some(ExcessPrice { priced_quantity: 375, monthly_micros: 2625 }),
        );
        let duplicate = evaluate_deployed_batch(&[valid, valid]).unwrap();
        assert_eq!(duplicate.len(), 1);
        assert_eq!(duplicate[0].published_micros(), Some(2625));

        let other_check = CheckId::ExcessIops;
        let other_valid = input(
            other_check,
            evidence(other_check, 5000, Some(2900)),
            Some(ExcessPrice { priced_quantity: 2000, monthly_micros: 8000 }),
        );
        let both = evaluate_deployed_batch(&[valid, valid, other_valid, other_valid]).unwrap();
        assert_eq!(both.len(), 2);
        for (expected_check, expected_micros) in [(check, 2625), (other_check, 8000)] {
            let matching: Vec<_> = both.iter().filter(|output| output.check == expected_check).collect();
            assert_eq!(matching.len(), 1);
            assert_eq!(matching[0].published_micros(), Some(expected_micros));
        }
        assert_ne!(
            both[0].finding.as_ref().unwrap().stable_id(),
            both[1].finding.as_ref().unwrap().stable_id(),
        );

        let mut missing_evidence = evidence(check, 500, Some(120));
        missing_evidence.volume.max_observed = None;
        let missing = later(input(check, missing_evidence, valid.price));
        let replaced = evaluate_deployed_batch(&[valid, missing]).unwrap();
        assert_eq!(replaced.len(), 1);
        assert_eq!(replaced[0].published_micros(), None);
        assert_eq!(replaced[0].finding.unwrap().envelope().amount_basis(), AmountBasis::Absent);

        let active = later(input(check, evidence(check, 500, Some(126)), valid.price));
        let no_match = evaluate_deployed_batch(&[valid, active]).unwrap();
        assert_eq!(no_match.len(), 1);
        assert_eq!(no_match[0].assessment, Assessment::BelowThreshold);
        assert!(no_match[0].finding.is_none());
        assert!(no_match[0].publish(&resource, &scope).unwrap().is_none());
    }

    #[test]
    fn conflicting_and_out_of_order_observations_are_deterministic() {
        let check = CheckId::ExcessThroughput;
        let valid = input(
            check,
            evidence(check, 500, Some(120)),
            Some(ExcessPrice { priced_quantity: 375, monthly_micros: 2625 }),
        );
        let mut missing_evidence = evidence(check, 500, Some(120));
        missing_evidence.volume.max_observed = None;
        let missing = input(check, missing_evidence, valid.price);

        for inputs in [&[valid, missing][..], &[missing, valid][..]] {
            assert!(matches!(
                evaluate_deployed_batch(inputs),
                Err(DeploymentError::ConflictingEvidence),
            ));
        }

        let newer_valid = later(valid);
        for inputs in [&[newer_valid, missing][..], &[missing, newer_valid][..]] {
            let outputs = evaluate_deployed_batch(inputs).unwrap();
            assert_eq!(outputs.len(), 1);
            assert_eq!(
                outputs.first().and_then(|output| output.published_micros()),
                Some(2625),
            );
        }

        let newer_missing = later(missing);
        for inputs in [&[valid, newer_missing][..], &[newer_missing, valid][..]] {
            let outputs = evaluate_deployed_batch(inputs).unwrap();
            assert_eq!(outputs.len(), 1);
            assert_eq!(outputs.first().and_then(|output| output.published_micros()), None);
            assert!(matches!(
                outputs.first(),
                Some(DeploymentOutput { finding: Some(finding), .. })
                    if finding.envelope().amount_basis() == AmountBasis::Absent
            ));
        }
    }

    #[test]
    fn missing_fields_and_scope_publish_unknown_without_amount() {
        let resource = resource();
        let scope = scope();
        let check = CheckId::ExcessThroughput;
        let price = Some(ExcessPrice { priced_quantity: 375, monthly_micros: 2625 });
        for incomplete in [
            DeploymentEvidence {
                kind: None,
                ..evidence(check, 500, Some(120))
            },
            DeploymentEvidence {
                scope: DependencyScope::Unknown,
                ..evidence(check, 500, Some(120))
            },
        ] {
            let output = evaluate_deployed(input(check, incomplete, price)).unwrap();
            assert!(matches!(output.assessment, Assessment::NotAssessed(_)));
            assert_eq!(output.published_micros(), None);
            let finding = output.finding.as_ref().unwrap();
            assert_eq!(finding.envelope().amount_basis(), AmountBasis::Absent);
            let view = output.publish(&resource, &scope).unwrap().unwrap();
            let section = view.section(check.as_str()).unwrap();
            assert_eq!(section.status(), SectionStatus::Unknown);
            assert_eq!(section.findings()[0].amount_basis(), AmountBasis::Absent);
        }
    }

    #[test]
    fn protection_and_retention_publish_no_cleanup_finding() {
        let resource = resource();
        let scope = scope();
        let check = CheckId::ExcessIops;
        let price = Some(ExcessPrice { priced_quantity: 2000, monthly_micros: 8000 });
        for excluded in [
            DeploymentEvidence { protection: ProtectionStatus::Protected, ..evidence(check, 5000, Some(2900)) },
            DeploymentEvidence { retention: RetentionStatus::Retained, ..evidence(check, 5000, Some(2900)) },
        ] {
            let output = evaluate_deployed(input(check, excluded, price)).unwrap();
            assert!(matches!(output.assessment, Assessment::Excluded(_)));
            assert!(output.finding.is_none());
            assert!(output.publish(&resource, &scope).unwrap().is_none());
        }
    }
}

#[cfg(test)]
mod pricing_tests;
