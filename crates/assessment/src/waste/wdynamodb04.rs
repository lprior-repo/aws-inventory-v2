#[cfg(not(inventory_verus))]
use crate::evidence::fact::EvidenceReference;
#[cfg(not(inventory_verus))]
use crate::waste::live_consumer::hash_option_i128;
#[cfg(not(inventory_verus))]
use inventory_core::inventory::ResourceKey;

#[cfg(not(inventory_verus))]
const DYNAMODB_EVIDENCE_SOURCE: &[u8] = b"aws/dynamodb";
#[path = "wdynamodb04/flux_core.rs"]
mod flux_core;
pub use flux_core::{
    CheckId, Classification, DynamoDbEvidence, NotAssessedReason, Policy, ResourceKind, classify,
};
#[cfg(inventory_verus)]
pub use flux_core::{
    classify_spec, classify_stale_global_replica_input_spec,
    classify_unconsumed_stream_retention_input_spec, policy_standard_spec,
    standard_policy_thresholds,
};

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbObservation {
    pub check: CheckId,
    pub resource: ResourceKey,
    pub evidence: DynamoDbEvidence,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub observed_at_ms: u64,
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn dynamodb_evidence_reference(
    check: CheckId,
    resource: &ResourceKey,
    evidence: DynamoDbEvidence,
    period: u64,
    observed_at_ms: u64,
) -> EvidenceReference {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"aws-inventory/wdynamodb04/evidence/v1\0");
    hasher.update(resource.digest().as_bytes());
    hasher.update(check.as_str().as_bytes());
    hasher.update(DYNAMODB_EVIDENCE_SOURCE);
    hasher.update(&period.to_le_bytes());
    hasher.update(&observed_at_ms.to_le_bytes());
    hasher.update(&[match evidence.resource_kind {
        ResourceKind::GlobalTable => 0,
        ResourceKind::Stream => 1,
    }]);
    hasher.update(&[u8::from(evidence.dependency_scope_complete)]);
    hash_option_i128(&mut hasher, evidence.observed_interval_ms);
    hash_option_i128(&mut hasher, evidence.replica_count);
    hash_option_i128(&mut hasher, evidence.replication_latency_ms);
    hash_option_bool(&mut hasher, evidence.stream_enabled);
    hash_option_i128(&mut hasher, evidence.active_consumer_count);
    hash_option_i128(&mut hasher, evidence.iterator_age_ms);
    EvidenceReference::from_bytes(*hasher.finalize().as_bytes())
}

#[cfg(not(inventory_verus))]
fn hash_option_bool(hasher: &mut blake3::Hasher, value: Option<bool>) {
    match value {
        Some(present_value) => {
            hasher.update(&[1, u8::from(present_value)]);
        }
        None => {
            hasher.update(&[0]);
        }
    }
}

#[cfg(not(inventory_verus))]
pub const MAX_DYNAMODB_OBSERVATIONS: usize = crate::evidence::view::MAX_FINDINGS;

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq)]
pub struct HygieneRecommendation<'view> {
    pub check: CheckId,
    pub finding: crate::evidence::view::FindingView<'view>,
    pub classification: Classification,
    pub evidence: DynamoDbEvidence,
    pub unpriced_reason: NotAssessedReason,
}

#[cfg(not(inventory_verus))]
impl Eq for HygieneRecommendation<'_> {}

#[cfg(not(inventory_verus))]
fn current_recommendations<'view>(
    view: &'view crate::evidence::view::AssessmentView<'view>,
    rows: &[(
        CheckId,
        crate::evidence::view::FindingView<'view>,
        DynamoDbEvidence,
    )],
    policy: Policy,
) -> Vec<HygieneRecommendation<'view>> {
    let invalid_decision = rows.iter().any(|(check, _, evidence)| {
        !matches!(
            classify(*check, *evidence, policy),
            Classification::ReviewReplica | Classification::ReviewStream
        )
    });
    let conflicting_duplicate =
        rows.iter()
            .enumerate()
            .any(|(index, (check, finding, evidence))| {
                rows.iter().skip(index.saturating_add(1)).any(
                    |(other_check, other_finding, other_evidence)| {
                        other_check == check
                            && other_finding.resource() == finding.resource()
                            && other_finding.stable_id() == finding.stable_id()
                            && other_finding
                                .finding()
                                .selected_provenance()
                                .evidence_reference()
                                == finding.finding().selected_provenance().evidence_reference()
                            && other_finding.finding().period() == finding.finding().period()
                            && other_evidence != evidence
                    },
                )
            });
    if invalid_decision || conflicting_duplicate {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (check, finding, evidence) in rows {
        let expected_kind = match check {
            CheckId::StaleGlobalReplica => "AWS::DynamoDB::GlobalTable",
            CheckId::UnconsumedStreamRetention => "AWS::DynamoDB::Table",
        };
        if finding.resource().kind.as_str() != expected_kind
            || finding.finding().evidence_source() != DYNAMODB_EVIDENCE_SOURCE
        {
            continue;
        }
        if finding.amount_basis() != crate::evidence::fact::AmountBasis::Absent {
            continue;
        }
        let decision = classify(*check, *evidence, policy);
        if !matches!(
            decision,
            Classification::ReviewReplica | Classification::ReviewStream
        ) {
            continue;
        }
        let rule = check.as_str().as_bytes();
        let mut matches = view.sections().iter().flat_map(|section| {
            section.findings().iter().copied().filter(move |candidate| {
                candidate.finding().rule_id() == rule
                    && candidate.resource() == finding.resource()
                    && candidate.finding() == finding.finding()
                    && section.source_links().iter().any(|link| {
                        link.resource() == candidate.resource()
                            && link.evidence_source() == candidate.finding().evidence_source()
                    })
            })
        });
        let Some(current) = matches.next() else {
            continue;
        };
        if matches.next().is_some() {
            continue;
        }
        if out.iter().any(|existing: &HygieneRecommendation<'_>| {
            existing.check == *check
                && existing.finding.resource() == finding.resource()
                && existing.finding.stable_id() == finding.stable_id()
                && existing
                    .finding
                    .finding()
                    .selected_provenance()
                    .evidence_reference()
                    == finding.finding().selected_provenance().evidence_reference()
                && existing.finding.finding().period() == finding.finding().period()
        }) {
            continue;
        }
        out.push(HygieneRecommendation {
            check: *check,
            finding: current,
            classification: decision,
            evidence: *evidence,
            unpriced_reason: NotAssessedReason::NoBillableQuantity,
        });
    }
    out
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HygieneBatchError {
    Allocation,
    TooManyObservations { actual: usize, max: usize },
}

#[cfg(not(inventory_verus))]
mod report;
#[cfg(not(inventory_verus))]
pub use report::{DynamoDbReportError, encode_dynamodb_report};

#[cfg(not(inventory_verus))]
pub fn recommendations_for_view<'view>(
    view: &'view crate::evidence::view::AssessmentView<'view>,
    observations: &[DynamoDbObservation],
    policy: Policy,
) -> Result<Vec<HygieneRecommendation<'view>>, HygieneBatchError> {
    if observations.len() > MAX_DYNAMODB_OBSERVATIONS {
        return Err(HygieneBatchError::TooManyObservations {
            actual: observations.len(),
            max: MAX_DYNAMODB_OBSERVATIONS,
        });
    }
    let mut rows = crate::try_vec_exact(observations.len(), HygieneBatchError::Allocation)?;
    for observation in observations {
        if observation.observed_at_ms == 0 {
            continue;
        }
        let rule = observation.check.as_str().as_bytes();
        let mut candidates = view.sections().iter().flat_map(|section| {
            section.findings().iter().copied().filter(move |candidate| {
                section.observed_at_ms() == observation.observed_at_ms
                    && candidate.resource() == &observation.resource
                    && candidate.finding().rule_id() == rule
                    && candidate.finding().evidence_source() == DYNAMODB_EVIDENCE_SOURCE
                    && candidate.finding().period() == observation.period
                    && candidate
                        .finding()
                        .selected_provenance()
                        .observation()
                        .observed_at_ms()
                        == observation.observed_at_ms
            })
        });
        let Some(finding) = candidates.next() else {
            continue;
        };
        if candidates.next().is_some() {
            continue;
        }
        let provenance_reference = finding.finding().selected_provenance().evidence_reference();
        if provenance_reference != observation.evidence_reference {
            return Ok(Vec::new());
        }
        if dynamodb_evidence_reference(
            observation.check,
            &observation.resource,
            observation.evidence,
            observation.period,
            observation.observed_at_ms,
        ) != observation.evidence_reference
        {
            return Ok(Vec::new());
        }
        rows.push((observation.check, finding, observation.evidence));
    }
    Ok(current_recommendations(view, &rows, policy))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn global(latency: Option<i128>, interval: Option<i128>) -> DynamoDbEvidence {
        DynamoDbEvidence {
            resource_kind: ResourceKind::GlobalTable,
            observed_interval_ms: interval,
            dependency_scope_complete: true,
            replica_count: Some(2),
            replication_latency_ms: latency,
            stream_enabled: None,
            active_consumer_count: None,
            iterator_age_ms: None,
        }
    }
    fn stream(
        consumers: Option<i128>,
        age: Option<i128>,
        interval: Option<i128>,
    ) -> DynamoDbEvidence {
        DynamoDbEvidence {
            resource_kind: ResourceKind::Stream,
            observed_interval_ms: interval,
            dependency_scope_complete: true,
            replica_count: None,
            replication_latency_ms: None,
            stream_enabled: Some(true),
            active_consumer_count: consumers,
            iterator_age_ms: age,
        }
    }

    #[test]
    fn distinct_ids_thresholds_and_active_counterexamples() {
        let p = Policy::standard();
        assert_eq!(
            CheckId::StaleGlobalReplica.as_str(),
            "wdynamodb04.stale_global_replica"
        );
        assert_eq!(
            CheckId::UnconsumedStreamRetention.as_str(),
            "wdynamodb04.unconsumed_stream_retention"
        );
        assert_eq!(
            classify(
                CheckId::StaleGlobalReplica,
                global(Some(p.stale_latency_ms()), Some(p.lookback_ms())),
                p
            ),
            Classification::ReviewReplica
        );
        assert_eq!(
            classify(
                CheckId::StaleGlobalReplica,
                global(
                    Some(p.stale_latency_ms().saturating_sub(1)),
                    Some(p.lookback_ms())
                ),
                p
            ),
            Classification::NotEligible
        );
        assert_eq!(
            classify(
                CheckId::StaleGlobalReplica,
                global(
                    Some(p.stale_latency_ms().saturating_add(1)),
                    Some(p.lookback_ms())
                ),
                p
            ),
            Classification::ReviewReplica
        );
        assert_eq!(
            classify(
                CheckId::UnconsumedStreamRetention,
                stream(
                    Some(0),
                    Some(p.stream_retention_ms()),
                    Some(p.lookback_ms())
                ),
                p
            ),
            Classification::ReviewStream
        );
        assert_eq!(
            classify(
                CheckId::UnconsumedStreamRetention,
                stream(
                    Some(0),
                    Some(p.stream_retention_ms().saturating_add(1)),
                    Some(p.lookback_ms())
                ),
                p
            ),
            Classification::ReviewStream
        );
        assert_eq!(
            classify(
                CheckId::UnconsumedStreamRetention,
                stream(
                    Some(0),
                    Some(p.stream_retention_ms().saturating_sub(1)),
                    Some(p.lookback_ms())
                ),
                p
            ),
            Classification::NotEligible
        );
        assert_eq!(
            classify(
                CheckId::UnconsumedStreamRetention,
                stream(
                    Some(1),
                    Some(p.stream_retention_ms()),
                    Some(p.lookback_ms())
                ),
                p
            ),
            Classification::NotEligible
        );
        assert_eq!(
            classify(
                CheckId::StaleGlobalReplica,
                stream(
                    Some(0),
                    Some(p.stream_retention_ms()),
                    Some(p.lookback_ms())
                ),
                p
            ),
            Classification::NotEligible
        );
        assert_eq!(
            classify(
                CheckId::UnconsumedStreamRetention,
                global(Some(p.stale_latency_ms()), Some(p.lookback_ms())),
                p
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn missing_partial_and_invalid_evidence_fail_closed_after_success() {
        let p = Policy::standard();
        assert_eq!(
            classify(
                CheckId::StaleGlobalReplica,
                global(Some(p.stale_latency_ms()), Some(p.lookback_ms())),
                p
            ),
            Classification::ReviewReplica
        );
        assert_eq!(
            classify(
                CheckId::StaleGlobalReplica,
                global(None, Some(p.lookback_ms())),
                p
            ),
            Classification::NotAssessed(NotAssessedReason::MissingSignal)
        );
        assert_eq!(
            classify(
                CheckId::StaleGlobalReplica,
                global(Some(p.stale_latency_ms()), None),
                p
            ),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        let mut partial = stream(
            Some(0),
            Some(p.stream_retention_ms()),
            Some(p.lookback_ms()),
        );
        partial.dependency_scope_complete = false;
        assert_eq!(
            classify(CheckId::UnconsumedStreamRetention, partial, p),
            Classification::NotAssessed(NotAssessedReason::IncompleteDependencyScope)
        );
        assert_eq!(
            classify(
                CheckId::UnconsumedStreamRetention,
                stream(
                    Some(-1),
                    Some(p.stream_retention_ms()),
                    Some(p.lookback_ms())
                ),
                p
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidObservation)
        );
    }

    #[test]
    fn malformed_policy_and_observations_fail_closed() {
        let p = Policy::standard();
        let invalid_latency = Policy::with_values(0, p.lookback_ms(), p.stream_retention_ms());
        assert_eq!(
            classify(
                CheckId::StaleGlobalReplica,
                global(Some(900_000), Some(3_600_000)),
                invalid_latency
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy),
        );
        let invalid_lookback =
            Policy::with_values(p.stale_latency_ms(), -1, p.stream_retention_ms());
        assert_eq!(
            classify(
                CheckId::UnconsumedStreamRetention,
                stream(Some(0), Some(86_400_000), Some(3_600_000)),
                invalid_lookback
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy),
        );
        assert_eq!(
            classify(
                CheckId::StaleGlobalReplica,
                global(Some(-1), Some(p.lookback_ms())),
                p
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidObservation),
        );
        assert_eq!(
            classify(
                CheckId::UnconsumedStreamRetention,
                stream(Some(0), Some(-1), Some(p.lookback_ms())),
                p
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidObservation),
        );
        assert_eq!(
            classify(
                CheckId::StaleGlobalReplica,
                global(
                    Some(p.stale_latency_ms()),
                    Some(p.lookback_ms().saturating_sub(1))
                ),
                p
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidObservation),
        );
    }

    #[cfg(not(inventory_verus))]
    mod deployed {
        use super::*;

        use proptest::prelude::*;
        use proptest::test_runner::{Config as ProptestConfig, TestCaseError, TestRunner};

        type TestCaseResult = Result<(), TestCaseError>;

        use crate::evidence::fact::{
            AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
            Finding, ReasonCode,
        };
        use crate::evidence::view::{
            AssessmentView, FindingResourceBinding, FindingView, ResourceCoverageEvidence,
            ResourceDenominator, ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
        };
        use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

        trait TestValue<T> {
            fn must(self, context: &str) -> Result<T, TestCaseError>;
        }

        impl<T, E: std::fmt::Debug> TestValue<T> for Result<T, E> {
            fn must(self, context: &str) -> Result<T, TestCaseError> {
                self.map_err(|error| TestCaseError::fail(format!("{context}: {error:?}")))
            }
        }

        impl<T> TestValue<T> for Option<T> {
            fn must(self, context: &str) -> Result<T, TestCaseError> {
                self.ok_or_else(|| TestCaseError::fail(context.to_owned()))
            }
        }

        const FIXTURE_OBSERVED_AT_MS: u64 = 1_735_689_600_000;

        const SOURCE: &[u8] = b"aws/dynamodb";

        struct DeployedCase {
            check: CheckId,
            kind: &'static str,
            subject: &'static str,
            evidence_byte: u8,
            period: u64,
            valid: DynamoDbEvidence,
            below: DynamoDbEvidence,
            above: DynamoDbEvidence,
            missing_signal: DynamoDbEvidence,
            counterexample: DynamoDbEvidence,
            counterexample_decision: Classification,
        }

        fn cases(policy: Policy) -> [DeployedCase; 2] {
            let mut replica_count_protected =
                global(Some(policy.stale_latency_ms()), Some(policy.lookback_ms()));
            replica_count_protected.replica_count = Some(1);
            [
                DeployedCase {
                    check: CheckId::StaleGlobalReplica,
                    kind: "AWS::DynamoDB::GlobalTable",
                    subject: "global-table-1",
                    evidence_byte: 41,
                    period: 31,
                    valid: global(Some(policy.stale_latency_ms()), Some(policy.lookback_ms())),
                    below: global(
                        Some(policy.stale_latency_ms().saturating_sub(1)),
                        Some(policy.lookback_ms()),
                    ),
                    above: global(
                        Some(policy.stale_latency_ms().saturating_add(1)),
                        Some(policy.lookback_ms()),
                    ),
                    missing_signal: global(None, Some(policy.lookback_ms())),
                    counterexample: replica_count_protected,
                    counterexample_decision: Classification::NotAssessed(
                        NotAssessedReason::InvalidObservation,
                    ),
                },
                DeployedCase {
                    check: CheckId::UnconsumedStreamRetention,
                    kind: "AWS::DynamoDB::Table",
                    subject: "stream-table-1",
                    evidence_byte: 42,
                    period: 32,
                    valid: stream(
                        Some(0),
                        Some(policy.stream_retention_ms()),
                        Some(policy.lookback_ms()),
                    ),
                    below: stream(
                        Some(0),
                        Some(policy.stream_retention_ms().saturating_sub(1)),
                        Some(policy.lookback_ms()),
                    ),
                    above: stream(
                        Some(0),
                        Some(policy.stream_retention_ms().saturating_add(1)),
                        Some(policy.lookback_ms()),
                    ),
                    missing_signal: stream(Some(0), None, Some(policy.lookback_ms())),
                    counterexample: stream(
                        Some(1),
                        Some(policy.stream_retention_ms()),
                        Some(policy.lookback_ms()),
                    ),
                    counterexample_decision: Classification::NotEligible,
                },
            ]
        }

        fn deployed_finding(case: &DeployedCase) -> Result<Finding, TestCaseError> {
            deployed_finding_with_basis(case, AmountBasis::Absent)
        }

        fn deployed_finding_with_basis(
            case: &DeployedCase,
            basis: AmountBasis,
        ) -> Result<Finding, TestCaseError> {
            deployed_finding_with_evidence_and_basis(case, case.valid, basis)
        }

        fn deployed_finding_with_evidence_and_basis(
            case: &DeployedCase,
            evidence: DynamoDbEvidence,
            basis: AmountBasis,
        ) -> Result<Finding, TestCaseError> {
            let resource = deployed_resource(case)?;
            let (coverage, reason) = match basis {
                AmountBasis::Absent => (CoverageClass::NoCoverage, ReasonCode::FieldAbsent),
                AmountBasis::Incremental { .. } => {
                    (CoverageClass::Partial, ReasonCode::PartialCoverage)
                }
                _ => (CoverageClass::Fresh, ReasonCode::None),
            };
            let envelope = Envelope::new(
                EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")
                    .must("valid evidence scope")?,
                coverage,
                reason,
                FIXTURE_OBSERVED_AT_MS,
                1000,
                basis,
            )
            .must("valid hygiene envelope")?;
            Finding::new(
                case.check.as_str().as_bytes(),
                b"1",
                case.subject.as_bytes(),
                SOURCE,
                dynamodb_evidence_reference(
                    case.check,
                    &resource,
                    evidence,
                    case.period,
                    FIXTURE_OBSERVED_AT_MS,
                ),
                case.period,
                envelope,
            )
            .must("valid deployed finding")
        }

        fn deployed_resource(case: &DeployedCase) -> Result<ResourceKey, TestCaseError> {
            Ok(ResourceKey {
                account: AccountId::parse("123456789012").must("valid account")?,
                region: Region::parse("us-east-1").must("valid region")?,
                kind: Kind::parse(case.kind).must("valid DynamoDB kind")?,
                id: ResourceId::parse(case.subject).must("valid DynamoDB subject")?,
            })
        }

        fn deployed_observation(
            case: &DeployedCase,
            evidence: DynamoDbEvidence,
        ) -> Result<DynamoDbObservation, TestCaseError> {
            let resource = deployed_resource(case)?;
            Ok(DynamoDbObservation {
                check: case.check,
                resource: resource.clone(),
                evidence,
                evidence_reference: dynamodb_evidence_reference(
                    case.check,
                    &resource,
                    evidence,
                    case.period,
                    FIXTURE_OBSERVED_AT_MS,
                ),
                period: case.period,
                observed_at_ms: FIXTURE_OBSERVED_AT_MS,
            })
        }

        fn deployed_view<'a>(
            findings: &'a [Finding],
            keys: &'a [ResourceKey],
        ) -> Result<AssessmentView<'a>, TestCaseError> {
            if findings.len() != keys.len() {
                return Err(TestCaseError::fail(
                    "finding/resource fixture length mismatch",
                ));
            }
            let finding_refs = findings.iter().collect::<Vec<_>>();
            let coverage = keys
                .iter()
                .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE))
                .collect::<Vec<_>>();
            let source_links = keys.iter().map(|key| (key, SOURCE)).collect::<Vec<_>>();
            let finding_resources = finding_refs
                .iter()
                .copied()
                .zip(keys.iter())
                .map(|(finding, key)| FindingResourceBinding::new(finding, key))
                .collect::<Vec<_>>();
            let mut builder = ViewBuilder::new();
            let finding_count = u32::try_from(findings.len())
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            if let Err(error) = builder.add_section_with_finding_resources(
                SectionInput {
                    id: "dynamodb-waste",
                    status: SectionStatus::Partial,
                    findings: &finding_refs,
                    eligible_resources: ResourceDenominator::Known {
                        eligible: finding_count,
                        observed: finding_count,
                    },
                    default_resources: ResourceDenominator::Known {
                        eligible: 0,
                        observed: 0,
                    },
                    resource_coverage: &coverage,
                    expected_scopes: ScopeDenominator::Known { expected: 0 },
                    scope_outcomes: &[],
                    source_links: &source_links,
                    scope_explanations: &[],
                    observed_at_ms: FIXTURE_OBSERVED_AT_MS,
                },
                &finding_resources,
            ) {
                return Err(TestCaseError::fail(format!(
                    "valid deployed view: {error:?}"
                )));
            }
            Ok(builder.finish())
        }

        fn json_field<'a>(
            value: &'a serde_json::Value,
            key: &str,
        ) -> Result<&'a serde_json::Value, TestCaseError> {
            value.get(key).must("published field missing")
        }

        fn published_hygiene(
            report: &serde_json::Value,
        ) -> Result<&[serde_json::Value], TestCaseError> {
            json_field(report, "dynamodb_hygiene")?
                .as_array()
                .must("published hygiene array")
                .map(|items| items.as_slice())
        }

        fn published_check_id(item: &serde_json::Value) -> Result<&str, TestCaseError> {
            json_field(item, "check_id")?
                .as_str()
                .must("check ID missing")
        }

        fn first_published_item(
            items: &[serde_json::Value],
        ) -> Result<&serde_json::Value, TestCaseError> {
            items.first().must("published hygiene item")
        }
        fn finding_for<'a>(
            view: &AssessmentView<'a>,
            check: CheckId,
        ) -> Result<FindingView<'a>, TestCaseError> {
            view.findings()
                .find(|finding| finding.finding().rule_id() == check.as_str().as_bytes())
                .must("deployed finding for check")
        }

        fn assert_public_threshold(
            stale_view: &AssessmentView<'_>,
            case: &DeployedCase,
            evidence: DynamoDbEvidence,
            expected: bool,
        ) -> TestCaseResult {
            let observation = [deployed_observation(case, evidence)?];
            if evidence != case.valid {
                let stale = recommendations_for_view(stale_view, &observation, Policy::standard())
                    .map_err(|error| {
                        TestCaseError::fail(format!("stale recommendations: {error:?}"))
                    })?;
                prop_assert!(stale.is_empty());
                let stale_report =
                    encode_dynamodb_report(stale_view, &observation, Policy::standard())
                        .map_err(|error| TestCaseError::fail(format!("stale report: {error:?}")))?;
                let inner_stale_report: serde_json::Value = serde_json::from_str(&stale_report)
                    .map_err(|error| TestCaseError::fail(format!("stale report JSON: {error}")))?;
                prop_assert!(
                    inner_stale_report
                        .get("dynamodb_hygiene")
                        .and_then(serde_json::Value::as_array)
                        .is_some_and(Vec::is_empty)
                );
            }
            let resource = deployed_resource(case)?;
            let finding =
                deployed_finding_with_evidence_and_basis(case, evidence, AmountBasis::Absent)?;
            let findings = [finding];
            let keys = [resource];
            let view = deployed_view(&findings, &keys)?;
            let recommendations = recommendations_for_view(&view, &observation, Policy::standard())
                .map_err(|error| TestCaseError::fail(format!("recommendations: {error:?}")))?;
            let expected_count = usize::from(expected);
            prop_assert_eq!(recommendations.len(), expected_count);
            if expected {
                let recommendation = recommendations
                    .first()
                    .ok_or_else(|| TestCaseError::fail("expected recommendation missing"))?;
                prop_assert_eq!(recommendation.check, case.check);
                prop_assert_eq!(recommendation.finding.resource().id.as_str(), case.subject);
                prop_assert_eq!(recommendation.finding.amount_basis(), AmountBasis::Absent);
                prop_assert_eq!(recommendation.evidence, evidence);
                prop_assert_eq!(
                    recommendation
                        .finding
                        .finding()
                        .selected_provenance()
                        .evidence_reference(),
                    dynamodb_evidence_reference(
                        case.check,
                        recommendation.finding.resource(),
                        evidence,
                        case.period,
                        FIXTURE_OBSERVED_AT_MS,
                    )
                );
                prop_assert_eq!(
                    recommendation.unpriced_reason,
                    NotAssessedReason::NoBillableQuantity
                );
            }

            let report = encode_dynamodb_report(&view, &observation, Policy::standard())
                .map_err(|error| TestCaseError::fail(format!("report: {error:?}")))?;
            let inner_report: serde_json::Value = serde_json::from_str(&report)
                .map_err(|error| TestCaseError::fail(format!("report JSON: {error}")))?;
            let items = inner_report
                .get("dynamodb_hygiene")
                .and_then(serde_json::Value::as_array)
                .ok_or_else(|| TestCaseError::fail("published hygiene array missing"))?;
            prop_assert_eq!(items.len(), expected_count);
            if expected {
                let item = items
                    .first()
                    .ok_or_else(|| TestCaseError::fail("expected published item missing"))?;
                prop_assert_eq!(
                    item.get("check_id"),
                    Some(&serde_json::json!(case.check.as_str()))
                );
                prop_assert_eq!(
                    item.get("resource_id"),
                    Some(&serde_json::json!(case.subject))
                );
                prop_assert_eq!(item.get("pricing"), Some(&serde_json::Value::Null));
                prop_assert_eq!(
                    item.get("evidence_reference"),
                    Some(&serde_json::json!(
                        dynamodb_evidence_reference(
                            case.check,
                            &deployed_resource(case)?,
                            evidence,
                            case.period,
                            FIXTURE_OBSERVED_AT_MS,
                        )
                        .as_bytes()
                    ))
                );
                prop_assert_eq!(
                    item.get("unpriced_reason"),
                    Some(&serde_json::json!("no_proven_billable_quantity"))
                );
            }
            Ok(())
        }

        #[test]
        fn generated_threshold_boundaries_match_public_deployed_consumers() -> TestCaseResult {
            let policy = Policy::standard();
            let cases = cases(policy);
            let findings = cases
                .each_ref()
                .map(deployed_finding)
                .into_iter()
                .collect::<Result<Vec<_>, _>>()?;
            let keys = cases
                .each_ref()
                .map(deployed_resource)
                .into_iter()
                .collect::<Result<Vec<_>, _>>()?;
            let view = deployed_view(&findings, &keys)?;
            let mut runner = TestRunner::new(ProptestConfig {
                cases: 32,
                rng_seed: proptest::test_runner::RngSeed::Fixed(0xDDB0_0404),
                ..ProptestConfig::default()
            });

            for case in &cases {
                let threshold = match case.check {
                    CheckId::StaleGlobalReplica => policy.stale_latency_ms(),
                    CheckId::UnconsumedStreamRetention => policy.stream_retention_ms(),
                };
                let max = u64::try_from(threshold.saturating_mul(2).saturating_add(1))
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let step_max = u64::try_from(threshold.saturating_add(1))
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let run = runner.run(&(0_u64..max, 0_u64..step_max), |(value, step)| {
                    let converted_value = i128::from(value);
                    let Some(raised) = converted_value.checked_add(i128::from(step)) else {
                        return Err(TestCaseError::fail("generated value overflow"));
                    };
                    let evidence_at = |signal| match case.check {
                        CheckId::StaleGlobalReplica => {
                            global(Some(signal), Some(policy.lookback_ms()))
                        }
                        CheckId::UnconsumedStreamRetention => {
                            stream(Some(0), Some(signal), Some(policy.lookback_ms()))
                        }
                    };
                    assert_public_threshold(
                        &view,
                        case,
                        evidence_at(converted_value),
                        converted_value >= threshold,
                    )?;
                    assert_public_threshold(&view, case, evidence_at(raised), raised >= threshold)?;
                    Ok(())
                });
                run.map_err(|error| TestCaseError::fail(error.to_string()))?;
            }
            Ok(())
        }

        fn assert_unpriced(recommendation: &HygieneRecommendation<'_>, case: &DeployedCase) {
            assert_eq!(recommendation.check, case.check);
            assert_eq!(recommendation.finding.resource().kind.as_str(), case.kind);
            assert_eq!(recommendation.finding.resource().id.as_str(), case.subject);
            assert_eq!(
                recommendation.finding.finding().rule_id(),
                case.check.as_str().as_bytes()
            );
            assert_eq!(recommendation.finding.finding().evidence_source(), SOURCE);
            assert_eq!(
                recommendation
                    .finding
                    .finding()
                    .selected_provenance()
                    .evidence_reference(),
                dynamodb_evidence_reference(
                    case.check,
                    recommendation.finding.resource(),
                    case.valid,
                    case.period,
                    FIXTURE_OBSERVED_AT_MS,
                )
            );
            assert_eq!(recommendation.finding.finding().period(), case.period);
            assert_eq!(recommendation.finding.amount_basis(), AmountBasis::Absent);
            assert_eq!(
                recommendation.unpriced_reason,
                NotAssessedReason::NoBillableQuantity
            );
            let expected = match case.check {
                CheckId::StaleGlobalReplica => Classification::ReviewReplica,
                CheckId::UnconsumedStreamRetention => Classification::ReviewStream,
            };
            assert_eq!(recommendation.classification, expected);
        }

        #[test]
        fn deployed_batch_boundary_is_current_only_and_clears_adverse_results() -> TestCaseResult {
            let policy = Policy::standard();
            let cases = cases(policy);
            let findings = cases
                .each_ref()
                .map(deployed_finding)
                .into_iter()
                .collect::<Result<Vec<_>, _>>()?;
            let keys = cases
                .each_ref()
                .map(deployed_resource)
                .into_iter()
                .collect::<Result<Vec<_>, _>>()?;
            let view = deployed_view(&findings, &keys)?;
            let observations = cases
                .iter()
                .map(|case| deployed_observation(case, case.valid))
                .collect::<Result<Vec<_>, _>>()?;

            let replica_case = cases.first().must("replica deployed case")?;
            let stream_case = cases.iter().nth(1).must("stream deployed case")?;
            let independent = [
                deployed_observation(replica_case, replica_case.valid)?,
                deployed_observation(stream_case, stream_case.valid)?,
            ];
            let independent_result = recommendations_for_view(&view, &independent, policy)
                .must("bounded independent observations")?;
            assert_eq!(independent_result.len(), 2);
            for case in &cases {
                assert!(independent_result.iter().any(|recommendation| {
                    recommendation.check == case.check
                        && recommendation.finding.resource().id.as_str() == case.subject
                }));
            }

            let accepted = recommendations_for_view(&view, &observations, policy)
                .must("bounded valid observations")?;
            assert_eq!(accepted.len(), 2);
            let report = encode_dynamodb_report(&view, &observations, policy)
                .must("complete assessment report with hygiene findings")?;
            let inner_report: serde_json::Value =
                serde_json::from_str(&report).must("valid published report JSON")?;
            let published = published_hygiene(&inner_report)?;
            assert_eq!(published.len(), 2);
            for item in published {
                assert!(json_field(item, "check_id")?.is_string());
                assert!(json_field(item, "evidence_reference")?.is_array());
                assert_eq!(json_field(item, "pricing")?, &serde_json::Value::Null);
                assert_eq!(
                    json_field(item, "unpriced_reason")?,
                    "no_proven_billable_quantity"
                );
            }
            let published_ids = published
                .iter()
                .map(published_check_id)
                .collect::<Result<std::collections::HashSet<_>, _>>()?;
            assert_eq!(
                published_ids,
                cases
                    .iter()
                    .map(|case| case.check.as_str())
                    .collect::<std::collections::HashSet<_>>()
            );
            for item in published {
                assert!(json_field(item, "evidence_reference")?.is_array());
                assert_eq!(json_field(item, "pricing")?, &serde_json::Value::Null);
                assert_eq!(
                    json_field(item, "unpriced_reason")?,
                    "no_proven_billable_quantity"
                );
                assert!(json_field(item, "evidence")?.is_object());
                assert!(json_field(item, "resource_id")?.is_string());
            }
            for case in &cases {
                let encoded_observation = observations
                    .iter()
                    .find(|observation| observation.check == case.check)
                    .cloned()
                    .must("accepted observation for each DynamoDB ID")?;
                let isolated = [encoded_observation];
                let isolated_report = encode_dynamodb_report(&view, &isolated, policy)
                    .must("complete report for an isolated deployed finding")?;
                let encoded_report = encode_dynamodb_report(&view, &observations, policy)
                    .must("repeat accepted case through report consumer")?;
                let inner_encoded_report: serde_json::Value =
                    serde_json::from_str(&encoded_report).must("valid repeated report JSON")?;
                assert_eq!(
                    json_field(&inner_encoded_report, "dynamodb_hygiene")?,
                    json_field(&inner_report, "dynamodb_hygiene")?
                );
                let inner_isolated_report: serde_json::Value =
                    serde_json::from_str(&isolated_report).must("valid isolated report JSON")?;
                let isolated_items = published_hygiene(&inner_isolated_report)?;
                assert_eq!(isolated_items.len(), 1);
                let isolated_item = first_published_item(isolated_items)?;
                assert_eq!(json_field(isolated_item, "check_id")?, case.check.as_str());
                assert_eq!(json_field(isolated_item, "resource_kind")?, case.kind);
                assert_eq!(json_field(isolated_item, "resource_id")?, case.subject);
                assert_eq!(
                    json_field(
                        json_field(isolated_item, "evidence")?,
                        "dependency_scope_complete"
                    )?,
                    &serde_json::Value::Bool(true)
                );
                assert_eq!(
                    json_field(isolated_item, "pricing")?,
                    &serde_json::Value::Null
                );
                assert_eq!(
                    json_field(isolated_item, "unpriced_reason")?,
                    "no_proven_billable_quantity"
                );
                let cross_signal = [deployed_observation(
                    case,
                    cases
                        .iter()
                        .find(|other| other.check != case.check)
                        .must("other deployed signal missing")?
                        .valid,
                )?];
                let cross_report = encode_dynamodb_report(&view, &cross_signal, policy)
                    .must("complete report with mismatched DynamoDB signal")?;
                let inner_cross_report: serde_json::Value =
                    serde_json::from_str(&cross_report).must("valid mismatched report JSON")?;
                assert!(
                    json_field(&inner_cross_report, "dynamodb_hygiene")?
                        .as_array()
                        .must("published hygiene array")?
                        .is_empty()
                );
                let cross_result = recommendations_for_view(&view, &cross_signal, policy)
                    .must("bounded mismatched DynamoDB observation")?;
                assert!(cross_result.is_empty());

                let below = [deployed_observation(case, case.below)?];
                assert!(
                    recommendations_for_view(&view, &below, policy)
                        .must("bounded below-threshold evidence")?
                        .is_empty()
                );
                let below_report = encode_dynamodb_report(&view, &below, policy)
                    .must("report rejects below-threshold evidence")?;
                let below_json: serde_json::Value =
                    serde_json::from_str(&below_report).must("valid below-threshold report")?;
                assert!(
                    json_field(&below_json, "dynamodb_hygiene")?
                        .as_array()
                        .must("published hygiene array")?
                        .is_empty()
                );

                let at_threshold = [deployed_observation(case, case.valid)?];
                let exact = recommendations_for_view(&view, &at_threshold, policy)
                    .must("bounded exact-threshold evidence")?;
                assert_eq!(exact.len(), 1);
                assert_eq!(
                    exact.first().must("exact recommendation missing")?.check,
                    case.check
                );
                let exact_report = encode_dynamodb_report(&view, &at_threshold, policy)
                    .must("report accepts exact-threshold evidence")?;
                let exact_json: serde_json::Value =
                    serde_json::from_str(&exact_report).must("valid exact-threshold report")?;
                let exact_items = json_field(&exact_json, "dynamodb_hygiene")?
                    .as_array()
                    .must("published hygiene array")?;
                assert_eq!(exact_items.len(), 1);
                assert_eq!(
                    json_field(first_published_item(exact_items)?, "check_id")?,
                    case.check.as_str()
                );

                let above = [deployed_observation(case, case.above)?];
                assert!(
                    recommendations_for_view(&view, &above, policy)
                        .must("stale view rejects changed above-threshold evidence")?
                        .is_empty()
                );
                let above_finding = deployed_finding_with_evidence_and_basis(
                    case,
                    case.above,
                    AmountBasis::Absent,
                )?;
                let above_findings = [above_finding];
                let above_keys = [deployed_resource(case)?];
                let above_view = deployed_view(&above_findings, &above_keys)?;
                let above_result = recommendations_for_view(&above_view, &above, policy)
                    .must("bounded above-threshold evidence")?;
                assert_eq!(above_result.len(), 1);
                assert_eq!(
                    above_result
                        .first()
                        .must("above-threshold recommendation missing")?
                        .check,
                    case.check
                );
                let above_report = encode_dynamodb_report(&above_view, &above, policy)
                    .must("report accepts above-threshold evidence")?;
                let above_json: serde_json::Value =
                    serde_json::from_str(&above_report).must("valid above-threshold report")?;
                assert_eq!(
                    json_field(
                        first_published_item(published_hygiene(&above_json)?)?,
                        "check_id"
                    )?,
                    case.check.as_str()
                );

                let protected = [deployed_observation(case, case.counterexample)?];
                assert!(
                    recommendations_for_view(&view, &protected, policy)
                        .must("bounded protected or active evidence")?
                        .is_empty()
                );
                let protected_report = encode_dynamodb_report(&view, &protected, policy)
                    .must("report rejects protected or active evidence")?;
                let protected_json: serde_json::Value = serde_json::from_str(&protected_report)
                    .must("valid protected or active report")?;
                assert!(
                    json_field(&protected_json, "dynamodb_hygiene")?
                        .as_array()
                        .must("published hygiene array")?
                        .is_empty()
                );
            }
            for case in &cases {
                let recommendation = accepted
                    .iter()
                    .find(|recommendation| recommendation.check == case.check)
                    .must("recommendation for each deployed case missing")?;
                assert_unpriced(recommendation, case);
            }

            let duplicates = observations
                .iter()
                .flat_map(|observation| [observation.clone(), observation.clone()])
                .collect::<Vec<_>>();
            assert_eq!(
                recommendations_for_view(&view, &duplicates, policy)
                    .must("bounded duplicate observations")?,
                accepted
            );

            for case in &cases {
                let valid_observation = deployed_observation(case, case.valid)?;
                let mut conflicting_adverse = deployed_observation(case, case.missing_signal)?;
                conflicting_adverse.evidence_reference = valid_observation.evidence_reference;
                let adverse = [conflicting_adverse, valid_observation];
                assert!(
                    recommendations_for_view(&view, &adverse, policy)
                        .must("bounded mixed valid/adverse observations")?
                        .is_empty()
                );
                let adverse_report = encode_dynamodb_report(&view, &adverse, policy)
                    .must("full report rejects mixed valid/adverse observations")?;
                let inner_adverse_report: serde_json::Value = serde_json::from_str(&adverse_report)
                    .must("valid mixed adverse report JSON")?;
                assert!(
                    json_field(&inner_adverse_report, "dynamodb_hygiene")?
                        .as_array()
                        .must("published hygiene array")?
                        .is_empty()
                );
            }
            let mixed = [
                deployed_observation(replica_case, replica_case.valid)?,
                deployed_observation(stream_case, stream_case.missing_signal)?,
            ];
            assert!(
                recommendations_for_view(&view, &mixed, policy)
                    .must("bounded mixed signal batch")?
                    .is_empty()
            );
            let mixed_report = encode_dynamodb_report(&view, &mixed, policy)
                .must("complete report rejects mixed signal batch")?;
            let inner_mixed_report: serde_json::Value =
                serde_json::from_str(&mixed_report).must("valid mixed batch report JSON")?;
            assert!(
                json_field(&inner_mixed_report, "dynamodb_hygiene")?
                    .as_array()
                    .must("published hygiene array")?
                    .is_empty()
            );
            for case in &cases {
                let recovered = [deployed_observation(case, case.valid)?];
                assert_eq!(
                    recommendations_for_view(&view, &recovered, policy)
                        .must("bounded valid observation")?
                        .len(),
                    1
                );
                let valid_report = encode_dynamodb_report(&view, &recovered, policy)
                    .must("report accepts current evidence before stale evidence")?;
                let valid_json: serde_json::Value =
                    serde_json::from_str(&valid_report).must("valid current report JSON")?;
                assert_eq!(
                    json_field(&valid_json, "dynamodb_hygiene")?
                        .as_array()
                        .must("published current hygiene array")?
                        .len(),
                    1
                );

                let current_observation = recovered
                    .first()
                    .cloned()
                    .must("valid observation fixture missing")?;
                let mut stale_timestamp = current_observation.clone();
                stale_timestamp.observed_at_ms = stale_timestamp.observed_at_ms.saturating_sub(1);
                let mut missing_timestamp = current_observation.clone();
                missing_timestamp.observed_at_ms = 0;
                let mut stale_reference = current_observation.clone();
                stale_reference.evidence_reference =
                    EvidenceReference::from_bytes([case.evidence_byte.wrapping_add(1); 32]);
                let mut stale_period = current_observation.clone();
                stale_period.period = case.period.saturating_add(1);
                for stale in [
                    stale_timestamp,
                    missing_timestamp,
                    stale_reference,
                    stale_period,
                ] {
                    let stale_batch = std::slice::from_ref(&stale);
                    assert!(
                        recommendations_for_view(&view, stale_batch, policy)
                            .must("bounded stale observation")?
                            .is_empty()
                    );
                    let stale_report = encode_dynamodb_report(&view, stale_batch, policy)
                        .must("report rejects unbound or stale evidence")?;
                    let stale_json: serde_json::Value =
                        serde_json::from_str(&stale_report).must("valid stale report JSON")?;
                    assert!(
                        json_field(&stale_json, "dynamodb_hygiene")?
                            .as_array()
                            .must("published hygiene array")?
                            .is_empty()
                    );
                    let recovered_report = encode_dynamodb_report(&view, &recovered, policy)
                        .must("report recovers after stale evidence")?;
                    let recovered_json: serde_json::Value = serde_json::from_str(&recovered_report)
                        .must("valid recovered report JSON")?;
                    assert_eq!(
                        json_field(&recovered_json, "dynamodb_hygiene")?
                            .as_array()
                            .must("published recovered hygiene array")?
                            .len(),
                        1
                    );
                }
                let adverse = [deployed_observation(case, case.missing_signal)?];
                assert!(
                    recommendations_for_view(&view, &adverse, policy)
                        .must("bounded adverse observations")?
                        .is_empty()
                );
                let adverse_report = encode_dynamodb_report(&view, &adverse, policy)
                    .must("complete report after adverse observation")?;
                let inner_adverse_report: serde_json::Value =
                    serde_json::from_str(&adverse_report).must("valid adverse report JSON")?;
                assert!(
                    json_field(&inner_adverse_report, "dynamodb_hygiene")?
                        .as_array()
                        .must("published hygiene array")?
                        .is_empty()
                );
                let after_adverse = recommendations_for_view(&view, &recovered, policy)
                    .must("bounded recovery after adverse observation")?;
                let recovered_report = encode_dynamodb_report(&view, &recovered, policy)
                    .must("complete recovered report after adverse observation")?;
                let inner_recovered_report: serde_json::Value =
                    serde_json::from_str(&recovered_report).must("valid recovered report JSON")?;
                let recovered_items = json_field(&inner_recovered_report, "dynamodb_hygiene")?
                    .as_array()
                    .must("published recovered hygiene array")?;
                assert_eq!(recovered_items.len(), 1);
                let recovered_item = first_published_item(recovered_items)?;
                assert_eq!(json_field(recovered_item, "check_id")?, case.check.as_str());
                assert_eq!(json_field(recovered_item, "resource_id")?, case.subject);
                assert_eq!(after_adverse.len(), 1);
                assert_unpriced(
                    after_adverse
                        .first()
                        .must("recovered recommendation missing")?,
                    case,
                );
                let mut no_interval = case.valid;
                no_interval.observed_interval_ms = None;
                let resolved_adverse = [deployed_observation(case, no_interval)?];
                assert!(
                    recommendations_for_view(&view, &resolved_adverse, policy)
                        .must("bounded missing-interval observation")?
                        .is_empty()
                );
                let after_missing_interval = recommendations_for_view(&view, &recovered, policy)
                    .must("bounded recovery after missing interval")?;
                assert_eq!(after_missing_interval.len(), 1);
                assert_unpriced(
                    after_missing_interval
                        .first()
                        .must("missing-interval recovery missing")?,
                    case,
                );
                let mut invalid = case.valid;
                invalid.observed_interval_ms = Some(policy.lookback_ms().saturating_sub(1));
                let resolved_adverse = [deployed_observation(case, invalid)?];
                assert!(
                    recommendations_for_view(&view, &resolved_adverse, policy)
                        .must("bounded short-interval observation")?
                        .is_empty()
                );
                let mut next_invalid = case.valid;
                next_invalid.observed_interval_ms = Some(policy.lookback_ms().saturating_sub(1));
                let valid_observation = deployed_observation(case, case.valid)?;
                let mut conflicting_adverse = deployed_observation(case, next_invalid)?;
                conflicting_adverse.evidence_reference = valid_observation.evidence_reference;
                let next_mixed = [valid_observation, conflicting_adverse];
                let partial = recommendations_for_view(&view, &next_mixed, policy)
                    .must("bounded conflicting duplicate observations")?;
                assert!(partial.is_empty());
                let recovered_observation = [deployed_observation(case, case.valid)?];
                let recovered_recommendations =
                    recommendations_for_view(&view, &recovered_observation, policy)
                        .must("bounded recovery after conflicting duplicate")?;
                assert_eq!(recovered_recommendations.len(), 1);
                assert_unpriced(
                    recovered_recommendations
                        .first()
                        .must("duplicate recovery missing")?,
                    case,
                );

                let oversized = vec![
                    deployed_observation(case, case.valid)?;
                    MAX_DYNAMODB_OBSERVATIONS.saturating_add(1)
                ];
                assert_eq!(
                    recommendations_for_view(&view, &oversized, policy),
                    Err(HygieneBatchError::TooManyObservations {
                        actual: MAX_DYNAMODB_OBSERVATIONS.saturating_add(1),
                        max: MAX_DYNAMODB_OBSERVATIONS,
                    })
                );

                if case.check == CheckId::UnconsumedStreamRetention {
                    let active = [deployed_observation(case, case.counterexample)?];
                    assert!(
                        recommendations_for_view(&view, &active, policy)
                            .must("bounded active-consumer observation")?
                            .is_empty()
                    );
                    let recovered_once =
                        recommendations_for_view(&view, &recovered_observation, policy)
                            .must("bounded recovered observation")?;
                    let recovered_twice =
                        recommendations_for_view(&view, &recovered_observation, policy)
                            .must("bounded repeated recovery")?;
                    assert_eq!(recovered_once, recovered_twice);
                }
                let mut forged = deployed_observation(case, case.valid)?;
                match case.check {
                    CheckId::StaleGlobalReplica => {
                        forged.evidence.replication_latency_ms = Some(
                            case.valid
                                .replication_latency_ms
                                .unwrap_or_default()
                                .saturating_add(1),
                        );
                    }
                    CheckId::UnconsumedStreamRetention => {
                        forged.evidence.iterator_age_ms = Some(
                            case.valid
                                .iterator_age_ms
                                .unwrap_or_default()
                                .saturating_add(1),
                        );
                    }
                }
                let inner_forged = [forged];
                assert!(
                    recommendations_for_view(&view, &inner_forged, policy)
                        .must("reject evidence inconsistent with provenance reference")?
                        .is_empty()
                );
                let forged_report = encode_dynamodb_report(&view, &inner_forged, policy)
                    .must("forged evidence report")?;
                let inner_forged_report: serde_json::Value =
                    serde_json::from_str(&forged_report).must("forged evidence report JSON")?;
                assert!(published_hygiene(&inner_forged_report)?.is_empty());
                let mut short_scope = case.valid;
                short_scope.dependency_scope_complete = false;
                let resolved_adverse = [deployed_observation(case, short_scope)?];
                assert!(
                    recommendations_for_view(&view, &resolved_adverse, policy)
                        .must("bounded incomplete-scope observation")?
                        .is_empty()
                );
            }
            Ok(())
        }

        #[test]
        fn public_view_isolates_ids_thresholds_duplicates_and_unpriced_evidence() -> TestCaseResult
        {
            let policy = Policy::standard();
            assert_eq!(
                CheckId::StaleGlobalReplica.source_unit(),
                (
                    "DynamoDB:DescribeTable+CloudWatch ReplicationLatency",
                    "milliseconds"
                )
            );
            assert_eq!(
                CheckId::UnconsumedStreamRetention.source_unit(),
                (
                    "DynamoDB:DescribeStream+CloudWatch IteratorAgeMilliseconds",
                    "milliseconds"
                )
            );
            for case in cases(policy) {
                let findings = [deployed_finding(&case)?];
                let keys = [deployed_resource(&case)?];
                let view = deployed_view(&findings, &keys).must("valid deployed view")?;
                let current = finding_for(&view, case.check)?;
                let accepted =
                    current_recommendations(&view, &[(case.check, current, case.valid)], policy);
                assert_eq!(accepted.len(), 1);
                assert_unpriced(
                    accepted.first().must("accepted recommendation missing")?,
                    &case,
                );

                let other = match case.check {
                    CheckId::StaleGlobalReplica => CheckId::UnconsumedStreamRetention,
                    CheckId::UnconsumedStreamRetention => CheckId::StaleGlobalReplica,
                };
                assert!(
                    current_recommendations(&view, &[(other, current, case.valid)], policy)
                        .is_empty()
                );
                let sibling_evidence = cases(policy)
                    .into_iter()
                    .find(|sibling| sibling.check == other)
                    .must("other DynamoDB signal case missing")?
                    .valid;
                assert!(
                    recommendations_for_view(
                        &view,
                        &[deployed_observation(&case, sibling_evidence)?],
                        policy,
                    )
                    .must("bounded cross-signal observation")?
                    .is_empty()
                );
                assert!(
                    current_recommendations(&view, &[(case.check, current, case.below)], policy)
                        .is_empty()
                );
                let stale_above = [deployed_observation(&case, case.above)?];
                assert!(
                    recommendations_for_view(&view, &stale_above, policy)
                        .must("stale view rejects changed above-threshold evidence")?
                        .is_empty()
                );
                let above_finding = deployed_finding_with_evidence_and_basis(
                    &case,
                    case.above,
                    AmountBasis::Absent,
                )?;
                let above_findings = [above_finding];
                let above_keys = [deployed_resource(&case)?];
                let above_view = deployed_view(&above_findings, &above_keys)?;
                let above_current = finding_for(&above_view, case.check)?;
                let above = current_recommendations(
                    &above_view,
                    &[(case.check, above_current, case.above)],
                    policy,
                );
                assert_eq!(above.len(), 1);
                let sibling = cases(policy)
                    .into_iter()
                    .find(|sibling| sibling.check != case.check)
                    .must("sibling DynamoDB evidence missing")?;
                assert!(
                    recommendations_for_view(
                        &view,
                        &[deployed_observation(&case, sibling.valid)?],
                        policy,
                    )
                    .must("bounded wrong-signal evidence")?
                    .is_empty()
                );

                let duplicate = current_recommendations(
                    &view,
                    &[
                        (case.check, current, case.valid),
                        (case.check, current, case.valid),
                    ],
                    policy,
                );
                assert_eq!(duplicate, accepted);
            }
            Ok(())
        }

        #[test]
        fn public_view_valid_adverse_recovery_and_active_counterexamples() -> TestCaseResult {
            let policy = Policy::standard();
            for case in cases(policy) {
                let findings = [deployed_finding(&case)?];
                let keys = [deployed_resource(&case)?];
                let view = deployed_view(&findings, &keys).must("valid deployed view")?;
                let current = finding_for(&view, case.check)?;
                let accepted =
                    current_recommendations(&view, &[(case.check, current, case.valid)], policy);
                assert_eq!(accepted.len(), 1);

                let rejected = current_recommendations(
                    &view,
                    &[(case.check, current, case.missing_signal)],
                    policy,
                );
                assert!(rejected.is_empty());
                assert_eq!(
                    classify(case.check, case.missing_signal, policy),
                    Classification::NotAssessed(NotAssessedReason::MissingSignal)
                );

                let mut no_interval = case.valid;
                no_interval.observed_interval_ms = None;
                assert!(
                    current_recommendations(&view, &[(case.check, current, no_interval)], policy)
                        .is_empty()
                );
                assert_eq!(
                    classify(case.check, no_interval, policy),
                    Classification::NotAssessed(NotAssessedReason::MissingObservation)
                );

                let mut short_interval = case.valid;
                short_interval.observed_interval_ms = Some(
                    policy
                        .lookback_ms()
                        .checked_sub(1)
                        .must("fixture lookback is positive")?,
                );
                assert!(
                    current_recommendations(
                        &view,
                        &[(case.check, current, short_interval)],
                        policy
                    )
                    .is_empty()
                );
                assert_eq!(
                    classify(case.check, short_interval, policy),
                    Classification::NotAssessed(NotAssessedReason::InvalidObservation)
                );

                let mut partial_scope = case.valid;
                partial_scope.dependency_scope_complete = false;
                assert!(
                    current_recommendations(&view, &[(case.check, current, partial_scope)], policy)
                        .is_empty()
                );
                assert_eq!(
                    classify(case.check, partial_scope, policy),
                    Classification::NotAssessed(NotAssessedReason::IncompleteDependencyScope)
                );

                assert!(
                    current_recommendations(
                        &view,
                        &[(case.check, current, case.counterexample)],
                        policy
                    )
                    .is_empty()
                );
                assert_eq!(
                    classify(case.check, case.counterexample, policy),
                    case.counterexample_decision
                );

                if case.check == CheckId::UnconsumedStreamRetention {
                    let mut disabled = case.valid;
                    disabled.stream_enabled = Some(false);
                    assert!(
                        current_recommendations(&view, &[(case.check, current, disabled)], policy)
                            .is_empty()
                    );
                    assert_eq!(
                        classify(case.check, disabled, policy),
                        Classification::NotEligible
                    );
                }

                let recovered =
                    current_recommendations(&view, &[(case.check, current, case.valid)], policy);
                assert_eq!(recovered, accepted);
            }
            Ok(())
        }

        #[test]
        fn public_view_rejects_quantified_findings_then_recovers_unpriced() -> TestCaseResult {
            let policy = Policy::standard();
            for case in cases(policy) {
                let findings = [deployed_finding(&case)?];
                let keys = [deployed_resource(&case)?];
                let view = deployed_view(&findings, &keys).must("valid deployed view")?;
                let current = finding_for(&view, case.check)?;
                let accepted =
                    current_recommendations(&view, &[(case.check, current, case.valid)], policy);
                assert_eq!(accepted.len(), 1);

                let quantified = [
                    AmountBasis::KnownZero,
                    AmountBasis::Gross { usd_micros: 1 },
                    AmountBasis::Incremental { usd_micros: 1 },
                    AmountBasis::Uncertain { usd_micros: 1 },
                ];
                for basis in quantified {
                    let priced_findings = [deployed_finding_with_basis(&case, basis)?];
                    let priced_keys = [deployed_resource(&case)?];
                    let priced_view =
                        deployed_view(&priced_findings, &priced_keys).must("valid priced view")?;
                    let priced_current = finding_for(&priced_view, case.check)?;
                    assert_eq!(priced_current.amount_basis(), basis);
                    let rejected = current_recommendations(
                        &priced_view,
                        &[(case.check, priced_current, case.valid)],
                        policy,
                    );
                    assert!(
                        rejected.is_empty(),
                        "quantified finding accepted for {}",
                        case.check.as_str()
                    );
                }

                let recovered =
                    current_recommendations(&view, &[(case.check, current, case.valid)], policy);
                assert_eq!(recovered, accepted);
            }
            Ok(())
        }
    }
}
