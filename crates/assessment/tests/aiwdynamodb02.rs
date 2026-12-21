use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wdynamodb02::{
    CapacityDimension, CheckId, Classification, DynamoDbAssessment, DynamoDbBinding,
    DynamoDbEvidence, DynamoDbInput, DynamoDbRates, DynamoDbRequest, NotAssessedReason,
    SavingsOutcome, assess_dynamodb, current_recommendations, priced_amount_text, savings_input,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const SOURCE: &[u8] = b"cloudwatch://dynamodb-metrics";
const SOURCE_TEXT: &str = "cloudwatch://dynamodb-metrics";
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;

struct Fixture {
    resource: ResourceKey,
    finding: Finding,
    input: DynamoDbInput,
}

fn table_resource(subject: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::DynamoDB::Table")?,
        id: ResourceId::parse(subject)?,
    })
}

fn observation(dimension: CapacityDimension) -> DynamoDbEvidence {
    DynamoDbEvidence {
        dimension,
        provisioned_units: Some(1),
        consumed_units: Some(0),
        observation_hours: Some(1),
        lookback_hours: Some(1),
        on_demand_billing: false,
        deployed_resource_digest: None,
    }
}

impl Fixture {
    fn new(
        check: CheckId,
        subject: &str,
        mut evidence: DynamoDbEvidence,
    ) -> Result<Self, Box<dyn Error>> {
        let resource = table_resource(subject)?;
        let (marker, period) = match check {
            CheckId::ExcessReadUnits => (0x31, 17),
            CheckId::ExcessWriteUnits => (0x37, 18),
        };
        let evidence_reference = EvidenceReference::from_bytes([marker; 32]);
        let envelope = Envelope::new(
            EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            CoverageClass::Fresh,
            ReasonCode::None,
            OBSERVED_AT_MS,
            1000,
            AmountBasis::Gross { usd_micros: 730 },
        )?;
        let finding = Finding::new(
            check.finding_rule_id(),
            b"1",
            subject.as_bytes(),
            SOURCE,
            evidence_reference,
            period,
            envelope,
        )?;
        evidence.deployed_resource_digest = Some(*resource.digest().as_bytes());
        let input = DynamoDbInput {
            binding: DynamoDbBinding {
                resource: resource.clone(),
                source: SOURCE_TEXT.to_owned(),
                stable_id: finding.stable_id(),
                evidence_reference,
                period,
            },
            check,
            evidence,
            deletion_protected: false,
            point_in_time_recovery_enabled: false,
        };
        Ok(Self {
            resource,
            finding,
            input,
        })
    }

    fn view(&self) -> Result<AssessmentView<'_>, Box<dyn Error>> {
        let findings = [&self.finding];
        let coverage = [ResourceCoverageEvidence::new(
            &self.resource,
            Eligibility::Eligible,
            true,
            SOURCE,
        )];
        let source_links = [(&self.resource, SOURCE)];
        let mut builder = ViewBuilder::new();
        builder.add_section(SectionInput {
            id: "dynamodb-public-integration",
            status: SectionStatus::Partial,
            findings: &findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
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
            observed_at_ms: OBSERVED_AT_MS,
        })?;
        Ok(builder.finish())
    }

    fn assess(&self, request: &DynamoDbRequest) -> DynamoDbAssessment {
        let view = self.view().expect("valid DynamoDB integration view");
        assess_dynamodb(&view, request)
    }
}

fn unit_rates() -> DynamoDbRates {
    DynamoDbRates {
        usd_micros_per_rcu_hour: Some(1),
        usd_micros_per_wcu_hour: Some(1),
    }
}

fn request(fixture: &Fixture, threshold: i128) -> DynamoDbRequest {
    DynamoDbRequest {
        inputs: vec![fixture.input.clone()],
        rates: unit_rates(),
        threshold,
    }
}

fn assert_priced(fixture: &Fixture, assessment: &DynamoDbAssessment, expected: i128) {
    assert_eq!(assessment.items().len(), 1);
    let item = &assessment.items()[0];
    assert_eq!(item.check, fixture.input.check);
    assert_eq!(item.binding, fixture.input.binding);
    assert_eq!(item.evidence, fixture.input.evidence);
    assert_eq!(
        item.classification,
        Classification::Priced {
            monthly_savings: expected,
        }
    );
    assert_eq!(assessment.publication().len(), 1);
    assert_eq!(assessment.publication()[0].check, fixture.input.check);
    assert_eq!(assessment.publication()[0].evidence, fixture.input.evidence);
    assert_eq!(assessment.priced_total_monthly_savings(), expected);
}

fn assert_unpriced(
    fixture: &Fixture,
    assessment: &DynamoDbAssessment,
    classification: Classification,
    outcome: SavingsOutcome,
) {
    assert_eq!(assessment.items().len(), 1);
    assert_eq!(assessment.items()[0].check, fixture.input.check);
    assert_eq!(assessment.items()[0].classification, classification);
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);

    let view = fixture.view().expect("valid current DynamoDB view");
    let recommendations = current_recommendations(&view, assessment);
    assert_eq!(recommendations.len(), 1);
    let recommendation = &recommendations[0];
    assert_eq!(recommendation.check, fixture.input.check);
    assert_eq!(recommendation.outcome, outcome);
    assert_eq!(
        recommendation.finding.finding().stable_id(),
        fixture.finding.stable_id()
    );
    assert_eq!(
        recommendation
            .finding
            .finding()
            .selected_provenance()
            .evidence_reference(),
        fixture.input.binding.evidence_reference
    );
    assert_eq!(
        recommendation.finding.finding().period(),
        fixture.input.binding.period
    );
    let projected = savings_input(
        &view,
        assessment,
        recommendation,
        None,
        "USD",
        BillingPeriod::Monthly,
    )
    .expect("non-priced recommendation must remain a valid non-savings projection");
    assert!(projected.is_none());
}

fn assert_ineligible(fixture: &Fixture, assessment: &DynamoDbAssessment) {
    assert_eq!(assessment.items().len(), 1);
    assert_eq!(assessment.items()[0].check, fixture.input.check);
    assert_eq!(
        assessment.items()[0].classification,
        Classification::NotEligible
    );
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
    let view = fixture.view().expect("valid current DynamoDB view");
    assert!(current_recommendations(&view, assessment).is_empty());
}

fn priced_csv(
    fixture: &Fixture,
    assessment: &DynamoDbAssessment,
) -> Result<String, Box<dyn Error>> {
    let view = fixture.view()?;
    let recommendations = current_recommendations(&view, assessment);
    assert_eq!(recommendations.len(), 1);
    let recommendation = &recommendations[0];
    let amount = priced_amount_text(recommendation);
    let projected = savings_input(
        &view,
        assessment,
        recommendation,
        amount.as_deref(),
        "USD",
        BillingPeriod::Monthly,
    )?
    .expect("priced result must produce a savings input");
    assert_eq!(
        projected.amount().map(|value| value.as_str()),
        amount.as_deref()
    );
    assert_eq!(projected.currency().as_str(), "USD");
    assert_eq!(projected.billing_period(), BillingPeriod::Monthly);
    assert_eq!(projected.finding_id(), fixture.finding.stable_id());
    assert_eq!(
        projected.evidence_reference(),
        fixture.input.binding.evidence_reference
    );
    assert_eq!(projected.evidence_period(), fixture.input.binding.period);

    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe_report = share_view(&view, &policy)?;
    Ok(encode_savings_csv(
        &view,
        &safe_report,
        std::slice::from_ref(&projected),
    )?)
}

#[test]
fn public_threshold_boundary_repeats_and_recovers_through_savings_consumer()
-> Result<(), Box<dyn Error>> {
    for (check, dimension, subject) in [
        (
            CheckId::ExcessReadUnits,
            CapacityDimension::Read,
            "tbl-external-read-threshold",
        ),
        (
            CheckId::ExcessWriteUnits,
            CapacityDimension::Write,
            "tbl-external-write-threshold",
        ),
    ] {
        let fixture = Fixture::new(check, subject, observation(dimension))?;

        // The native guard is cost > 0 && cost >= threshold. The proof-only
        // (2, 2) wrappers do not exercise public intake; this valid witness
        // drives that guard through assess_dynamodb for both deployed IDs.
        // One excess unit at rate one is exactly 730 micros: above, at, and
        // below the threshold are all reachable through valid public intake.
        let above = fixture.assess(&request(&fixture, 729));
        assert_priced(&fixture, &above, 730);

        let valid_request = request(&fixture, 730);
        let valid = fixture.assess(&valid_request);
        assert_priced(&fixture, &valid, 730);
        let repeated = fixture.assess(&valid_request);
        assert_eq!(repeated, valid);
        let valid_csv = priced_csv(&fixture, &valid)?;
        let expected_csv = format!(
            "{}123456789012,0.000730,USD,monthly,known\r\n",
            SAVINGS_CSV_HEADER
        );
        assert_eq!(&valid_csv, &expected_csv);
        let repeated_csv = priced_csv(&fixture, &repeated)?;
        assert_eq!(&repeated_csv, &valid_csv);

        let mut below_request = valid_request.clone();
        below_request.threshold = 731;
        let below = fixture.assess(&below_request);
        assert_unpriced(
            &fixture,
            &below,
            Classification::BelowThreshold { monthly_cost: 730 },
            SavingsOutcome::BelowThreshold,
        );

        let recovered = fixture.assess(&valid_request);
        assert_eq!(recovered, valid);
        let recovered_csv = priced_csv(&fixture, &recovered)?;
        assert_eq!(&recovered_csv, &valid_csv);
    }
    Ok(())
}

#[test]
fn public_missing_observation_rate_and_dimension_counterexample_fail_closed()
-> Result<(), Box<dyn Error>> {
    for (check, dimension, subject) in [
        (
            CheckId::ExcessReadUnits,
            CapacityDimension::Read,
            "tbl-external-read-adverse",
        ),
        (
            CheckId::ExcessWriteUnits,
            CapacityDimension::Write,
            "tbl-external-write-adverse",
        ),
    ] {
        let fixture = Fixture::new(check, subject, observation(dimension))?;
        let valid_request = request(&fixture, 730);
        let valid = fixture.assess(&valid_request);
        assert_priced(&fixture, &valid, 730);

        let mut missing_observation_request = valid_request.clone();
        missing_observation_request.inputs[0]
            .evidence
            .observation_hours = None;
        let missing_observation = fixture.assess(&missing_observation_request);
        assert_unpriced(
            &fixture,
            &missing_observation,
            Classification::NotAssessed(NotAssessedReason::MissingObservationHours),
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingObservationHours,
            },
        );
        let recovered = fixture.assess(&valid_request);
        assert_eq!(recovered, valid);

        let mut missing_rate_request = valid_request.clone();
        match check {
            CheckId::ExcessReadUnits => {
                missing_rate_request.rates.usd_micros_per_rcu_hour = None;
            }
            CheckId::ExcessWriteUnits => {
                missing_rate_request.rates.usd_micros_per_wcu_hour = None;
            }
        }
        let missing_rate = fixture.assess(&missing_rate_request);
        assert_unpriced(
            &fixture,
            &missing_rate,
            Classification::NotAssessed(NotAssessedReason::MissingRate),
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingRate,
            },
        );

        let mut wrong_dimension_request = valid_request.clone();
        wrong_dimension_request.inputs[0].evidence.dimension = match dimension {
            CapacityDimension::Read => CapacityDimension::Write,
            CapacityDimension::Write => CapacityDimension::Read,
        };
        let wrong_dimension = fixture.assess(&wrong_dimension_request);
        assert_ineligible(&fixture, &wrong_dimension);

        let recovered = fixture.assess(&valid_request);
        assert_eq!(recovered, valid);
    }
    Ok(())
}

#[test]
fn public_missing_or_mismatched_deployed_digest_is_unpriced_then_recovers()
-> Result<(), Box<dyn Error>> {
    for (check, dimension, subject) in [
        (
            CheckId::ExcessReadUnits,
            CapacityDimension::Read,
            "tbl-external-read-digest",
        ),
        (
            CheckId::ExcessWriteUnits,
            CapacityDimension::Write,
            "tbl-external-write-digest",
        ),
    ] {
        let fixture = Fixture::new(check, subject, observation(dimension))?;
        let valid_request = request(&fixture, 730);
        let valid = fixture.assess(&valid_request);
        assert_priced(&fixture, &valid, 730);

        for (digest, reason) in [
            (None, NotAssessedReason::MissingDeployedIdentity),
            (Some([0xA5; 32]), NotAssessedReason::InvalidBinding),
        ] {
            let mut adverse_request = valid_request.clone();
            adverse_request.inputs[0].evidence.deployed_resource_digest = digest;
            let rejected = fixture.assess(&adverse_request);
            assert_unpriced(
                &fixture,
                &rejected,
                Classification::NotAssessed(reason),
                SavingsOutcome::NotPriced { reason },
            );
            let recovered = fixture.assess(&valid_request);
            assert_eq!(recovered, valid);
        }
    }
    Ok(())
}

#[test]
fn replacement_keeps_same_current_finding_assessable() -> Result<(), Box<dyn Error>> {
    for (check, dimension, subject) in [
        (
            CheckId::ExcessReadUnits,
            CapacityDimension::Read,
            "tbl-replaced-read",
        ),
        (
            CheckId::ExcessWriteUnits,
            CapacityDimension::Write,
            "tbl-replaced-write",
        ),
    ] {
        let fixture = Fixture::new(check, subject, observation(dimension))?;
        let findings = [&fixture.finding];
        let coverage = [ResourceCoverageEvidence::new(
            &fixture.resource,
            Eligibility::Eligible,
            true,
            SOURCE,
        )];
        let source_links = [(&fixture.resource, SOURCE)];
        let input = SectionInput {
            id: "dynamodb-public-integration",
            status: SectionStatus::Partial,
            findings: &findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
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
            observed_at_ms: OBSERVED_AT_MS,
        };
        let mut builder = ViewBuilder::new();
        builder.add_section(input)?;
        let replacement_input = SectionInput {
            observed_at_ms: OBSERVED_AT_MS + 1,
            ..input
        };
        builder.replace_section(replacement_input)?;
        let view = builder.finish();
        assert_eq!(view.historical_sections().len(), 1);

        let assessment = assess_dynamodb(&view, &request(&fixture, 730));
        assert_priced(&fixture, &assessment, 730);
        let recommendations = current_recommendations(&view, &assessment);
        assert_eq!(recommendations.len(), 1);
        let amount = priced_amount_text(&recommendations[0]);
        let projected = savings_input(
            &view,
            &assessment,
            &recommendations[0],
            amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )
        .expect("replacement must preserve savings projection")
        .expect("priced recommendation must project");
        assert_eq!(
            projected.amount().map(|amount| amount.as_str()),
            Some("0.000730")
        );
        assert_eq!(projected.currency().as_str(), "USD");
        assert_eq!(projected.billing_period(), BillingPeriod::Monthly);
        let accounts: [AccountId; 0] = [];
        let resources: [ResourceId; 0] = [];
        let contacts: [&str; 0] = [];
        let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
        let safe_report = share_view(&view, &policy)?;
        let csv = encode_savings_csv(&view, &safe_report, std::slice::from_ref(&projected))?;
        assert_eq!(
            csv,
            format!(
                "{}123456789012,0.000730,USD,monthly,known\\r\\n",
                SAVINGS_CSV_HEADER
            )
        );
    }
    Ok(())
}

#[test]
fn public_duplicate_and_cleanup_protection_boundaries_fail_closed() -> Result<(), Box<dyn Error>> {
    for (check, dimension, subject) in [
        (
            CheckId::ExcessReadUnits,
            CapacityDimension::Read,
            "tbl-external-read-duplicates",
        ),
        (
            CheckId::ExcessWriteUnits,
            CapacityDimension::Write,
            "tbl-external-write-duplicates",
        ),
    ] {
        let fixture = Fixture::new(check, subject, observation(dimension))?;

        let mut duplicate_request = request(&fixture, 730);
        duplicate_request.inputs.push(fixture.input.clone());
        let duplicate = fixture.assess(&duplicate_request);
        assert_priced(&fixture, &duplicate, 730);

        let mut conflicting_request = request(&fixture, 730);
        conflicting_request.inputs.push(fixture.input.clone());
        conflicting_request.inputs[1].evidence.provisioned_units = Some(2);
        let conflicting = fixture.assess(&conflicting_request);
        assert_unpriced(
            &fixture,
            &conflicting,
            Classification::NotAssessed(NotAssessedReason::ConflictingDuplicate),
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::ConflictingDuplicate,
            },
        );

        let mut protected_request = request(&fixture, 730);
        protected_request.inputs[0].deletion_protected = true;
        let protected = fixture.assess(&protected_request);
        assert_ineligible(&fixture, &protected);

        let mut retained_request = request(&fixture, 730);
        retained_request.inputs[0].point_in_time_recovery_enabled = true;
        let retained = fixture.assess(&retained_request);
        assert_ineligible(&fixture, &retained);

        let recovered_request = request(&fixture, 730);
        let recovered = fixture.assess(&recovered_request);
        assert_priced(&fixture, &recovered, 730);
    }
    Ok(())
}
