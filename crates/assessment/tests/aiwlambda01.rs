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
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p02::{PriceInstant, ingest_offer_file};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wlambda01::{
    CheckId, Classification, LambdaAssessment, LambdaBinding, LambdaEvidence, LambdaInput,
    LambdaPolicy, LambdaRequest, NotAssessedReason, ResolvedRate, ResourceKind,
    SavingsInputOptions, SavingsOutcome, assess_lambda, current_recommendations,
    priced_amount_text, region_binding, resolve_published_rate, savings_input,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

const SOURCE: &[u8] = b"lambda://provisioned-concurrency";
const SOURCE_TEXT: &str = "lambda://provisioned-concurrency";
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const MEMORY_MIB: i128 = 128;
const MONTHLY_HOURS: i128 = 720;
const RATE_MICROS: i128 = 2_500;
const GB_SECONDS_PER_CONCURRENCY_HOUR: i128 = 450;
const IDLE_DELTA: i128 = 10 * MONTHLY_HOURS * GB_SECONDS_PER_CONCURRENCY_HOUR * RATE_MICROS;
const EXCESS_DELTA: i128 = 2 * MONTHLY_HOURS * GB_SECONDS_PER_CONCURRENCY_HOUR * RATE_MICROS;
const IDLE_ID: &str = "lambda.idle_provisioned_concurrency";
const EXCESS_ID: &str = "lambda.excess_provisioned_concurrency";

struct Fixture {
    input: LambdaInput,
    finding: Finding,
}

fn fixture(
    check: CheckId,
    subject: &str,
    evidence_byte: u8,
    period: u64,
) -> Result<Fixture, Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let resource = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: region.clone(),
        kind: Kind::parse("AWS::Lambda::Function")?,
        id: ResourceId::parse(subject)?,
    };
    let evidence_reference = EvidenceReference::from_bytes([evidence_byte; 32]);
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    })?;
    let finding = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: check.finding_rule_id(),
        rule_version: b"1",
        subject_key: subject.as_bytes(),
        evidence_source: SOURCE,
        evidence_reference: evidence_reference.clone(),
        period,
        envelope,
    })?;
    let (observed_invocations, observed_peak_concurrency) = match check {
        CheckId::IdleProvisionedConcurrency => (0, None),
        CheckId::ExcessProvisionedConcurrency => (120, Some(8)),
    };
    let evidence = LambdaEvidence {
        resource_kind: ResourceKind::LambdaFunction,
        provisioned_concurrency: Some(10),
        required_floor_excluded: Some(false),
        lookback_hours: Some(720),
        observed_invocations: Some(observed_invocations),
        observed_peak_concurrency,
        memory_mib: Some(MEMORY_MIB),
        metered_gb_seconds: Some(match check {
            CheckId::IdleProvisionedConcurrency => {
                10 * MONTHLY_HOURS * GB_SECONDS_PER_CONCURRENCY_HOUR
            }
            CheckId::ExcessProvisionedConcurrency => {
                2 * MONTHLY_HOURS * GB_SECONDS_PER_CONCURRENCY_HOUR
            }
        }),
        region_digest: Some(region_binding(&region)),
        deployed_resource_digest: Some(*resource.digest().as_bytes()),
    };
    let binding = LambdaBinding {
        resource: resource.clone(),
        source: SOURCE_TEXT.to_string(),
        stable_id: finding.stable_id(),
        evidence_reference,
        period,
    };
    Ok(Fixture {
        input: LambdaInput {
            binding,
            check,
            evidence,
        },
        finding,
    })
}

fn view_for_overlapping_findings<'a>(
    findings: &'a [&'a Finding],
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let source_links = [(key, SOURCE)];
    let finding_resources: Vec<_> = findings
        .iter()
        .map(|finding| FindingResourceBinding::new(finding, key))
        .collect();
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "lambda-waste",
            status: SectionStatus::Complete,
            findings,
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
        },
        &finding_resources,
    )?;
    Ok(builder.finish())
}

fn view_for<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let source_links = [(key, SOURCE)];
    let finding_resources = [FindingResourceBinding::new(finding, key)];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "lambda-waste",
            status: SectionStatus::Complete,
            findings: &[finding],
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
        },
        &finding_resources,
    )?;
    Ok(builder.finish())
}

fn rates() -> Result<(ResolvedRate, ResolvedRate), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let offer = serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T00:00:00Z",
        "products": {
            "LAMBDA-TEST": {
                "sku": "LAMBDA-TEST",
                "productFamily": "AWSLambda",
                "attributes": {
                    "regionCode": region.as_str(),
                    "memorytype": "128 MB",
                    "group": "AWS-Lambda-Provisioned-Concurrency-GB-Second",
                },
            },
        },
        "terms": {
            "OnDemand": {
                "LAMBDA-TEST": {
                    "LAMBDA-TEST.LAMBDA-ONDEMAND": {
                        "sku": "LAMBDA-TEST",
                        "offerTermCode": "LAMBDA-ONDEMAND",
                        "effectiveDate": "2026-01-01T00:00:00Z",
                        "termAttributes": {},
                        "priceDimensions": {
                            "LAMBDA-TEST.LAMBDA-ONDEMAND.GB-Second": {
                                "rateCode": "LAMBDA-TEST.LAMBDA-ONDEMAND.GB-Second",
                                "description": "Lambda GB-second",
                                "unit": "GB-Second",
                                "beginRange": "0",
                                "endRange": "Inf",
                                "appliesTo": [],
                                "pricePerUnit": {"USD": "0.0025"},
                            },
                        },
                    },
                },
            },
        },
    });
    let resolved_offer = serde_json::to_vec(&offer)?;
    let index = ingest_offer_file(Partition::Aws, region.clone(), &resolved_offer)?;
    let resolved = resolve_published_rate(
        &index,
        Partition::Aws,
        &region,
        PriceInstant::parse("2026-03-01T00:00:00Z")?,
        Some(MEMORY_MIB),
    );
    let unpriced = resolve_published_rate(
        &index,
        Partition::Aws,
        &region,
        PriceInstant::parse("2025-12-31T00:00:00Z")?,
        Some(MEMORY_MIB),
    );
    Ok((resolved, unpriced))
}

fn request(inputs: Vec<LambdaInput>, policy: LambdaPolicy, rate: ResolvedRate) -> LambdaRequest {
    LambdaRequest {
        inputs,
        policy,
        rate,
    }
}

fn project_csv(
    view: &AssessmentView<'_>,
    assessment: &LambdaAssessment,
    check: CheckId,
) -> Result<String, Box<dyn Error>> {
    let recommendations = current_recommendations(view, assessment);
    let recommendation = recommendations
        .iter()
        .find(|candidate| candidate.check == check)
        .ok_or("missing current Lambda recommendation")?;
    let amount = priced_amount_text(recommendation);
    let projected = savings_input(
        view,
        assessment,
        recommendation,
        &SavingsInputOptions {
            amount: amount.as_deref(),
            currency: "USD",
            billing_period: BillingPeriod::Monthly,
        },
    )?;
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe = share_view(view, &policy)?;
    let projected_iter = projected.into_iter().collect::<Vec<_>>();
    Ok(encode_savings_csv(view, &safe, &projected_iter)?)
}

fn priced_csv(amount: &str) -> String {
    format!("{SAVINGS_CSV_HEADER}123456789012,{amount},USD,monthly,known\r\n")
}

fn assert_priced(
    assessment: &LambdaAssessment,
    check: CheckId,
    expected_id: &str,
    subject: &str,
    evidence: &LambdaEvidence,
    delta: i128,
) {
    assert_eq!(assessment.items().len(), 1);
    let item = &assessment.items()[0];
    assert_eq!(item.check, check);
    assert_eq!(item.check.as_str(), expected_id);
    assert_eq!(item.check.finding_rule_id(), expected_id.as_bytes());
    assert_eq!(item.binding.resource.id.as_str(), subject);
    assert_eq!(
        item.evidence.deployed_resource_digest,
        Some(*item.binding.resource.digest().as_bytes())
    );
    assert_eq!(&item.evidence, evidence);
    assert_eq!(
        item.classification,
        Classification::Priced {
            monthly_savings: delta
        }
    );
    assert_eq!(assessment.publication().len(), 1);
    assert_eq!(assessment.priced_total_monthly_savings(), delta);
}

fn assert_not_assessed(assessment: &LambdaAssessment, check: CheckId, reason: NotAssessedReason) {
    assert_eq!(assessment.items().len(), 1);
    assert_eq!(assessment.items()[0].check, check);
    assert_eq!(
        assessment.items()[0].classification,
        Classification::NotAssessed(reason)
    );
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
}

fn assert_unpriced_projection(
    view: &AssessmentView<'_>,
    assessment: &LambdaAssessment,
    check: CheckId,
    reason: NotAssessedReason,
) -> Result<(), Box<dyn Error>> {
    let recommendations = current_recommendations(view, assessment);
    assert_eq!(recommendations.len(), 1);
    assert!(matches!(
        recommendations[0].outcome,
        SavingsOutcome::NotPriced {
            reason: actual,
        } if actual == reason
    ));
    assert_eq!(priced_amount_text(&recommendations[0]), None);
    assert_eq!(
        project_csv(view, assessment, check)?,
        SAVINGS_CSV_HEADER.to_string()
    );
    Ok(())
}

fn assert_not_eligible(view: &AssessmentView<'_>, assessment: &LambdaAssessment, check: CheckId) {
    assert_eq!(assessment.items().len(), 1);
    assert_eq!(assessment.items()[0].check, check);
    assert_eq!(
        assessment.items()[0].classification,
        Classification::NotEligible
    );
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
    assert!(current_recommendations(view, assessment).is_empty());
}

#[test]
fn idle_public_consumer_repeats_and_recovers_after_missing_interval() -> Result<(), Box<dyn Error>>
{
    let fixture = fixture(
        CheckId::IdleProvisionedConcurrency,
        "fn-public-idle",
        41,
        41,
    )?;
    let key = fixture.input.binding.resource.clone();
    let view = view_for(&fixture.finding, &key)?;
    let (rate, unpriced) = rates()?;
    let valid = fixture.input.clone();
    let accepted_request = request(vec![valid.clone()], LambdaPolicy::default_policy(), rate);
    let accepted = assess_lambda(&view, &accepted_request);
    assert_priced(
        &accepted,
        CheckId::IdleProvisionedConcurrency,
        IDLE_ID,
        "fn-public-idle",
        &valid.evidence,
        IDLE_DELTA,
    );
    assert_eq!(
        project_csv(&view, &accepted, valid.check)?,
        priced_csv("8100.00")
    );

    let repeated = assess_lambda(&view, &accepted_request);
    assert_eq!(repeated, accepted);
    assert_eq!(
        project_csv(&view, &repeated, valid.check)?,
        priced_csv("8100.00")
    );

    let mut empty_interval = valid.clone();
    empty_interval.evidence.lookback_hours = Some(0);
    let empty_interval_result = assess_lambda(
        &view,
        &request(vec![empty_interval], LambdaPolicy::default_policy(), rate),
    );
    assert_not_assessed(
        &empty_interval_result,
        valid.check,
        NotAssessedReason::IncompleteScope,
    );
    assert_unpriced_projection(
        &view,
        &empty_interval_result,
        valid.check,
        NotAssessedReason::IncompleteScope,
    )?;

    let mut adverse = valid.clone();
    adverse.evidence.lookback_hours = None;
    let rejected = assess_lambda(
        &view,
        &request(vec![adverse.clone()], LambdaPolicy::default_policy(), rate),
    );
    assert_not_assessed(
        &rejected,
        valid.check,
        NotAssessedReason::MissingLookbackHours,
    );
    assert_unpriced_projection(
        &view,
        &rejected,
        valid.check,
        NotAssessedReason::MissingLookbackHours,
    )?;

    let mixed = assess_lambda(
        &view,
        &request(
            vec![valid.clone(), adverse],
            LambdaPolicy::default_policy(),
            rate,
        ),
    );
    assert_not_assessed(&mixed, valid.check, NotAssessedReason::ConflictingEvidence);

    let recovered = assess_lambda(&view, &accepted_request);
    assert_eq!(recovered, accepted);
    assert_eq!(
        project_csv(&view, &recovered, valid.check)?,
        priced_csv("8100.00")
    );

    let duplicate = assess_lambda(
        &view,
        &request(
            vec![valid.clone(), valid.clone()],
            LambdaPolicy::default_policy(),
            rate,
        ),
    );
    assert_eq!(duplicate, accepted);

    let unresolved = assess_lambda(
        &view,
        &request(
            vec![valid.clone()],
            LambdaPolicy::default_policy(),
            unpriced,
        ),
    );
    assert_not_assessed(&unresolved, valid.check, NotAssessedReason::InvalidRate);
    assert_unpriced_projection(
        &view,
        &unresolved,
        valid.check,
        NotAssessedReason::InvalidRate,
    )?;
    Ok(())
}

#[test]
fn excess_public_consumer_repeats_and_recovers_after_missing_peak() -> Result<(), Box<dyn Error>> {
    let fixture = fixture(
        CheckId::ExcessProvisionedConcurrency,
        "fn-public-excess",
        42,
        42,
    )?;
    let key = fixture.input.binding.resource.clone();
    let view = view_for(&fixture.finding, &key)?;
    let (rate, unpriced) = rates()?;
    let valid = fixture.input.clone();
    let accepted_request = request(vec![valid.clone()], LambdaPolicy::default_policy(), rate);
    let accepted = assess_lambda(&view, &accepted_request);
    assert_priced(
        &accepted,
        CheckId::ExcessProvisionedConcurrency,
        EXCESS_ID,
        "fn-public-excess",
        &valid.evidence,
        EXCESS_DELTA,
    );
    assert_eq!(
        project_csv(&view, &accepted, valid.check)?,
        priced_csv("1620.00")
    );

    let repeated = assess_lambda(&view, &accepted_request);
    assert_eq!(repeated, accepted);
    assert_eq!(
        project_csv(&view, &repeated, valid.check)?,
        priced_csv("1620.00")
    );

    let mut adverse = valid.clone();
    adverse.evidence.observed_peak_concurrency = None;
    let rejected = assess_lambda(
        &view,
        &request(vec![adverse.clone()], LambdaPolicy::default_policy(), rate),
    );
    assert_not_assessed(
        &rejected,
        valid.check,
        NotAssessedReason::MissingPeakObservation,
    );
    assert_unpriced_projection(
        &view,
        &rejected,
        valid.check,
        NotAssessedReason::MissingPeakObservation,
    )?;
    let mut missing_lookback = valid.clone();
    missing_lookback.evidence.lookback_hours = None;
    let inner_missing_lookback = assess_lambda(
        &view,
        &request(vec![missing_lookback], LambdaPolicy::default_policy(), rate),
    );
    assert_not_assessed(
        &inner_missing_lookback,
        valid.check,
        NotAssessedReason::MissingLookbackHours,
    );
    assert_unpriced_projection(
        &view,
        &inner_missing_lookback,
        valid.check,
        NotAssessedReason::MissingLookbackHours,
    )?;

    let mixed = assess_lambda(
        &view,
        &request(
            vec![valid.clone(), adverse],
            LambdaPolicy::default_policy(),
            rate,
        ),
    );
    assert_not_assessed(&mixed, valid.check, NotAssessedReason::ConflictingEvidence);

    let recovered = assess_lambda(&view, &accepted_request);
    assert_eq!(recovered, accepted);
    assert_eq!(
        project_csv(&view, &recovered, valid.check)?,
        priced_csv("1620.00")
    );

    let duplicate = assess_lambda(
        &view,
        &request(
            vec![valid.clone(), valid.clone()],
            LambdaPolicy::default_policy(),
            rate,
        ),
    );
    assert_eq!(duplicate, accepted);

    let unresolved = assess_lambda(
        &view,
        &request(
            vec![valid.clone()],
            LambdaPolicy::default_policy(),
            unpriced,
        ),
    );
    assert_not_assessed(&unresolved, valid.check, NotAssessedReason::InvalidRate);
    assert_unpriced_projection(
        &view,
        &unresolved,
        valid.check,
        NotAssessedReason::InvalidRate,
    )?;
    Ok(())
}

#[test]
fn same_function_idle_and_excess_findings_publish_one_saving() -> Result<(), Box<dyn Error>> {
    let idle = fixture(CheckId::IdleProvisionedConcurrency, "fn-overlap", 51, 51)?;
    let excess = fixture(CheckId::ExcessProvisionedConcurrency, "fn-overlap", 52, 52)?;
    let findings = [&idle.finding, &excess.finding];
    let key = idle.input.binding.resource.clone();
    let view = view_for_overlapping_findings(&findings, &key)?;
    let (rate, _) = rates()?;
    let assessment = assess_lambda(
        &view,
        &request(
            vec![idle.input.clone(), excess.input.clone()],
            LambdaPolicy::default_policy(),
            rate,
        ),
    );

    assert_eq!(assessment.items().len(), 2);
    assert_eq!(
        assessment.items()[0].classification,
        Classification::Priced {
            monthly_savings: IDLE_DELTA,
        }
    );
    assert_eq!(
        assessment.items()[1].classification,
        Classification::FindingWithoutSavings
    );
    assert_eq!(assessment.publication().len(), 1);
    assert_eq!(assessment.priced_total_monthly_savings(), IDLE_DELTA);
    let recommendations = current_recommendations(&view, &assessment);
    assert_eq!(recommendations.len(), 2);
    let excess_recommendation = recommendations
        .iter()
        .find(|recommendation| recommendation.check == CheckId::ExcessProvisionedConcurrency)
        .expect("excess finding remains reportable");
    assert_eq!(
        excess_recommendation.outcome,
        SavingsOutcome::FindingWithoutSavings
    );
    assert_eq!(priced_amount_text(excess_recommendation), None);
    assert_eq!(
        project_csv(&view, &assessment, CheckId::ExcessProvisionedConcurrency)?,
        SAVINGS_CSV_HEADER
    );
    Ok(())
}

#[test]
fn idle_requires_complete_coverage_and_excludes_required_capacity() -> Result<(), Box<dyn Error>> {
    let fixture = fixture(
        CheckId::IdleProvisionedConcurrency,
        "fn-idle-boundary",
        51,
        51,
    )?;
    let key = fixture.input.binding.resource.clone();
    let view = view_for(&fixture.finding, &key)?;
    let (rate, _) = rates()?;
    let valid = fixture.input.clone();

    let accepted = assess_lambda(
        &view,
        &request(vec![valid.clone()], LambdaPolicy::default_policy(), rate),
    );
    assert_priced(
        &accepted,
        CheckId::IdleProvisionedConcurrency,
        IDLE_ID,
        "fn-idle-boundary",
        &valid.evidence,
        IDLE_DELTA,
    );

    let mut incomplete = valid.clone();
    incomplete.evidence.lookback_hours = Some(719);
    let inner_incomplete = assess_lambda(
        &view,
        &request(vec![incomplete], LambdaPolicy::default_policy(), rate),
    );
    assert_not_assessed(
        &inner_incomplete,
        CheckId::IdleProvisionedConcurrency,
        NotAssessedReason::IncompleteScope,
    );

    let mut required = valid.clone();
    required.evidence.required_floor_excluded = Some(true);
    let inner_required = assess_lambda(
        &view,
        &request(vec![required], LambdaPolicy::default_policy(), rate),
    );
    assert_not_eligible(&view, &inner_required, CheckId::IdleProvisionedConcurrency);

    let mut active = valid.clone();
    active.evidence.observed_invocations = Some(1);
    let inner_active = assess_lambda(
        &view,
        &request(vec![active], LambdaPolicy::default_policy(), rate),
    );
    assert_not_eligible(&view, &inner_active, CheckId::IdleProvisionedConcurrency);
    Ok(())
}

#[test]
fn excess_uses_peak_spare_and_ignores_invocation_observations() -> Result<(), Box<dyn Error>> {
    let fixture = fixture(
        CheckId::ExcessProvisionedConcurrency,
        "fn-excess-boundary",
        52,
        52,
    )?;
    let key = fixture.input.binding.resource.clone();
    let view = view_for(&fixture.finding, &key)?;
    let (rate, _) = rates()?;
    let mut valid = fixture.input.clone();
    valid.evidence.provisioned_concurrency = Some(10);
    valid.evidence.observed_peak_concurrency = Some(8);
    valid.evidence.metered_gb_seconds = Some(2 * MONTHLY_HOURS * GB_SECONDS_PER_CONCURRENCY_HOUR);
    valid.evidence.observed_invocations = None;

    let accepted = assess_lambda(
        &view,
        &request(vec![valid.clone()], LambdaPolicy::default_policy(), rate),
    );
    let expected = 2 * MONTHLY_HOURS * GB_SECONDS_PER_CONCURRENCY_HOUR * RATE_MICROS;
    assert_priced(
        &accepted,
        CheckId::ExcessProvisionedConcurrency,
        EXCESS_ID,
        "fn-excess-boundary",
        &valid.evidence,
        expected,
    );

    let mut near_miss = valid.clone();
    near_miss.evidence.observed_peak_concurrency = Some(9);
    near_miss.evidence.metered_gb_seconds = Some(MONTHLY_HOURS * GB_SECONDS_PER_CONCURRENCY_HOUR);
    let inner_near_miss = assess_lambda(
        &view,
        &request(vec![near_miss], LambdaPolicy::default_policy(), rate),
    );
    assert_not_eligible(
        &view,
        &inner_near_miss,
        CheckId::ExcessProvisionedConcurrency,
    );

    let mut missing_peak = valid.clone();
    missing_peak.evidence.observed_peak_concurrency = None;
    let inner_missing_peak = assess_lambda(
        &view,
        &request(vec![missing_peak], LambdaPolicy::default_policy(), rate),
    );
    assert_not_assessed(
        &inner_missing_peak,
        CheckId::ExcessProvisionedConcurrency,
        NotAssessedReason::MissingPeakObservation,
    );

    let mut required = valid.clone();
    required.evidence.required_floor_excluded = Some(true);
    let inner_required = assess_lambda(
        &view,
        &request(vec![required], LambdaPolicy::default_policy(), rate),
    );
    assert_not_eligible(
        &view,
        &inner_required,
        CheckId::ExcessProvisionedConcurrency,
    );
    Ok(())
}
