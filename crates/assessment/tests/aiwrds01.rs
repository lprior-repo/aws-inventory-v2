use inventory_assessment::{
    evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
        Finding, ReasonCode,
    },
    evidence::view::{
        AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
        ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
    },
    prices::p02::{PriceInstant, ingest_offer_file},
    report::{
        csv::savings::{BillingPeriod, SAVINGS_CSV_HEADER, encode_savings_csv},
        redaction::{RedactionPolicy, share_view},
    },
    waste::wrds01::*,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

const SOURCE: &str = "cur://rds";
const INSTANCE_TYPE: &str = "db.m6g.large";
const MONTHLY_MICROS: i128 = 70_080_000;

type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

fn resource(subject: &str) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::RDS::DBInstance")?,
        id: ResourceId::parse(subject)?,
    })
}

fn finding(check: CheckId, subject: &str, evidence_byte: u8, period: u64) -> TestResult<Finding> {
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        CoverageClass::Fresh,
        ReasonCode::None,
        1_735_689_600_000,
        1000,
        AmountBasis::Gross { usd_micros: 1 },
    )?;
    Ok(Finding::new(
        check.as_str().as_bytes(),
        b"1",
        subject.as_bytes(),
        SOURCE.as_bytes(),
        EvidenceReference::from_bytes([evidence_byte; 32]),
        period,
        envelope,
    )?)
}

fn view_for<'a>(
    findings: &'a [&'a Finding],
    keys: &'a [ResourceKey],
) -> TestResult<AssessmentView<'a>> {
    let coverage: Vec<ResourceCoverageEvidence> = keys
        .iter()
        .map(|key| {
            ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE.as_bytes())
        })
        .collect();
    let source_links: Vec<_> = keys
        .iter()
        .map(|key| (key, SOURCE.as_bytes() as &[u8]))
        .collect();
    let finding_resources: Vec<_> = findings
        .iter()
        .copied()
        .zip(keys.iter())
        .map(|(finding, key)| FindingResourceBinding::new(finding, key))
        .collect();
    let input = SectionInput {
        id: "rds-waste",
        status: SectionStatus::Complete,
        findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: u32::try_from(findings.len())?,
            observed: u32::try_from(findings.len())?,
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
    };
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(input, &finding_resources)?;
    Ok(builder.finish())
}

fn input(
    check: CheckId,
    resource: &ResourceKey,
    finding: &Finding,
    evidence: RdsEvidence,
) -> RdsInput {
    RdsInput {
        binding: RdsBinding {
            resource: resource.clone(),
            source: SOURCE.to_owned(),
            stable_id: finding.stable_id(),
            evidence_reference: finding.selected_provenance().evidence_reference(),
            period: finding.period(),
        },
        check,
        evidence,
    }
}

fn resolved_rates(resource: &ResourceKey) -> TestResult<RdsRates> {
    let bytes = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"SKU-RDS":{"sku":"SKU-RDS","productFamily":"Database Instance","attributes":{"instanceType":"db.m6g.large","regionCode":"us-east-1"}}},"terms":{"OnDemand":{"SKU-RDS":{"SKU-RDS.term":{"sku":"SKU-RDS","offerTermCode":"term","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"SKU-RDS.term.hourly":{"rateCode":"SKU-RDS.term.hourly","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.096"}}}}}}}}"#;
    let index = ingest_offer_file(Partition::Aws, Region::parse("us-east-1")?, bytes)?;
    let at = PriceInstant::parse("2026-03-01T00:00:00Z")?;
    let dimensions = [("instanceType", INSTANCE_TYPE), ("regionCode", "us-east-1")];
    Ok(RdsRates::from_price_index(
        &index,
        resource,
        "SKU-RDS",
        &dimensions,
        "SKU-RDS.term.hourly",
        at,
    )?)
}

fn zero_evidence(connections: i128, quantity: i128) -> RdsEvidence {
    RdsEvidence {
        connections_observed: true,
        lookback_days: 30,
        connections,
        cpu_observed: true,
        cpu_max_pct: 15,
        memory_observed: true,
        memory_used_pct: 61,
        quantity,
        age_days: 45,
    }
}

fn low_cpu_evidence(cpu_max_pct: i128, memory_observed: bool, quantity: i128) -> RdsEvidence {
    RdsEvidence {
        connections_observed: true,
        lookback_days: 30,
        connections: 3,
        cpu_observed: true,
        cpu_max_pct,
        memory_observed,
        memory_used_pct: 40,
        quantity,
        age_days: 45,
    }
}

/// Consume an assessment through the same public projection path as a
/// caller: recommendations, savings inputs, share-safe report, then CSV.
fn consume(
    view: &AssessmentView<'_>,
    assessment: &RdsAssessment,
    expected: Classification,
    expected_recommendations: usize,
) -> TestResult<String> {
    assert_eq!(assessment.items().len(), 1);
    let result = &assessment.items()[0];
    assert_eq!(result.classification, expected);

    let recommendations = recommendations(view, assessment);
    assert_eq!(recommendations, current_recommendations(view, assessment));
    assert_eq!(recommendations.len(), expected_recommendations);
    if let Some(recommendation) = recommendations.first() {
        assert_eq!(recommendation.check, result.check);
        assert_eq!(recommendation.finding.stable_id(), result.binding.stable_id);
        assert_eq!(recommendation.finding.resource(), &result.binding.resource);
        assert_eq!(
            recommendation.evidence_reference(),
            result.binding.evidence_reference
        );
        assert_eq!(recommendation.evidence_period(), result.binding.period);
        match expected {
            Classification::Priced { monthly_savings } => assert_eq!(
                recommendation.outcome,
                SavingsOutcome::Priced {
                    monthly_savings_micros: monthly_savings,
                }
            ),
            Classification::BelowThreshold { .. } => {
                assert_eq!(recommendation.outcome, SavingsOutcome::BelowThreshold)
            }
            Classification::NotAssessed(reason) => {
                assert_eq!(recommendation.outcome, SavingsOutcome::NotPriced { reason })
            }
            Classification::NotEligible => {
                assert_eq!(recommendation.outcome, SavingsOutcome::NotEligible)
            }
        }
    }

    let mut inputs = Vec::with_capacity(recommendations.len());
    let amount_texts: Vec<_> = recommendations.iter().map(priced_amount_text).collect();
    for (recommendation, amount_text) in recommendations.iter().zip(&amount_texts) {
        if let Some(input) = savings_input(
            view,
            assessment,
            recommendation,
            amount_text.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )? {
            inputs.push(input);
        }
    }
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe = share_view(view, &policy)?;
    Ok(encode_savings_csv(view, &safe, &inputs)?)
}

fn exercise_public_consumer(
    check: CheckId,
    subject: &str,
    evidence_byte: u8,
    period: u64,
    quantity: i128,
    expected_amount: &str,
) -> TestResult<()> {
    let key = resource(subject)?;
    let finding = finding(check, subject, evidence_byte, period)?;
    let keys = [key.clone()];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;
    let rates = resolved_rates(&key)?;
    let authority = rates.authority().expect("production price authority");
    assert_eq!(authority.resource(), &key);
    assert_eq!(authority.monthly_usd_micros(), MONTHLY_MICROS);
    assert!(rates.applies_to(&key));

    let valid = match check {
        CheckId::ZeroConnectionInstance => zero_evidence(0, quantity),
        CheckId::LowCpuMemoryHeadroom => low_cpu_evidence(5, true, quantity),
    };
    let expected_cost = quantity * MONTHLY_MICROS;
    // Make the valid case land exactly on the inclusive monthly-cost gate.
    let policy = RdsPolicy {
        zero_connection_threshold: expected_cost,
        low_cpu_threshold: expected_cost,
        ..RdsPolicy::default_policy()
    };
    let assess = |inputs: Vec<RdsInput>| {
        assess_rds(
            &view,
            &RdsRequest {
                inputs,
                rates: rates.clone(),
                policy,
            },
        )
    };
    let valid_input = input(check, &key, &finding, valid);

    let accepted = assess(vec![valid_input.clone()]);
    assert_eq!(accepted.priced_total_monthly_savings(), expected_cost);
    let accepted_csv = consume(
        &view,
        &accepted,
        Classification::Priced {
            monthly_savings: expected_cost,
        },
        1,
    )?;
    assert_eq!(
        accepted_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,{expected_amount},USD,monthly,known\r\n")
    );

    // Repeating an authentic observation is idempotent. A forged duplicate
    // with the same stable ID but a different observation cannot win or be
    // suppressed by the authentic observation.
    let mut forged = valid_input.clone();
    forged.binding.period += 1;
    for inputs in [
        vec![valid_input.clone(), forged.clone()],
        vec![forged, valid_input.clone()],
    ] {
        let repeated = assess(inputs);
        assert_eq!(repeated.items().len(), 1);
        assert_eq!(repeated.items()[0].binding, valid_input.binding);
        assert_eq!(repeated.priced_total_monthly_savings(), expected_cost);
        assert_eq!(
            consume(
                &view,
                &repeated,
                Classification::Priced {
                    monthly_savings: expected_cost,
                },
                1,
            )?,
            accepted_csv
        );
    }

    let mut active = valid;
    match check {
        CheckId::ZeroConnectionInstance => active.connections = 3,
        CheckId::LowCpuMemoryHeadroom => active.cpu_max_pct = 15,
    }
    let active_assessment = assess(vec![input(check, &key, &finding, active)]);
    assert_eq!(
        consume(&view, &active_assessment, Classification::NotEligible, 0)?,
        SAVINGS_CSV_HEADER
    );

    let mut missing = valid;
    match check {
        CheckId::ZeroConnectionInstance => missing.connections_observed = false,
        CheckId::LowCpuMemoryHeadroom => missing.memory_observed = false,
    }
    let missing_assessment = assess(vec![input(check, &key, &finding, missing)]);
    assert_eq!(
        consume(
            &view,
            &missing_assessment,
            Classification::NotAssessed(NotAssessedReason::MissingObservation),
            1,
        )?,
        SAVINGS_CSV_HEADER
    );

    let mut below = valid;
    below.quantity = quantity - 1;
    let below_assessment = assess(vec![input(check, &key, &finding, below)]);
    assert_eq!(
        consume(
            &view,
            &below_assessment,
            Classification::BelowThreshold {
                monthly_cost: (quantity - 1) * MONTHLY_MICROS,
            },
            1,
        )?,
        SAVINGS_CSV_HEADER
    );

    let recovered = assess(vec![valid_input]);
    assert_eq!(
        consume(
            &view,
            &recovered,
            Classification::Priced {
                monthly_savings: expected_cost,
            },
            1,
        )?,
        accepted_csv
    );
    Ok(())
}

#[test]
fn zero_connection_public_consumers_cover_repeat_adverse_and_recovery() -> TestResult<()> {
    exercise_public_consumer(
        CheckId::ZeroConnectionInstance,
        "db-zero-public",
        23,
        17,
        10,
        "700.800000",
    )
}

#[test]
fn low_cpu_public_consumers_cover_repeat_adverse_and_recovery() -> TestResult<()> {
    exercise_public_consumer(
        CheckId::LowCpuMemoryHeadroom,
        "db-low-public",
        24,
        18,
        24,
        "1681.920000",
    )
}
