use super::super::consumer_tests::{evidence, fixture, fixture_with_peer, price_queries};

use super::super::{CheckId, ClassRates, Classification, GenerationClass, NotAssessedReason};
use super::{BoundRdsEvidence, CheckPriceQueries};
use super::{
    SavingsProjectionError, SavingsProjectionInput, SavingsProjectionRow, project_savings_batch,
    project_savings_batch_outcome, project_savings_row,
};
use crate::evidence::fact::EvidenceReference;
use crate::evidence::view::{AssessmentView, FindingView};
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::p07::{ManagedDbQuery, price_managed_db};
use crate::report::csv::savings::SAVINGS_CSV_HEADER;
use crate::report::redaction::ShareSafeReport;
use proptest::test_runner::{Config, RngSeed, TestCaseError, TestRunner};
use proptest::{prop_assert, prop_assert_eq};

fn cases() -> [(CheckId, i128, &'static str); 2] {
    [
        (CheckId::ExtendedSupportPremium, 43_200, "0.043200"),
        (CheckId::PreviousGenerationDelta, 129_600, "0.129600"),
    ]
}

#[test]
fn policy_table_has_distinct_explicit_rds_contracts() {
    use super::super::{POLICY_TABLE, PolicyDescriptor};

    let [premium, previous]: [PolicyDescriptor; 2] = POLICY_TABLE;
    assert_eq!(premium.id, CheckId::ExtendedSupportPremium);
    assert_eq!(previous.id, CheckId::PreviousGenerationDelta);
    assert_ne!(premium.finding_rule_id, previous.finding_rule_id);
    for policy in [premium, previous] {
        assert_eq!(policy.eligible_kind, "AWS::RDS::DBInstance");
        assert!(policy.aws_source.contains("Amazon RDS"));
        assert!(policy.units.contains("USD microdollars"));
        assert!(!policy.lookback.is_empty());
        assert!(!policy.exclusions.is_empty());
    }
}

fn expected_csv(amount: &str) -> String {
    format!("{SAVINGS_CSV_HEADER}123456789012,{amount},USD,monthly,known\r\n")
}

fn other(check: CheckId) -> CheckId {
    match check {
        CheckId::ExtendedSupportPremium => CheckId::PreviousGenerationDelta,
        CheckId::PreviousGenerationDelta => CheckId::ExtendedSupportPremium,
    }
}

#[test]
fn deployed_rows_isolate_ids_evidence_and_priced_components()
-> Result<(), Box<dyn std::error::Error>> {
    for (check, delta, amount) in cases() {
        fixture(check, |view, safe, finding, index, queries| {
            let bound = evidence(check, finding);
            assert_eq!(finding.finding().rule_id(), check.finding_rule_id());
            assert_eq!(
                finding.finding().evidence_source(),
                b"cloudwatch://rds-lookback"
            );
            assert_eq!(
                finding.finding().selected_provenance().evidence_reference(),
                EvidenceReference::from_bytes([17; 32])
            );
            assert_eq!(
                super::super::classify(
                    other(check),
                    bound.evidence,
                    ClassRates::fully_proven(),
                    100,
                ),
                Classification::NotEligible
            );

            let resolved_rate = |query| {
                price_managed_db(index, query)
                    .expect("fixture offer resolves for the exact query")
                    .rate()
                    .amount()
                    .scaled_units()
            };
            let (adverse_rate, current_rate) = match check {
                CheckId::ExtendedSupportPremium => (resolved_rate(queries[1]), 0),
                CheckId::PreviousGenerationDelta => {
                    (resolved_rate(queries[2]), resolved_rate(queries[3]))
                }
            };
            let rate_spread = adverse_rate - current_rate;
            let expected_component = 720 * rate_spread / 10_000;
            assert_eq!(delta, expected_component);
            let outcome = project_savings_batch_outcome(
                view,
                safe,
                &[(check, finding, bound, price_queries(check, queries), 100)],
                index,
            )?;
            assert_eq!(outcome.csv, expected_csv(amount));
            assert_eq!(outcome.csv.matches("\r\n").count(), 2);
            assert_eq!(outcome.rows.len(), 1);
            assert_eq!(outcome.rows[0].finding_id, finding.stable_id());
            assert_eq!(
                outcome.rows[0].resource_digest,
                *finding.resource().digest().as_bytes()
            );
            assert_eq!(
                outcome.rows[0].classification,
                Classification::Priced {
                    monthly_savings: expected_component,
                }
            );

            let wrong_id = project_savings_row(
                view,
                safe,
                SavingsProjectionInput::new((
                    other(check),
                    finding,
                    bound,
                    price_queries(other(check), queries),
                    100,
                )),
                index,
            );
            assert!(matches!(
                wrong_id,
                Err(SavingsProjectionError::FindingRuleMismatch)
            ));
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn same_subject_projects_both_ids_and_conflict_then_recovers()
-> Result<(), Box<dyn std::error::Error>> {
    let premium_check = CheckId::ExtendedSupportPremium;
    fixture_with_peer(
        premium_check,
        true,
        |view, safe, premium_finding, index, queries| {
            let previous_check = CheckId::PreviousGenerationDelta;
            let previous_finding = view
                .findings()
                .find(|finding| finding.finding().rule_id() == previous_check.finding_rule_id())
                .ok_or("peer finding missing")?;
            assert_eq!(premium_finding.resource(), previous_finding.resource());

            let premium_row = (
                premium_check,
                premium_finding,
                evidence(premium_check, premium_finding),
                price_queries(premium_check, queries),
                100,
            );
            let previous_row = (
                previous_check,
                previous_finding,
                evidence(previous_check, previous_finding),
                price_queries(previous_check, queries),
                100,
            );
            let expected = format!(
                "{SAVINGS_CSV_HEADER}123456789012,0.043200,USD,monthly,known\r\n123456789012,0.129600,USD,monthly,known\r\n"
            );
            let rows = [premium_row, previous_row];
            let valid = project_savings_batch(view, safe, &rows, index)?;
            assert_eq!(valid, expected);

            for (check, finding, bound, price, _threshold) in [premium_row, previous_row] {
                let (first, second) = if check == premium_check {
                    (premium_row, previous_row)
                } else {
                    (previous_row, premium_row)
                };
                let conflicting = (check, finding, bound, price, 101);
                let rejected =
                    project_savings_batch(view, safe, &[first, second, conflicting], index);
                assert!(matches!(
                    rejected,
                    Err(SavingsProjectionError::DuplicateBinding)
                ));
            }

            let recovered = project_savings_batch(view, safe, &rows, index)?;
            assert_eq!(recovered, expected);
            Ok(())
        },
    )?;
    Ok(())
}

#[test]
fn unrelated_or_stale_provenance_cannot_publish_and_valid_recovers()
-> Result<(), Box<dyn std::error::Error>> {
    for (check, _, amount) in cases() {
        fixture(check, |view, safe, finding, index, queries| {
            let bound = evidence(check, finding);
            let price = price_queries(check, queries);
            let valid_row: SavingsProjectionRow<'_, '_> = (check, finding, bound, price, 100);
            let valid = project_savings_batch(view, safe, &[valid_row], index)?;
            assert_eq!(valid, expected_csv(amount));

            let wrong_reference = BoundRdsEvidence {
                evidence_reference: EvidenceReference::from_bytes([18; 32]),
                ..bound
            };
            let wrong_reference_row = (check, finding, wrong_reference, price, 100);
            assert!(matches!(
                project_savings_batch(view, safe, &[wrong_reference_row], index),
                Err(SavingsProjectionError::FindingRuleMismatch)
            ));

            let wrong_source = BoundRdsEvidence {
                evidence_source_digest: [19; 32],
                ..bound
            };
            let wrong_source_row = (check, finding, wrong_source, price, 100);
            assert!(matches!(
                project_savings_batch(view, safe, &[wrong_source_row], index),
                Err(SavingsProjectionError::FindingRuleMismatch)
            ));
            let wrong_subject = BoundRdsEvidence {
                deployed_resource_digest: [20; 32],
                ..bound
            };
            assert!(matches!(
                project_savings_batch(
                    view,
                    safe,
                    &[(check, finding, wrong_subject, price, 100)],
                    index
                ),
                Err(SavingsProjectionError::FindingRuleMismatch)
            ));

            let recovered = project_savings_batch(view, safe, &[valid_row], index)?;
            assert_eq!(recovered, valid);
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn missing_running_hours_is_unpriced_at_public_consumer_then_recovers()
-> Result<(), Box<dyn std::error::Error>> {
    for (check, _, amount) in cases() {
        fixture(check, |view, safe, finding, index, queries| {
            let bound = evidence(check, finding);
            let price = price_queries(check, queries);
            let valid_row: SavingsProjectionRow<'_, '_> = (check, finding, bound, price, 100);
            let expected = expected_csv(amount);
            assert_eq!(
                project_savings_batch(view, safe, &[valid_row], index)?,
                expected
            );

            let mut missing_hours = bound.evidence;
            missing_hours.observed_running_hours = None;
            let unpriced_evidence = BoundRdsEvidence {
                evidence: missing_hours,
                ..bound
            };
            let unpriced_row = (check, finding, unpriced_evidence, price, 100);
            let unpriced_outcome =
                project_savings_batch_outcome(view, safe, &[unpriced_row], index)?;
            assert_eq!(
                unpriced_outcome.csv,
                format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
            );
            assert_eq!(unpriced_outcome.rows.len(), 1);
            assert_eq!(
                unpriced_outcome.rows[0].classification,
                Classification::NotAssessed(NotAssessedReason::MissingRunningHours)
            );
            assert_eq!(
                project_savings_batch_outcome(view, safe, &[unpriced_row], index)?,
                unpriced_outcome
            );
            let bad_reference = BoundRdsEvidence {
                evidence_reference: EvidenceReference::from_bytes([0; 32]),
                ..unpriced_evidence
            };
            assert!(matches!(
                project_savings_batch_outcome(
                    view,
                    safe,
                    &[(check, finding, bad_reference, price, 100)],
                    index,
                ),
                Err(SavingsProjectionError::FindingRuleMismatch)
            ));
            let stale_subject = BoundRdsEvidence {
                deployed_resource_digest: [0; 32],
                ..unpriced_evidence
            };
            assert!(matches!(
                project_savings_batch_outcome(
                    view,
                    safe,
                    &[(check, finding, stale_subject, price, 100)],
                    index,
                ),
                Err(SavingsProjectionError::FindingRuleMismatch)
            ));
            let wrong_policy = BoundRdsEvidence {
                check: other(check),
                ..unpriced_evidence
            };
            assert!(matches!(
                project_savings_batch_outcome(
                    view,
                    safe,
                    &[(check, finding, wrong_policy, price, 100)],
                    index,
                ),
                Err(SavingsProjectionError::FindingRuleMismatch)
            ));

            let recovered = project_savings_batch_outcome(view, safe, &[unpriced_row], index)?;
            assert_eq!(recovered, unpriced_outcome);
            let resolved_recovered = project_savings_batch(view, safe, &[valid_row], index)?;
            assert_eq!(resolved_recovered, expected);
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn adverse_then_recovery_never_returns_stale_or_partial_csv()
-> Result<(), Box<dyn std::error::Error>> {
    for (check, _, amount) in cases() {
        fixture(check, |view, safe, finding, index, queries| {
            let bound = evidence(check, finding);
            let price = price_queries(check, queries);
            let valid_row: SavingsProjectionRow<'_, '_> = (check, finding, bound, price, 100);
            let valid = project_savings_batch(view, safe, &[valid_row], index)?;
            assert_eq!(valid, expected_csv(amount));

            let mut missing_observation = bound.evidence;
            missing_observation.lookback_hours = None;
            missing_observation.observed_running_hours = None;
            let missing = BoundRdsEvidence {
                evidence: missing_observation,
                ..bound
            };
            let missing_row = (check, finding, missing, price, 100);
            let unpriced = project_savings_batch_outcome(view, safe, &[missing_row], index)?;
            assert_eq!(unpriced.rows.len(), 1);
            assert_eq!(unpriced.csv.matches("\r\n").count(), 2);
            assert_eq!(
                unpriced.rows[0].classification,
                Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
            );

            let mut counterexample_evidence = bound.evidence;
            match check {
                CheckId::ExtendedSupportPremium => {
                    counterexample_evidence.extended_support_observed = false;
                }
                CheckId::PreviousGenerationDelta => {
                    counterexample_evidence.generation_class = GenerationClass::Current;
                }
            }
            let counterexample = BoundRdsEvidence {
                evidence: counterexample_evidence,
                ..bound
            };
            let counterexample_row = (check, finding, counterexample, price, 100);
            let rejected =
                project_savings_batch(view, safe, &[valid_row, counterexample_row], index);
            assert!(matches!(
                rejected,
                Err(SavingsProjectionError::NotPriced(
                    Classification::NotEligible
                ))
            ));

            let conflicting_row = (check, finding, bound, price, 99);
            assert!(matches!(
                project_savings_batch(view, safe, &[valid_row, conflicting_row], index),
                Err(SavingsProjectionError::DuplicateBinding)
            ));

            let recovered = project_savings_batch(view, safe, &[valid_row, valid_row], index)?;
            assert_eq!(recovered, valid);
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn mixed_quote_dates_are_rejected_then_valid_recovery() -> Result<(), Box<dyn std::error::Error>> {
    for (check, _, amount) in cases() {
        fixture(check, |view, safe, finding, index, queries| {
            let bound = evidence(check, finding);
            let valid_queries = price_queries(check, queries);
            let valid_row: SavingsProjectionRow<'_, '_> =
                (check, finding, bound, valid_queries, 100);
            let valid = project_savings_batch(view, safe, &[valid_row], index)?;
            assert_eq!(valid, expected_csv(amount));

            let later = PriceInstant::parse("2024-12-02T00:00:00Z")?;
            let mut mixed_queries = valid_queries;
            match check {
                CheckId::ExtendedSupportPremium => mixed_queries.adverse.at = later,
                CheckId::PreviousGenerationDelta => mixed_queries.current.at = later,
            }
            let mixed_row = (check, finding, bound, mixed_queries, 100);
            assert!(matches!(
                project_savings_batch(view, safe, &[valid_row, mixed_row], index),
                Err(SavingsProjectionError::InvalidPriceQuery)
            ));

            let recovered = project_savings_batch(view, safe, &[valid_row], index)?;
            assert_eq!(recovered, valid);
            Ok(())
        })?;
    }
    Ok(())
}

struct OracleCase<'a, 'view, 'queries> {
    check: CheckId,
    view: &'a AssessmentView<'view>,
    safe: &'a ShareSafeReport<'view>,
    finding: FindingView<'view>,
    index: &'a PriceIndex,
    queries: [ManagedDbQuery<'queries>; 4],
}

fn oracle_projection(case: OracleCase<'_, '_, '_>) -> Result<(), Box<dyn std::error::Error>> {
    let OracleCase {
        check,
        view,
        safe,
        finding,
        index,
        queries,
    } = case;
    let price = price_queries(check, queries);
    let mut runner = TestRunner::new(Config {
        cases: 48,
        rng_seed: RngSeed::Fixed(6_060),
        ..Config::default()
    });
    runner
        .run(&(1i128..=720, 1i128..=200_000), |(running, threshold)| {
            assert_oracle_case(&OracleAssertion {
                check,
                view,
                safe,
                finding,
                index,
                price,
                running,
                threshold,
            })
        })
        .map_err(|error| {
            std::io::Error::other(format!("RDS projection property failed: {error:?}"))
        })?;
    Ok(())
}

struct OracleAssertion<'a, 'view, 'queries> {
    check: CheckId,
    view: &'a AssessmentView<'view>,
    safe: &'a ShareSafeReport<'view>,
    finding: FindingView<'view>,
    index: &'a PriceIndex,
    price: CheckPriceQueries<'queries>,
    running: i128,
    threshold: i128,
}

fn assert_oracle_case(case: &OracleAssertion<'_, '_, '_>) -> Result<(), TestCaseError> {
    let OracleAssertion {
        check,
        view,
        safe,
        finding,
        index,
        price,
        running,
        threshold,
    } = case;
    let mut observed = evidence(*check, *finding);
    observed.evidence.observed_running_hours = Some(*running);
    let delta_per_hour = match *check {
        CheckId::ExtendedSupportPremium => 600_000,
        CheckId::PreviousGenerationDelta => 3_000_000 - 1_200_000,
    };
    let expected_raw = running
        .checked_mul(delta_per_hour)
        .ok_or_else(|| TestCaseError::fail("bounded RDS oracle multiplication overflowed"))?;
    let expected_delta = expected_raw / 10_000;
    let result = project_savings_row(
        view,
        safe,
        SavingsProjectionInput::new((*check, *finding, observed, *price, *threshold)),
        index,
    );
    if expected_delta >= *threshold {
        let amount = format!(
            "{}.{:06}",
            expected_delta / 1_000_000,
            expected_delta % 1_000_000
        );
        prop_assert_eq!(result, Ok(expected_csv(&amount)));
    } else {
        let matches_expected = match result {
            Err(SavingsProjectionError::NotPriced(Classification::BelowThreshold { delta })) => {
                delta == expected_delta
            }
            _ => false,
        };
        prop_assert!(
            matches_expected,
            "expected below-threshold result: {:?}",
            result
        );
    }
    Ok(())
}

#[test]
fn public_projection_matches_bounded_independent_rds_pricing_oracle()
-> Result<(), Box<dyn std::error::Error>> {
    fixture(
        CheckId::ExtendedSupportPremium,
        |view, safe, finding, index, queries| {
            oracle_projection(OracleCase {
                check: CheckId::ExtendedSupportPremium,
                view,
                safe,
                finding,
                index,
                queries,
            })
        },
    )?;
    fixture(
        CheckId::PreviousGenerationDelta,
        |view, safe, finding, index, queries| {
            oracle_projection(OracleCase {
                check: CheckId::PreviousGenerationDelta,
                view,
                safe,
                finding,
                index,
                queries,
            })
        },
    )?;
    Ok(())
}

fn thresholds_for(check: CheckId) -> [(i128, bool); 3] {
    match check {
        CheckId::ExtendedSupportPremium => [(43_199, true), (43_200, true), (43_201, false)],
        CheckId::PreviousGenerationDelta => [(129_599, true), (129_600, true), (129_601, false)],
    }
}

fn assert_threshold_cases(
    case: &ThresholdCase<'_, '_, '_>,
) -> Result<(), Box<dyn std::error::Error>> {
    let ThresholdCase {
        check,
        view,
        safe,
        finding,
        index,
        queries,
        delta,
        amount,
    } = case;
    let bound = evidence(*check, *finding);
    let price = price_queries(*check, *queries);
    for (threshold, expected) in thresholds_for(*check) {
        let result = project_savings_row(
            view,
            safe,
            SavingsProjectionInput::new((*check, *finding, bound, price, threshold)),
            index,
        );
        if expected {
            assert_eq!(result?, expected_csv(amount));
        } else {
            assert!(matches!(
                result,
                Err(SavingsProjectionError::NotPriced(
                    Classification::BelowThreshold { delta: actual }
                )) if actual == *delta
            ));
        }
    }

    let row = (*check, *finding, bound, price, *delta);
    let csv = project_savings_batch(view, safe, &[row, row], index)?;
    assert_eq!(csv, expected_csv(amount));
    assert_eq!(csv.matches("123456789012").count(), 1);
    Ok(())
}

struct ThresholdCase<'a, 'view, 'queries> {
    check: CheckId,
    view: &'a AssessmentView<'view>,
    safe: &'a ShareSafeReport<'view>,
    finding: FindingView<'view>,
    index: &'a PriceIndex,
    queries: [ManagedDbQuery<'queries>; 4],
    delta: i128,
    amount: &'static str,
}

#[test]
fn exact_threshold_both_sides_and_duplicate_evidence() -> Result<(), Box<dyn std::error::Error>> {
    for (check, delta, amount) in cases() {
        fixture(check, |view, safe, finding, index, queries| {
            assert_threshold_cases(&ThresholdCase {
                check,
                view,
                safe,
                finding,
                index,
                queries,
                delta,
                amount,
            })
        })?;
    }
    Ok(())
}
