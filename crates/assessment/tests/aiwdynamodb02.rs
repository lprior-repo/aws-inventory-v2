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
    SavingsOutcome, SavingsTerms, assess_dynamodb, current_recommendations, priced_amount_text,
    savings_input,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const SOURCE: &[u8] = b"cloudwatch://dynamodb-metrics";
const SOURCE_TEXT: &str = "cloudwatch://dynamodb-metrics";
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;

macro_rules! ensure_eq {
    ($left:expr, $right:expr) => {{
        let (left, right) = (&$left, &$right);
        if left != right {
            return Err(format!("assertion failed: {left:?} != {right:?}").into());
        }
    }};
}

macro_rules! ensure {
    ($condition:expr) => {{
        if !$condition {
            return Err(format!("assertion failed: {}", stringify!($condition)).into());
        }
    }};
}

fn only<T>(items: &[T]) -> Result<&T, Box<dyn Error>> {
    match items {
        [item] => Ok(item),
        _ => Err(format!("expected one item, found {}", items.len()).into()),
    }
}

fn only_mut<T>(items: &mut [T]) -> Result<&mut T, Box<dyn Error>> {
    let len = items.len();
    match items {
        [item] => Ok(item),
        _ => Err(format!("expected one item, found {len}").into()),
    }
}

fn get_mut<T>(items: &mut [T], index: usize) -> Result<&mut T, Box<dyn Error>> {
    items
        .get_mut(index)
        .ok_or_else(|| format!("missing item at index {index}").into())
}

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
        let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
            context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: OBSERVED_AT_MS,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross { usd_micros: 730 },
        })?;
        let finding = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
            rule_id: check.finding_rule_id(),
            rule_version: b"1",
            subject_key: subject.as_bytes(),
            evidence_source: SOURCE,
            evidence_reference,
            period,
            envelope,
        })?;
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

    fn assess(&self, request: &DynamoDbRequest) -> Result<DynamoDbAssessment, Box<dyn Error>> {
        let view = self.view()?;
        Ok(assess_dynamodb(&view, request))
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

fn assert_priced(
    fixture: &Fixture,
    assessment: &DynamoDbAssessment,
    expected: i128,
) -> Result<(), Box<dyn Error>> {
    ensure_eq!(assessment.items().len(), 1);
    let item = only(assessment.items())?;
    ensure_eq!(item.check, fixture.input.check);
    ensure_eq!(item.binding, fixture.input.binding);
    ensure_eq!(item.evidence, fixture.input.evidence);
    ensure_eq!(
        item.classification,
        Classification::Priced {
            monthly_savings: expected,
        }
    );
    ensure_eq!(assessment.publication().len(), 1);
    let publication = only(assessment.publication())?;
    ensure_eq!(publication.check, fixture.input.check);
    ensure_eq!(publication.evidence, fixture.input.evidence);
    ensure_eq!(assessment.priced_total_monthly_savings(), expected);
    Ok(())
}

fn assert_unpriced(
    fixture: &Fixture,
    assessment: &DynamoDbAssessment,
    classification: Classification,
    outcome: SavingsOutcome,
) -> Result<(), Box<dyn Error>> {
    ensure_eq!(assessment.items().len(), 1);
    let item = only(assessment.items())?;
    ensure_eq!(item.check, fixture.input.check);
    ensure_eq!(item.classification, classification);
    ensure!(assessment.publication().is_empty());
    ensure_eq!(assessment.priced_total_monthly_savings(), 0);

    let view = fixture.view()?;
    let recommendations = current_recommendations(&view, assessment);
    ensure_eq!(recommendations.len(), 1);
    let recommendation = only(&recommendations)?;
    ensure_eq!(recommendation.check, fixture.input.check);
    ensure_eq!(recommendation.outcome, outcome);
    ensure_eq!(
        recommendation.finding.finding().stable_id(),
        fixture.finding.stable_id()
    );
    ensure_eq!(
        recommendation
            .finding
            .finding()
            .selected_provenance()
            .evidence_reference(),
        fixture.input.binding.evidence_reference
    );
    ensure_eq!(
        recommendation.finding.finding().period(),
        fixture.input.binding.period
    );
    let projected = savings_input(
        &view,
        assessment,
        recommendation,
        &SavingsTerms {
            amount: None,
            currency: "USD",
            billing_period: BillingPeriod::Monthly,
        },
    )?;
    ensure!(projected.is_none());
    Ok(())
}

fn assert_ineligible(
    fixture: &Fixture,
    assessment: &DynamoDbAssessment,
) -> Result<(), Box<dyn Error>> {
    ensure_eq!(assessment.items().len(), 1);
    let item = only(assessment.items())?;
    ensure_eq!(item.check, fixture.input.check);
    ensure_eq!(item.classification, Classification::NotEligible);
    ensure!(assessment.publication().is_empty());
    ensure_eq!(assessment.priced_total_monthly_savings(), 0);
    let view = fixture.view()?;
    ensure!(current_recommendations(&view, assessment).is_empty());
    Ok(())
}

fn priced_csv(
    fixture: &Fixture,
    assessment: &DynamoDbAssessment,
) -> Result<String, Box<dyn Error>> {
    let view = fixture.view()?;
    priced_csv_in_view(&view, fixture, assessment)
}

fn priced_csv_in_view<'view>(
    view: &'view AssessmentView<'view>,
    fixture: &Fixture,
    assessment: &DynamoDbAssessment,
) -> Result<String, Box<dyn Error>> {
    let recommendations = current_recommendations(view, assessment);
    ensure_eq!(recommendations.len(), 1);
    let recommendation = only(&recommendations)?;
    let amount = priced_amount_text(recommendation);
    let projected = savings_input(
        view,
        assessment,
        recommendation,
        &SavingsTerms {
            amount: amount.as_deref(),
            currency: "USD",
            billing_period: BillingPeriod::Monthly,
        },
    )?
    .ok_or("priced result has no savings input")?;
    ensure_eq!(
        projected.amount().map(|value| value.as_str()),
        amount.as_deref()
    );
    ensure_eq!(projected.currency().as_str(), "USD");
    ensure_eq!(projected.billing_period(), BillingPeriod::Monthly);
    ensure_eq!(projected.finding_id(), fixture.finding.stable_id());
    ensure_eq!(
        projected.evidence_reference(),
        fixture.input.binding.evidence_reference
    );
    ensure_eq!(projected.evidence_period(), fixture.input.binding.period);

    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe_report = share_view(view, &policy)?;
    Ok(encode_savings_csv(
        view,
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

        let above = fixture.assess(&request(&fixture, 729))?;
        assert_priced(&fixture, &above, 730)?;

        let valid_request = request(&fixture, 730);
        let valid = fixture.assess(&valid_request)?;
        assert_priced(&fixture, &valid, 730)?;
        let repeated = fixture.assess(&valid_request)?;
        ensure_eq!(repeated, valid);
        let valid_csv = priced_csv(&fixture, &valid)?;
        let expected_csv = format!(
            "{}123456789012,0.000730,USD,monthly,known\r\n",
            SAVINGS_CSV_HEADER
        );
        ensure_eq!(&valid_csv, &expected_csv);
        let repeated_csv = priced_csv(&fixture, &repeated)?;
        ensure_eq!(&repeated_csv, &valid_csv);

        let mut below_request = valid_request.clone();
        below_request.threshold = 731;
        let below = fixture.assess(&below_request)?;
        assert_unpriced(
            &fixture,
            &below,
            Classification::BelowThreshold { monthly_cost: 730 },
            SavingsOutcome::BelowThreshold,
        )?;

        let recovered = fixture.assess(&valid_request)?;
        ensure_eq!(recovered, valid);
        let recovered_csv = priced_csv(&fixture, &recovered)?;
        ensure_eq!(&recovered_csv, &valid_csv);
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
        let valid = fixture.assess(&valid_request)?;
        assert_priced(&fixture, &valid, 730)?;

        let mut missing_observation_request = valid_request.clone();
        only_mut(&mut missing_observation_request.inputs)?
            .evidence
            .observation_hours = None;
        let missing_observation = fixture.assess(&missing_observation_request)?;
        assert_unpriced(
            &fixture,
            &missing_observation,
            Classification::NotAssessed(NotAssessedReason::MissingObservationHours),
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingObservationHours,
            },
        )?;
        let recovered = fixture.assess(&valid_request)?;
        ensure_eq!(recovered, valid);

        let mut missing_rate_request = valid_request.clone();
        match check {
            CheckId::ExcessReadUnits => {
                missing_rate_request.rates.usd_micros_per_rcu_hour = None;
            }
            CheckId::ExcessWriteUnits => {
                missing_rate_request.rates.usd_micros_per_wcu_hour = None;
            }
        }
        let missing_rate = fixture.assess(&missing_rate_request)?;
        assert_unpriced(
            &fixture,
            &missing_rate,
            Classification::NotAssessed(NotAssessedReason::MissingRate),
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingRate,
            },
        )?;

        let mut wrong_dimension_request = valid_request.clone();
        only_mut(&mut wrong_dimension_request.inputs)?
            .evidence
            .dimension = match dimension {
            CapacityDimension::Read => CapacityDimension::Write,
            CapacityDimension::Write => CapacityDimension::Read,
        };
        let wrong_dimension = fixture.assess(&wrong_dimension_request)?;
        assert_ineligible(&fixture, &wrong_dimension)?;

        let resolved_recovered = fixture.assess(&valid_request)?;
        ensure_eq!(resolved_recovered, valid);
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
        let valid = fixture.assess(&valid_request)?;
        assert_priced(&fixture, &valid, 730)?;

        for (digest, reason) in [
            (None, NotAssessedReason::MissingDeployedIdentity),
            (Some([0xA5; 32]), NotAssessedReason::InvalidBinding),
        ] {
            let mut adverse_request = valid_request.clone();
            only_mut(&mut adverse_request.inputs)?
                .evidence
                .deployed_resource_digest = digest;
            let rejected = fixture.assess(&adverse_request)?;
            assert_unpriced(
                &fixture,
                &rejected,
                Classification::NotAssessed(reason),
                SavingsOutcome::NotPriced { reason },
            )?;
            let recovered = fixture.assess(&valid_request)?;
            ensure_eq!(recovered, valid);
        }
    }
    Ok(())
}

#[test]
fn replacement_finding_remains_assessable_and_projects() -> Result<(), Box<dyn Error>> {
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
        let replacement_reference = EvidenceReference::from_bytes([0xA0; 32]);
        let replacement_period = fixture.input.binding.period + 1;
        let replacement_envelope =
            Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
                context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
                coverage_class: CoverageClass::Fresh,
                reason_code: ReasonCode::None,
                observed_at_ms: OBSERVED_AT_MS + 1,
                confidence_permille: 1000,
                amount_basis: AmountBasis::Gross { usd_micros: 730 },
            })?;
        let replacement_finding =
            Finding::new(&inventory_assessment::evidence::fact::FindingInput {
                rule_id: check.finding_rule_id(),
                rule_version: b"2",
                subject_key: subject.as_bytes(),
                evidence_source: SOURCE,
                evidence_reference: replacement_reference,
                period: replacement_period,
                envelope: replacement_envelope,
            })?;
        let mut replacement_input = fixture.input.clone();
        replacement_input.binding.stable_id = replacement_finding.stable_id();
        replacement_input.binding.evidence_reference = replacement_reference;
        replacement_input.binding.period = replacement_period;
        let replacement_fixture = Fixture {
            resource: fixture.resource.clone(),
            finding: replacement_finding,
            input: replacement_input,
        };
        let findings = [&fixture.finding];
        let replacement_findings = [&replacement_fixture.finding];
        let coverage = [ResourceCoverageEvidence::new(
            &fixture.resource,
            Eligibility::Eligible,
            true,
            SOURCE,
        )];
        let source_links = [(&fixture.resource, SOURCE)];
        let old_section = SectionInput {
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
        let replacement_section = SectionInput {
            id: "dynamodb-public-integration",
            status: SectionStatus::Partial,
            findings: &replacement_findings,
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
            observed_at_ms: OBSERVED_AT_MS + 1,
        };
        let mut builder = ViewBuilder::new();
        builder.add_section(old_section)?;
        builder.replace_section(replacement_section)?;
        let view = builder.finish();
        ensure_eq!(view.historical_sections().len(), 1);

        let assessment = assess_dynamodb(&view, &request(&replacement_fixture, 730));
        assert_priced(&replacement_fixture, &assessment, 730)?;
        let csv = priced_csv_in_view(&view, &replacement_fixture, &assessment)?;
        ensure_eq!(
            csv,
            format!(
                "{}123456789012,0.000730,USD,monthly,known\r\n",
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
        let duplicate = fixture.assess(&duplicate_request)?;
        assert_priced(&fixture, &duplicate, 730)?;

        let mut conflicting_request = request(&fixture, 730);
        conflicting_request.inputs.push(fixture.input.clone());
        get_mut(&mut conflicting_request.inputs, 1)?
            .evidence
            .provisioned_units = Some(2);
        let conflicting = fixture.assess(&conflicting_request)?;
        assert_unpriced(
            &fixture,
            &conflicting,
            Classification::NotAssessed(NotAssessedReason::ConflictingDuplicate),
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::ConflictingDuplicate,
            },
        )?;

        let mut protected_request = request(&fixture, 730);
        only_mut(&mut protected_request.inputs)?.deletion_protected = true;
        let protected = fixture.assess(&protected_request)?;
        assert_ineligible(&fixture, &protected)?;

        let mut retained_request = request(&fixture, 730);
        only_mut(&mut retained_request.inputs)?.point_in_time_recovery_enabled = true;
        let retained = fixture.assess(&retained_request)?;
        assert_ineligible(&fixture, &retained)?;

        let recovered_request = request(&fixture, 730);
        let recovered = fixture.assess(&recovered_request)?;
        assert_priced(&fixture, &recovered, 730)?;
    }
    Ok(())
}
