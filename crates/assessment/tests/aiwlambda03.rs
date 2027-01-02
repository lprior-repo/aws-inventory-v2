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
use inventory_assessment::prices::{
    p01::Currency,
    p02::{PriceIndex, PriceInstant, ingest_offer_file},
    rate::RateQuery,
};
use inventory_assessment::report::csv::savings::{BillingPeriod, SAVINGS_CSV_HEADER};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wlambda03::{
    CheckId, Classification, DependencyScope, LambdaAssessment, LambdaBinding, LambdaInput,
    LambdaKind, LambdaObservation, LambdaRates, LambdaResult, NotAssessedReason, assess_lambda,
    priced_amount_text, recommendations, savings_csv, select_priced,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use serde_json::{Map, json};

const REGION: &str = "us-east-1";
const SOURCE: &str = "cur://lambda";
const PERIOD: u64 = 17;
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const LOOKBACK_SECONDS: i128 = 2_592_000;
const SKU: &str = "PMC9N5C923BP22G8";
const DIMENSION: &str = "PMC9N5C923BP22G8.JRTCKXETXF.SharedRate";
const DIMENSIONS: [(&str, &str); 3] = [
    ("location", "US East (N. Virginia)"),
    ("regionCode", REGION),
    ("servicecode", "AWSLambda"),
];

struct BoundFixture {
    resource: ResourceKey,
    finding: Finding,
    input: LambdaInput,
}

fn scope(check: CheckId) -> DependencyScope {
    match check {
        CheckId::LowMeasuredMemory => DependencyScope::MemoryGbSecond,
        CheckId::OverallocatedEphemeralStorage => DependencyScope::EphemeralStorageGbSecond,
    }
}

fn subject(check: CheckId) -> &'static str {
    match check {
        CheckId::LowMeasuredMemory => "lambda-memory-integration",
        CheckId::OverallocatedEphemeralStorage => "lambda-storage-integration",
    }
}

fn evidence_reference(check: CheckId) -> EvidenceReference {
    let byte = match check {
        CheckId::LowMeasuredMemory => 41,
        CheckId::OverallocatedEphemeralStorage => 42,
    };
    EvidenceReference::from_bytes([byte; 32])
}

fn quote_index(check: CheckId) -> Result<PriceIndex, Box<dyn Error>> {
    let description = quote_description(check);
    let mut attributes = Map::new();
    attributes.insert("location".into(), json!("US East (N. Virginia)"));
    attributes.insert("regionCode".into(), json!(REGION));
    attributes.insert("servicecode".into(), json!("AWSLambda"));
    let dimension = format!("{SKU}.JRTCKXETXF.SharedRate");
    let bytes = serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T00:00:00Z",
        "products": {(SKU): {"sku": SKU, "attributes": attributes}},
        "terms": {"OnDemand": {(SKU): {
            (format!("{SKU}.JRTCKXETXF")): {
                "sku": SKU,
                "offerTermCode": "JRTCKXETXF",
                "effectiveDate": "2026-01-01T00:00:00Z",
                    "termAttributes": {"operation": "", "purchaseOption": "Standard"},
                    "priceDimensions": {(dimension.clone()): {
                    "rateCode": dimension,
                    "description": description,
                    "unit": "Lambda-GB-Second",
                    "beginRange": "0",
                    "endRange": "Inf",
                    "appliesTo": [],
                    "pricePerUnit": {"USD": "0.0000010000"}
                }}
            }
        }}}
    }))?;
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION)?,
        &bytes,
    )?)
}

fn resolved_rates(check: CheckId) -> Result<LambdaRates, Box<dyn Error>> {
    let region = Region::parse(REGION)?;
    let query = RateQuery {
        region: &region,
        sku: SKU,
        dimensions: &DIMENSIONS,
        term_type: "OnDemand",
        dimension_code: DIMENSION,
        currency: Currency::USD,
        at: PriceInstant::parse("2026-03-01T00:00:00Z")?,
        tier: 0,
    };
    Ok(LambdaRates::resolve(&quote_index(check)?, check, query))
}

fn deployed_evidence(check: CheckId) -> (i128, i128, i128, i128) {
    match check {
        CheckId::LowMeasuredMemory => (4, 1, 8, 4),
        CheckId::OverallocatedEphemeralStorage => (4, 4, 10_240, 2_560),
    }
}

fn quote_description(check: CheckId) -> &'static str {
    match check {
        CheckId::LowMeasuredMemory => "AWS Lambda compute GB-second",
        CheckId::OverallocatedEphemeralStorage => "AWS Lambda ephemeral storage GB-second",
    }
}

fn deployed_input(subject: &str, check: CheckId) -> Result<LambdaInput, Box<dyn Error>> {
    let (allocated_memory, measured_memory, allocated_storage, measured_storage) =
        deployed_evidence(check);
    Ok(LambdaInput {
        subject: subject.to_owned(),
        binding: None,
        check,
        kind: LambdaKind::Function,
        evidence: LambdaObservation {
            allocated_memory_mb: Some(allocated_memory),
            measured_memory_mb: Some(measured_memory),
            allocated_storage_mb: Some(allocated_storage),
            measured_storage_mb: Some(measured_storage),
            billed_gb_seconds: Some(200),
            observation_seconds: Some(LOOKBACK_SECONDS),
            expected_metric_samples: Some(720),
            observed_metric_samples: Some(720),
        },
        rates: resolved_rates(check)?,
        dependency_scope: Some(scope(check)),
        retained: false,
        protected: false,
    })
}

fn set_dimensions(input: &mut LambdaInput, allocated: i128, measured: i128) {
    match input.check {
        CheckId::LowMeasuredMemory => {
            input.evidence.allocated_memory_mb = Some(allocated);
            input.evidence.measured_memory_mb = Some(measured);
        }
        CheckId::OverallocatedEphemeralStorage => {
            input.evidence.allocated_storage_mb = Some(allocated);
            input.evidence.measured_storage_mb = Some(measured);
        }
    }
}

fn clear_allocated(input: &mut LambdaInput) {
    match input.check {
        CheckId::LowMeasuredMemory => input.evidence.allocated_memory_mb = None,
        CheckId::OverallocatedEphemeralStorage => input.evidence.allocated_storage_mb = None,
    }
}

fn set_equal_allocation(input: &mut LambdaInput) -> Result<(), Box<dyn Error>> {
    let allocated = match input.check {
        CheckId::LowMeasuredMemory => input.evidence.allocated_memory_mb,
        CheckId::OverallocatedEphemeralStorage => input.evidence.allocated_storage_mb,
    }
    .ok_or("allocated observation is required for equal allocation")?;
    match input.check {
        CheckId::LowMeasuredMemory => input.evidence.measured_memory_mb = Some(allocated),
        CheckId::OverallocatedEphemeralStorage => {
            input.evidence.measured_storage_mb = Some(allocated);
        }
    }
    Ok(())
}

fn sole(assessment: &LambdaAssessment) -> Result<&LambdaResult, Box<dyn Error>> {
    match assessment.items() {
        [result] => Ok(result),
        _ => Err("expected exactly one Lambda result".into()),
    }
}

fn resource_key(account: &str, subject: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(REGION)?,
        kind: Kind::parse("AWS::Lambda::Function")?,
        id: ResourceId::parse(subject)?,
    })
}

fn finding_in_scope(
    check: CheckId,
    subject: &str,
    account: &str,
    reference: EvidenceReference,
) -> Result<Finding, Box<dyn Error>> {
    let scope = format!("aws/{account}");
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 150 },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: check.as_str().as_bytes(),
            rule_version: b"1",
            subject_key: subject.as_bytes(),
            evidence_source: SOURCE.as_bytes(),
            evidence_reference: reference,
            period: PERIOD,
            envelope,
        },
    )?)
}

fn bound_fixture(check: CheckId) -> Result<BoundFixture, Box<dyn Error>> {
    bound_fixture_in_account(check, "123456789012", evidence_reference(check))
}

fn bound_fixture_in_account(
    check: CheckId,
    account: &str,
    reference: EvidenceReference,
) -> Result<BoundFixture, Box<dyn Error>> {
    bound_fixture_for_subject(check, subject(check), account, reference)
}

fn bound_fixture_for_subject(
    check: CheckId,
    subject: &str,
    account: &str,
    reference: EvidenceReference,
) -> Result<BoundFixture, Box<dyn Error>> {
    let resource = resource_key(account, subject)?;
    let finding = finding_in_scope(check, subject, account, reference)?;
    let mut input = deployed_input(subject, check)?;
    input.binding = Some(LambdaBinding {
        resource: resource.clone(),
        source: SOURCE.to_owned(),
        stable_id: finding.stable_id(),
        evidence_reference: reference,
        period: PERIOD,
    });
    Ok(BoundFixture {
        resource,
        finding,
        input,
    })
}

fn view_for<'a>(fixture: &'a BoundFixture) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let findings = [&fixture.finding];
    let coverage = [ResourceCoverageEvidence::new(
        &fixture.resource,
        Eligibility::Eligible,
        true,
        SOURCE.as_bytes(),
    )];
    let source_links = [(&fixture.resource, SOURCE.as_bytes())];
    let finding_resources = [FindingResourceBinding::new(
        &fixture.finding,
        &fixture.resource,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "lambda-waste",
            status: SectionStatus::Complete,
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
        },
        &finding_resources,
    )?;
    Ok(builder.finish())
}

fn scoped_view_for<'a>(
    first: &'a BoundFixture,
    second: &'a BoundFixture,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let findings = [&first.finding, &second.finding];
    let coverage = [
        ResourceCoverageEvidence::new(
            &first.resource,
            Eligibility::Eligible,
            true,
            SOURCE.as_bytes(),
        ),
        ResourceCoverageEvidence::new(
            &second.resource,
            Eligibility::Eligible,
            true,
            SOURCE.as_bytes(),
        ),
    ];
    let source_links = [
        (&first.resource, SOURCE.as_bytes()),
        (&second.resource, SOURCE.as_bytes()),
    ];
    let finding_resources = [
        FindingResourceBinding::new(&first.finding, &first.resource),
        FindingResourceBinding::new(&second.finding, &second.resource),
    ];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "lambda-waste-scoped",
            status: SectionStatus::Complete,
            findings: &findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: 2,
                observed: 2,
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

fn safe_report<'view, 'data>(
    view: &'view AssessmentView<'data>,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

#[test]
fn lambda_check_sources_and_units_are_stable() {
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        assert_eq!(
            check.source_unit(),
            (
                "cloudwatch:Lambda+Lambda:GetFunctionConfiguration",
                "GB-second"
            )
        );
    }
}

#[test]
fn public_threshold_results_are_isolated_by_lambda_check() -> Result<(), Box<dyn Error>> {
    let check = CheckId::OverallocatedEphemeralStorage;
    for (measured, expected) in [
        (
            2_560,
            Classification::Priced {
                monthly_savings: 150,
            },
        ),
        (2_561, Classification::NotEligible),
    ] {
        let mut input = deployed_input(subject(check), check)?;
        set_dimensions(&mut input, 10_240, measured);
        let assessment = assess_lambda([input]);
        let result = sole(&assessment)?;
        assert_eq!(result.input().check, check);
        assert_eq!(result.classification(), expected);
        assert_eq!(result.input().evidence.allocated_storage_mb, Some(10_240));
        assert_eq!(result.input().evidence.measured_storage_mb, Some(measured));
        assert_eq!(
            result.input().evidence.observation_seconds,
            Some(LOOKBACK_SECONDS)
        );
        assert_eq!(result.input().dependency_scope, Some(scope(check)));
        assert_eq!(result.monthly_savings(), expected.monthly_savings());
        let publication_count = usize::from(matches!(expected, Classification::Priced { .. }));
        assert_eq!(assessment.publication().count(), publication_count);
        assert_eq!(assessment.recommendations().count(), publication_count);
    }

    let memory = deployed_input(
        subject(CheckId::LowMeasuredMemory),
        CheckId::LowMeasuredMemory,
    )?;
    let memory_assessment = assess_lambda([memory]);
    let memory_result = sole(&memory_assessment)?;
    assert_eq!(
        memory_result.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote)
    );
    assert_eq!(memory_result.monthly_savings(), None);
    assert_eq!(memory_assessment.publication().count(), 0);
    assert_eq!(memory_assessment.recommendations().count(), 1);

    let mut unpriced = deployed_input(subject(check), check)?;
    unpriced.rates = LambdaRates::unpriced();
    let assessment = assess_lambda([unpriced]);
    let result = sole(&assessment)?;
    assert_eq!(
        result.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(result.monthly_savings(), None);
    assert_eq!(assessment.publication().count(), 0);
    assert_eq!(assessment.recommendations().count(), 1);
    Ok(())
}

#[test]
fn public_bound_consumer_rejects_missing_metric_samples() -> Result<(), Box<dyn Error>> {
    let check = CheckId::OverallocatedEphemeralStorage;
    let fixture = bound_fixture(check)?;
    let view = view_for(&fixture)?;
    let safe = safe_report(&view)?;
    let mut gapped = fixture.input.clone();
    gapped.evidence.observed_metric_samples = Some(719);
    let assessment = assess_lambda([gapped]);
    assert_eq!(
        assessment.items()[0].classification(),
        Classification::NotAssessed(NotAssessedReason::IncompleteMetricCoverage)
    );
    assert_eq!(assessment.publication().count(), 0);
    assert!(recommendations(&view, &assessment).is_empty());
    assert_eq!(
        savings_csv(&view, &safe, &assessment, "USD", BillingPeriod::Monthly)?,
        SAVINGS_CSV_HEADER
    );
    Ok(())
}

#[test]
fn public_bound_consumer_rejects_equal_but_insufficient_metric_samples()
-> Result<(), Box<dyn Error>> {
    let check = CheckId::OverallocatedEphemeralStorage;
    let fixture = bound_fixture(check)?;
    let view = view_for(&fixture)?;
    let safe = safe_report(&view)?;
    let mut equal_insufficient = fixture.input.clone();
    equal_insufficient.evidence.expected_metric_samples = Some(1);
    equal_insufficient.evidence.observed_metric_samples = Some(1);
    let assessment = assess_lambda([equal_insufficient]);
    assert_eq!(
        assessment.items()[0].classification(),
        Classification::NotAssessed(NotAssessedReason::IncompleteMetricCoverage)
    );
    assert_eq!(assessment.publication().count(), 0);
    assert!(recommendations(&view, &assessment).is_empty());
    assert_eq!(
        savings_csv(&view, &safe, &assessment, "USD", BillingPeriod::Monthly)?,
        SAVINGS_CSV_HEADER
    );
    Ok(())
}

#[test]
fn public_bound_consumer_fail_closed_then_recovers_for_both_ids() -> Result<(), Box<dyn Error>> {
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        let fixture = bound_fixture(check)?;
        let view = view_for(&fixture)?;
        let safe = safe_report(&view)?;
        let valid = fixture.input.clone();
        if check == CheckId::LowMeasuredMemory {
            let assessment = select_priced([valid.clone()]);
            assert_eq!(
                sole(&assessment)?.classification(),
                Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote)
            );
            assert_eq!(assessment.publication().count(), 0);
            assert_eq!(assessment.recommendations().count(), 1);
            let projected = recommendations(&view, &assessment);
            assert_eq!(projected.len(), 1);
            assert_eq!(projected[0].subject_id(), subject(check));
            assert_eq!(projected[0].resource_key(), &fixture.resource);
            assert_eq!(projected[0].priced_monthly_savings_micros(), None);
            assert_eq!(priced_amount_text(&projected[0]), None);
            assert_eq!(
                savings_csv(&view, &safe, &assessment, "USD", BillingPeriod::Monthly)?,
                SAVINGS_CSV_HEADER
            );
            continue;
        }
        let expected_amount = "0.000150";
        let expected_savings = 150;
        let expected_csv =
            format!("{SAVINGS_CSV_HEADER}123456789012,{expected_amount},USD,monthly,known\r\n");

        let repeated = select_priced([valid.clone(), valid.clone()]);
        assert_eq!(repeated.items().len(), 1);
        assert_eq!(
            sole(&repeated)?.classification(),
            Classification::Priced {
                monthly_savings: expected_savings
            }
        );
        assert_eq!(repeated.publication().count(), 1);
        let projected = recommendations(&view, &repeated);
        assert_eq!(projected.len(), 1);
        let recommendation = projected.first().ok_or("priced result was not projected")?;
        assert_eq!(recommendation.subject_id(), subject(check));
        assert_eq!(recommendation.resource_key(), &fixture.resource);
        assert_eq!(recommendation.check_id(), check.as_str());
        assert_eq!(
            recommendation.evidence_reference(),
            evidence_reference(check)
        );
        assert_eq!(recommendation.evidence_period(), PERIOD);
        assert_eq!(
            recommendation.priced_monthly_savings_micros(),
            Some(expected_savings)
        );
        assert_eq!(
            savings_csv(&view, &safe, &repeated, "USD", BillingPeriod::Monthly)?,
            expected_csv
        );

        let mut missing_field = valid.clone();
        clear_allocated(&mut missing_field);
        let mut missing_billed_quantity = valid.clone();
        missing_billed_quantity.evidence.billed_gb_seconds = None;
        let billed_missing = select_priced([missing_billed_quantity.clone()]);
        assert_eq!(
            sole(&billed_missing)?.classification(),
            Classification::NotAssessed(NotAssessedReason::MissingEvidence)
        );
        assert_eq!(billed_missing.publication().count(), 0);
        let mut missing_observation = valid.clone();
        missing_observation.evidence.observation_seconds = None;
        let mut short_lookback = valid.clone();
        short_lookback.evidence.observation_seconds = Some(LOOKBACK_SECONDS - 1);
        let mut gapped_metric = valid.clone();
        gapped_metric.evidence.observed_metric_samples = Some(719);
        let mut missing_scope = valid.clone();
        missing_scope.dependency_scope = None;
        let mut missing_rate = valid.clone();
        missing_rate.rates = LambdaRates::unpriced();
        let mut equal_allocation = valid.clone();
        set_equal_allocation(&mut equal_allocation)?;

        for (adverse, expected) in [
            (
                missing_field,
                Classification::NotAssessed(NotAssessedReason::MissingEvidence),
            ),
            (
                missing_billed_quantity,
                Classification::NotAssessed(NotAssessedReason::MissingEvidence),
            ),
            (
                missing_observation,
                Classification::NotAssessed(NotAssessedReason::MissingObservation),
            ),
            (
                short_lookback,
                Classification::NotAssessed(NotAssessedReason::IncompleteLookback),
            ),
            (
                gapped_metric,
                Classification::NotAssessed(NotAssessedReason::IncompleteMetricCoverage),
            ),
            (
                missing_scope,
                Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
            ),
            (
                missing_rate,
                Classification::NotAssessed(NotAssessedReason::MissingRate),
            ),
            (equal_allocation, Classification::NotEligible),
        ] {
            let rejected = select_priced([valid.clone(), adverse.clone()]);
            assert_eq!(sole(&rejected)?.classification(), expected);
            assert_eq!(sole(&rejected)?.monthly_savings(), None);
            assert_eq!(rejected.publication().count(), 0);
            let next_projected = recommendations(&view, &rejected);
            if matches!(
                expected,
                Classification::NotEligible
                    | Classification::NotAssessed(NotAssessedReason::IncompleteLookback)
                    | Classification::NotAssessed(NotAssessedReason::IncompleteMetricCoverage)
            ) {
                assert!(next_projected.is_empty());
            } else {
                assert_eq!(next_projected.len(), 1);
                let next_recommendation = next_projected
                    .first()
                    .ok_or("unpriced result was not projected")?;
                assert_eq!(next_recommendation.subject_id(), subject(check));
                assert_eq!(next_recommendation.check_id(), check.as_str());
                assert_eq!(
                    next_recommendation.evidence_reference(),
                    evidence_reference(check)
                );
                assert_eq!(next_recommendation.evidence_period(), PERIOD);
                assert_eq!(next_recommendation.priced_monthly_savings_micros(), None);
                assert_eq!(priced_amount_text(next_recommendation), None);
            }
            assert_eq!(
                savings_csv(&view, &safe, &rejected, "USD", BillingPeriod::Monthly)?,
                SAVINGS_CSV_HEADER
            );

            let still_rejected = select_priced([valid.clone(), adverse.clone(), valid.clone()]);
            assert_eq!(sole(&still_rejected)?.classification(), expected);
            assert_eq!(sole(&still_rejected)?.monthly_savings(), None);
            assert_eq!(still_rejected.publication().count(), 0);
            let expected_matches = recommendations(&view, &still_rejected);
            if matches!(
                expected,
                Classification::NotEligible
                    | Classification::NotAssessed(NotAssessedReason::IncompleteLookback)
                    | Classification::NotAssessed(NotAssessedReason::IncompleteMetricCoverage)
            ) {
                assert!(expected_matches.is_empty());
            }
            assert_eq!(
                savings_csv(&view, &safe, &still_rejected, "USD", BillingPeriod::Monthly)?,
                SAVINGS_CSV_HEADER
            );
        }

        let mut wrong_reference = valid.clone();
        wrong_reference
            .binding
            .as_mut()
            .ok_or("bound fixture lost its binding")?
            .evidence_reference = EvidenceReference::from_bytes([99; 32]);
        let mut wrong_period = valid.clone();
        wrong_period
            .binding
            .as_mut()
            .ok_or("bound fixture lost its binding")?
            .period = PERIOD + 1;
        for mismatched in [wrong_reference, wrong_period] {
            let assessment = select_priced([mismatched]);
            assert_eq!(sole(&assessment)?.monthly_savings(), Some(expected_savings));
            assert_eq!(assessment.publication().count(), 1);
            assert!(recommendations(&view, &assessment).is_empty());
            assert_eq!(
                savings_csv(&view, &safe, &assessment, "USD", BillingPeriod::Monthly)?,
                SAVINGS_CSV_HEADER
            );
        }

        let recovered = select_priced([valid.clone()]);
        assert_eq!(
            sole(&recovered)?.classification(),
            Classification::Priced {
                monthly_savings: expected_savings
            }
        );
        assert_eq!(recovered.publication().count(), 1);
        let next_projected = recommendations(&view, &recovered);
        assert_eq!(next_projected.len(), 1);
        assert_eq!(
            next_projected
                .first()
                .ok_or("recovered result was not projected")?
                .priced_monthly_savings_micros(),
            Some(expected_savings)
        );
        assert_eq!(
            savings_csv(&view, &safe, &recovered, "USD", BillingPeriod::Monthly)?,
            expected_csv
        );
    }
    Ok(())
}

#[test]
fn same_local_name_in_distinct_accounts_keeps_independent_bound_results()
-> Result<(), Box<dyn Error>> {
    for check in [CheckId::OverallocatedEphemeralStorage] {
        let subject = "worker";
        let first = bound_fixture_for_subject(
            check,
            subject,
            "111111111111",
            EvidenceReference::from_bytes([51; 32]),
        )?;
        let second = bound_fixture_for_subject(
            check,
            subject,
            "222222222222",
            EvidenceReference::from_bytes([52; 32]),
        )?;
        assert_eq!(first.input.subject, second.input.subject);
        assert_ne!(first.input.binding, second.input.binding);
        let view = scoped_view_for(&first, &second)?;
        let safe = safe_report(&view)?;

        let assessment = select_priced([
            first.input.clone(),
            second.input.clone(),
            first.input.clone(),
            second.input.clone(),
        ]);
        assert_eq!(assessment.items().len(), 2);
        assert_eq!(assessment.publication().count(), 2);
        for (account, result) in [
            ("111111111111", &assessment.items()[0]),
            ("222222222222", &assessment.items()[1]),
        ] {
            assert_eq!(result.input().subject, subject);
            assert_eq!(
                result
                    .input()
                    .binding
                    .as_ref()
                    .map(|binding| binding.resource.account.as_str()),
                Some(account)
            );
            assert_eq!(result.monthly_savings(), Some(150));
        }
        let projected = recommendations(&view, &assessment);
        assert_eq!(projected.len(), 2);
        assert_eq!(
            projected
                .iter()
                .map(|recommendation| recommendation.resource_key())
                .collect::<Vec<_>>(),
            [&first.resource, &second.resource]
        );
        assert_eq!(
            projected
                .iter()
                .map(|recommendation| recommendation.subject_id())
                .collect::<Vec<_>>(),
            [subject, subject]
        );
        let csv = savings_csv(&view, &safe, &assessment, "USD", BillingPeriod::Monthly)?;
        let mut rows = csv.lines().skip(1).collect::<Vec<_>>();
        rows.sort_unstable();
        assert_eq!(
            rows,
            [
                "111111111111,0.000150,USD,monthly,known",
                "222222222222,0.000150,USD,monthly,known",
            ]
        );

        let mut equal_allocation_first = first.input.clone();
        set_equal_allocation(&mut equal_allocation_first)?;
        for inputs in [
            [
                first.input.clone(),
                equal_allocation_first.clone(),
                second.input.clone(),
            ],
            [
                equal_allocation_first.clone(),
                first.input.clone(),
                second.input.clone(),
            ],
        ] {
            let conflicted = select_priced(inputs);
            assert_eq!(conflicted.items().len(), 2);
            assert_eq!(conflicted.publication().count(), 1);
            let first_result =
                conflicted
                    .items()
                    .iter()
                    .find(|result| {
                        result.input().binding.as_ref().is_some_and(|binding| {
                            binding.resource.account.as_str() == "111111111111"
                        })
                    })
                    .ok_or("missing first account's scoped result")?;
            let second_result =
                conflicted
                    .items()
                    .iter()
                    .find(|result| {
                        result.input().binding.as_ref().is_some_and(|binding| {
                            binding.resource.account.as_str() == "222222222222"
                        })
                    })
                    .ok_or("missing second account's scoped result")?;
            assert_eq!(first_result.classification(), Classification::NotEligible);
            assert_eq!(first_result.monthly_savings(), None);
            assert_eq!(second_result.monthly_savings(), Some(150));
            let next_projected = recommendations(&view, &conflicted);
            assert_eq!(next_projected.len(), 1);
            assert_eq!(next_projected[0].subject_id(), subject);
            assert_eq!(
                savings_csv(&view, &safe, &conflicted, "USD", BillingPeriod::Monthly)?,
                format!("{SAVINGS_CSV_HEADER}222222222222,0.000150,USD,monthly,known\r\n")
            );
        }

        let mut conflicting = first.input.clone();
        conflicting.evidence.billed_gb_seconds = Some(202);
        for inputs in [
            [
                first.input.clone(),
                conflicting.clone(),
                second.input.clone(),
            ],
            [
                conflicting.clone(),
                first.input.clone(),
                second.input.clone(),
            ],
        ] {
            let conflicted = select_priced(inputs);
            assert_eq!(conflicted.items().len(), 2);
            assert_eq!(conflicted.publication().count(), 1);
            let first_result =
                conflicted
                    .items()
                    .iter()
                    .find(|result| {
                        result.input().binding.as_ref().is_some_and(|binding| {
                            binding.resource.account.as_str() == "111111111111"
                        })
                    })
                    .ok_or("missing conflicting first-account result")?;
            let second_result =
                conflicted
                    .items()
                    .iter()
                    .find(|result| {
                        result.input().binding.as_ref().is_some_and(|binding| {
                            binding.resource.account.as_str() == "222222222222"
                        })
                    })
                    .ok_or("missing unaffected second-account result")?;
            assert_eq!(
                first_result.classification(),
                Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
            );
            assert_eq!(first_result.monthly_savings(), None);
            assert_eq!(second_result.monthly_savings(), Some(150));
            let scoped_recommendations = recommendations(&view, &conflicted);
            assert_eq!(scoped_recommendations.len(), 1);
            assert_eq!(scoped_recommendations[0].subject_id(), subject);
            assert_eq!(
                savings_csv(&view, &safe, &conflicted, "USD", BillingPeriod::Monthly)?,
                format!("{SAVINGS_CSV_HEADER}222222222222,0.000150,USD,monthly,known\r\n")
            );
        }

        let recovered = select_priced([first.input.clone()]);
        assert_eq!(recovered.items().len(), 1);
        assert_eq!(sole(&recovered)?.monthly_savings(), Some(150));
        assert_eq!(recovered.publication().count(), 1);
        assert_eq!(
            savings_csv(&view, &safe, &recovered, "USD", BillingPeriod::Monthly)?,
            format!("{SAVINGS_CSV_HEADER}111111111111,0.000150,USD,monthly,known\r\n")
        );
    }
    Ok(())
}

#[test]
fn public_duplicate_identity_and_cleanup_exclusions_are_fail_closed() -> Result<(), Box<dyn Error>>
{
    let shared_subject = "lambda-shared-integration";
    let memory = deployed_input(shared_subject, CheckId::LowMeasuredMemory)?;
    let storage = deployed_input(shared_subject, CheckId::OverallocatedEphemeralStorage)?;
    let assessment = select_priced([memory.clone(), memory, storage.clone(), storage]);
    assert_eq!(assessment.items().len(), 2);
    assert_eq!(assessment.publication().count(), 1);
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        assert_eq!(
            assessment
                .items()
                .iter()
                .filter(|item| item.input().check == check)
                .count(),
            1
        );
        let result = assessment
            .items()
            .iter()
            .find(|item| item.input().check == check)
            .ok_or("missing duplicate-scoped Lambda result")?;
        assert_eq!(
            result.monthly_savings(),
            if check == CheckId::LowMeasuredMemory {
                None
            } else {
                Some(150)
            }
        );
    }

    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        let fixture = bound_fixture(check)?;
        let view = view_for(&fixture)?;
        let safe = safe_report(&view)?;
        let valid = fixture.input.clone();
        let mut protected = valid.clone();
        protected.protected = true;
        let mut retained = valid.clone();
        retained.retained = true;
        for excluded in [protected, retained] {
            let assessment_copy = select_priced([valid.clone(), excluded]);
            assert_eq!(
                sole(&assessment_copy)?.classification(),
                Classification::NotEligible
            );
            assert_eq!(assessment_copy.recommendations().count(), 0);
            assert_eq!(assessment_copy.publication().count(), 0);
            assert!(recommendations(&view, &assessment_copy).is_empty());
            assert_eq!(
                savings_csv(
                    &view,
                    &safe,
                    &assessment_copy,
                    "USD",
                    BillingPeriod::Monthly
                )?,
                SAVINGS_CSV_HEADER
            );
        }
    }
    Ok(())
}
