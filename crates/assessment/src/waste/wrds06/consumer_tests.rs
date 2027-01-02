use super::consumer::{
    BoundRdsEvidence, CheckPriceEvidence, CheckPriceQueries, SavingsProjectionError,
    SavingsProjectionInput, project_savings_row,
};
use super::{CheckId, Classification, GenerationClass, NotAssessedReason};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use crate::evidence::view::{
    AssessmentView, FindingView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder,
};
use crate::ops::rds_cost::{RdsManagedDbEvidence, SupportWindow};
use crate::ops::rds_lifecycle::EngineId;
use crate::prices::p01::Currency;
use crate::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use crate::prices::p07::{DatabaseEngine, Deployment, ManagedDbQuery};
use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

const OBSERVED_MS: u64 = 1_735_689_600_000;

pub(super) fn fixture(
    check: CheckId,
    run: impl FnOnce(
        &AssessmentView<'_>,
        &ShareSafeReport<'_>,
        FindingView<'_>,
        &PriceIndex,
        [ManagedDbQuery<'_>; 4],
    ) -> Result<(), Box<dyn std::error::Error>>,
) -> Result<(), Box<dyn std::error::Error>> {
    fixture_with_peer(check, false, run)
}

pub(super) fn fixture_with_peer(
    check: CheckId,
    include_peer: bool,
    run: impl FnOnce(
        &AssessmentView<'_>,
        &ShareSafeReport<'_>,
        FindingView<'_>,
        &PriceIndex,
        [ManagedDbQuery<'_>; 4],
    ) -> Result<(), Box<dyn std::error::Error>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let key = ResourceKey {
        account,
        region: region.clone(),
        kind: Kind::parse("AWS::RDS::DBInstance")?,
        id: ResourceId::parse("db-test")?,
    };
    let make_finding = |selected_check: CheckId| -> Result<_, Box<dyn std::error::Error>> {
        Ok(Finding::new(&crate::evidence::fact::FindingInput {
            rule_id: selected_check.finding_rule_id(),
            rule_version: b"1",
            subject_key: key.id.as_str().as_bytes(),
            evidence_source: b"cloudwatch://rds-lookback",
            evidence_reference: EvidenceReference::from_bytes(if include_peer {
                match selected_check {
                    CheckId::ExtendedSupportPremium => [18; 32],
                    CheckId::PreviousGenerationDelta => [19; 32],
                }
            } else {
                [17; 32]
            }),
            period: 202412,
            envelope: Envelope::new(&crate::evidence::fact::EnvelopeInput {
                context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
                coverage_class: CoverageClass::Fresh,
                reason_code: ReasonCode::None,
                observed_at_ms: OBSERVED_MS,
                confidence_permille: 1000,
                amount_basis: AmountBasis::Gross { usd_micros: 1 },
            })?,
        })?)
    };
    let mut owned_findings = vec![make_finding(check)?];
    if include_peer {
        owned_findings.push(make_finding(match check {
            CheckId::ExtendedSupportPremium => CheckId::PreviousGenerationDelta,
            CheckId::PreviousGenerationDelta => CheckId::ExtendedSupportPremium,
        })?);
    }
    let findings = owned_findings.iter().collect::<Vec<_>>();
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        b"cloudwatch://rds-lookback",
    )];
    let links = [(&key, b"cloudwatch://rds-lookback".as_slice())];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "rds-waste",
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
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: OBSERVED_MS,
    })?;
    let view = builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let safe = share_view(&view, &policy)?;
    let current = view
        .findings()
        .find(|finding| finding.finding().rule_id() == check.finding_rule_id())
        .ok_or("fixture finding missing")?;
    let source = br#"{"formatVersion":"v1.0","publicationDate":"2024-12-01T00:00:00Z","products":{"BASE":{"sku":"BASE","productFamily":"Database Instance","attributes":{"databaseEngine":"MySQL","deploymentOption":"Single-AZ","regionCode":"us-east-1","servicecode":"AmazonRDS"}},"PREMIUM":{"sku":"PREMIUM","productFamily":"Database Instance","attributes":{"databaseEngine":"MySQL","deploymentOption":"Single-AZ","regionCode":"us-east-1","servicecode":"AmazonRDS"}},"PREVIOUS":{"sku":"PREVIOUS","productFamily":"Database Instance","attributes":{"databaseEngine":"MySQL","deploymentOption":"Single-AZ","regionCode":"us-east-1","servicecode":"AmazonRDS"}},"CURRENT":{"sku":"CURRENT","productFamily":"Database Instance","attributes":{"databaseEngine":"MySQL","deploymentOption":"Single-AZ","regionCode":"us-east-1","servicecode":"AmazonRDS"}}},"terms":{"OnDemand":{"BASE":{"BASE.TERM":{"sku":"BASE","offerTermCode":"TERM","effectiveDate":"2024-01-01","termAttributes":{},"priceDimensions":{"BASE.TERM.hourly":{"rateCode":"BASE.TERM.hourly","description":"instance hour","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0002400000"}}}}},"PREMIUM":{"PREMIUM.TERM":{"sku":"PREMIUM","offerTermCode":"TERM","effectiveDate":"2024-01-01","termAttributes":{},"priceDimensions":{"PREMIUM.TERM.hourly":{"rateCode":"PREMIUM.TERM.hourly","description":"instance hour","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0000600000"}}}}},"PREVIOUS":{"PREVIOUS.TERM":{"sku":"PREVIOUS","offerTermCode":"TERM","effectiveDate":"2024-01-01","termAttributes":{},"priceDimensions":{"PREVIOUS.TERM.hourly":{"rateCode":"PREVIOUS.TERM.hourly","description":"instance hour","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0003000000"}}}}},"CURRENT":{"CURRENT.TERM":{"sku":"CURRENT","offerTermCode":"TERM","effectiveDate":"2024-01-01","termAttributes":{},"priceDimensions":{"CURRENT.TERM.hourly":{"rateCode":"CURRENT.TERM.hourly","description":"instance hour","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0001200000"}}}}}}}}"#;
    let index = ingest_offer_file(Partition::Aws, region.clone(), source)?;
    let start = 1_733_011_200;
    let at = PriceInstant::parse("2024-12-01T00:00:00Z")?;
    let make_query = |sku: &'static str, code: &'static str| ManagedDbQuery {
        engine: DatabaseEngine::MySql,
        deployment: Deployment::Instance,
        region: &region,
        sku,
        dimension_code: code,
        cores: 2,
        support_start_seconds: start,
        support_end_seconds: 1_735_603_200,
        currency: Currency::USD,
        at,
    };
    let queries = [
        make_query("BASE", "BASE.TERM.hourly"),
        make_query("PREMIUM", "PREMIUM.TERM.hourly"),
        make_query("PREVIOUS", "PREVIOUS.TERM.hourly"),
        make_query("CURRENT", "CURRENT.TERM.hourly"),
    ];
    run(&view, &safe, current, &index, queries)
}

fn caller_evidence(check: CheckId) -> super::RdsEvidence {
    super::RdsEvidence {
        lookback_hours: Some(720),
        observed_running_hours: Some(720),
        extended_support_observed: check == CheckId::ExtendedSupportPremium,
        generation_class: if check == CheckId::PreviousGenerationDelta {
            GenerationClass::Previous
        } else {
            GenerationClass::Current
        },
    }
}

pub(super) fn evidence(check: CheckId, finding: FindingView<'_>) -> BoundRdsEvidence {
    BoundRdsEvidence::bind(check, finding, caller_evidence(check))
}

pub(super) fn price_queries(
    check: CheckId,
    queries: [ManagedDbQuery<'_>; 4],
) -> CheckPriceQueries<'_> {
    let [base, premium, previous, current] = queries;
    let adverse = match check {
        CheckId::ExtendedSupportPremium => premium,
        CheckId::PreviousGenerationDelta => previous,
    };
    CheckPriceQueries {
        base,
        adverse,
        current,
    }
}

fn managed_evidence<'a>(
    resource: &'a ResourceKey,
    engine: &'a EngineId,
    support: SupportWindow,
    query: ManagedDbQuery<'a>,
) -> RdsManagedDbEvidence<'a> {
    RdsManagedDbEvidence {
        resource,
        engine,
        cores: Some(query.cores),
        multi_az: Some(query.deployment == Deployment::MultiAzInstance),
        support: Some(support),
        sku: Some(query.sku),
        dimension_code: Some(query.dimension_code),
        currency: query.currency,
        at: query.at,
    }
}

fn price_evidence<'a>(
    resource: &'a ResourceKey,
    engine: &'a EngineId,
    support: SupportWindow,
    queries: [ManagedDbQuery<'a>; 4],
    check: CheckId,
) -> CheckPriceEvidence<'a> {
    let [base, premium, previous, current] = queries;
    let adverse = match check {
        CheckId::ExtendedSupportPremium => premium,
        CheckId::PreviousGenerationDelta => previous,
    };
    CheckPriceEvidence {
        base: (check == CheckId::ExtendedSupportPremium)
            .then_some(managed_evidence(resource, engine, support, base)),
        adverse: managed_evidence(resource, engine, support, adverse),
        current: (check == CheckId::PreviousGenerationDelta)
            .then_some(managed_evidence(resource, engine, support, current)),
    }
}

#[test]
fn live_price_projection_and_recovery() -> Result<(), Box<dyn std::error::Error>> {
    for check in [
        CheckId::ExtendedSupportPremium,
        CheckId::PreviousGenerationDelta,
    ] {
        fixture(check, |view, safe, finding, index, queries| {
            let caller_claim = caller_evidence(check);
            let engine = EngineId::parse("mysql")?;
            let support = SupportWindow::new(
                queries[0].support_start_seconds,
                queries[0].support_end_seconds,
            )?;
            let bound = BoundRdsEvidence::from_finding(
                view,
                check,
                finding,
                caller_claim,
                index,
                price_evidence(finding.resource(), &engine, support, queries, check),
            )?;
            let outcome = project_savings_row(
                view,
                safe,
                SavingsProjectionInput::new((
                    check,
                    finding,
                    bound,
                    price_queries(check, queries),
                    100,
                )),
                index,
            );
            assert!(matches!(outcome, Ok(csv)
                if csv.contains(",,USD,monthly,unknown\r\n")
                    && !csv.contains("129600")));
            Ok(())
        })?;
        fixture(check, |view, safe, finding, index, queries| {
            let result = project_savings_row(
                view,
                safe,
                SavingsProjectionInput::new((
                    check,
                    finding,
                    evidence(check, finding),
                    price_queries(check, queries),
                    100,
                )),
                index,
            );
            assert!(matches!(result, Ok(csv) if csv.contains("USD,monthly")));
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn absent_rate_and_recovery_are_not_claimed() -> Result<(), Box<dyn std::error::Error>> {
    fixture(
        CheckId::PreviousGenerationDelta,
        |view, safe, finding, index, queries| {
            let check = CheckId::PreviousGenerationDelta;
            let bound_evidence = evidence(check, finding);
            let valid = project_savings_row(
                view,
                safe,
                SavingsProjectionInput::new((
                    check,
                    finding,
                    bound_evidence,
                    price_queries(check, queries),
                    100,
                )),
                index,
            );
            assert!(matches!(valid, Ok(csv) if csv.contains("USD,monthly")));
            let absent = ManagedDbQuery {
                sku: "ABSENT",
                ..queries[2]
            };
            let result = project_savings_row(
                view,
                safe,
                SavingsProjectionInput::new((
                    check,
                    finding,
                    bound_evidence,
                    CheckPriceQueries {
                        adverse: absent,
                        ..price_queries(check, queries)
                    },
                    100,
                )),
                index,
            );
            assert!(matches!(result, Err(SavingsProjectionError::Unpriced)));
            let recovered = project_savings_row(
                view,
                safe,
                SavingsProjectionInput::new((
                    check,
                    finding,
                    evidence(check, finding),
                    price_queries(check, queries),
                    100,
                )),
                index,
            );
            assert!(matches!(recovered, Ok(csv) if csv.contains("USD,monthly")));
            Ok(())
        },
    )
}

#[test]
fn zero_lookback_precedes_rate_and_does_not_publish() -> Result<(), Box<dyn std::error::Error>> {
    fixture(
        CheckId::PreviousGenerationDelta,
        |view, safe, finding, index, queries| {
            let check = CheckId::PreviousGenerationDelta;
            let no_window = BoundRdsEvidence::bind(
                check,
                finding,
                super::RdsEvidence {
                    lookback_hours: Some(0),
                    observed_running_hours: Some(0),
                    extended_support_observed: false,
                    generation_class: super::GenerationClass::Previous,
                },
            );
            let result = project_savings_row(
                view,
                safe,
                SavingsProjectionInput::new((
                    check,
                    finding,
                    no_window,
                    CheckPriceQueries {
                        adverse: ManagedDbQuery {
                            sku: "ABSENT",
                            ..queries[2]
                        },
                        ..price_queries(check, queries)
                    },
                    100,
                )),
                index,
            );
            assert!(matches!(
                result,
                Err(SavingsProjectionError::NotPriced(
                    Classification::NotAssessed(NotAssessedReason::InvalidInterval)
                ))
            ));
            Ok(())
        },
    )
}
