use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{BillingPeriod, SAVINGS_CSV_HEADER};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wcloudwatch02::{
    CheckId, Classification, CleanupSafety, CloudWatchEvidence, CloudWatchSavingsInput,
    DebugLogEvidence, DestinationIngestion, DuplicateIngestionEvidence, EnvironmentTag,
    LinkCoverage, NotAssessedReason, SavingsCandidate, CloudWatchSavingsError,
    classify_with_prices as quote_with_prices, encode_savings_candidates,
    publish_savings_batch,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::quote::{ItemRateQuery, RateCandidate};
use inventory_fleet_core::Partition;
use serde_json::json;

fn key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Logs::LogGroup")?,
        id: ResourceId::parse("/aws/lambda/example")?,
    })
}

fn rule_id(check: CheckId) -> &'static [u8] {
    match check {
        CheckId::OldDebugRetention => b"aws.cloudwatch.old_debug_retention",
        CheckId::DuplicateIngestion => b"aws.cloudwatch.duplicate_ingestion",
    }
}

fn finding(source: &[u8], subject: &[u8], period: u64) -> Result<Finding, Box<dyn Error>> {
    finding_for(CheckId::OldDebugRetention, source, subject, period)
}

fn finding_for(
    check: CheckId,
    source: &[u8],
    subject: &[u8],
    period: u64,
) -> Result<Finding, Box<dyn Error>> {
    let scope = b"aws/123456789012";
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, scope)?,
        CoverageClass::Fresh,
        ReasonCode::None,
        1_773_964_800_000,
        1000,
        AmountBasis::Gross { usd_micros: 1 },
    )?;
    Ok(Finding::new(
        rule_id(check),
        b"2",
        subject,
        source,
        EvidenceReference::from_bytes([17; 32]),
        period,
        envelope,
    )?)
}

fn input<'a, 'input>(
    findings: &'input [&'a Finding],
    source_links: &'input [(&'a ResourceKey, &'a [u8])],
) -> SectionInput<'a, 'input> {
    SectionInput {
        id: "cloudwatch",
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
        resource_coverage: &[],
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    }
}

fn view_for<'a>(
    findings: &[&'a Finding],
    key: &'a ResourceKey,
    source: &'a [u8],
) -> AssessmentView<'a> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let source_links = [(key, source)];
    let mut builder = ViewBuilder::new();
    let mut section = input(findings, &source_links);
    section.resource_coverage = &coverage;
    builder.add_section(section).expect("valid fixture section");
    builder.finish()
}

fn view<'a>(finding: &'a Finding, key: &'a ResourceKey, source: &'a [u8]) -> AssessmentView<'a> {
    view_for(std::slice::from_ref(&finding), key, source)
}

fn safe_report<'a>(view: &AssessmentView<'a>) -> Result<ShareSafeReport<'a>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

const CW_SKU: &str = "CWTESTSKU";
const CW_DIMENSION: &str = "CWTESTSKU.CWTERM.SharedRate";
const CW_REGION: &str = "us-east-1";

fn price_index(amount: i128, currency: &str, unit: &str) -> Result<PriceIndex, Box<dyn Error>> {
    price_index_published(amount, currency, unit, "2026-03-01T12:30:45Z")
}

fn price_index_published(
    amount: i128,
    currency: &str,
    unit: &str,
    publication_date: &str,
) -> Result<PriceIndex, Box<dyn Error>> {
    let decimal = format_scaled(amount);
    let dimension = json!({
        "rateCode": CW_DIMENSION,
        "description": "CloudWatch Logs GB-month rate fixture",
        "unit": unit,
        "beginRange": "0",
        "endRange": "Inf",
        "appliesTo": [],
        "pricePerUnit": {(currency): decimal}
    });
    let source = serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": publication_date,
        "products": { (CW_SKU): { "sku": CW_SKU, "attributes": {
            "location": "US East (N. Virginia)", "regionCode": CW_REGION,
            "servicecode": "AmazonCloudWatch"
        } } },
        "terms": { "OnDemand": { (CW_SKU): { (format!("{CW_SKU}.CWTERM")): {
            "sku": CW_SKU, "offerTermCode": "CWTERM",
            "effectiveDate": "2026-01-01T00:00:00Z", "termAttributes": {},
            "priceDimensions": { (CW_DIMENSION): dimension }
        } } } }
    }))?;
    Ok(ingest_offer_file(Partition::Aws, Region::parse(CW_REGION)?, &source)?)
}

fn format_scaled(value: i128) -> String {
    let whole = value / 10_000_000_000;
    let fraction = value % 10_000_000_000;
    if fraction == 0 { whole.to_string() } else {
        format!("{whole}.{:010}", fraction.abs()).trim_end_matches('0').to_owned()
    }
}

fn quote_query<'a>(region: &'a Region, candidates: &'a [RateCandidate<'a>], currency: Currency) -> ItemRateQuery<'a> {
    const DIMENSIONS: [(&str, &str); 3] = [
        ("location", "US East (N. Virginia)"), ("regionCode", CW_REGION),
        ("servicecode", "AmazonCloudWatch"),
    ];
    const TERM_ATTRIBUTES: [(&str, &str); 0] = [];
    const APPLICABLE_TO: [&str; 0] = [];
    ItemRateQuery {
        partition: Partition::Aws, region, service_code: "AmazonCloudWatch",
        dimensions: &DIMENSIONS, candidates, term_attributes: &TERM_ATTRIBUTES,
        applicable_to: &APPLICABLE_TO, term_type: "OnDemand", currency,
        at: PriceInstant::parse("2026-03-02T00:00:00Z").expect("fixture date"), tier: 0,
    }
}

fn classify_with_prices(
    check: CheckId,
    evidence: CloudWatchEvidence,
    index: &PriceIndex,
    query: ItemRateQuery<'_>,
) -> Classification {
    quote_with_prices(check, evidence, index, query).classification()
}

fn classify(check: CheckId, evidence: CloudWatchEvidence, rate: Option<i128>) -> Classification {
    let Some(rate) = rate else {
        return Classification::NotAssessed(NotAssessedReason::PriceUnavailable);
    };
    let amount = rate.checked_mul(10_000_000_000).expect("test rate scaling");
    let index = price_index(amount, "USD", "GB-Mo").expect("fixture price index");
    let region = Region::parse(CW_REGION).expect("fixture region");
    let candidates = [RateCandidate { sku: CW_SKU, dimension_code: CW_DIMENSION }];
    match classify_with_prices(check, evidence, &index, quote_query(&region, &candidates, Currency::USD)) {
        Classification::Priced { monthly_savings } => Classification::Priced {
            monthly_savings: monthly_savings / 10_000_000_000,
        },
        other => other,
    }
}

fn candidate<'a>(
    view: &AssessmentView<'a>,
    evidence: CloudWatchEvidence,
    cleanup_safety: CleanupSafety,
) -> SavingsCandidate<'a> {
    candidate_for(view, CheckId::OldDebugRetention, evidence, Some(3), cleanup_safety)
}

fn candidate_for<'a>(
    view: &AssessmentView<'a>,
    check: CheckId,
    evidence: CloudWatchEvidence,
    rate: Option<i128>,
    cleanup_safety: CleanupSafety,
) -> SavingsCandidate<'a> {
    let finding = view
        .findings()
        .find(|finding| finding.finding().rule_id() == rule_id(check))
        .expect("fixture finding for check");
    let scaled_rate = rate.unwrap_or(3)
        .checked_mul(10_000_000_000)
        .expect("test rate scaling");
    let unit = if rate.is_some() { "GB-Mo" } else { "Requests" };
    let index = price_index(scaled_rate, "USD", unit).expect("fixture price index");
    let region = Region::parse(CW_REGION).expect("fixture region");
    let candidates = [RateCandidate { sku: CW_SKU, dimension_code: CW_DIMENSION }];
    SavingsCandidate::new(finding, check, evidence, &index, quote_query(&region, &candidates, Currency::USD), cleanup_safety)
}

fn project<'view, 'data>(
    view: &'view AssessmentView<'data>,
    safe_report: &ShareSafeReport,
    candidates: &'data [SavingsCandidate<'data>],
) -> Result<String, Box<dyn Error>>
where
    'view: 'data,
{
    Ok(encode_savings_candidates(
        view,
        safe_report,
        candidates,
        "USD",
        BillingPeriod::Monthly,
    )?)
}

fn debug_log(age: i128) -> DebugLogEvidence {
    DebugLogEvidence {
        environment_tag: Some(EnvironmentTag::Debug),
        last_event_age_days: Some(age),
        retained_bytes: Some(500),
        billed_gb_month: Some(2),
    }
}

fn debug_evidence() -> CloudWatchEvidence {
    CloudWatchEvidence::DebugLog(debug_log(31))
}

fn ingestion(groups: &[(i128, i128)]) -> DuplicateIngestionEvidence {
    DuplicateIngestionEvidence {
        primary_fingerprint: 7,
        link_coverage: LinkCoverage::Complete,
        observation_period_day: Some(100),
        destinations: groups
            .iter()
            .map(|&(group_id, gb)| DestinationIngestion {
                group_id,
                source_fingerprint: 7,
                billed: true,
                period_day: 100,
                ingested_bytes: 1000,
                billed_gb_month: Some(gb),
            })
            .collect(),
    }
}

fn duplicate_evidence() -> CloudWatchEvidence {
    CloudWatchEvidence::Ingestion(ingestion(&[(1, 2), (2, 1)]))
}

struct PolicyCase {
    check: CheckId,
    source: &'static [u8],
    valid: CloudWatchEvidence,
    rate: i128,
    expected_savings: i128,
    adverse: Vec<(CloudWatchEvidence, NotAssessedReason)>,
    counterexample: CloudWatchEvidence,
    counterexample_classification: Classification,
    hygiene: CloudWatchEvidence,
}

fn policy_cases() -> [PolicyCase; 2] {
    let mut debug_missing_quantity = debug_log(31);
    debug_missing_quantity.billed_gb_month = None;
    let mut debug_missing_age = debug_log(31);
    debug_missing_age.last_event_age_days = None;
    let mut debug_hygiene = debug_log(31);
    debug_hygiene.billed_gb_month = Some(0);

    let mut duplicate_missing_period = ingestion(&[(1, 2), (2, 1)]);
    duplicate_missing_period.observation_period_day = None;
    let mut duplicate_missing_scope = ingestion(&[(1, 2), (2, 1)]);
    duplicate_missing_scope.link_coverage = LinkCoverage::Partial;
    let mut duplicate_missing_quantity = ingestion(&[(1, 2), (2, 1)]);
    duplicate_missing_quantity.destinations[1].billed_gb_month = None;

    [
        PolicyCase {
            check: CheckId::OldDebugRetention,
            source: b"logs://debug-deployed",
            valid: debug_evidence(),
            rate: 3,
            expected_savings: 6,
            adverse: vec![
                (
                    CloudWatchEvidence::DebugLog(debug_missing_quantity),
                    NotAssessedReason::MissingBilledQuantity,
                ),
                (
                    CloudWatchEvidence::DebugLog(debug_missing_age),
                    NotAssessedReason::MissingLastEventCoverage,
                ),
            ],
            counterexample: CloudWatchEvidence::DebugLog(debug_log(30)),
            counterexample_classification: Classification::BelowThreshold {
                observed: 30,
                threshold: 30,
            },
            hygiene: CloudWatchEvidence::DebugLog(debug_hygiene),
        },
        PolicyCase {
            check: CheckId::DuplicateIngestion,
            source: b"logs://duplicate-deployed",
            valid: duplicate_evidence(),
            rate: 3,
            expected_savings: 3,
            adverse: vec![
                (
                    CloudWatchEvidence::Ingestion(duplicate_missing_period),
                    NotAssessedReason::MissingObservationPeriod,
                ),
                (
                    CloudWatchEvidence::Ingestion(duplicate_missing_scope),
                    NotAssessedReason::MissingSourceLinkage,
                ),
                (
                    CloudWatchEvidence::Ingestion(duplicate_missing_quantity),
                    NotAssessedReason::MissingBilledQuantity,
                ),
            ],
            counterexample: CloudWatchEvidence::Ingestion(ingestion(&[(1, 2)])),
            counterexample_classification: Classification::BelowThreshold {
                observed: 1,
                threshold: 2,
            },
            hygiene: CloudWatchEvidence::Ingestion(ingestion(&[(1, 0), (2, 0)])),
        },
    ]
}

#[test]
fn current_candidate_projects_and_stale_candidate_is_rejected_then_recovery_projects()
-> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let old_source = b"logs://old-observation";
    let current_source = b"logs://recovered-observation";
    let old_finding = finding(old_source, b"log-group-1", 17)?;
    let current_finding = finding(current_source, b"log-group-1", 18)?;

    let old_view = view(&old_finding, &resource, old_source);
    let old_candidate = candidate(&old_view, debug_evidence(), CleanupSafety::Clear);
    let initial_safe = safe_report(&old_view)?;
    assert!(
        encode_savings_candidates(
            &old_view,
            &initial_safe,
            std::slice::from_ref(&old_candidate),
            "USD",
            BillingPeriod::Monthly,
        )?
        .ends_with("123456789012,6,USD,monthly,known\r\n")
    );

    let coverage = [ResourceCoverageEvidence::new(
        &resource,
        Eligibility::Eligible,
        true,
        current_source,
    )];
    let mut builder = ViewBuilder::new();
    let old_findings = [&old_finding];
    let old_source_links = [(&resource, &old_source[..])];
    builder.add_section(input(&old_findings, &old_source_links))?;
    let current_findings = [&current_finding];
    let current_source_links = [(&resource, &current_source[..])];
    let mut replacement = input(&current_findings, &current_source_links);
    replacement.resource_coverage = &coverage;
    builder.replace_section(replacement)?;
    let recovered_view = builder.finish();
    assert_eq!(recovered_view.historical_sections().len(), 1);
    let recovered_safe = safe_report(&recovered_view)?;
    assert_eq!(
        encode_savings_candidates(
            &recovered_view,
            &recovered_safe,
            std::slice::from_ref(&old_candidate),
            "USD",
            BillingPeriod::Monthly,
        )?,
        SAVINGS_CSV_HEADER,
    );
    let recovered_candidate = candidate(&recovered_view, debug_evidence(), CleanupSafety::Clear);
    assert!(
        encode_savings_candidates(
            &recovered_view,
            &recovered_safe,
            std::slice::from_ref(&recovered_candidate),
            "USD",
            BillingPeriod::Monthly,
        )?
        .ends_with("123456789012,6,USD,monthly,known\r\n")
    );
    let blocked = candidate(&recovered_view, debug_evidence(), CleanupSafety::Protected);
    assert!(
        encode_savings_candidates(
            &recovered_view,
            &recovered_safe,
            std::slice::from_ref(&blocked),
            "USD",
            BillingPeriod::Monthly,
        )?
        .ends_with(",USD,monthly,unknown\r\n")
    );
    let exempt = candidate(
        &recovered_view,
        debug_evidence(),
        CleanupSafety::RetentionExempt,
    );
    assert!(
        encode_savings_candidates(
            &recovered_view,
            &recovered_safe,
            std::slice::from_ref(&exempt),
            "USD",
            BillingPeriod::Monthly,
        )?
        .ends_with(",USD,monthly,unknown\r\n")
    );
    let unknown = candidate(&recovered_view, debug_evidence(), CleanupSafety::Unknown);
    assert!(
        encode_savings_candidates(
            &recovered_view,
            &recovered_safe,
            std::slice::from_ref(&unknown),
            "USD",
            BillingPeriod::Monthly,
        )?
        .ends_with(",USD,monthly,unknown\r\n")
    );
    Ok(())
}

#[test]
fn public_policy_cases_price_adverse_and_recover_without_stale_rows()
-> Result<(), Box<dyn Error>> {
    for case in policy_cases() {
        let resource = key()?;
        let finding = finding_for(case.check, case.source, b"log-group-1", 40)?;
        let view = view(&finding, &resource, case.source);
        let safe = safe_report(&view)?;
        let bound = view.findings().next().expect("one policy finding");
        let expected_rule: &[u8] = match case.check {
            CheckId::OldDebugRetention => b"aws.cloudwatch.old_debug_retention",
            CheckId::DuplicateIngestion => b"aws.cloudwatch.duplicate_ingestion",
        };
        assert_eq!(bound.finding().rule_id(), expected_rule);
        assert_eq!(bound.finding().evidence_source(), case.source);
        assert_eq!(case.check.as_str().as_bytes(), &expected_rule[4..]);
        assert_eq!(
            classify(case.check, case.valid.clone(), Some(case.rate)),
            Classification::Priced {
                monthly_savings: case.expected_savings,
            }
        );

        let expected = format!(
            "{SAVINGS_CSV_HEADER}123456789012,{},USD,monthly,known\r\n",
            case.expected_savings
        );
        let accepted = candidate_for(
            &view,
            case.check,
            case.valid.clone(),
            Some(case.rate),
            CleanupSafety::Clear,
        );
        assert_eq!(
            project(&view, &safe, std::slice::from_ref(&accepted))?,
            expected
        );

        for (evidence, reason) in &case.adverse {
            assert_eq!(
                classify(case.check, evidence.clone(), Some(case.rate)),
                Classification::NotAssessed(*reason)
            );
            let rejected = candidate_for(
                &view,
                case.check,
                evidence.clone(),
                Some(case.rate),
                CleanupSafety::Clear,
            );
            assert_eq!(
                project(&view, &safe, std::slice::from_ref(&rejected))?,
                format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
            );
            let recovered = candidate_for(
                &view,
                case.check,
                case.valid.clone(),
                Some(case.rate),
                CleanupSafety::Clear,
            );
            assert_eq!(
                project(&view, &safe, std::slice::from_ref(&recovered))?,
                expected
            );
        }

        assert_eq!(
            classify(
                case.check,
                case.counterexample.clone(),
                Some(case.rate),
            ),
            case.counterexample_classification
        );
        let counterexample = candidate_for(
            &view,
            case.check,
            case.counterexample.clone(),
            Some(case.rate),
            CleanupSafety::Clear,
        );
        assert_eq!(
            project(&view, &safe, std::slice::from_ref(&counterexample))?,
            SAVINGS_CSV_HEADER
        );

        assert_eq!(
            classify(case.check, case.hygiene.clone(), Some(case.rate)),
            Classification::HygieneOnly
        );
        let hygiene = candidate_for(
            &view,
            case.check,
            case.hygiene.clone(),
            Some(case.rate),
            CleanupSafety::Clear,
        );
        assert_eq!(
            project(&view, &safe, std::slice::from_ref(&hygiene))?,
            SAVINGS_CSV_HEADER
        );

        let recovered = candidate_for(
            &view,
            case.check,
            case.valid.clone(),
            Some(case.rate),
            CleanupSafety::Clear,
        );
        assert_eq!(
            project(&view, &safe, std::slice::from_ref(&recovered))?,
            expected
        );
    }
    Ok(())
}

#[test]
fn wrong_finding_period_cannot_bind_to_a_different_observation() -> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let source = b"logs://period-binding";
    let finding = finding(source, b"period-subject", 61)?;
    let view = view(&finding, &resource, source);
    let safe = safe_report(&view)?;
    let bound = view.findings().next().expect("fixture finding");
    let region = Region::parse(CW_REGION)?;
    let candidates = [RateCandidate { sku: CW_SKU, dimension_code: CW_DIMENSION }];
    let index = price_index(30_000_000_000, "USD", "GB-Mo")?;
    let inputs = [CloudWatchSavingsInput {
        check: CheckId::OldDebugRetention,
        evidence: debug_evidence(),
        finding_stable_id: bound.stable_id(),
        finding_period: bound.finding().period() + 1,
        subject_key: b"period-subject",
        evidence_source: source,
        query: quote_query(&region, &candidates, Currency::USD),
        cleanup_safety: CleanupSafety::Clear,
    }];
    assert!(matches!(
        publish_savings_batch(
            &view,
            &safe,
            &inputs,
            &index,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchSavingsError::UnboundFinding),
    ));
    Ok(())
}
#[test]
fn typed_batch_api_binds_each_policy_to_its_deployed_finding() -> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let source = b"logs://separate-policy-findings";
    let debug_finding = finding_for(
        CheckId::OldDebugRetention,
        source,
        b"debug-log-group",
        55,
    )?;
    let duplicate_finding = finding_for(
        CheckId::DuplicateIngestion,
        source,
        b"duplicate-log-group",
        56,
    )?;
    let findings = [&debug_finding, &duplicate_finding];
    let view = view_for(&findings, &resource, source);
    let safe = safe_report(&view)?;
    let region = Region::parse(CW_REGION)?;
    let rate_candidates = [RateCandidate { sku: CW_SKU, dimension_code: CW_DIMENSION }];
    let query = quote_query(&region, &rate_candidates, Currency::USD);
    let index = price_index(30_000_000_000, "USD", "GB-Mo")?;
    let mut ranked = view.findings();
    let debug = ranked
        .find(|finding| finding.finding().rule_id() == rule_id(CheckId::OldDebugRetention))
        .expect("debug policy finding");
    let duplicate = view
        .findings()
        .find(|finding| finding.finding().rule_id() == rule_id(CheckId::DuplicateIngestion))
        .expect("duplicate policy finding");
    let inputs = [
        CloudWatchSavingsInput {
            check: CheckId::OldDebugRetention,
            evidence: debug_evidence(),
            finding_stable_id: debug.stable_id(),
            finding_period: debug.finding().period(),
            subject_key: b"debug-log-group",
            evidence_source: source,
            query,
            cleanup_safety: CleanupSafety::Clear,
        },
        CloudWatchSavingsInput {
            check: CheckId::DuplicateIngestion,
            evidence: duplicate_evidence(),
            finding_stable_id: duplicate.stable_id(),
            finding_period: duplicate.finding().period(),
            subject_key: b"duplicate-log-group",
            evidence_source: source,
            query,
            cleanup_safety: CleanupSafety::Clear,
        },
    ];
    let output = publish_savings_batch(
        &view,
        &safe,
        &inputs,
        &index,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(output.lines().count(), 3);
    assert_eq!(output.matches("123456789012,").count(), 2);
    assert!(output.contains("123456789012,6,USD,monthly,known\r\n"));
    assert!(output.contains("123456789012,3,USD,monthly,known\r\n"));

    let mismatched = [CloudWatchSavingsInput {
        check: CheckId::OldDebugRetention,
        evidence: debug_evidence(),
        finding_stable_id: duplicate.stable_id(),
        finding_period: duplicate.finding().period(),
        subject_key: b"duplicate-log-group",
        evidence_source: source,
        query,
        cleanup_safety: CleanupSafety::Clear,
    }];
    assert!(matches!(
        publish_savings_batch(
            &view,
            &safe,
            &mismatched,
            &index,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchSavingsError::UnboundFinding),
    ));
    let wrong_subject = [CloudWatchSavingsInput {
        subject_key: b"another-log-group",
        ..inputs[0].clone()
    }];
    assert!(matches!(
        publish_savings_batch(
            &view,
            &safe,
            &wrong_subject,
            &index,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchSavingsError::UnboundFinding),
    ));
    let wrong_source = [CloudWatchSavingsInput {
        evidence_source: b"logs://another-source",
        ..inputs[0].clone()
    }];
    assert!(matches!(
        publish_savings_batch(
            &view,
            &safe,
            &wrong_source,
            &index,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchSavingsError::UnboundFinding),
    ));
    let eur_candidates = [RateCandidate { sku: CW_SKU, dimension_code: CW_DIMENSION }];
    let failed_quote = [CloudWatchSavingsInput {
        check: CheckId::OldDebugRetention,
        evidence: debug_evidence(),
        finding_stable_id: debug.stable_id(),
        finding_period: debug.finding().period(),
        subject_key: b"debug-log-group",
        evidence_source: source,
        query: quote_query(&region, &eur_candidates, Currency::EUR),
        cleanup_safety: CleanupSafety::Clear,
    }];
    assert_eq!(
        publish_savings_batch(
            &view,
            &safe,
            &failed_quote,
            &index,
            "USD",
            BillingPeriod::Monthly,
        )?,
        format!(
            "{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n"
        ),
    );
    Ok(())
}

fn duplicate_evidence_collapses_per_subject_and_id_without_cross_policy_collapse()
-> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let source = b"logs://shared-deployed";
    let debug_finding = finding_for(
        CheckId::OldDebugRetention,
        source,
        b"shared-log-group",
        41,
    )?;
    let duplicate_finding = finding_for(
        CheckId::DuplicateIngestion,
        source,
        b"shared-log-group",
        41,
    )?;
    let findings = [&debug_finding, &duplicate_finding];
    let view = view_for(&findings, &resource, source);
    let safe = safe_report(&view)?;
    let mut bound = view.findings();
    let first = bound.next().expect("first policy finding");
    let second = bound.next().expect("second policy finding");
    assert!(bound.next().is_none());
    assert_ne!(first.stable_id(), second.stable_id());

    let candidates = [
        candidate_for(
            &view,
            CheckId::OldDebugRetention,
            debug_evidence(),
            Some(3),
            CleanupSafety::Clear,
        ),
        candidate_for(
            &view,
            CheckId::OldDebugRetention,
            debug_evidence(),
            Some(3),
            CleanupSafety::Clear,
        ),
        candidate_for(
            &view,
            CheckId::DuplicateIngestion,
            duplicate_evidence(),
            Some(3),
            CleanupSafety::Clear,
        ),
        candidate_for(
            &view,
            CheckId::DuplicateIngestion,
            duplicate_evidence(),
            Some(3),
            CleanupSafety::Clear,
        ),
    ];
    let csv = project(&view, &safe, &candidates)?;
    assert_eq!(csv.lines().count(), 3);
    assert_eq!(csv.matches("123456789012,").count(), 2);
    assert!(csv.contains("123456789012,6,USD,monthly,known\r\n"));
    assert!(csv.contains("123456789012,3,USD,monthly,known\r\n"));
    Ok(())
}

#[test]
fn future_or_unpublished_quotes_do_not_enter_a_savings_report() -> Result<(), Box<dyn Error>> {
    let evidence = debug_evidence();
    let resource = key()?;
    let source = b"logs://quote-temporal-binding";
    let finding = finding(source, b"temporal", 59)?;
    let view = view(&finding, &resource, source);
    let safe = safe_report(&view)?;
    let bound = view.findings().next().expect("fixture finding");
    let region = Region::parse(CW_REGION)?;
    let candidates = [RateCandidate { sku: CW_SKU, dimension_code: CW_DIMENSION }];

    let index = price_index(30_000_000_000, "USD", "GB-Mo")?;
    let mut before_publication = quote_query(&region, &candidates, Currency::USD);
    before_publication.at = PriceInstant::parse("2026-03-01T00:00:00Z")?;
    assert_eq!(
        classify_with_prices(
            CheckId::OldDebugRetention,
            evidence.clone(),
            &index,
            before_publication,
        ),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );

    let future_publication = price_index_published(
        30_000_000_000,
        "USD",
        "GB-Mo",
        "2026-03-21T12:30:45Z",
    )?;
    let mut after_publication = quote_query(&region, &candidates, Currency::USD);
    after_publication.at = PriceInstant::parse("2026-03-22T00:00:00Z")?;
    let future_candidate = SavingsCandidate::new(
        bound,
        CheckId::OldDebugRetention,
        evidence.clone(),
        &future_publication,
        after_publication,
        CleanupSafety::Clear,
    );
    assert_eq!(
        project(&view, &safe, std::slice::from_ref(&future_candidate))?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n"),
    );

    let future_query_finding = finding(source, b"future-query", 60)?;
    let future_query_view = view(&future_query_finding, &resource, source);
    let future_query_safe = safe_report(&future_query_view)?;
    let future_query_bound = future_query_view.findings().next().expect("fixture finding");
    let mut future_query = quote_query(&region, &candidates, Currency::USD);
    future_query.at = PriceInstant::parse("2026-03-21T00:00:00Z")?;
    let future_query_candidate = SavingsCandidate::new(
        future_query_bound,
        CheckId::OldDebugRetention,
        evidence,
        &index,
        future_query,
        CleanupSafety::Clear,
    );
    assert_eq!(
        project(
            &future_query_view,
            &future_query_safe,
            std::slice::from_ref(&future_query_candidate),
        )?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n"),
    );
    Ok(())
}

#[test]
fn typed_cloudwatch_quote_binds_currency_unit_date_and_sku() -> Result<(), Box<dyn Error>> {
    let evidence = debug_evidence();
    let region = Region::parse(CW_REGION)?;
    let candidates = [RateCandidate { sku: CW_SKU, dimension_code: CW_DIMENSION }];
    let valid_query = quote_query(&region, &candidates, Currency::USD);
    let usd_index = price_index(30_000_000_000, "USD", "GB-Mo")?;
    assert_eq!(
        classify_with_prices(CheckId::OldDebugRetention, evidence.clone(), &usd_index, valid_query),
        Classification::Priced { monthly_savings: 60_000_000_000 },
    );

    let fractional_rate = price_index(2_500_000_000, "USD", "GB-Mo")?;
    assert_eq!(
        classify_with_prices(CheckId::OldDebugRetention, evidence.clone(), &fractional_rate, valid_query),
        Classification::Priced { monthly_savings: 5_000_000_000 },
    );
    let eur_index = price_index(30_000_000_000, "EUR", "GB-Mo")?;
    assert_eq!(
        classify_with_prices(
            CheckId::OldDebugRetention,
            evidence.clone(),
            &eur_index,
            valid_query,
        ),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let eur_quote = quote_with_prices(
        CheckId::OldDebugRetention,
        evidence.clone(),
        &eur_index,
        quote_query(&region, &candidates, Currency::EUR),
    );
    assert_eq!(eur_quote.currency(), Currency::EUR);
    assert_eq!(
        eur_quote.classification(),
        Classification::Priced { monthly_savings: 60_000_000_000 },
    );
    assert_eq!(
        classify(CheckId::OldDebugRetention, evidence.clone(), None),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let wrong_unit = price_index(30_000_000_000, "USD", "Requests")?;
    assert_eq!(
        classify_with_prices(CheckId::OldDebugRetention, evidence.clone(), &wrong_unit, valid_query),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let wrong_currency = quote_query(&region, &candidates, Currency::EUR);
    assert_eq!(
        classify_with_prices(CheckId::OldDebugRetention, evidence.clone(), &usd_index, wrong_currency),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let mut wrong_date = valid_query;
    wrong_date.at = PriceInstant::parse("2025-12-01T00:00:00Z")?;
    assert_eq!(
        classify_with_prices(CheckId::OldDebugRetention, evidence.clone(), &usd_index, wrong_date),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let wrong_sku = [RateCandidate { sku: "UNKNOWN", dimension_code: CW_DIMENSION }];
    assert_eq!(
        classify_with_prices(CheckId::OldDebugRetention, evidence.clone(), &usd_index, quote_query(&region, &wrong_sku, Currency::USD)),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let wrong_dimension = [RateCandidate { sku: CW_SKU, dimension_code: "CWTESTSKU.OtherRate" }];
    assert_eq!(
        classify_with_prices(CheckId::OldDebugRetention, evidence.clone(), &usd_index, quote_query(&region, &wrong_dimension, Currency::USD)),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let mut wrong_service = valid_query;
    wrong_service.service_code = "AmazonEC2";
    assert_eq!(
        classify_with_prices(CheckId::OldDebugRetention, evidence.clone(), &usd_index, wrong_service),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let mut wrong_term = valid_query;
    wrong_term.term_type = "Reserved";
    assert_eq!(
        classify_with_prices(CheckId::OldDebugRetention, evidence, &usd_index, wrong_term),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let duplicate = duplicate_evidence();
    assert_eq!(
        classify_with_prices(CheckId::DuplicateIngestion, duplicate.clone(), &usd_index, valid_query),
        Classification::Priced { monthly_savings: 30_000_000_000 },
    );
    let mut incomplete_duplicate = match duplicate {
        CloudWatchEvidence::Ingestion(evidence) => evidence,
        CloudWatchEvidence::DebugLog(_) => unreachable!(),
    };
    incomplete_duplicate.observation_period_day = None;
    assert_eq!(
        classify_with_prices(
            CheckId::DuplicateIngestion,
            CloudWatchEvidence::Ingestion(incomplete_duplicate),
            &usd_index,
            valid_query,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservationPeriod),
    );
    Ok(())
}

#[test]
fn publication_and_quote_dates_must_not_exceed_observation_time() -> Result<(), Box<dyn Error>> {
    let evidence = debug_evidence();
    let region = Region::parse(CW_REGION)?;
    let candidates = [RateCandidate { sku: CW_SKU, dimension_code: CW_DIMENSION }];
    let same_day_unpublished = price_index(30_000_000_000, "USD", "GB-Mo")?;
    let mut before_publication = quote_query(&region, &candidates, Currency::USD);
    before_publication.at = PriceInstant::parse("2026-03-01T00:00:00Z")?;
    assert_eq!(
        classify_with_prices(
            CheckId::OldDebugRetention,
            evidence.clone(),
            &same_day_unpublished,
            before_publication,
        ),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );

    let resource = key()?;
    let source = b"logs://future-publication";
    let finding = finding(source, b"future-publication", 57)?;
    let view = view(&finding, &resource, source);
    let safe = safe_report(&view)?;
    let bound = view.findings().next().expect("fixture finding");
    let future_index = price_index_published(
        30_000_000_000,
        "USD",
        "GB-Mo",
        "2026-03-21T12:30:45Z",
    )?;
    let candidate = SavingsCandidate::new(
        bound,
        CheckId::OldDebugRetention,
        evidence.clone(),
        &future_index,
        quote_query(&region, &candidates, Currency::USD),
        CleanupSafety::Clear,
    );
    assert_eq!(
        project(&view, &safe, std::slice::from_ref(&candidate))?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n"),
    );

    let future_query_finding = finding(source, b"future-query", 58)?;
    let future_query_view = view(&future_query_finding, &resource, source);
    let future_query_safe = safe_report(&future_query_view)?;
    let future_query_bound = future_query_view.findings().next().expect("fixture finding");
    let ordinary_index = price_index(30_000_000_000, "USD", "GB-Mo")?;
    let mut after_observation = quote_query(&region, &candidates, Currency::USD);
    after_observation.at = PriceInstant::parse("2026-03-22T00:00:00Z")?;
    let future_query_candidate = SavingsCandidate::new(
        future_query_bound,
        CheckId::OldDebugRetention,
        evidence,
        &ordinary_index,
        after_observation,
        CleanupSafety::Clear,
    );
    assert_eq!(
        project(&future_query_view, &future_query_safe, std::slice::from_ref(&future_query_candidate))?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n"),
    );
    Ok(())
}

#[test]
fn candidate_currency_must_match_output_currency() -> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let source = b"logs://eur-quote";
    let finding = finding(source, b"eur", 52)?;
    let view = view(&finding, &resource, source);
    let safe = safe_report(&view)?;
    let bound = view.findings().next().expect("fixture finding");
    let index = price_index(30_000_000_000, "EUR", "GB-Mo")?;
    let region = Region::parse(CW_REGION)?;
    let rate_candidates = [RateCandidate { sku: CW_SKU, dimension_code: CW_DIMENSION }];
    let candidate = SavingsCandidate::new(
        bound,
        CheckId::OldDebugRetention,
        debug_evidence(),
        &index,
        quote_query(&region, &rate_candidates, Currency::EUR),
        CleanupSafety::Clear,
    );
    let error = project(&view, &safe, std::slice::from_ref(&candidate))
        .expect_err("USD output cannot serialize an EUR quote");
    assert!(matches!(
        error.downcast_ref::<CloudWatchSavingsError>(),
        Some(CloudWatchSavingsError::CurrencyMismatch),
    ));
    let output = encode_savings_candidates(
        &view,
        &safe,
        std::slice::from_ref(&candidate),
        "EUR",
        BillingPeriod::Monthly,
    )?;
    assert!(output.ends_with("123456789012,6,EUR,monthly,known\r\n"));
    Ok(())
}

#[test]
fn fractional_cloudwatch_quote_preserves_priced_precision() -> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let source = b"logs://fractional-quote";
    let finding = finding(source, b"fractional", 53)?;
    let view = view(&finding, &resource, source);
    let safe = safe_report(&view)?;
    let bound = view.findings().next().expect("fixture finding");
    let index = price_index(2_500_000_000, "USD", "GB-Mo")?;
    let region = Region::parse(CW_REGION)?;
    let rate_candidates = [RateCandidate { sku: CW_SKU, dimension_code: CW_DIMENSION }];
    let candidate = SavingsCandidate::new(
        bound,
        CheckId::OldDebugRetention,
        debug_evidence(),
        &index,
        quote_query(&region, &rate_candidates, Currency::USD),
        CleanupSafety::Clear,
    );
    assert_eq!(
        project(&view, &safe, std::slice::from_ref(&candidate))?,
        format!("{SAVINGS_CSV_HEADER}123456789012,0.5,USD,monthly,known\r\n"),
    );
    Ok(())
}

#[test]
fn failed_typed_quote_projects_unknown_instead_of_savings() -> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let source = b"logs://currency-mismatch";
    let finding = finding(source, b"mismatch", 51)?;
    let view = view(&finding, &resource, source);
    let safe = safe_report(&view)?;
    let unpriced = candidate_for(&view, CheckId::OldDebugRetention, debug_evidence(), None, CleanupSafety::Clear);
    assert_eq!(
        project(&view, &safe, std::slice::from_ref(&unpriced))?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n"),
    );
    Ok(())
}

#[test]
fn duplicate_protection_and_retention_block_cleanup_guidance() -> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let source = b"logs://duplicate-protection";
    let finding = finding_for(
        CheckId::DuplicateIngestion,
        source,
        b"protected-log-group",
        42,
    )?;
    let view = view(&finding, &resource, source);
    let safe = safe_report(&view)?;
    for safety in [
        CleanupSafety::Protected,
        CleanupSafety::RetentionExempt,
        CleanupSafety::Unknown,
    ] {
        let blocked = candidate_for(
            &view,
            CheckId::DuplicateIngestion,
            duplicate_evidence(),
            Some(3),
            safety,
        );
        assert_eq!(
            project(&view, &safe, std::slice::from_ref(&blocked))?,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
        );
    }
    Ok(())
}
