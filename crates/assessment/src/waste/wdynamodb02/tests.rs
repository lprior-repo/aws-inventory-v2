use super::*;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const SOURCE: &[u8] = b"cloudwatch://dynamodb-metrics";
const SOURCE_STR: &str = "cloudwatch://dynamodb-metrics";

fn table_resource(id: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let kind = Kind::parse("AWS::DynamoDB::Table")?;
    let id = ResourceId::parse(id)?;
    Ok(ResourceKey {
        account,
        region,
        kind,
        id,
    })
}

fn ddb_finding(
    rule_id: &[u8],
    subject: &str,
    source: &[u8],
    evidence_byte: u8,
    period: u64,
) -> Result<crate::evidence::fact::Finding, crate::evidence::fact::FactError> {
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, ReasonCode,
    };
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        CoverageClass::Fresh,
        ReasonCode::None,
        1_735_689_600_000,
        1000,
        AmountBasis::Gross { usd_micros: 1 },
    )?;
    crate::evidence::fact::Finding::new(
        rule_id,
        b"1",
        subject.as_bytes(),
        source,
        EvidenceReference::from_bytes([evidence_byte; 32]),
        period,
        envelope,
    )
}

fn binding(
    check: CheckId,
    subject: &str,
    evidence_byte: u8,
    period: u64,
) -> DynamoDbBinding {
    DynamoDbBinding {
        resource: table_resource(subject).expect("valid table resource"),
        source: SOURCE_STR.to_string(),
        stable_id: ddb_finding(
            check.finding_rule_id(),
            subject,
            SOURCE,
            evidence_byte,
            period,
        )
        .expect("valid stable identity")
        .stable_id(),
        evidence_reference: EvidenceReference::from_bytes([evidence_byte; 32]),
        period,
    }
}

fn read_ev(provisioned: i128, consumed: i128, hours: i128, lookback: i128) -> DynamoDbEvidence {
    DynamoDbEvidence {
        dimension: CapacityDimension::Read,
        provisioned_units: Some(provisioned),
        consumed_units: Some(consumed),
        observation_hours: Some(hours),
        lookback_hours: Some(lookback),
        on_demand_billing: false,
        deployed_resource_digest: Some([7; 32]),
    }
}

fn write_ev(provisioned: i128, consumed: i128, hours: i128, lookback: i128) -> DynamoDbEvidence {
    DynamoDbEvidence {
        dimension: CapacityDimension::Write,
        provisioned_units: Some(provisioned),
        consumed_units: Some(consumed),
        observation_hours: Some(hours),
        lookback_hours: Some(lookback),
        on_demand_billing: false,
        deployed_resource_digest: Some([7; 32]),
    }
}

fn input(check: CheckId, subject: &str, evidence: DynamoDbEvidence) -> DynamoDbInput {
    let (evidence_byte, period) = match check {
        CheckId::ExcessReadUnits => (31, 17),
        CheckId::ExcessWriteUnits => (37, 18),
    };
    DynamoDbInput {
        binding: binding(check, subject, evidence_byte, period),
        check,
        evidence,
        deletion_protected: false,
        point_in_time_recovery_enabled: false,
    }
}

fn request(inputs: Vec<DynamoDbInput>, rates: DynamoDbRates) -> DynamoDbRequest {
    DynamoDbRequest {
        inputs,
        rates,
        threshold: 10,
    }
}

fn view_findings(inputs: &[DynamoDbInput]) -> Vec<crate::evidence::fact::Finding> {
    inputs
        .iter()
        .map(|input| {
            ddb_finding(
                input.check.finding_rule_id(),
                input.binding.resource.id.as_str(),
                input.binding.source.as_bytes(),
                input.binding.evidence_reference.as_bytes()[0],
                input.binding.period,
            )
            .expect("valid finding")
        })
        .collect()
}

fn view_keys(inputs: &[DynamoDbInput]) -> Vec<ResourceKey> {
    let mut keys: Vec<ResourceKey> = Vec::new();
    for input in inputs {
        if !keys.contains(&input.binding.resource) {
            keys.push(input.binding.resource.clone());
        }
    }
    keys
}

fn view_for<'a>(
    findings: &'a [&'a crate::evidence::fact::Finding],
    keys: &'a [ResourceKey],
) -> Result<crate::evidence::view::AssessmentView<'a>, Box<dyn std::error::Error>> {
    use crate::evidence::view::{
        ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
        SectionStatus, ViewBuilder,
    };
    let finding_refs: Vec<&_> = findings.iter().copied().collect();
    let coverage: Vec<_> = keys
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, crate::evidence::fact::Eligibility::Eligible, true, SOURCE))
        .collect();
    let source_links: Vec<_> = keys.iter().map(|key| (key, SOURCE)).collect();
    let mut builder = ViewBuilder::new();
    builder.add_section(
        SectionInput {
            id: "dynamodb-waste",
            status: SectionStatus::Partial,
            findings: &finding_refs,
            eligible_resources: ResourceDenominator::Known {
                eligible: u32::try_from(keys.len()).unwrap_or(u32::MAX),
                observed: u32::try_from(keys.len()).unwrap_or(u32::MAX),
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
            observed_at_ms: 1_735_689_600_000,
        },
    )?;
    Ok(builder.finish())
}

fn assess_authoritative(request: &DynamoDbRequest) -> DynamoDbAssessment {
    let inputs = &request.inputs;
    let findings = view_findings(inputs);
    let keys = view_keys(inputs);
    let finding_refs: Vec<_> = findings.iter().collect();
    let view = view_for(&finding_refs, &keys).expect("valid authoritative view");
    assess_dynamodb(&view, request)
}

// ---------------------------------------------------------------------
// Positive isolation: each check ID prices only its own dimension
// ---------------------------------------------------------------------
#[test]
fn positive_read_and_write_isolate_their_ids() {
    let rates = DynamoDbRates::resolved(1);
    let read = read_ev(100, 10, 744, 744);
    assert_eq!(
        classify(CheckId::ExcessReadUnits, read, rates, 10),
        Classification::Priced {
            monthly_savings:         (100 - 10) * 730
        }
    );
    assert_eq!(
        classify(CheckId::ExcessWriteUnits, read, rates, 10),
        Classification::NotEligible
    );
    let write = write_ev(50, 5, 744, 744);
    assert_eq!(
        classify(CheckId::ExcessWriteUnits, write, rates, 10),
        Classification::Priced {
            monthly_savings:         (50 - 5) * 730
        }
    );
    assert_eq!(
        classify(CheckId::ExcessReadUnits, write, rates, 10),
        Classification::NotEligible
    );
    assert_eq!(
        CheckId::ExcessReadUnits.as_str(),
        "wdynamodb02.excess_read_units"
    );
    assert_eq!(
        CheckId::ExcessWriteUnits.as_str(),
        "wdynamodb02.excess_write_units"
    );
    assert_eq!(
        CheckId::ExcessReadUnits.source_unit(),
        ("cloudwatch:GetMetricStatistics", "RCU-hour")
    );
    assert_eq!(
        CheckId::ExcessWriteUnits.source_unit(),
        ("cloudwatch:GetMetricStatistics", "WCU-hour")
    );
    assert_eq!(
        CheckId::ExcessReadUnits.finding_rule_id(),
        b"wdynamodb02.excess_read_units"
    );
}

// ---------------------------------------------------------------------
// Threshold: exact boundary either side
// ---------------------------------------------------------------------
#[test]
fn threshold_exact_and_either_side() {
    let rates = DynamoDbRates::resolved(1);
    // One excess unit-hour is normalized to 730 hours in the billing month.
    assert_eq!(
        classify(CheckId::ExcessReadUnits, read_ev(11, 0, 1, 1), rates, 7300),
        Classification::Priced { monthly_savings: 8030 }
    );
    // 10 exactly at threshold => priced
    assert_eq!(
        classify(CheckId::ExcessReadUnits, read_ev(10, 0, 1, 1), rates, 7300),
        Classification::Priced { monthly_savings: 7300 }
    );
    // 9 below threshold
    assert_eq!(
        classify(CheckId::ExcessReadUnits, read_ev(9, 0, 1, 1), rates, 7300),
        Classification::BelowThreshold { monthly_cost: 6570 }
    );
    assert_eq!(
        classify(CheckId::ExcessWriteUnits, write_ev(11, 0, 1, 1), rates, 7300),
        Classification::Priced { monthly_savings: 8030 }
    );
    assert_eq!(
        classify(CheckId::ExcessWriteUnits, write_ev(10, 0, 1, 1), rates, 7300),
        Classification::Priced { monthly_savings: 7300 }
    );
    assert_eq!(
        classify(CheckId::ExcessWriteUnits, write_ev(9, 0, 1, 1), rates, 7300),
        Classification::BelowThreshold { monthly_cost: 6570 }
    );
    assert_eq!(
        threshold_classification(7300, 7300),
        Classification::Priced { monthly_savings: 7300 }
    );
    assert_eq!(
        threshold_classification(6570, 7300),
        Classification::BelowThreshold { monthly_cost: 6570 }
    );
    assert_eq!(
        threshold_classification(0, 0),
        Classification::BelowThreshold { monthly_cost: 0 }
    );
    assert_eq!(
        threshold_classification(-1, 0),
        Classification::BelowThreshold { monthly_cost: -1 }
    );
}

#[test]
fn negative_lookback_is_invalid_quantity_in_both_ids_and_consumer_recovers() {
    let rates = DynamoDbRates::resolved(1);
    for (check, subject, invalid, valid) in [
        (
            CheckId::ExcessReadUnits,
            "tbl-negative-lookback-read",
            read_ev(10, 0, 1, -1),
            read_ev(10, 0, 1, 1),
        ),
        (
            CheckId::ExcessWriteUnits,
            "tbl-negative-lookback-write",
            write_ev(10, 0, 1, -1),
            write_ev(10, 0, 1, 1),
        ),
    ] {
        assert_eq!(
            classify(check, invalid, rates, 10),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        let zero_lookback = match check {
            CheckId::ExcessReadUnits => read_ev(10, 0, 1, 0),
            CheckId::ExcessWriteUnits => write_ev(10, 0, 1, 0),
        };
        assert_eq!(
            classify(check, zero_lookback, rates, 10),
            Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
        );
        let zero_assessment = assess_authoritative(&request(
            vec![input(check, subject, zero_lookback)],
            rates,
        ));
        assert_eq!(
            zero_assessment.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
        );
        assert!(zero_assessment.publication().is_empty());
        let assessment = assess_authoritative(&request(
            vec![input(check, subject, invalid)],
            rates,
        ));
        assert_eq!(
            assessment.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        assert!(assessment.publication().is_empty());
        assert_eq!(assessment.priced_total_monthly_savings(), 0);

        let recovered = assess_authoritative(&request(
            vec![input(check, subject, valid)],
            rates,
        ));
        assert_eq!(recovered.publication().len(), 1);
        assert_eq!(recovered.priced_total_monthly_savings(), 7_300);
        assert_eq!(
            recovered.items()[0].classification,
            Classification::Priced { monthly_savings: 7_300 }
        );
    }
}

// ---------------------------------------------------------------------
// Lookback gate: an interval shorter than the lookback is unknown
// ---------------------------------------------------------------------
#[test]
fn short_observation_interval_is_not_assessed_never_eligible_or_zero() {
    let rates = DynamoDbRates::resolved(1);
    // A longer valid sample satisfies the minimum but does not inflate the
    // monthly estimate beyond the standard 730-hour billing period.
    assert_eq!(
        classify(CheckId::ExcessReadUnits, read_ev(100, 0, 745, 744), rates, 10),
        Classification::Priced { monthly_savings: 73_000 }
    );
    assert_eq!(
        classify(CheckId::ExcessReadUnits, read_ev(100, 0, 743, 744), rates, 10),
        Classification::NotAssessed(NotAssessedReason::MissingObservationHours)
    );
    // Exact lookback is fine.
    assert_eq!(
        classify(CheckId::ExcessReadUnits, read_ev(100, 0, 744, 744), rates, 10),
        Classification::Priced {
            monthly_savings: 100 * 730
        }
    );
    assert_eq!(
        classify(CheckId::ExcessWriteUnits, write_ev(100, 0, 10, 744), rates, 10),
        Classification::NotAssessed(NotAssessedReason::MissingObservationHours)
    );
}

// ---------------------------------------------------------------------
// Required field removal: each missing field is not-assessed with no savings
// ---------------------------------------------------------------------
#[test]
fn missing_required_fields_are_not_assessed() {
    let rates = DynamoDbRates::resolved(1);
    let base = read_ev(100, 10, 744, 744);
    let cases: [(DynamoDbEvidence, NotAssessedReason); 10] = [
        (
            DynamoDbEvidence { provisioned_units: None, ..base },
            NotAssessedReason::MissingProvisionedUnits,
        ),
        (
            DynamoDbEvidence { consumed_units: None, ..base },
            NotAssessedReason::MissingConsumedUnits,
        ),
        (
            DynamoDbEvidence { observation_hours: None, ..base },
            NotAssessedReason::MissingObservationHours,
        ),
        (
            DynamoDbEvidence { lookback_hours: None, ..base },
            NotAssessedReason::MissingLookbackHours,
        ),
        (
            DynamoDbEvidence { observation_hours: Some(0), ..base },
            NotAssessedReason::MissingObservationHours,
        ),
        (
            DynamoDbEvidence { lookback_hours: Some(0), ..base },
            NotAssessedReason::MissingLookbackHours,
        ),
        (
            DynamoDbEvidence { observation_hours: Some(0), lookback_hours: Some(0), ..base },
            NotAssessedReason::MissingObservationHours,
        ),
        (
            DynamoDbEvidence { deployed_resource_digest: None, ..base },
            NotAssessedReason::MissingDeployedIdentity,
        ),
        (
            DynamoDbEvidence { provisioned_units: Some(-1), ..base },
            NotAssessedReason::InvalidQuantity,
        ),
        (
            DynamoDbEvidence { consumed_units: Some(101), ..base },
            NotAssessedReason::InvalidQuantity,
        ),
    ];
    for (evidence, reason) in cases {
        assert_eq!(
            classify(CheckId::ExcessReadUnits, evidence, rates, 10),
            Classification::NotAssessed(reason)
        );
    }
}

// ---------------------------------------------------------------------
// Rate: unresolved is not-assessed; negative is invalid; overflow guarded
// ---------------------------------------------------------------------
#[test]
fn rate_and_overflow_cases_are_not_assessed() {
    let missing = DynamoDbRates { usd_micros_per_unit_hour: None };
    assert_eq!(
        classify(CheckId::ExcessReadUnits, read_ev(100, 0, 744, 744), missing, 10),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    let negative = DynamoDbRates { usd_micros_per_unit_hour: Some(-2) };
    assert_eq!(
        classify(CheckId::ExcessReadUnits, read_ev(100, 0, 744, 744), negative, 10),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    let huge = DynamoDbRates { usd_micros_per_unit_hour: Some(i128::MAX) };
    assert_eq!(
        classify(CheckId::ExcessReadUnits, read_ev(i128::MAX, 0, 744, 744), huge, 10),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
    // Each authentic record prices successfully on its own; only their
    // independent aggregate overflows. The whole publication fails closed.
    let rates = DynamoDbRates::resolved(1);
    let excess = i128::MAX / 730;
    let monthly_savings = excess * 730;
    let read_overflow = input(
        CheckId::ExcessReadUnits,
        "tbl-overflow-read",
        read_ev(excess, 0, 1, 1),
    );
    let write_overflow = input(
        CheckId::ExcessWriteUnits,
        "tbl-overflow-write",
        write_ev(excess, 0, 1, 1),
    );
    assert_eq!(
        classify(CheckId::ExcessReadUnits, read_overflow.evidence, rates, 10),
        Classification::Priced { monthly_savings }
    );
    assert_eq!(
        classify(CheckId::ExcessWriteUnits, write_overflow.evidence, rates, 10),
        Classification::Priced { monthly_savings }
    );
    let assessment = assess_authoritative(&request(
        vec![read_overflow, write_overflow],
        rates,
    ));
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
    assert!(assessment.publication().is_empty());
    assert!(assessment.items().iter().all(|item| {
        item.classification
            == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    }));

    // Independent valid records recover after the rejected aggregate.
    let recovered = assess_authoritative(&request(
        vec![
            input(CheckId::ExcessReadUnits, "tbl-recovered-read", read_ev(10, 0, 1, 1)),
            input(CheckId::ExcessWriteUnits, "tbl-recovered-write", write_ev(10, 0, 1, 1)),
        ],
        rates,
    ));
    assert_eq!(recovered.publication().len(), 2);
    assert_eq!(recovered.priced_total_monthly_savings(), 14_600);
    assert!(recovered.items().iter().all(|item| {
        item.classification == Classification::Priced { monthly_savings: 7_300 }
    }));
}

// ---------------------------------------------------------------------
// Active counterexamples
// ---------------------------------------------------------------------
#[test]
fn active_counterexamples_are_not_eligible() {
    let rates = DynamoDbRates::resolved(1);
    // On-demand billing has no provisioned units to trim.
    let on_demand_read = DynamoDbEvidence { on_demand_billing: true, ..read_ev(100, 0, 744, 744) };
    let on_demand_write = DynamoDbEvidence { on_demand_billing: true, ..write_ev(100, 0, 744, 744) };
    assert_eq!(
        classify(CheckId::ExcessReadUnits, on_demand_read, rates, 10),
        Classification::NotEligible
    );
    assert_eq!(
        classify(CheckId::ExcessWriteUnits, on_demand_write, rates, 10),
        Classification::NotEligible
    );
    // Dimension mismatch: write evidence against the read check.
    assert_eq!(
        classify(CheckId::ExcessReadUnits, write_ev(100, 0, 744, 744), rates, 10),
        Classification::NotEligible
    );
    assert_eq!(
        classify(CheckId::ExcessWriteUnits, read_ev(100, 0, 744, 744), rates, 10),
        Classification::NotEligible
    );
}

// ---------------------------------------------------------------------
// Consumer boundary: dedup, invalid binding, no stale publication
// ---------------------------------------------------------------------
#[test]
fn exact_duplicate_evidence_is_idempotent_and_each_id_is_distinct() {
    let inputs = vec![
        input(CheckId::ExcessReadUnits, "tbl-1", read_ev(10, 0, 1, 1)),
        input(CheckId::ExcessReadUnits, "tbl-1", read_ev(10, 0, 1, 1)),
        input(CheckId::ExcessWriteUnits, "tbl-1", write_ev(10, 0, 1, 1)),
        input(CheckId::ExcessWriteUnits, "tbl-1", write_ev(10, 0, 1, 1)),
        input(CheckId::ExcessReadUnits, "tbl-2", read_ev(10, 0, 1, 1)),
    ];
    let authoritative = vec![
        input(CheckId::ExcessReadUnits, "tbl-1", read_ev(10, 0, 1, 1)),
        input(CheckId::ExcessWriteUnits, "tbl-1", write_ev(10, 0, 1, 1)),
        input(CheckId::ExcessReadUnits, "tbl-2", read_ev(10, 0, 1, 1)),
    ];
    let auth_findings = view_findings(&authoritative);
    let auth_keys = view_keys(&authoritative);
    let auth_refs: Vec<_> = auth_findings.iter().collect();
    let view = view_for(&auth_refs, &auth_keys).expect("authoritative view");
    let assessment = assess_dynamodb(&view, &request(inputs, DynamoDbRates::resolved(1)));
    let results = assessment.items();
    assert_eq!(results.len(), 3);
    let r1 = results
        .iter()
        .find(|r| r.binding.resource.id.as_str() == "tbl-1" && r.check == CheckId::ExcessReadUnits)
        .expect("read result");
    assert!(matches!(
        r1.classification,
        Classification::Priced { monthly_savings: 7_300 }
    ));
    let w1 = results
        .iter()
        .find(|r| r.binding.resource.id.as_str() == "tbl-1" && r.check == CheckId::ExcessWriteUnits)
        .expect("write result");
    assert!(matches!(
        w1.classification,
        Classification::Priced { monthly_savings: 7_300 }
    ));
    // One item per subject and ID: no double counting.
    assert_eq!(
        results.iter().filter(|r| r.binding.resource.id.as_str() == "tbl-1").count(),
        2
    );
}

#[test]
fn duplicate_conflicts_rejected_in_both_orders_and_exact_duplicates_are_idempotent() {
    let valid = input(CheckId::ExcessReadUnits, "tbl-dup", read_ev(10, 0, 1, 1));
    let different_evidence =
        input(CheckId::ExcessReadUnits, "tbl-dup", read_ev(20, 0, 1, 1));

    for inputs in [
        vec![valid.clone(), different_evidence.clone()],
        vec![different_evidence, valid.clone()],
    ] {
        let assessment = assess_authoritative(&request(inputs, DynamoDbRates::resolved(1)));
        assert_eq!(assessment.items().len(), 1);
        assert_eq!(
            assessment.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::ConflictingDuplicate)
        );
        assert!(assessment.publication().is_empty());
        assert_eq!(assessment.priced_total_monthly_savings(), 0);
    }

    let assessment = assess_authoritative(&request(
        vec![valid.clone(), valid],
        DynamoDbRates::resolved(1),
    ));
    assert_eq!(assessment.items().len(), 1);
    assert_eq!(assessment.items()[0].classification, Classification::Priced { monthly_savings: 7_300 });
    assert_eq!(assessment.publication().len(), 1);
}

#[test]
fn invalid_duplicate_conflicts_with_valid_in_both_orders() {
    let valid = input(CheckId::ExcessReadUnits, "tbl-binding-conflict", read_ev(10, 0, 1, 1));
    let mut invalid = valid.clone();
    invalid.binding.period += 1;
    let conflicting_evidence =
        input(CheckId::ExcessReadUnits, "tbl-binding-conflict", read_ev(10, 1, 1, 1));
    let rate_change_is_temporal = assess_authoritative(&request(
        vec![valid.clone()],
        DynamoDbRates::resolved(2),
    ));
    assert_eq!(
        rate_change_is_temporal.items()[0].classification,
        Classification::Priced { monthly_savings: 14_600 }
    );
    assert_eq!(rate_change_is_temporal.priced_total_monthly_savings(), 14_600);
    for inputs in [
        vec![valid.clone(), conflicting_evidence.clone()],
        vec![conflicting_evidence, valid.clone()],
    ] {
        let assessment = assess_authoritative(&request(inputs, DynamoDbRates::resolved(1)));
        assert_eq!(
            assessment.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::ConflictingDuplicate)
        );
        assert!(assessment.publication().is_empty());
    }

    for inputs in [
        vec![valid.clone(), invalid.clone()],
        vec![invalid, valid],
    ] {
        let assessment = assess_authoritative(&request(inputs, DynamoDbRates::resolved(1)));
        assert_eq!(assessment.items().len(), 1);
        assert_eq!(
            assessment.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::ConflictingDuplicate)
        );
        assert!(assessment.publication().is_empty());
        assert_eq!(assessment.priced_total_monthly_savings(), 0);
    }
}

#[test]
fn invalid_binding_downgrades_priced_results_and_never_publishes() {
    // Priced read result whose finding is absent from the current view.
    let priced_inputs = vec![input(CheckId::ExcessReadUnits, "tbl-1", read_ev(10, 0, 1, 1))];
    let other_view_inputs = [input(CheckId::ExcessWriteUnits, "tbl-2", write_ev(10, 0, 1, 1))];
    let other_findings = view_findings(&other_view_inputs);
    let other_keys = view_keys(&other_view_inputs);
    let other_refs: Vec<_> = other_findings.iter().collect();
    let other_view = view_for(&other_refs, &other_keys).expect("other view");
    let assessment = assess_dynamodb(
        &other_view,
        &request(priced_inputs, DynamoDbRates::resolved(1)),
    );
    assert_eq!(assessment.items().len(), 1);
    assert_eq!(
        assessment.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
}

#[test]
fn updated_rates_recompute_and_unpriced_revision_clears_prior_publication() {
    let read_input = input(CheckId::ExcessReadUnits, "tbl-rate-revision", read_ev(10, 0, 1, 1));
    let view_inputs = [read_input.clone()];
    let findings = view_findings(&view_inputs);
    let keys = view_keys(&view_inputs);
    let refs: Vec<_> = findings.iter().collect();
    let view = view_for(&refs, &keys).expect("view");

    let first = assess_dynamodb(&view, &request(vec![read_input.clone()], DynamoDbRates::resolved(1)));
    assert_eq!(first.items()[0].classification, Classification::Priced { monthly_savings: 7_300 });
    assert_eq!(first.priced_total_monthly_savings(), 7_300);

    let repriced = assess_dynamodb(&view, &request(vec![read_input.clone()], DynamoDbRates::resolved(2)));
    assert_eq!(repriced.items()[0].classification, Classification::Priced { monthly_savings: 14_600 });
    assert_eq!(repriced.priced_total_monthly_savings(), 14_600);
    assert_eq!(repriced.publication()[0].classification, Classification::Priced { monthly_savings: 14_600 });

    let invalidated = assess_dynamodb(
        &view,
        &request(vec![read_input.clone()], DynamoDbRates { usd_micros_per_unit_hour: None }),
    );
    assert_eq!(invalidated.items()[0].classification, Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert_eq!(invalidated.priced_total_monthly_savings(), 0);
    assert!(invalidated.publication().is_empty());

    let recovered = assess_dynamodb(&view, &request(vec![read_input], DynamoDbRates::resolved(1)));
    assert_eq!(recovered.items()[0].classification, Classification::Priced { monthly_savings: 7_300 });
    assert_eq!(recovered.priced_total_monthly_savings(), 7_300);
}

#[test]
fn current_deployed_finding_reaches_savings_csv_consumer_and_stale_recovery_is_denied() {
    let cases = [
        (
            CheckId::ExcessReadUnits,
            "tbl-current-read-csv",
            read_ev(100, 0, 744, 744),
            "wdynamodb02.excess_read_units",
        ),
        (
            CheckId::ExcessWriteUnits,
            "tbl-current-write-csv",
            write_ev(100, 0, 744, 744),
            "wdynamodb02.excess_write_units",
        ),
    ];
    for (check, subject, evidence, stable_id) in cases {
        let deployed = input(check, subject, evidence);
        let inputs = [deployed.clone()];
        let findings = view_findings(&inputs);
        let keys = view_keys(&inputs);
        let finding_refs: Vec<_> = findings.iter().collect();
        let view = view_for(&finding_refs, &keys).expect("valid current view");
        let assessment = assess_dynamodb(
            &view,
            &request(vec![deployed.clone()], DynamoDbRates::resolved(1)),
        );
        assert_eq!(assessment.items().len(), 1);
        assert_eq!(assessment.publication().len(), 1);
        assert_eq!(assessment.items()[0].check, check);
        assert_eq!(assessment.items()[0].binding.evidence_reference, deployed.binding.evidence_reference);
        assert_eq!(assessment.items()[0].binding.period, deployed.binding.period);
        assert_eq!(
            assessment.items()[0].classification,
            Classification::Priced { monthly_savings: 73_000 }
        );
        let recs = current_recommendations(&view, &assessment);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].check, check);
        assert_eq!(recs[0].finding.finding().rule_id(), stable_id.as_bytes());
        assert_eq!(
            recs[0].finding.finding().selected_provenance().evidence_reference(),
            deployed.binding.evidence_reference
        );
        assert_eq!(recs[0].priced_monthly_savings_micros(), Some(73_000));
        assert!(savings_input(
            &view,
            &assessment,
            &recs[0],
            Some("0.073000"),
            "USD",
            BillingPeriod::Monthly,
        ).expect("current priced finding reaches the real savings CSV input").is_some());

        let mut stale_input = deployed.clone();
        stale_input.binding.period += 1;
        let stale = assess_dynamodb(
            &view,
            &request(vec![stale_input], DynamoDbRates::resolved(1)),
        );
        assert_eq!(
            stale.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidBinding)
        );
        assert!(current_recommendations(&view, &stale).is_empty());
        assert!(stale.publication().is_empty());
        assert_eq!(stale.priced_total_monthly_savings(), 0);

        let recovered = assess_dynamodb(
            &view,
            &request(vec![deployed], DynamoDbRates::resolved(1)),
        );
        assert_eq!(recovered, assessment);
        let recovered_recs = current_recommendations(&view, &recovered);
        assert_eq!(recovered_recs, recs);
        assert!(savings_input(
            &view,
            &recovered,
            &recovered_recs[0],
            Some("0.073000"),
            "USD",
            BillingPeriod::Monthly,
        ).expect("recovered current finding reaches savings CSV input").is_some());
    }
}

#[test]
fn valid_then_rejected_then_recovered_publishes_no_stale_result() {
    let rates = DynamoDbRates::resolved(1);
    let missing_rates = DynamoDbRates { usd_micros_per_unit_hour: None };
    for (check, subject, evidence, wrong_dimension) in [
        (
            CheckId::ExcessReadUnits,
            "tbl-read-recovery",
            read_ev(10, 0, 1, 1),
            write_ev(10, 0, 1, 1),
        ),
        (
            CheckId::ExcessWriteUnits,
            "tbl-write-recovery",
            write_ev(10, 0, 1, 1),
            read_ev(10, 0, 1, 1),
        ),
    ] {
        let valid_input = input(check, subject, evidence);
        let view_inputs = [valid_input.clone()];
        let findings = view_findings(&view_inputs);
        let keys = view_keys(&view_inputs);
        let refs: Vec<_> = findings.iter().collect();
        let view = view_for(&refs, &keys).expect("view");
        let missing_field = input(
            check,
            subject,
            DynamoDbEvidence { provisioned_units: None, ..evidence },
        );
        let missing_interval = input(
            check,
            subject,
            DynamoDbEvidence { observation_hours: None, ..evidence },
        );
        let active = input(
            check,
            subject,
            DynamoDbEvidence { on_demand_billing: true, ..evidence },
        );
        let wrong_dimension = input(check, subject, wrong_dimension);
        let adverse = [
            (missing_field, rates, Some(NotAssessedReason::MissingProvisionedUnits)),
            (missing_interval, rates, Some(NotAssessedReason::MissingObservationHours)),
            (valid_input.clone(), missing_rates, Some(NotAssessedReason::MissingRate)),
            (active, rates, None),
            (wrong_dimension, rates, None),
        ];
        for (rejected_input, rejected_rates, reason) in adverse {
            let valid = assess_dynamodb(
                &view,
                &request(vec![valid_input.clone()], rates),
            );
            assert_eq!(valid.publication().len(), 1);
            assert_eq!(valid.priced_total_monthly_savings(), 7_300);
            let valid_recs = current_recommendations(&view, &valid);
            assert_eq!(valid_recs.len(), 1);

            let rejected = assess_dynamodb(
                &view,
                &request(vec![rejected_input], rejected_rates),
            );
            assert!(rejected.publication().is_empty());
            assert_eq!(rejected.priced_total_monthly_savings(), 0);
            let rejected_recs = current_recommendations(&view, &rejected);
            if let Some(reason) = reason {
                assert_eq!(
                    rejected.items()[0].classification,
                    Classification::NotAssessed(reason)
                );
                assert_eq!(rejected_recs.len(), 1);
                assert_eq!(
                    rejected_recs[0].outcome,
                    SavingsOutcome::NotPriced { reason }
                );
                assert!(savings_input(
                    &view,
                    &rejected,
                    &rejected_recs[0],
                    None,
                    "USD",
                    BillingPeriod::Monthly,
                ).expect("explicit unpriced reason is not a CSV savings row").is_none());
            } else {
                assert_eq!(rejected.items()[0].classification, Classification::NotEligible);
                assert!(rejected_recs.is_empty());
            }

            let recovered = assess_dynamodb(
                &view,
                &request(vec![valid_input.clone()], rates),
            );
            assert_eq!(recovered, valid);
            assert_eq!(current_recommendations(&view, &recovered), valid_recs);
        }
    }
}

#[test]
fn protection_and_retention_block_consumer_guidance_for_both_ids() {
    for (check, subject, evidence) in [
        (CheckId::ExcessReadUnits, "tbl-protected-read", read_ev(10, 0, 1, 1)),
        (CheckId::ExcessWriteUnits, "tbl-protected-write", write_ev(10, 0, 1, 1)),
    ] {
        for (deletion_protected, point_in_time_recovery_enabled) in [(true, false), (false, true)] {
            let mut protected = input(check, subject, evidence);
            protected.deletion_protected = deletion_protected;
            protected.point_in_time_recovery_enabled = point_in_time_recovery_enabled;
            let inputs = [protected];
            let findings = view_findings(&inputs);
            let keys = view_keys(&inputs);
            let refs: Vec<_> = findings.iter().collect();
            let view = view_for(&refs, &keys).expect("view");
            let assessment = assess_dynamodb(
                &view,
                &request(inputs.to_vec(), DynamoDbRates::resolved(1)),
            );
            assert_eq!(assessment.items()[0].classification, Classification::NotEligible);
            assert!(assessment.publication().is_empty());
            assert_eq!(assessment.priced_total_monthly_savings(), 0);
            assert!(current_recommendations(&view, &assessment).is_empty());
        }

        let unprotected = input(check, subject, evidence);
        let mut protected = unprotected.clone();
        protected.deletion_protected = true;
        for duplicate_inputs in [
            vec![unprotected.clone(), protected.clone()],
            vec![protected, unprotected.clone()],
        ] {
            let assessment = assess_authoritative(&request(
                duplicate_inputs,
                DynamoDbRates::resolved(1),
            ));
            assert_eq!(assessment.items().len(), 1);
            assert_eq!(
                assessment.items()[0].classification,
                Classification::NotAssessed(NotAssessedReason::ConflictingDuplicate)
            );
            assert!(assessment.publication().is_empty());
            assert_eq!(assessment.priced_total_monthly_savings(), 0);
        }
    }
}

#[test]
fn consumer_publishes_only_priced_and_reports_explicit_unpriced_reasons() {
    let inputs = vec![
        input(CheckId::ExcessReadUnits, "tbl-1", read_ev(10, 0, 1, 1)),
        input(CheckId::ExcessWriteUnits, "tbl-1", write_ev(10, 0, 1, 1)),
        // Active counterexample on a bound finding: not eligible.
        input(CheckId::ExcessWriteUnits, "tbl-2", DynamoDbEvidence { on_demand_billing: true, ..write_ev(10, 0, 1, 1) }),
    ];
    let assessment = assess_authoritative(&request(inputs, DynamoDbRates::resolved(1)));
    assert_eq!(assessment.items().len(), 3);
    assert_eq!(assessment.publication().len(), 2);
    assert_eq!(assessment.priced_total_monthly_savings(), 14_600);
    assert!(
        assessment
            .publication()
            .iter()
            .all(|r| matches!(r.classification, Classification::Priced { .. }))
    );
    // Mixed: priced + not-assessed + not-eligible.
    let mixed_inputs = vec![
        input(CheckId::ExcessReadUnits, "tbl-1", read_ev(10, 0, 1, 1)),
        input(CheckId::ExcessWriteUnits, "tbl-1", write_ev(5, 0, 1, 1)),
        input(CheckId::ExcessReadUnits, "tbl-2", write_ev(10, 0, 1, 1)),
    ];
    let mixed_findings = view_findings(&mixed_inputs);
    let mixed_keys = view_keys(&mixed_inputs);
    let mixed_refs: Vec<_> = mixed_findings.iter().collect();
    let mixed_view = view_for(&mixed_refs, &mixed_keys).expect("mixed view");
    let mixed = assess_dynamodb(
        &mixed_view,
        &request(
            mixed_inputs,
            DynamoDbRates { usd_micros_per_unit_hour: None },
        ),
    );
    assert_eq!(mixed.publication().len(), 0);
    assert_eq!(mixed.priced_total_monthly_savings(), 0);
    assert!(matches!(
        mixed.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    ));
    assert_eq!(
        mixed.items()[1].classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(mixed.items()[2].classification, Classification::NotEligible);
    let unpriced = current_recommendations(&mixed_view, &mixed);
    assert_eq!(unpriced.len(), 2);
    for recommendation in &unpriced {
        assert_eq!(
            recommendation.outcome,
            SavingsOutcome::NotPriced { reason: NotAssessedReason::MissingRate }
        );
        assert!(savings_input(
            &mixed_view,
            &mixed,
            recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        ).expect("unpriced recommendation has an explicit reason, not savings").is_none());
    }
}

include!("kind_tests.rs");
