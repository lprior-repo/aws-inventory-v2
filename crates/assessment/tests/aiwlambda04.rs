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
    AssessmentView, FindingResourceBinding, FindingView, ResourceCoverageEvidence,
    ResourceDenominator, ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER;
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wlambda04::{
    CheckId, Classification, LambdaAssessment, LambdaBinding, LambdaDailyTelemetrySample,
    LambdaEvidence, LambdaInput, LambdaPolicy, LambdaRates, LambdaRetryAttempt,
    LambdaSupplementalFacts, LambdaTelemetryError, LambdaTelemetryMetric,
    LambdaTelemetryObservation, LambdaTelemetrySource, NotAssessedReason, assess_lambda_bound,
    assess_lambda_savings_csv, resolve_published_rate,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use serde_json::json;

const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const PERIOD: u64 = 1;
const RETRY_COUNT: i128 = 100;
const RECURSION_DEPTH: i128 = 10;

const REGION: &str = "us-east-1";
const SKU: &str = "PMC9N5C923BP22G8";

const BILLED_GB_SECONDS: i128 = 10_000;
const INF_TIER_MICROS: i128 = 133_334;

fn published_index() -> Result<PriceIndex, Box<dyn Error>> {
    published_index_with(&[("0", "Inf", "0.0000133334")])
}

fn published_tiered_index() -> Result<PriceIndex, Box<dyn Error>> {
    published_index_with(&[
        ("0", "6000000000", "0.0000166667"),
        ("6000000000", "15000000000", "0.0000150001"),
        ("15000000000", "Inf", "0.0000133334"),
    ])
}

fn published_index_with(tiers: &[(&str, &str, &str)]) -> Result<PriceIndex, Box<dyn Error>> {
    let attributes = json!({
        "location": "US East (N. Virginia)",
        "regionCode": REGION,
        "servicecode": "AWSLambda",
        "group": "AWS-Lambda-Duration",
    });
    let dimensions: serde_json::Map<String, serde_json::Value> = tiers
        .iter()
        .map(|&(begin, end, usd)| {
            let rate_code = format!("{SKU}.JRTCKXETXF.{end}");
            (
                rate_code.clone(),
                json!({
                    "rateCode": rate_code,
                    "description": "Lambda-GB-Second",
                    "unit": "Lambda-GB-Second",
                    "beginRange": begin,
                    "endRange": end,
                    "appliesTo": [],
                    "pricePerUnit": {"USD": usd},
                }),
            )
        })
        .collect();
    let bytes = serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T00:00:00Z",
        "products": {(SKU): {"sku": SKU, "productFamily": "Serverless", "attributes": attributes}},
        "terms": {"OnDemand": {(SKU): {
            (format!("{SKU}.JRTCKXETXF")): {
                "sku": SKU,
                "offerTermCode": "JRTCKXETXF",
                "effectiveDate": "2026-01-01T00:00:00Z",
                "termAttributes": {"operation": "", "purchaseOption": "Standard"},
                "priceDimensions": dimensions,
            }
        }}}
    }))?;
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION)?,
        &bytes,
    )?)
}

fn source_for(_check: CheckId) -> &'static [u8] {
    b"aws/lambda/correlated-invocation-records"
}

fn deployed_resource(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Lambda::Function")?,
        id: ResourceId::parse(id)?,
    })
}

fn finding_for(
    check: CheckId,
    key: &ResourceKey,
    evidence_reference: EvidenceReference,
) -> Result<Finding, Box<dyn Error>> {
    let scope = format!("aws/123456789012/{}", key.id.as_str());
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Uncertain { usd_micros: 0 },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: check.as_str().as_bytes(),
            rule_version: b"1",
            subject_key: key.id.as_str().as_bytes(),
            evidence_source: source_for(check),
            evidence_reference,
            period: PERIOD,
            envelope,
        },
    )?)
}

fn view_for<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let findings = [finding];
    let source = finding.evidence_source();
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let source_links = [(key, source)];
    let finding_resources = [FindingResourceBinding::new(finding, key)];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "lambda-waste",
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
        },
        &finding_resources,
    )?;
    Ok(builder.finish())
}

fn window_start_ms() -> Result<u64, Box<dyn Error>> {
    PERIOD
        .checked_mul(86_400_000)
        .and_then(|span| OBSERVED_AT_MS.checked_sub(span))
        .ok_or_else(|| "telemetry window exceeds the timestamp range".into())
}

fn supplemental_facts(
    key: &ResourceKey,
    observation: &LambdaTelemetryObservation,
) -> Result<LambdaSupplementalFacts, Box<dyn Error>> {
    Ok(LambdaSupplementalFacts {
        function_arn: key.id.as_str().to_owned(),
        region: key.region.clone(),
        window_start_ms: window_start_ms()?,
        evidence_id: observation.provenance.source_evidence_id.clone(),
        dlq_async_complete: true,
        recursion_guard_complete: true,
        retry_gb_seconds: BILLED_GB_SECONDS,
        recursive_gb_seconds: BILLED_GB_SECONDS,
    })
}

fn observation_for(
    check: CheckId,
    key: &ResourceKey,
    source_evidence_id: &str,
    complete: bool,
) -> Result<LambdaTelemetryObservation, Box<dyn Error>> {
    let window_start_ms = window_start_ms()?;
    let samples = (0..PERIOD)
        .map(|day| {
            let day_start_ms = day
                .checked_mul(86_400_000)
                .and_then(|offset| window_start_ms.checked_add(offset))
                .ok_or_else(|| -> Box<dyn Error> {
                    "telemetry sample day exceeds the timestamp range".into()
                })?;
            Ok(LambdaDailyTelemetrySample {
                day_start_ms,
                retry_attempts: if check == CheckId::HighRetrySpend && day == 0 {
                    (0..RETRY_COUNT)
                        .map(|index| LambdaRetryAttempt {
                            invocation_id: format!("invoke-{index:03}"),
                            attempt_number: 2,
                        })
                        .collect()
                } else {
                    Vec::new()
                },
                metric_count: if check == CheckId::RecursiveInvocationCost && day == 0 {
                    Some(RECURSION_DEPTH)
                } else if check == CheckId::RecursiveInvocationCost {
                    Some(0)
                } else {
                    None
                },
                invocation_denominator: if check == CheckId::HighRetrySpend {
                    10_000
                } else {
                    0
                },
            })
        })
        .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
    let (metric, source_id) = match check {
        CheckId::HighRetrySpend => (
            LambdaTelemetryMetric::RetryAttemptCount,
            "correlated-invocation-records:RetryAttemptCount",
        ),
        CheckId::RecursiveInvocationCost => (
            LambdaTelemetryMetric::RecursiveChainDepth,
            "correlated-invocation-records:RecursiveChainDepth",
        ),
    };
    Ok(LambdaTelemetryObservation {
        source: LambdaTelemetrySource::CorrelatedInvocationRecords,
        resource: key.clone(),
        metric,
        window_start_ms,
        observed_at_ms: OBSERVED_AT_MS,
        provenance: inventory_assessment::evidence::meter::SeriesProvenance {
            source_id: source_id.to_owned(),
            source_evidence_id: source_evidence_id.to_owned(),
            origin: inventory_assessment::evidence::meter::SampleOrigin::Observed,
            metric_unit: inventory_assessment::evidence::meter::MetricUnit::Count,
            scope: inventory_assessment::evidence::meter::ResourceScope::Known {
                id: format!(
                    "{}/{}/{}",
                    key.account.as_str(),
                    key.region.as_str(),
                    key.id.as_str()
                ),
            },
            eligibility: inventory_assessment::evidence::meter::ResourceEligibility::Eligible,
            completeness: if complete {
                inventory_assessment::evidence::meter::SourceCompleteness::Complete
            } else {
                inventory_assessment::evidence::meter::SourceCompleteness::Partial {
                    explanation: "partial test input".to_owned(),
                    evidence_id: source_evidence_id.to_owned(),
                }
            },
        },
        samples,
    })
}

fn finding_for_observation(
    check: CheckId,
    key: &ResourceKey,
    observation: &LambdaTelemetryObservation,
) -> Result<Finding, Box<dyn Error>> {
    finding_for(check, key, observation.evidence_reference(check)?)
}

fn input_for(
    check: CheckId,
    key: &ResourceKey,
    finding: FindingView<'_>,
) -> Result<LambdaInput, Box<dyn Error>> {
    Ok(LambdaInput {
        check,
        resource: key.clone(),
        evidence: LambdaEvidence::from_finding(check, finding)?,
        binding: LambdaBinding::from_finding(finding),
    })
}

fn assert_unpriced_result(
    assessment: &LambdaAssessment,
    check: CheckId,
    key: &ResourceKey,
    expected_evidence: LambdaEvidence,
    expected: &Classification,
) -> Result<(), Box<dyn Error>> {
    let Some(item) = assessment.items().first() else {
        return Err("assessment has no result".into());
    };
    if assessment.items().len() != 1
        || item.input.check != check
        || &item.input.resource != key
        || item.input.evidence != expected_evidence
        || &item.classification != expected
        || !assessment.publication().is_empty()
        || assessment.priced_total_window_savings() != 0
    {
        return Err("assessment did not preserve the expected unpriced result".into());
    }
    Ok(())
}

fn public_csv(view: &AssessmentView<'_>, inputs: &[LambdaInput]) -> Result<String, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let redaction = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe = share_view(view, &redaction)?;
    Ok(assess_lambda_savings_csv(
        view,
        &safe,
        inputs,
        LambdaPolicy::default_policy(),
        LambdaRates::unresolved(),
    )?)
}

fn exercise_unobserved_binding_sequence(check: CheckId, id: &str) -> Result<(), Box<dyn Error>> {
    let key = deployed_resource(id)?;
    let finding = finding_for(check, &key, EvidenceReference::from_bytes([7; 32]))?;
    let adverse_finding = finding_for(check, &key, EvidenceReference::from_bytes([8; 32]))?;
    let current_view = view_for(&finding, &key)?;
    let adverse_view = view_for(&adverse_finding, &key)?;
    let finding_view = current_view
        .findings()
        .next()
        .ok_or("current finding missing")?;
    let bound_unobserved = input_for(check, &key, finding_view)?;
    let adverse = LambdaInput {
        check,
        resource: key.clone(),
        evidence: bound_unobserved.evidence,
        binding: LambdaBinding::from_finding(
            adverse_view
                .findings()
                .next()
                .ok_or("adverse finding missing")?,
        ),
    };
    let rates = LambdaRates::unresolved();
    let expected_missing_observation =
        Classification::NotAssessed(NotAssessedReason::MissingObservation);
    let initially_unpriced = assess_lambda_bound(
        &current_view,
        std::slice::from_ref(&bound_unobserved),
        LambdaPolicy::default_policy(),
        rates,
    );
    assert_unpriced_result(
        &initially_unpriced,
        check,
        &key,
        bound_unobserved.evidence,
        &expected_missing_observation,
    )?;
    let repeated = assess_lambda_bound(
        &current_view,
        &[bound_unobserved.clone(), bound_unobserved.clone()],
        LambdaPolicy::default_policy(),
        rates,
    );
    if repeated != initially_unpriced {
        return Err("duplicate evidence changed the assessment result".into());
    }
    assert_unpriced_result(
        &repeated,
        check,
        &key,
        bound_unobserved.evidence,
        &expected_missing_observation,
    )?;
    if public_csv(
        &current_view,
        &[bound_unobserved.clone(), bound_unobserved.clone()],
    )? != SAVINGS_CSV_HEADER
    {
        return Err("duplicate unobserved evidence produced public CSV rows".into());
    }

    let rejected = assess_lambda_bound(
        &current_view,
        std::slice::from_ref(&adverse),
        LambdaPolicy::default_policy(),
        rates,
    );
    assert_unpriced_result(
        &rejected,
        check,
        &key,
        bound_unobserved.evidence,
        &Classification::NotAssessed(NotAssessedReason::InvalidBinding),
    )?;
    if public_csv(&current_view, std::slice::from_ref(&adverse))? != SAVINGS_CSV_HEADER {
        return Err("invalid binding produced public CSV rows".into());
    }
    if public_csv(&current_view, &[bound_unobserved.clone(), adverse.clone()])?
        != SAVINGS_CSV_HEADER
    {
        return Err("adverse binding produced public CSV rows".into());
    }

    let recovery = assess_lambda_bound(
        &current_view,
        std::slice::from_ref(&bound_unobserved),
        LambdaPolicy::default_policy(),
        rates,
    );
    if recovery != initially_unpriced {
        return Err("assessment failed to recover after adverse binding".into());
    }
    assert_unpriced_result(
        &recovery,
        check,
        &key,
        bound_unobserved.evidence,
        &expected_missing_observation,
    )?;
    if public_csv(&current_view, std::slice::from_ref(&bound_unobserved))? != SAVINGS_CSV_HEADER {
        return Err("recovered unobserved evidence produced public CSV rows".into());
    }
    Ok(())
}

#[test]
fn supplied_retry_and_recursive_evidence_is_bound_complete_and_unpriced_without_rate()
-> Result<(), Box<dyn Error>> {
    for (check, id) in [
        (CheckId::HighRetrySpend, "retry-evidence-fn"),
        (CheckId::RecursiveInvocationCost, "recursion-evidence-fn"),
    ] {
        let key = deployed_resource(id)?;
        let observation = observation_for(check, &key, "records/2026-12", true)?;
        let finding = finding_for_observation(check, &key, &observation)?;
        let view = view_for(&finding, &key)?;
        let finding_view = view.findings().next().ok_or("finding missing")?;
        let evidence = observation
            .clone()
            .into_evidence(check, finding_view, None)?;
        let input = LambdaInput {
            check,
            resource: key.clone(),
            evidence,
            binding: LambdaBinding::from_finding(finding_view),
        };
        let assessment = assess_lambda_bound(
            &view,
            std::slice::from_ref(&input),
            LambdaPolicy::default_policy(),
            LambdaRates::unresolved(),
        );
        let expected = Classification::NotAssessed(NotAssessedReason::MissingObservation);
        assert_unpriced_result(&assessment, check, &key, evidence, &expected)?;

        let mut partial = observation.clone();
        partial.provenance.completeness =
            inventory_assessment::evidence::meter::SourceCompleteness::Partial {
                explanation: "incomplete interval".to_owned(),
                evidence_id: "records/partial".to_owned(),
            };
        if partial.clone().into_evidence(check, finding_view, None)
            != Err(LambdaTelemetryError::IncompleteSamples)
        {
            return Err("partial telemetry was accepted".into());
        }
        let mut wrong_resource = observation.clone();
        wrong_resource.resource = deployed_resource("different-fn")?;
        if wrong_resource.into_evidence(check, finding_view, None)
            != Err(LambdaTelemetryError::WrongResource)
        {
            return Err("mismatched telemetry resource was accepted".into());
        }
        let mut stale_window = observation.clone();
        stale_window.window_start_ms = stale_window.window_start_ms.saturating_add(1);
        if stale_window.into_evidence(check, finding_view, None)
            != Err(LambdaTelemetryError::InvalidWindow)
        {
            return Err("stale telemetry interval was accepted".into());
        }
        let mut incomplete_interval = observation.clone();
        incomplete_interval.samples.pop();
        if incomplete_interval.into_evidence(check, finding_view, None)
            != Err(LambdaTelemetryError::IncompleteSamples)
        {
            return Err("truncated telemetry interval was accepted".into());
        }

        let mut wrong_unit = observation.clone();
        wrong_unit.provenance.metric_unit =
            inventory_assessment::evidence::meter::MetricUnit::Milliseconds;
        if wrong_unit.into_evidence(check, finding_view, None)
            != Err(LambdaTelemetryError::WrongUnit)
        {
            return Err("mismatched telemetry unit was accepted".into());
        }

        let mut other_metric_source = observation.clone();
        other_metric_source.provenance.source_id = match check {
            CheckId::HighRetrySpend => {
                "correlated-invocation-records:RecursiveChainDepth".to_owned()
            }
            CheckId::RecursiveInvocationCost => {
                "correlated-invocation-records:RetryAttemptCount".to_owned()
            }
        };
        if other_metric_source.into_evidence(check, finding_view, None)
            != Err(LambdaTelemetryError::MissingProvenance)
        {
            return Err("telemetry from the other check's metric was accepted".into());
        }
        let mut wrong_metric = observation.clone();
        wrong_metric.metric = match check {
            CheckId::HighRetrySpend => LambdaTelemetryMetric::RecursiveChainDepth,
            CheckId::RecursiveInvocationCost => LambdaTelemetryMetric::RetryAttemptCount,
        };
        if wrong_metric.into_evidence(check, finding_view, None)
            != Err(LambdaTelemetryError::WrongMetric)
        {
            return Err("mismatched telemetry metric was accepted".into());
        }
        let mut wrong_reference = observation.clone();
        wrong_reference.provenance.source_evidence_id = "records/forged".to_owned();
        if wrong_reference.into_evidence(check, finding_view, None)
            != Err(LambdaTelemetryError::MissingProvenance)
        {
            return Err("unbound telemetry provenance was accepted".into());
        }
        if check == CheckId::HighRetrySpend {
            let mut first_attempt = observation.clone();
            let Some(sample) = first_attempt.samples.get_mut(0) else {
                return Err("retry telemetry sample is missing".into());
            };
            let Some(attempt) = sample.retry_attempts.get_mut(0) else {
                return Err("retry telemetry attempt is missing".into());
            };
            attempt.attempt_number = 1;
            if first_attempt.into_evidence(check, finding_view, None)
                != Err(LambdaTelemetryError::InvalidCounts)
            {
                return Err("initial invocation was counted as a retry".into());
            }
            let mut missing_denominator = observation.clone();
            let Some(sample) = missing_denominator.samples.get_mut(0) else {
                return Err("retry telemetry sample is missing".into());
            };
            sample.invocation_denominator = 0;
            if missing_denominator.into_evidence(check, finding_view, None)
                != Err(LambdaTelemetryError::InvalidCounts)
            {
                return Err("retry attempts without a denominator were accepted".into());
            }
            let mut wrong_identity = observation.clone();
            let Some(sample) = wrong_identity.samples.get_mut(0) else {
                return Err("retry telemetry sample is missing".into());
            };
            let Some(attempt) = sample.retry_attempts.get_mut(0) else {
                return Err("retry telemetry attempt is missing".into());
            };
            attempt.invocation_id.clear();
            if wrong_identity.into_evidence(check, finding_view, None)
                != Err(LambdaTelemetryError::InvalidCounts)
            {
                return Err("retry without an invocation identity was accepted".into());
            }
        }
        let recovered = observation.into_evidence(check, finding_view, None)?;
        if recovered != evidence {
            return Err("valid telemetry did not recover after rejected observations".into());
        }
        let recovered_input = LambdaInput {
            evidence: recovered,
            ..input
        };
        let recovered_assessment = assess_lambda_bound(
            &view,
            std::slice::from_ref(&recovered_input),
            LambdaPolicy::default_policy(),
            LambdaRates::unresolved(),
        );
        assert_unpriced_result(&recovered_assessment, check, &key, recovered, &expected)?;
    }
    Ok(())
}

#[test]
fn high_retry_public_consumers_preserve_unobserved_fail_closed_sequence()
-> Result<(), Box<dyn Error>> {
    exercise_unobserved_binding_sequence(CheckId::HighRetrySpend, "retry-fn")
}

#[test]
fn telemetry_alone_is_not_priced() -> Result<(), Box<dyn Error>> {
    let index = published_index()?;
    let at = PriceInstant::parse("2026-03-01T00:00:00Z")?;
    let rates = resolve_published_rate(&index, Partition::Aws, &Region::parse(REGION)?, at);
    for (check, id) in [
        (CheckId::HighRetrySpend, "telemetry-retry-fn"),
        (CheckId::RecursiveInvocationCost, "telemetry-recursion-fn"),
    ] {
        let key = deployed_resource(id)?;
        let observation = observation_for(check, &key, "records/telemetry/2026-12", true)?;
        let finding = finding_for_observation(check, &key, &observation)?;
        let view = view_for(&finding, &key)?;
        let finding_view = view.findings().next().ok_or("finding missing")?;
        let evidence = observation.into_evidence(check, finding_view, None)?;
        let input = LambdaInput {
            check,
            resource: key.clone(),
            evidence,
            binding: LambdaBinding::from_finding(finding_view),
        };
        let assessment = assess_lambda_bound(
            &view,
            std::slice::from_ref(&input),
            LambdaPolicy::default_policy(),
            rates,
        );
        let Some(item) = assessment.items().first() else {
            return Err("assessment has no result".into());
        };
        if !matches!(item.classification, Classification::NotAssessed(_))
            || assessment.priced_total_window_savings() != 0
        {
            return Err("telemetry without a billed quantity was priced".into());
        }
    }
    Ok(())
}

#[test]
fn tiered_published_rate_stays_unresolved() -> Result<(), Box<dyn Error>> {
    let index = published_tiered_index()?;
    let at = PriceInstant::parse("2026-03-01T00:00:00Z")?;
    let rates = resolve_published_rate(&index, Partition::Aws, &Region::parse(REGION)?, at);
    if rates != LambdaRates::unresolved() {
        return Err("tiered published rate resolved to one tier's price".into());
    }
    Ok(())
}

#[test]
fn published_rate_resolves_only_for_its_quoted_region() -> Result<(), Box<dyn Error>> {
    let index = published_index()?;
    let at = PriceInstant::parse("2026-03-01T00:00:00Z")?;
    let east = resolve_published_rate(&index, Partition::Aws, &Region::parse(REGION)?, at);
    if east == LambdaRates::unresolved() {
        return Err("published us-east-1 Lambda rate did not resolve".into());
    }
    let west = resolve_published_rate(&index, Partition::Aws, &Region::parse("us-west-2")?, at);
    if west != LambdaRates::unresolved() {
        return Err("published rate resolved for a region it was not quoted for".into());
    }
    Ok(())
}

#[test]
fn supplied_billed_facts_price_both_checks_through_the_public_api() -> Result<(), Box<dyn Error>> {
    let index = published_index()?;
    let at = PriceInstant::parse("2026-03-01T00:00:00Z")?;
    let rates = resolve_published_rate(&index, Partition::Aws, &Region::parse(REGION)?, at);
    for (check, id) in [
        (CheckId::HighRetrySpend, "priced-retry-fn"),
        (CheckId::RecursiveInvocationCost, "priced-recursion-fn"),
    ] {
        let key = deployed_resource(id)?;
        let observation = observation_for(check, &key, "records/priced/2026-12", true)?;
        let finding = finding_for_observation(check, &key, &observation)?;
        let view = view_for(&finding, &key)?;
        let finding_view = view.findings().next().ok_or("finding missing")?;
        let facts = supplemental_facts(&key, &observation)?;
        let evidence = observation.into_evidence(check, finding_view, Some(facts))?;
        let input = LambdaInput {
            check,
            resource: key.clone(),
            evidence,
            binding: LambdaBinding::from_finding(finding_view),
        };
        let assessment = assess_lambda_bound(
            &view,
            std::slice::from_ref(&input),
            LambdaPolicy::default_policy(),
            rates,
        );
        let Some(item) = assessment.items().first() else {
            return Err("assessment has no result".into());
        };
        if item.classification
            != (Classification::Priced {
                window_savings: INF_TIER_MICROS,
            })
            || assessment.priced_total_window_savings() != INF_TIER_MICROS
        {
            return Err("billed facts at the open-ended tier did not price the finding".into());
        }
    }
    Ok(())
}

#[test]
fn mismatched_or_missing_billed_facts_stay_not_assessed() -> Result<(), Box<dyn Error>> {
    let index = published_index()?;
    let at = PriceInstant::parse("2026-03-01T00:00:00Z")?;
    let rates = resolve_published_rate(&index, Partition::Aws, &Region::parse(REGION)?, at);
    for (check, id) in [
        (CheckId::HighRetrySpend, "unbound-retry-fn"),
        (CheckId::RecursiveInvocationCost, "unbound-recursion-fn"),
    ] {
        let key = deployed_resource(id)?;
        let observation = observation_for(check, &key, "records/unbound/2026-12", true)?;
        let finding = finding_for_observation(check, &key, &observation)?;
        let view = view_for(&finding, &key)?;
        let finding_view = view.findings().next().ok_or("finding missing")?;
        let base = supplemental_facts(&key, &observation)?;
        let wrong_region = LambdaSupplementalFacts {
            region: Region::parse("us-west-2")?,
            ..base.clone()
        };
        let wrong_arn = LambdaSupplementalFacts {
            function_arn: format!("{id}-other"),
            ..base
        };
        for facts in [Some(wrong_region), Some(wrong_arn), None] {
            let evidence = observation
                .clone()
                .into_evidence(check, finding_view, facts)?;
            let input = LambdaInput {
                check,
                resource: key.clone(),
                evidence,
                binding: LambdaBinding::from_finding(finding_view),
            };
            let assessment = assess_lambda_bound(
                &view,
                std::slice::from_ref(&input),
                LambdaPolicy::default_policy(),
                rates,
            );
            let Some(item) = assessment.items().first() else {
                return Err("assessment has no result".into());
            };
            if !matches!(item.classification, Classification::NotAssessed(_))
                || assessment.priced_total_window_savings() != 0
            {
                return Err("unbound or missing billed facts were priced".into());
            }
        }
    }
    Ok(())
}

#[test]
fn retry_attempts_below_count_gate_are_not_eligible() -> Result<(), Box<dyn Error>> {
    let check = CheckId::HighRetrySpend;
    let key = deployed_resource("retry-gate-fn")?;
    let observation = observation_for(check, &key, "records/retry-gate/2026-12", true)?;
    let finding = finding_for_observation(check, &key, &observation)?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("finding missing")?;
    let accepted = observation
        .clone()
        .into_evidence(check, finding_view, None)?;

    let mut below_gate = observation;
    let Some(sample) = below_gate.samples.get_mut(0) else {
        return Err("retry telemetry sample is missing".into());
    };
    sample.retry_attempts.pop();
    let below_finding = finding_for_observation(check, &key, &below_gate)?;
    let below_view = view_for(&below_finding, &key)?;
    let below_finding_view = below_view.findings().next().ok_or("finding missing")?;
    let below_evidence = below_gate.into_evidence(check, below_finding_view, None)?;
    if below_evidence == accepted {
        return Err("retry count below the gate did not change the evidence".into());
    }
    let below_input = LambdaInput {
        check,
        resource: key.clone(),
        evidence: below_evidence,
        binding: LambdaBinding::from_finding(below_finding_view),
    };
    let assessment = assess_lambda_bound(
        &below_view,
        std::slice::from_ref(&below_input),
        LambdaPolicy::default_policy(),
        LambdaRates::unresolved(),
    );
    assert_unpriced_result(
        &assessment,
        check,
        &key,
        below_evidence,
        &Classification::NotEligible,
    )
}

#[test]
fn recursive_chain_depth_gates_through_public_consumer_recovery() -> Result<(), Box<dyn Error>> {
    let check = CheckId::RecursiveInvocationCost;
    let key = deployed_resource("recursive-fn")?;
    let observation = observation_for(check, &key, "records/recursive-depth/2026-12", true)?;
    let finding = finding_for_observation(check, &key, &observation)?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("finding missing")?;
    let evidence = observation
        .clone()
        .into_evidence(check, finding_view, None)?;
    let accepted = LambdaInput {
        check,
        resource: key.clone(),
        evidence,
        binding: LambdaBinding::from_finding(finding_view),
    };
    let policy = LambdaPolicy::default_policy();
    let rates = LambdaRates::unresolved();
    let expected = Classification::NotAssessed(NotAssessedReason::MissingObservation);

    let valid = assess_lambda_bound(&view, std::slice::from_ref(&accepted), policy, rates);
    assert_unpriced_result(&valid, check, &key, evidence, &expected)?;
    if public_csv(&view, std::slice::from_ref(&accepted))? != SAVINGS_CSV_HEADER {
        return Err("chain depth at the gate produced public savings rows".into());
    }

    let mut shallow = observation.clone();
    let Some(sample) = shallow.samples.get_mut(0) else {
        return Err("recursion telemetry sample is missing".into());
    };
    sample.metric_count = Some(RECURSION_DEPTH - 1);
    let shallow_finding = finding_for_observation(check, &key, &shallow)?;
    let shallow_view = view_for(&shallow_finding, &key)?;
    let shallow_finding_view = shallow_view.findings().next().ok_or("finding missing")?;
    let shallow_evidence = shallow.into_evidence(check, shallow_finding_view, None)?;
    if shallow_evidence == evidence {
        return Err("chain depth below the gate did not change the evidence".into());
    }
    let shallow_input = LambdaInput {
        check,
        resource: key.clone(),
        evidence: shallow_evidence,
        binding: LambdaBinding::from_finding(shallow_finding_view),
    };
    let shallow_assessment = assess_lambda_bound(
        &shallow_view,
        std::slice::from_ref(&shallow_input),
        policy,
        rates,
    );
    assert_unpriced_result(
        &shallow_assessment,
        check,
        &key,
        shallow_evidence,
        &Classification::NotEligible,
    )?;

    let duplicate =
        assess_lambda_bound(&view, &[accepted.clone(), accepted.clone()], policy, rates);
    if duplicate != valid {
        return Err("duplicate recursion evidence changed public assessment".into());
    }
    assert_unpriced_result(&duplicate, check, &key, evidence, &expected)?;
    if public_csv(&view, &[accepted.clone(), accepted.clone()])? != SAVINGS_CSV_HEADER {
        return Err("duplicate chain-depth evidence produced public savings rows".into());
    }

    let adverse_finding = finding_for(check, &key, EvidenceReference::from_bytes([9; 32]))?;
    let adverse_view = view_for(&adverse_finding, &key)?;
    let adverse = LambdaInput {
        binding: LambdaBinding::from_finding(
            adverse_view
                .findings()
                .next()
                .ok_or("adverse finding missing")?,
        ),
        ..accepted.clone()
    };
    let rejected = assess_lambda_bound(&view, std::slice::from_ref(&adverse), policy, rates);
    assert_unpriced_result(
        &rejected,
        check,
        &key,
        evidence,
        &Classification::NotAssessed(NotAssessedReason::InvalidBinding),
    )?;
    if public_csv(&view, std::slice::from_ref(&adverse))? != SAVINGS_CSV_HEADER {
        return Err("adverse recursion binding produced public savings rows".into());
    }

    let recovered = assess_lambda_bound(&view, std::slice::from_ref(&accepted), policy, rates);
    if recovered != valid {
        return Err("recursive consumer failed to recover after adverse evidence".into());
    }
    assert_unpriced_result(&recovered, check, &key, evidence, &expected)?;
    if public_csv(&view, std::slice::from_ref(&accepted))? != SAVINGS_CSV_HEADER {
        return Err("recovered chain-depth evidence produced public savings rows".into());
    }
    Ok(())
}

#[test]
fn evidence_reference_binds_eligibility_explanation_and_evidence_id() -> Result<(), Box<dyn Error>>
{
    use inventory_assessment::evidence::meter::ResourceEligibility;

    let check = CheckId::HighRetrySpend;
    let key = deployed_resource("eligibility-fn")?;
    let mut observation = observation_for(check, &key, "records/eligibility", true)?;
    let mut reference = |eligibility| {
        observation.provenance.eligibility = eligibility;
        observation.evidence_reference(check)
    };
    let ineligible = |explanation: &str, evidence_id: &str| ResourceEligibility::Ineligible {
        explanation: explanation.to_owned(),
        evidence_id: evidence_id.to_owned(),
    };
    let unknown = |explanation: &str, evidence_id: &str| ResourceEligibility::Unknown {
        explanation: explanation.to_owned(),
        evidence_id: evidence_id.to_owned(),
    };
    let references = [
        reference(ResourceEligibility::Eligible)?,
        reference(ResourceEligibility::Default)?,
        reference(ineligible("ab", "c"))?,
        reference(ineligible("a", "bc"))?,
        reference(ineligible("ab", "d"))?,
        reference(ineligible("other", "c"))?,
        reference(unknown("ab", "c"))?,
        reference(unknown("a", "bc"))?,
        reference(unknown("ab", "d"))?,
        reference(unknown("other", "c"))?,
    ];
    for (index, left) in references.iter().enumerate() {
        for right in references.iter().skip(index.saturating_add(1)) {
            if left == right {
                return Err("different eligibility evidence shares one reference".into());
            }
        }
    }
    if reference(ineligible("ab", "c"))? != reference(ineligible("ab", "c"))? {
        return Err("equal eligibility evidence changed its reference".into());
    }
    Ok(())
}

#[test]
fn eligible_telemetry_keeps_its_v1_evidence_reference() -> Result<(), Box<dyn Error>> {
    let key = deployed_resource("golden-fn")?;
    let mut actual = Vec::new();
    for check in [CheckId::HighRetrySpend, CheckId::RecursiveInvocationCost] {
        let observation = observation_for(check, &key, "records/golden", true)?;
        let reference = observation.evidence_reference(check)?;
        actual.push(
            reference
                .as_bytes()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>(),
        );
    }
    if actual
        != [
            "86bd61b527512200fd2c5253d43e0cc9bbac8528bda67bf4a332c8362c609a6d",
            "d2b1341fecb2932a5ff1ed69cfe81dcd8d3a3760f4704d7bda50a9af6afbc22a",
        ]
    {
        return Err(format!("eligible telemetry references moved: {actual:?}").into());
    }
    Ok(())
}

#[test]
fn lambda_savings_input_returns_early_for_no_amount() -> Result<(), Box<dyn Error>> {
    let key = deployed_resource("lambda-1")?;
    let finding = finding_for(
        CheckId::HighRetrySpend,
        &key,
        inventory_assessment::evidence::fact::EvidenceReference::from_bytes([7; 32]),
    )?;
    let view = view_for(&finding, &key)?;
    let input = input_for(
        CheckId::HighRetrySpend,
        &key,
        view.findings().next().ok_or("missing finding")?,
    )?;
    let assessment = assess_lambda_bound(
        &view,
        &[input],
        LambdaPolicy::default_policy(),
        LambdaRates::unresolved(),
    );
    let rec = inventory_assessment::waste::wlambda04::lambda_recommendations(&view, &assessment)
        .into_iter()
        .next()
        .ok_or("missing recommendation")?;
    let unpriced = inventory_assessment::waste::wlambda04::lambda_savings_input(
        &view,
        &assessment,
        &rec,
        None,
        "USD",
        inventory_assessment::report::csv::savings::BillingPeriod::Monthly,
    )?;
    assert!(unpriced.is_none());
    Ok(())
}
