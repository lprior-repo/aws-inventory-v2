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
    LambdaPolicy, LambdaRequest, NotAssessedReason, ResolvedRate, ResourceKind, SavingsOutcome,
    assess_lambda, current_recommendations, priced_amount_text, region_binding,
    resolve_published_rate, savings_input,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

const SOURCE: &[u8] = b"lambda://provisioned-concurrency";
const SOURCE_TEXT: &str = "lambda://provisioned-concurrency";
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const MEMORY_MIB: i128 = 128;
const MONTHLY_HOURS: i128 = 730;
const RATE_MICROS: i128 = 1_125_000;
const IDLE_DELTA: i128 = 10 * MONTHLY_HOURS * RATE_MICROS;
const EXCESS_DELTA: i128 = 7 * MONTHLY_HOURS * RATE_MICROS;
const IDLE_ID: &str = "wlambda01.idle_provisioned_concurrency";
const EXCESS_ID: &str = "wlambda01.excess_provisioned_concurrency";

const OFFER: &str = r#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"LAMBDA-TEST":{"sku":"LAMBDA-TEST","productFamily":"AWSLambda","attributes":{"regionCode":"us-east-1","memorytype":"128 MB","group":"AWS-Lambda-Provisioned-Concurrency-GB-Second"}}},"terms":{"OnDemand":{"LAMBDA-TEST":{"LAMBDA-ONDEMAND":{"sku":"LAMBDA-TEST","offerTermCode":"LAMBDA-ONDEMAND","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"LAMBDA-ONDEMAND.gb-second":{"rateCode":"LAMBDA-ONDEMAND.gb-second","description":"Lambda GB-second","unit":"GB-Second","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0025"}}}}}}}}}"#;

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
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        CoverageClass::Fresh,
        ReasonCode::None,
        OBSERVED_AT_MS,
        1000,
        AmountBasis::Gross { usd_micros: 1 },
    )?;
    let finding = Finding::new(
        check.finding_rule_id(),
        b"1",
        subject.as_bytes(),
        SOURCE,
        evidence_reference.clone(),
        period,
        envelope,
    )?;
    let (observed_invocations, observed_peak_concurrency) = match check {
        CheckId::IdleProvisionedConcurrency => (0, None),
        CheckId::ExcessProvisionedConcurrency => (120, Some(3)),
    };
    let evidence = LambdaEvidence {
        resource_kind: ResourceKind::LambdaFunction,
        provisioned_concurrency: Some(10),
        lookback_hours: Some(744),
        observed_invocations: Some(observed_invocations),
        observed_peak_concurrency,
        memory_mib: Some(MEMORY_MIB),
        region_digest: Some(region_binding(&region)),
        deployed_resource_digest: Some(*resource.digest().as_bytes()),
        age_days: 14,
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
    let index = ingest_offer_file(Partition::Aws, region.clone(), OFFER.as_bytes())?;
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
        amount.as_deref(),
        "USD",
        BillingPeriod::Monthly,
    )?;
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe = share_view(view, &policy)?;
    let projected = projected.into_iter().collect::<Vec<_>>();
    Ok(encode_savings_csv(view, &safe, &projected)?)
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
            monthly_savings: delta,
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
        priced_csv("8212.50")
    );

    let repeated = assess_lambda(&view, &accepted_request);
    assert_eq!(repeated, accepted);
    assert_eq!(
        project_csv(&view, &repeated, valid.check)?,
        priced_csv("8212.50")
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
        NotAssessedReason::InvalidQuantity,
    );
    assert_unpriced_projection(
        &view,
        &empty_interval_result,
        valid.check,
        NotAssessedReason::InvalidQuantity,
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
        priced_csv("8212.50")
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
        priced_csv("5748.75")
    );

    let repeated = assess_lambda(&view, &accepted_request);
    assert_eq!(repeated, accepted);
    assert_eq!(
        project_csv(&view, &repeated, valid.check)?,
        priced_csv("5748.75")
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
    let missing_lookback = assess_lambda(
        &view,
        &request(vec![missing_lookback], LambdaPolicy::default_policy(), rate),
    );
    assert_not_assessed(
        &missing_lookback,
        valid.check,
        NotAssessedReason::MissingLookbackHours,
    );
    assert_unpriced_projection(
        &view,
        &missing_lookback,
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
        priced_csv("5748.75")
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

fn check_boundaries(
    fixture: Fixture,
    rate: ResolvedRate,
    check: CheckId,
    expected_id: &str,
    delta: i128,
) -> Result<(), Box<dyn Error>> {
    let key = fixture.input.binding.resource.clone();
    let view = view_for(&fixture.finding, &key)?;
    let valid = fixture.input.clone();

    let mut at_policy = LambdaPolicy::default_policy();
    let mut below_policy = LambdaPolicy::default_policy();
    match check {
        CheckId::IdleProvisionedConcurrency => {
            at_policy.idle_threshold = delta;
            below_policy.idle_threshold = delta + 1;
        }
        CheckId::ExcessProvisionedConcurrency => {
            at_policy.excess_threshold = delta;
            below_policy.excess_threshold = delta + 1;
        }
    }
    let at_threshold = assess_lambda(&view, &request(vec![valid.clone()], at_policy, rate));
    assert_priced(
        &at_threshold,
        check,
        expected_id,
        valid.binding.resource.id.as_str(),
        &valid.evidence,
        delta,
    );

    let below_threshold = assess_lambda(&view, &request(vec![valid.clone()], below_policy, rate));
    assert_eq!(below_threshold.items().len(), 1);
    assert_eq!(
        below_threshold.items()[0].classification,
        Classification::BelowThreshold { delta }
    );
    assert!(below_threshold.publication().is_empty());
    assert_eq!(below_threshold.priced_total_monthly_savings(), 0);
    let below_recommendations = current_recommendations(&view, &below_threshold);
    assert_eq!(below_recommendations.len(), 1);
    assert_eq!(
        below_recommendations[0].outcome,
        SavingsOutcome::BelowThreshold
    );
    assert_eq!(priced_amount_text(&below_recommendations[0]), None);
    assert_eq!(
        project_csv(&view, &below_threshold, check)?,
        SAVINGS_CSV_HEADER.to_string()
    );

    let mut at_retention = valid.clone();
    at_retention.evidence.age_days = 7;
    let accepted_at_retention = assess_lambda(
        &view,
        &request(
            vec![at_retention.clone()],
            LambdaPolicy::default_policy(),
            rate,
        ),
    );
    assert_priced(
        &accepted_at_retention,
        check,
        expected_id,
        at_retention.binding.resource.id.as_str(),
        &at_retention.evidence,
        delta,
    );

    let mut fresh = valid.clone();
    fresh.evidence.age_days = 6;
    let retained = assess_lambda(
        &view,
        &request(vec![fresh], LambdaPolicy::default_policy(), rate),
    );
    assert_not_eligible(&view, &retained, check);

    let mut active = valid.clone();
    match check {
        CheckId::IdleProvisionedConcurrency => active.evidence.observed_invocations = Some(1),
        CheckId::ExcessProvisionedConcurrency => active.evidence.observed_invocations = Some(0),
    }
    let counterexample = assess_lambda(
        &view,
        &request(vec![active], LambdaPolicy::default_policy(), rate),
    );
    assert_not_eligible(&view, &counterexample, check);
    Ok(())
}

#[test]
fn idle_threshold_retention_and_counterexample_boundaries() -> Result<(), Box<dyn Error>> {
    let fixture = fixture(
        CheckId::IdleProvisionedConcurrency,
        "fn-idle-boundary",
        51,
        51,
    )?;
    let (rate, _) = rates()?;
    check_boundaries(
        fixture,
        rate,
        CheckId::IdleProvisionedConcurrency,
        IDLE_ID,
        IDLE_DELTA,
    )
}

#[test]
fn excess_threshold_retention_and_counterexample_boundaries() -> Result<(), Box<dyn Error>> {
    let fixture = fixture(
        CheckId::ExcessProvisionedConcurrency,
        "fn-excess-boundary",
        52,
        52,
    )?;
    let (rate, _) = rates()?;
    check_boundaries(
        fixture,
        rate,
        CheckId::ExcessProvisionedConcurrency,
        EXCESS_ID,
        EXCESS_DELTA,
    )
}
