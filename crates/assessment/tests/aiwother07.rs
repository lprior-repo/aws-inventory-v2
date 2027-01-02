#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use std::error::Error;

use proptest::prelude::*;
use proptest::test_runner::Config;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, EvidenceReference, ReasonCode,
};
use inventory_assessment::evidence::view::AssessmentView;
use inventory_assessment::report::csv::savings::{
    SAVINGS_CSV_HEADER, UNKNOWN_SAVINGS_COVERAGE, encode_savings_csv,
};
use inventory_assessment::report::redaction::ShareSafeReport;
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wother07::{
    CheckId, Classification, DependencyStatus, EvidenceProvenanceInput, Exclusion,
    NotAssessedReason, OtherEvidence, RecommendationError, ResourceKind,
    batch_recommendation_inputs, consume_batch, prepare_subject, row_for, threshold_classification,
};
use inventory_assessment::waste::wother07::{assessment_view, recommendation_input};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

macro_rules! check_eq {
    ($left:expr, $right:expr $(,)?) => {{
        let left = &$left;
        let right = &$right;
        if left != right {
            return Err(std::io::Error::other(format!("{left:?} != {right:?}")).into());
        }
    }};
}

macro_rules! check_ne {
    ($left:expr, $right:expr $(,)?) => {{
        let left = &$left;
        let right = &$right;
        if left == right {
            return Err(std::io::Error::other(format!("{left:?} == {right:?}")).into());
        }
    }};
}

macro_rules! check {
    ($condition:expr $(,)?) => {
        if !$condition {
            return Err(std::io::Error::other(stringify!($condition)).into());
        }
    };
}

const ACCOUNT: &str = "123456789012";

fn key(kind: &str, id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(ACCOUNT)?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn safe_report<'data>(
    view: &AssessmentView<'data>,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

fn provenance(source: &'static [u8]) -> EvidenceProvenanceInput<'static> {
    EvidenceProvenanceInput {
        source,
        reference: EvidenceReference::from_bytes([7; 32]),
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
    }
}

fn provenance_for_region(
    provenance: EvidenceProvenanceInput<'static>,
    reference_byte: u8,
) -> EvidenceProvenanceInput<'static> {
    EvidenceProvenanceInput {
        reference: EvidenceReference::from_bytes([reference_byte; 32]),
        ..provenance
    }
}

fn provenance_with_reference(
    provenance: EvidenceProvenanceInput<'static>,
    reference_byte: u8,
) -> EvidenceProvenanceInput<'static> {
    EvidenceProvenanceInput {
        reference: EvidenceReference::from_bytes([reference_byte; 32]),
        ..provenance
    }
}

struct PublicCase {
    check: CheckId,
    evidence: OtherEvidence,
    key: ResourceKey,
    provenance: EvidenceProvenanceInput<'static>,
}

fn cases() -> Result<[PublicCase; 2], Box<dyn Error>> {
    Ok([
        PublicCase {
            check: CheckId::IdleMemoryDbCluster,
            evidence: OtherEvidence {
                subject_id: 7_001,
                region_id: 1,
                inventory_key: Some(key("AWS::MemoryDB::Cluster", "memorydb-idle")?),
                kind: ResourceKind::MemoryDbCluster,
                observed_signal: Some(0),
                lookback_days: Some(14),
                dependency_scope: Some(DependencyStatus::Complete),
                monthly_cost_cents: Some(4_000),
                exclusion: None,
            },
            key: key("AWS::MemoryDB::Cluster", "memorydb-idle")?,
            provenance: provenance(b"memorydb://DescribeClusters"),
        },
        PublicCase {
            check: CheckId::UnusedRoute53HealthCheck,
            evidence: OtherEvidence {
                subject_id: 9_002,
                region_id: 1,
                inventory_key: Some(key("AWS::Route53::HealthCheck", "healthcheck-unused")?),
                kind: ResourceKind::Route53HealthCheck,
                observed_signal: Some(0),
                lookback_days: Some(7),
                dependency_scope: Some(DependencyStatus::Complete),
                monthly_cost_cents: Some(50),
                exclusion: None,
            },
            key: key("AWS::Route53::HealthCheck", "healthcheck-unused")?,
            provenance: provenance(b"route53://ListHealthChecks"),
        },
    ])
}

#[test]
fn public_boundary_rejects_crossed_inventory_keys_and_preserves_region_identity()
-> Result<(), Box<dyn Error>> {
    let mut examples = cases()?;
    for case in &examples {
        let wrong_key = key(case.key.kind.as_str(), "different-resource-id")?;
        check_eq!(
            prepare_subject(case.check, &case.evidence, &wrong_key, case.provenance),
            Err(RecommendationError::InventoryBindingMismatch)
        );
        let wrong_check = match case.check {
            CheckId::IdleMemoryDbCluster => CheckId::UnusedRoute53HealthCheck,
            CheckId::UnusedRoute53HealthCheck => CheckId::IdleMemoryDbCluster,
        };
        check_eq!(
            prepare_subject(wrong_check, &case.evidence, &case.key, case.provenance),
            Err(RecommendationError::KindMismatch)
        );
        let wrong_kind_key = key(wrong_check.inventory_kind(), "different-kind")?;
        check_eq!(
            prepare_subject(case.check, &case.evidence, &wrong_kind_key, case.provenance),
            Err(RecommendationError::InventoryKindMismatch {
                actual: wrong_kind_key.kind.as_str().to_owned(),
            })
        );
        check_eq!(
            batch_recommendation_inputs(
                case.check,
                &[(case.evidence.clone(), wrong_key, case.provenance)],
            ),
            Err(RecommendationError::InventoryBindingMismatch)
        );
    }

    let memorydb = examples
        .get_mut(0)
        .ok_or_else(|| std::io::Error::other("missing MemoryDB fixture"))?;
    memorydb.evidence.region_id = 2;
    memorydb.evidence.inventory_key = Some(ResourceKey {
        region: Region::parse("eu-west-1")?,
        ..memorydb.key.clone()
    });
    memorydb.key = memorydb
        .evidence
        .inventory_key
        .clone()
        .ok_or("missing bound key")?;
    let memorydb_case = examples
        .first()
        .ok_or_else(|| std::io::Error::other("missing MemoryDB fixture"))?;
    let mut other_region = memorydb_case.evidence.clone();
    other_region.region_id = 3;
    other_region.inventory_key = Some(ResourceKey {
        region: Region::parse("ap-south-1")?,
        ..memorydb_case.key.clone()
    });
    let prepared = batch_recommendation_inputs(
        memorydb_case.check,
        &[
            (
                memorydb_case.evidence.clone(),
                memorydb_case.key.clone(),
                memorydb_case.provenance,
            ),
            (
                other_region.clone(),
                other_region
                    .inventory_key
                    .clone()
                    .ok_or("missing bound key")?,
                provenance_for_region(memorydb_case.provenance, 8),
            ),
        ],
    )?;
    check_eq!(prepared.len(), 2);
    let prepared_first = prepared
        .first()
        .ok_or_else(|| std::io::Error::other("missing first prepared result"))?;
    let prepared_second = prepared
        .get(1)
        .ok_or_else(|| std::io::Error::other("missing second prepared result"))?;
    check_ne!(prepared_first.key.region, prepared_second.key.region);
    check_eq!(
        prepared_first
            .finding
            .selected_provenance()
            .evidence_reference(),
        memorydb_case.provenance.reference
    );
    check_eq!(
        prepared_second
            .finding
            .selected_provenance()
            .evidence_reference(),
        provenance_for_region(memorydb_case.provenance, 8).reference
    );

    let evidence = [
        memorydb_case.evidence.clone(),
        memorydb_case.evidence.clone(),
        other_region,
    ];
    let results = consume_batch(memorydb_case.check, &evidence)
        .map_err(|error| std::io::Error::other(format!("consume_batch failed: {error:?}")))?;
    check_eq!(results.len(), 2);
    let results_first = results
        .first()
        .ok_or_else(|| std::io::Error::other("missing first batch result"))?;
    let results_second = results
        .get(1)
        .ok_or_else(|| std::io::Error::other("missing second batch result"))?;
    check_eq!(results_first.subject_id, memorydb_case.evidence.subject_id);
    check_eq!(results_second.subject_id, memorydb_case.evidence.subject_id);
    check_ne!(results_first.region_id, results_second.region_id);
    Ok(())
}

#[test]
fn raw_cents_do_not_become_savings_for_either_public_policy() -> Result<(), Box<dyn Error>> {
    for case in cases()? {
        let prepared = batch_recommendation_inputs(
            case.check,
            &[(case.evidence.clone(), case.key.clone(), case.provenance)],
        )?;
        check_eq!(prepared.len(), 1);
        let subject = prepared
            .first()
            .ok_or_else(|| std::io::Error::other("missing prepared subject"))?;
        check_eq!(
            subject.classification,
            Classification::NotAssessed(NotAssessedReason::MissingPriceEvidence)
        );
        check_eq!(subject.evidence_source, case.provenance.source);
        check_eq!(subject.finding.evidence_source(), case.provenance.source);
        check_eq!(subject.observed_signal, case.evidence.observed_signal);
        let envelope = subject.finding.envelope();
        check_eq!(
            envelope.amount_basis(),
            AmountBasis::Uncertain { usd_micros: 0 }
        );
        check_eq!(envelope.coverage_class(), CoverageClass::Fresh);
        check_eq!(envelope.reason_code(), ReasonCode::None);
        let view = assessment_view(subject)?;
        check_eq!(view.sections().len(), 1);
        check_eq!(
            view.sections()[0].status(),
            inventory_assessment::evidence::view::SectionStatus::Partial
        );
        let recommendation = recommendation_input(&view, subject, "USD")?;
        check_eq!(recommendation.amount(), None);
        let view_finding = view.findings().next().ok_or("view has no finding")?;
        check_eq!(
            view_finding.finding().rule_id(),
            case.check.as_str().as_bytes()
        );
        check_eq!(
            view_finding.finding().evidence_source(),
            case.provenance.source
        );
        check_eq!(recommendation.finding_id(), view_finding.stable_id());
        let safe = safe_report(&view)?;
        let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
        check_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}{ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        );
    }
    Ok(())
}

#[test]
fn missing_observation_scope_or_signal_remains_unknown() -> Result<(), Box<dyn Error>> {
    for case in cases()? {
        let expected = [
            (
                OtherEvidence {
                    lookback_days: None,
                    ..case.evidence.clone()
                },
                NotAssessedReason::MissingObservation,
            ),
            (
                OtherEvidence {
                    dependency_scope: None,
                    ..case.evidence.clone()
                },
                NotAssessedReason::MissingDependencyScope,
            ),
            (
                OtherEvidence {
                    observed_signal: None,
                    ..case.evidence.clone()
                },
                NotAssessedReason::MissingSignal,
            ),
            (
                OtherEvidence {
                    lookback_days: Some(if case.check == CheckId::IdleMemoryDbCluster {
                        13
                    } else {
                        6
                    }),
                    ..case.evidence.clone()
                },
                NotAssessedReason::ShortObservationWindow,
            ),
        ];
        for (evidence, reason) in expected {
            check_eq!(
                prepare_subject(case.check, &evidence, &case.key, case.provenance),
                Err(RecommendationError::Unpriced(reason))
            );
        }
    }
    Ok(())
}

#[test]
fn active_subject_signal_is_preserved_in_public_results_for_both_policies()
-> Result<(), Box<dyn Error>> {
    for case in cases()? {
        let active = OtherEvidence {
            observed_signal: Some(1),
            ..case.evidence.clone()
        };
        let results = consume_batch(case.check, std::slice::from_ref(&active))
            .map_err(|error| std::io::Error::other(format!("consume_batch failed: {error:?}")))?;
        let result = results
            .first()
            .ok_or_else(|| std::io::Error::other("missing active result"))?;
        check_eq!(
            result.classification,
            Classification::NotIdle { observed_signal: 1 }
        );
        check_eq!(result.monthly_savings_cents(), 0);
        check_eq!(result.cleanup_guidance(), None);
    }
    Ok(())
}

#[test]
fn active_or_excluded_subjects_never_become_savings() -> Result<(), Box<dyn Error>> {
    for case in cases()? {
        let active = OtherEvidence {
            observed_signal: Some(1),
            ..case.evidence.clone()
        };
        let active_results = consume_batch(case.check, std::slice::from_ref(&active))
            .map_err(|error| std::io::Error::other(format!("consume_batch failed: {error:?}")))?;
        let active_result = active_results
            .first()
            .ok_or_else(|| std::io::Error::other("missing active result"))?;
        check_eq!(
            active_result.classification,
            Classification::NotIdle { observed_signal: 1 }
        );
        check_eq!(active_result.monthly_savings_cents(), 0);
        check_eq!(active_result.cleanup_guidance(), None);
        check_eq!(
            prepare_subject(case.check, &active, &case.key, case.provenance),
            Err(RecommendationError::NotIdle(1))
        );
        for exclusion in [Exclusion::Protection, Exclusion::Retention] {
            let excluded = OtherEvidence {
                exclusion: Some(exclusion),
                ..case.evidence.clone()
            };
            check_eq!(
                prepare_subject(case.check, &excluded, &case.key, case.provenance),
                Err(RecommendationError::Excluded(exclusion))
            );
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(Config {
        cases: 64,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1A0_0701),
        ..Config::default()
    })]

    #[test]
    fn policy_batch_identity_and_threshold_match_independent_oracle(
        signal in 0_i128..=2,
        region_id in 1_i128..=100,
        threshold_delta in -2_i128..=2,
    ) {
        for check in [
            CheckId::IdleMemoryDbCluster,
            CheckId::UnusedRoute53HealthCheck,
        ] {
            let expected_kind = match check {
                CheckId::IdleMemoryDbCluster => ResourceKind::MemoryDbCluster,
                CheckId::UnusedRoute53HealthCheck => ResourceKind::Route53HealthCheck,
            };
            let expected_threshold = match check {
                CheckId::IdleMemoryDbCluster => 100,
                CheckId::UnusedRoute53HealthCheck => 50,
            };
            prop_assert_eq!(row_for(check).savings_threshold_cents, expected_threshold);
            let cost = expected_threshold
                .checked_add(threshold_delta)
                .ok_or_else(|| TestCaseError::fail("threshold cost overflow"))?;
            let expected_helper = if cost > 0 && cost >= expected_threshold {
                Classification::Priced { monthly_savings: cost }
            } else {
                Classification::BelowThreshold { monthly_cost_cents: cost }
            };
            prop_assert_eq!(
                threshold_classification(cost, expected_threshold),
                expected_helper
            );

            let expected_other_region = if check == CheckId::IdleMemoryDbCluster {
                CheckId::UnusedRoute53HealthCheck
            } else {
                CheckId::IdleMemoryDbCluster
            };
            let evidence = OtherEvidence {
                subject_id: 42,
                region_id,
                inventory_key: None,
                kind: expected_kind,
                observed_signal: Some(signal),
                lookback_days: Some(if check == CheckId::UnusedRoute53HealthCheck {
                    7
                } else {
                    14
                }),
                dependency_scope: Some(DependencyStatus::Complete),
                monthly_cost_cents: Some(cost),
                exclusion: None,
            };
            for boundary_delta in [-1_i128, 0, 1] {
                let boundary_evidence = OtherEvidence {
                    observed_signal: Some(0),
                    monthly_cost_cents: Some(expected_threshold.checked_add(boundary_delta)
                        .ok_or_else(|| TestCaseError::fail("boundary cost overflow"))?),
                    ..evidence.clone()
                };
                let boundary_result = consume_batch(check, &[boundary_evidence])
                    .map_err(|error| TestCaseError::fail(format!("boundary batch failed: {error:?}")))?;
                prop_assert_eq!(boundary_result.len(), 1);
                let boundary_item = boundary_result
                    .first()
                    .ok_or_else(|| TestCaseError::fail("missing threshold result"))?;
                prop_assert_eq!(boundary_item.check_id, check.as_str());
                prop_assert_eq!(
                    boundary_item.classification,
                    Classification::NotAssessed(NotAssessedReason::MissingPriceEvidence)
                );
                prop_assert_eq!(boundary_item.monthly_savings_cents(), 0);
                prop_assert_eq!(boundary_item.cleanup_guidance(), None);
            }
            let expected = if signal == 0 {
                Classification::NotAssessed(NotAssessedReason::MissingPriceEvidence)
            } else {
                Classification::NotIdle { observed_signal: signal }
            };
            let other_region = OtherEvidence {
                region_id: region_id.checked_add(100)
                    .ok_or_else(|| TestCaseError::fail("region identity overflow"))?,
                ..evidence.clone()
            };
            let policy_result = consume_batch(check, std::slice::from_ref(&evidence))
                .map_err(|error| TestCaseError::fail(format!("policy batch failed: {error:?}")))?;
            prop_assert_eq!(policy_result.len(), 1);
            let policy_item = policy_result
                .first()
                .ok_or_else(|| TestCaseError::fail("missing policy result"))?;
            prop_assert_eq!(policy_item.check_id, check.as_str());
            prop_assert_eq!(policy_item.classification, expected);
            prop_assert_eq!(policy_item.monthly_savings_cents(), 0);
            prop_assert_eq!(policy_item.cleanup_guidance(), None);
            let batch = consume_batch(
                check,
                &[evidence.clone(), evidence.clone(), other_region.clone()],
            ).map_err(|error| TestCaseError::fail(format!("batch failed: {error:?}")))?;
            prop_assert_eq!(batch.len(), 2);
            let first_batch_item = batch
                .first()
                .ok_or_else(|| TestCaseError::fail("missing first batch result"))?;
            let second_batch_item = batch
                .get(1)
                .ok_or_else(|| TestCaseError::fail("missing second batch result"))?;
            prop_assert_eq!(first_batch_item.check_id, check.as_str());
            prop_assert_eq!(first_batch_item.subject_id, evidence.subject_id);
            prop_assert_eq!(first_batch_item.region_id, evidence.region_id);
            prop_assert_eq!(first_batch_item.classification, expected);
            prop_assert_eq!(second_batch_item.check_id, check.as_str());
            prop_assert_eq!(second_batch_item.subject_id, evidence.subject_id);
            prop_assert_eq!(second_batch_item.region_id, other_region.region_id);
            prop_assert_eq!(second_batch_item.classification, expected);

            let wrong_policy = consume_batch(expected_other_region, std::slice::from_ref(&evidence))
                .map_err(|error| TestCaseError::fail(format!("wrong policy batch failed: {error:?}")))?;
            prop_assert_eq!(wrong_policy.len(), 1);
            let wrong_policy_item = wrong_policy
                .first()
                .ok_or_else(|| TestCaseError::fail("missing wrong-policy result"))?;
            prop_assert_eq!(wrong_policy_item.check_id, expected_other_region.as_str());
            prop_assert_eq!(wrong_policy_item.classification, Classification::NotEligible);
            prop_assert_eq!(wrong_policy_item.monthly_savings_cents(), 0);
            prop_assert_eq!(wrong_policy_item.cleanup_guidance(), None);

            let conflict = OtherEvidence {
                observed_signal: Some(if signal == 0 { 1 } else { 0 }),
                ..evidence.clone()
            };
            let conflicted = consume_batch(check, &[evidence.clone(), conflict])
                .map_err(|error| TestCaseError::fail(format!("conflicting batch failed: {error:?}")))?;
            prop_assert_eq!(conflicted.len(), 1);
            let conflicted_item = conflicted
                .first()
                .ok_or_else(|| TestCaseError::fail("missing conflicted result"))?;
            prop_assert_eq!(conflicted_item.check_id, check.as_str());
            prop_assert_eq!(
                conflicted_item.classification,
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            );
            prop_assert_eq!(conflicted_item.monthly_savings_cents(), 0);
            prop_assert_eq!(conflicted_item.cleanup_guidance(), None);
        }
    }
}

#[test]
fn external_batch_rejects_conflicting_bindings_and_recovers() -> Result<(), Box<dyn Error>> {
    let case = cases()?
        .into_iter()
        .next()
        .ok_or("missing MemoryDB fixture")?;
    let second_key = key(case.key.kind.as_str(), "memorydb-other")?;
    let second_evidence = OtherEvidence {
        subject_id: case.evidence.subject_id + 1,
        inventory_key: Some(second_key.clone()),
        ..case.evidence.clone()
    };
    let second_provenance = provenance_with_reference(case.provenance, 8);
    let duplicate = [
        (case.evidence.clone(), case.key.clone(), case.provenance),
        (case.evidence.clone(), case.key.clone(), case.provenance),
    ];
    let results = batch_recommendation_inputs(case.check, &duplicate)?;
    check_eq!(results.len(), 1);
    check_eq!(results[0].evidence_source, case.provenance.source);

    let conflict = [
        (case.evidence.clone(), case.key.clone(), case.provenance),
        (
            OtherEvidence {
                observed_signal: Some(1),
                ..case.evidence.clone()
            },
            case.key.clone(),
            case.provenance,
        ),
    ];
    check_eq!(
        batch_recommendation_inputs(case.check, &conflict),
        Err(RecommendationError::AmbiguousBinding)
    );
    let provenance_conflict = [
        (case.evidence.clone(), case.key.clone(), case.provenance),
        (case.evidence.clone(), case.key.clone(), second_provenance),
    ];
    check_eq!(
        batch_recommendation_inputs(case.check, &provenance_conflict),
        Err(RecommendationError::AmbiguousBinding)
    );
    let crossed_key = [
        (case.evidence.clone(), case.key.clone(), case.provenance),
        (case.evidence.clone(), second_key.clone(), second_provenance),
    ];
    check_eq!(
        batch_recommendation_inputs(case.check, &crossed_key),
        Err(RecommendationError::AmbiguousBinding)
    );
    let provenance_reuse = [
        (case.evidence.clone(), case.key.clone(), case.provenance),
        (second_evidence.clone(), second_key.clone(), case.provenance),
    ];
    check_eq!(
        batch_recommendation_inputs(case.check, &provenance_reuse),
        Err(RecommendationError::AmbiguousBinding)
    );

    let other_region_key = ResourceKey {
        region: Region::parse("us-west-2")?,
        ..case.key.clone()
    };
    let other_region = OtherEvidence {
        region_id: case.evidence.region_id + 1,
        inventory_key: Some(other_region_key.clone()),
        ..case.evidence.clone()
    };
    let valid_other_region = [
        (case.evidence.clone(), case.key.clone(), case.provenance),
        (other_region, other_region_key.clone(), second_provenance),
    ];
    check_eq!(
        batch_recommendation_inputs(case.check, &valid_other_region)?.len(),
        2
    );

    check_eq!(
        batch_recommendation_inputs(case.check, &duplicate)?.len(),
        1
    );
    Ok(())
}

#[test]
fn subject_key_boundary_is_checked_without_accepting_oversize() -> Result<(), Box<dyn Error>> {
    let case = cases()?
        .into_iter()
        .next()
        .ok_or("missing MemoryDB fixture")?;
    let max = inventory_assessment::evidence::fact::MAX_SUBJECT_KEY_BYTES;
    let at_limit = "a".repeat(max);
    let at_limit_key = ResourceKey {
        id: ResourceId::parse(&at_limit)?,
        ..case.key.clone()
    };
    let at_limit_evidence = OtherEvidence {
        inventory_key: Some(at_limit_key.clone()),
        ..case.evidence.clone()
    };
    check!(
        prepare_subject(
            case.check,
            &at_limit_evidence,
            &at_limit_key,
            case.provenance
        )
        .is_ok()
    );
    let too_long = "a".repeat(max + 1);
    let too_long_key = ResourceKey {
        id: ResourceId::parse(&too_long)?,
        ..case.key.clone()
    };
    let too_long_evidence = OtherEvidence {
        inventory_key: Some(too_long_key.clone()),
        ..case.evidence.clone()
    };
    check_eq!(
        prepare_subject(
            case.check,
            &too_long_evidence,
            &too_long_key,
            case.provenance
        ),
        Err(RecommendationError::SubjectKeyTooLong)
    );
    Ok(())
}

#[test]
fn valid_unpriced_row_remains_blank_and_recovers_after_invalid_currency()
-> Result<(), Box<dyn Error>> {
    for case in cases()? {
        let subject = batch_recommendation_inputs(
            case.check,
            &[(case.evidence.clone(), case.key.clone(), case.provenance)],
        )?
        .into_iter()
        .next()
        .ok_or("missing prepared subject")?;
        let view = assessment_view(&subject)?;
        check!(recommendation_input(&view, &subject, "EURO").is_err());
        let recovered = recommendation_input(&view, &subject, "USD")?;
        check_eq!(recovered.amount(), None);
        let safe = safe_report(&view)?;
        let csv = encode_savings_csv(&view, &safe, &[recovered])?;
        check!(csv.contains(",,USD,monthly,"));
        check!(!csv.contains(",0,"));
    }
    Ok(())
}

#[test]
fn route53_public_boundary_keeps_valid_unpriced_csv_explicit() -> Result<(), Box<dyn Error>> {
    let case = cases()?
        .into_iter()
        .nth(1)
        .ok_or("missing Route53 fixture")?;
    let subject = prepare_subject(case.check, &case.evidence, &case.key, case.provenance)?;
    check_eq!(
        subject.classification,
        Classification::NotAssessed(NotAssessedReason::MissingPriceEvidence)
    );
    let view = assessment_view(&subject)?;
    let recommendation = recommendation_input(&view, &subject, "USD")?;
    check_eq!(recommendation.amount(), None);
    let safe = safe_report(&view)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    check!(csv.contains(",,USD,monthly,"));
    check!(!csv.contains(",0,"));
    Ok(())
}

#[test]
fn batch_keeps_unpriced_and_adverse_states_explicit() -> Result<(), Box<dyn Error>> {
    for case in cases()? {
        let prepared = batch_recommendation_inputs(
            case.check,
            &[
                (case.evidence.clone(), case.key.clone(), case.provenance),
                (case.evidence.clone(), case.key.clone(), case.provenance),
            ],
        )?;
        check_eq!(prepared.len(), 1);
        let valid_subject = prepared
            .first()
            .ok_or_else(|| std::io::Error::other("valid batch omitted its subject"))?;
        check_eq!(
            valid_subject.classification,
            Classification::NotAssessed(NotAssessedReason::MissingPriceEvidence)
        );
        check_eq!(
            valid_subject
                .finding
                .selected_provenance()
                .evidence_reference(),
            case.provenance.reference
        );
        let valid_view = assessment_view(valid_subject)?;
        let valid_recommendation = recommendation_input(&valid_view, valid_subject, "USD")?;
        let valid_safe = safe_report(&valid_view)?;
        let valid_csv = encode_savings_csv(&valid_view, &valid_safe, &[valid_recommendation])?;
        check_eq!(
            valid_csv,
            format!("{SAVINGS_CSV_HEADER}{ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        );
        let accepted = consume_batch(case.check, std::slice::from_ref(&case.evidence))
            .map_err(|error| std::io::Error::other(format!("consume_batch failed: {error:?}")))?;
        check_eq!(accepted.len(), 1);
        let accepted_item = accepted
            .first()
            .ok_or_else(|| std::io::Error::other("missing accepted result"))?;
        check_eq!(accepted_item.check_id, case.check.as_str());
        check_eq!(
            accepted_item.classification,
            Classification::NotAssessed(NotAssessedReason::MissingPriceEvidence)
        );

        let adverse = OtherEvidence {
            dependency_scope: None,
            ..case.evidence.clone()
        };
        check_eq!(
            batch_recommendation_inputs(
                case.check,
                &[(adverse.clone(), case.key.clone(), case.provenance)],
            ),
            Err(RecommendationError::Unpriced(
                NotAssessedReason::MissingDependencyScope
            ))
        );
        check_eq!(
            prepare_subject(case.check, &adverse, &case.key, case.provenance),
            Err(RecommendationError::Unpriced(
                NotAssessedReason::MissingDependencyScope
            ))
        );
        let rejected = OtherEvidence {
            inventory_key: Some(case.key.clone()),
            ..adverse.clone()
        };
        let rejected_batch = batch_recommendation_inputs(
            case.check,
            &[(rejected, case.key.clone(), case.provenance)],
        );
        check!(matches!(
            rejected_batch,
            Err(RecommendationError::Unpriced(
                NotAssessedReason::MissingDependencyScope
            ))
        ));
        let adverse_results = consume_batch(case.check, std::slice::from_ref(&adverse))
            .map_err(|error| std::io::Error::other(format!("consume_batch failed: {error:?}")))?;
        check_eq!(adverse_results.len(), 1);
        let adverse_item = adverse_results
            .first()
            .ok_or_else(|| std::io::Error::other("missing adverse result"))?;
        check_eq!(
            adverse_item.classification,
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        check_eq!(adverse_item.monthly_savings_cents(), 0);
        check_eq!(adverse_item.cleanup_guidance(), None);
        let recovered_results = consume_batch(case.check, std::slice::from_ref(&case.evidence))
            .map_err(|error| std::io::Error::other(format!("consume_batch failed: {error:?}")))?;
        check_eq!(recovered_results.len(), 1);
        let recovered_item = recovered_results
            .first()
            .ok_or_else(|| std::io::Error::other("missing recovered batch result"))?;
        check_eq!(recovered_item.check_id, accepted_item.check_id);
        check_eq!(recovered_item.subject_id, accepted_item.subject_id);
        check_eq!(recovered_item.region_id, accepted_item.region_id);
        check_eq!(recovered_item.classification, accepted_item.classification);
        check_eq!(recovered_item.monthly_savings_cents(), 0);
        check_eq!(recovered_item.cleanup_guidance(), None);
        let conflicting_results =
            consume_batch(case.check, &[case.evidence.clone(), adverse.clone()]).map_err(
                |error| std::io::Error::other(format!("consume_batch failed: {error:?}")),
            )?;
        check_eq!(conflicting_results.len(), 1);
        let conflicting_item = conflicting_results
            .first()
            .ok_or_else(|| std::io::Error::other("missing conflicting result"))?;
        check_eq!(
            conflicting_item.classification,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        check_eq!(conflicting_item.monthly_savings_cents(), 0);
        check_eq!(conflicting_item.cleanup_guidance(), None);

        let recovered = batch_recommendation_inputs(
            case.check,
            &[(case.evidence.clone(), case.key.clone(), case.provenance)],
        )?;
        check_eq!(recovered.len(), 1);
        let recovered_subject = recovered
            .first()
            .ok_or_else(|| std::io::Error::other("missing recovered subject"))?;
        check_eq!(
            recovered_subject.classification,
            Classification::NotAssessed(NotAssessedReason::MissingPriceEvidence)
        );
        check_eq!(recovered_subject.evidence_source, case.provenance.source);
        check_eq!(
            recovered_subject.finding.evidence_source(),
            case.provenance.source
        );
        check_eq!(
            recovered_subject.observed_signal,
            case.evidence.observed_signal
        );
        let recovered_view = assessment_view(recovered_subject)?;
        let recovered_recommendation =
            recommendation_input(&recovered_view, recovered_subject, "USD")?;
        let recovered_view_finding = recovered_view
            .findings()
            .next()
            .ok_or("recovered view has no finding")?;
        check_eq!(
            recovered_view_finding.finding().evidence_source(),
            case.provenance.source
        );
        let recovered_safe = safe_report(&recovered_view)?;
        let recovered_csv = encode_savings_csv(
            &recovered_view,
            &recovered_safe,
            &[recovered_recommendation],
        )?;
        check_eq!(recovered_csv, valid_csv);
    }
    Ok(())
}

#[test]
fn valid_eur_unpriced_row_is_rejected() -> Result<(), Box<dyn Error>> {
    for case in cases()? {
        let subject = batch_recommendation_inputs(
            case.check,
            &[(case.evidence.clone(), case.key.clone(), case.provenance)],
        )?
        .into_iter()
        .next()
        .ok_or("missing prepared subject")?;
        let view = assessment_view(&subject)?;
        check!(recommendation_input(&view, &subject, "EUR").is_err());
        check!(recommendation_input(&view, &subject, "USD").is_ok());
    }
    Ok(())
}
