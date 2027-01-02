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

use std::collections::BTreeSet;
use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, Finding, ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, FindingView, ResourceCoverageEvidence,
    ResourceDenominator, ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::quote::{ItemRateQuery, RateCandidate};
use inventory_assessment::report::csv::savings::{BillingPeriod, SAVINGS_CSV_HEADER};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wcloudwatch02::{
    CheckId, Classification, CleanupSafety, CloudWatchEvidence, CloudWatchEvidenceBinding,
    CloudWatchSavingsError, CloudWatchSavingsInput, DebugLogEvidence, DebugRetentionStatus,
    DestinationIngestion, DuplicateIngestionEvidence, EnvironmentTag, LinkCoverage,
    NotAssessedReason, ReplicationStatus, SavingsCandidate,
    classify_with_prices as quote_with_prices, cloudwatch_evidence_reference,
    encode_savings_candidates, publish_savings_batch,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use serde_json::json;
macro_rules! ensure {
    ($condition:expr $(,)?) => {
        if !$condition {
            return Err(stringify!($condition).to_owned().into());
        }
    };
    ($condition:expr, $($message:tt)+) => {
        if !$condition {
            return Err(format!($($message)+).into());
        }
    };
}

macro_rules! ensure_eq {
    ($left:expr, $right:expr $(,)?) => {
        if $left != $right {
            return Err(format!("{} != {}", stringify!($left), stringify!($right)).into());
        }
    };
}

macro_rules! ensure_ne {
    ($left:expr, $right:expr $(,)?) => {
        if $left == $right {
            return Err(format!("{} == {}", stringify!($left), stringify!($right)).into());
        }
    };
}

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
    let resource = key()?;
    finding_for_evidence_at(
        CheckId::OldDebugRetention,
        source,
        subject,
        period,
        b"aws/123456789012",
        &resource,
        &debug_evidence(),
    )
}

fn finding_for(
    check: CheckId,
    source: &[u8],
    subject: &[u8],
    period: u64,
) -> Result<Finding, Box<dyn Error>> {
    let resource = key()?;
    let evidence = match check {
        CheckId::OldDebugRetention => debug_evidence(),
        CheckId::DuplicateIngestion => duplicate_evidence(),
    };
    finding_for_evidence_at(
        check,
        source,
        subject,
        period,
        b"aws/123456789012",
        &resource,
        &evidence,
    )
}

fn finding_for_evidence_at(
    check: CheckId,
    source: &[u8],
    subject: &[u8],
    period: u64,
    scope: &[u8],
    resource: &ResourceKey,
    evidence: &CloudWatchEvidence,
) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, scope)?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_773_532_800_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Uncertain { usd_micros: 0 },
    })?;
    let evidence_copy = bind_unbound_fixture_to_supplier(evidence.clone(), resource, source);
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: rule_id(check),
            rule_version: b"2",
            subject_key: subject,
            evidence_source: source,
            evidence_reference: cloudwatch_evidence_reference(check, &evidence_copy, source),
            period,
            envelope,
        },
    )?)
}

fn input<'a, 'input>(
    findings: &'input [&'a Finding],
    source_links: &'input [(&'a ResourceKey, &'a [u8])],
) -> SectionInput<'a, 'input> {
    SectionInput {
        id: "cloudwatch",
        status: if findings.is_empty() {
            SectionStatus::Complete
        } else {
            SectionStatus::Partial
        },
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
) -> Result<AssessmentView<'a>, inventory_assessment::evidence::view::ViewError> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let source_links = [(key, source)];
    let mut bindings: Vec<_> = findings
        .iter()
        .map(|finding| FindingResourceBinding::new(finding, key))
        .collect();
    bindings.sort_by_key(|binding| binding.finding().stable_id());
    let mut builder = ViewBuilder::new();
    let mut section = input(findings, &source_links);
    section.resource_coverage = &coverage;
    builder.add_section_with_finding_resources(section, &bindings)?;
    Ok(builder.finish())
}

fn view<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
    source: &'a [u8],
) -> Result<AssessmentView<'a>, inventory_assessment::evidence::view::ViewError> {
    scoped_view(finding, key, source)
}

fn raw_view<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
    source: &'a [u8],
) -> Result<AssessmentView<'a>, inventory_assessment::evidence::view::ViewError> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let source_links = [(key, source)];
    let mut builder = ViewBuilder::new();
    let mut section = input(std::slice::from_ref(&finding), &source_links);
    section.resource_coverage = &coverage;
    builder.add_section(section)?;
    Ok(builder.finish())
}
fn scoped_view<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
    source: &'a [u8],
) -> Result<AssessmentView<'a>, inventory_assessment::evidence::view::ViewError> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let source_links = [(key, source)];
    let bindings = [FindingResourceBinding::new(finding, key)];
    let mut builder = ViewBuilder::new();
    let mut section = input(std::slice::from_ref(&finding), &source_links);
    section.resource_coverage = &coverage;
    builder.add_section_with_finding_resources(section, &bindings)?;
    Ok(builder.finish())
}

fn scoped_view_pair<'a>(
    findings: &[&'a Finding],
    resources: &[&'a ResourceKey],
    sources: &[&'a [u8]],
) -> Result<AssessmentView<'a>, inventory_assessment::evidence::view::ViewError> {
    let [
        (first_finding, first_resource, first_source),
        (second_finding, second_resource, second_source),
    ] = match (findings, resources, sources) {
        (
            [first_finding, second_finding],
            [first_resource, second_resource],
            [first_source, second_source],
        ) => [
            (first_finding, first_resource, first_source),
            (second_finding, second_resource, second_source),
        ],
        _ => return Err(inventory_assessment::evidence::view::ViewError::FindingWithoutEvidence),
    };
    let coverage = [
        ResourceCoverageEvidence::new(first_resource, Eligibility::Eligible, true, first_source),
        ResourceCoverageEvidence::new(second_resource, Eligibility::Eligible, true, second_source),
    ];
    let source_links = [
        (*first_resource, *first_source),
        (*second_resource, *second_source),
    ];
    let mut builder = ViewBuilder::new();
    let mut section = input(findings, &source_links);
    section.resource_coverage = &coverage;
    section.eligible_resources = ResourceDenominator::Known {
        eligible: 2,
        observed: 2,
    };
    let bindings = [
        FindingResourceBinding::new(first_finding, first_resource),
        FindingResourceBinding::new(second_finding, second_resource),
    ];
    builder.add_section_with_finding_resources(section, &bindings)?;
    Ok(builder.finish())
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
        "publicationDate": "2026-03-01T12:30:45Z",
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
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse(CW_REGION)?,
        &source,
    )?)
}

fn format_scaled(value: i128) -> String {
    let whole = value / 10_000_000_000;
    let fraction = value % 10_000_000_000;
    if fraction == 0 {
        whole.to_string()
    } else {
        format!("{whole}.{:010}", fraction.abs())
            .trim_end_matches('0')
            .to_owned()
    }
}

fn quote_query<'a>(
    region: &'a Region,
    candidates: &'a [RateCandidate<'a>],
    currency: Currency,
) -> Result<ItemRateQuery<'a>, Box<dyn Error>> {
    const DIMENSIONS: [(&str, &str); 3] = [
        ("location", "US East (N. Virginia)"),
        ("regionCode", CW_REGION),
        ("servicecode", "AmazonCloudWatch"),
    ];
    const TERM_ATTRIBUTES: [(&str, &str); 0] = [];
    const APPLICABLE_TO: [&str; 0] = [];
    Ok(ItemRateQuery {
        partition: Partition::Aws,
        region,
        service_code: "AmazonCloudWatch",
        dimensions: &DIMENSIONS,
        candidates,
        term_attributes: &TERM_ATTRIBUTES,
        applicable_to: &APPLICABLE_TO,
        term_type: "OnDemand",
        currency,
        at: PriceInstant::parse("2026-03-15T00:00:00Z")?,
        tier: 0,
    })
}

fn classify_with_prices(
    check: CheckId,
    evidence: CloudWatchEvidence,
    index: &PriceIndex,
    query: ItemRateQuery<'_>,
) -> Classification {
    quote_with_prices(check, evidence, index, query).classification()
}

fn classify(
    check: CheckId,
    evidence: CloudWatchEvidence,
    rate: i128,
) -> Result<Classification, Box<dyn Error>> {
    let amount = rate
        .checked_mul(10_000_000_000)
        .ok_or("fixture rate scaling overflow")?;
    let index = price_index(amount, "USD", "GB-Mo")?;
    let region = Region::parse(CW_REGION)?;
    let candidates = [RateCandidate {
        sku: CW_SKU,
        dimension_code: CW_DIMENSION,
    }];
    match quote_with_prices(
        check,
        evidence,
        &index,
        quote_query(&region, &candidates, Currency::USD)?,
    )
    .classification()
    {
        Classification::Priced { monthly_savings } => Ok(Classification::Priced {
            monthly_savings: monthly_savings / 10_000_000_000,
        }),
        other => Ok(other),
    }
}

fn candidate<'a>(
    view: &AssessmentView<'a>,
    evidence: CloudWatchEvidence,
    cleanup_safety: CleanupSafety,
) -> Result<SavingsCandidate<'a>, Box<dyn Error>> {
    candidate_for(
        view,
        CheckId::OldDebugRetention,
        evidence,
        3,
        cleanup_safety,
    )
}

fn unpriced_candidate<'a>(
    view: &AssessmentView<'a>,
    check: CheckId,
    evidence: CloudWatchEvidence,
    cleanup_safety: CleanupSafety,
) -> Result<SavingsCandidate<'a>, Box<dyn Error>> {
    let finding = view
        .findings()
        .find(|finding| finding.finding().rule_id() == rule_id(check))
        .ok_or("fixture finding for check")?;
    let index = price_index(30_000_000_000, "EUR", "GB-Mo")?;
    let region = Region::parse(CW_REGION)?;
    let candidates = [RateCandidate {
        sku: CW_SKU,
        dimension_code: CW_DIMENSION,
    }];
    Ok(SavingsCandidate::new(
        finding,
        check,
        bind_unbound_fixture_to_finding(evidence, finding),
        &index,
        quote_query(&region, &candidates, Currency::USD)?,
        cleanup_safety,
    ))
}

fn candidate_for<'a>(
    view: &AssessmentView<'a>,
    check: CheckId,
    evidence: CloudWatchEvidence,
    rate: i128,
    cleanup_safety: CleanupSafety,
) -> Result<SavingsCandidate<'a>, Box<dyn Error>> {
    let finding = view
        .findings()
        .find(|finding| finding.finding().rule_id() == rule_id(check))
        .ok_or("fixture finding for check")?;
    candidate_from_finding(finding, check, evidence, rate, cleanup_safety)
}

fn candidate_from_finding<'a>(
    finding: FindingView<'a>,
    check: CheckId,
    evidence: CloudWatchEvidence,
    rate: i128,
    cleanup_safety: CleanupSafety,
) -> Result<SavingsCandidate<'a>, Box<dyn Error>> {
    let scaled_rate = rate
        .checked_mul(10_000_000_000)
        .ok_or("fixture rate scaling overflow")?;
    let index = price_index(scaled_rate, "USD", "GB-Mo")?;
    let region = Region::parse(CW_REGION)?;
    let candidates = [RateCandidate {
        sku: CW_SKU,
        dimension_code: CW_DIMENSION,
    }];
    Ok(SavingsCandidate::new(
        finding,
        check,
        bind_unbound_fixture_to_finding(evidence, finding),
        &index,
        quote_query(&region, &candidates, Currency::USD)?,
        cleanup_safety,
    ))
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

fn project_fixture_evidence(
    resource: &ResourceKey,
    source: &[u8],
    check: CheckId,
    evidence: CloudWatchEvidence,
    rate: i128,
) -> Result<String, Box<dyn Error>> {
    let subject = resource.id.as_str().as_bytes();
    let finding = finding_for_evidence_at(
        check,
        source,
        &subject,
        80,
        b"aws/123456789012",
        resource,
        &evidence,
    )?;
    let view = view(&finding, resource, source)?;
    let safe = safe_report(&view)?;
    let candidate = candidate_for(&view, check, evidence, rate, CleanupSafety::Clear)?;
    project(&view, &safe, std::slice::from_ref(&candidate))
}

fn bind_evidence_to_supplier(
    mut evidence: CloudWatchEvidence,
    resource: &ResourceKey,
    source: &[u8],
) -> CloudWatchEvidence {
    let resource_digest = *resource.digest().as_bytes();
    let source_digest = *blake3::hash(source).as_bytes();
    match &mut evidence {
        CloudWatchEvidence::DebugLog(debug) => {
            debug.supplier_resource_digest = resource_digest;
            debug.supplier_source_digest = source_digest;
        }
        CloudWatchEvidence::Ingestion(ingestion) => {
            ingestion.supplier_resource_digest = resource_digest;
            ingestion.supplier_source_digest = source_digest;
        }
    }
    evidence
}

fn evidence_supplier_is_unbound(evidence: &CloudWatchEvidence) -> bool {
    match evidence {
        CloudWatchEvidence::DebugLog(debug) => {
            debug.supplier_resource_digest == [0; 32] && debug.supplier_source_digest == [0; 32]
        }
        CloudWatchEvidence::Ingestion(ingestion) => {
            ingestion.supplier_resource_digest == [0; 32]
                && ingestion.supplier_source_digest == [0; 32]
        }
    }
}

fn bind_unbound_fixture_to_supplier(
    evidence: CloudWatchEvidence,
    resource: &ResourceKey,
    source: &[u8],
) -> CloudWatchEvidence {
    if evidence_supplier_is_unbound(&evidence) {
        bind_evidence_to_supplier(evidence, resource, source)
    } else {
        evidence
    }
}

fn bind_unbound_fixture_to_finding(
    evidence: CloudWatchEvidence,
    finding: FindingView<'_>,
) -> CloudWatchEvidence {
    bind_unbound_fixture_to_supplier(
        evidence,
        finding.resource(),
        finding.finding().evidence_source(),
    )
}

fn evidence_binding<'a>(
    finding: FindingView<'a>,
    evidence: CloudWatchEvidence,
) -> Option<CloudWatchEvidenceBinding<'a>> {
    let check = if finding.finding().rule_id() == rule_id(CheckId::OldDebugRetention) {
        CheckId::OldDebugRetention
    } else {
        CheckId::DuplicateIngestion
    };
    CloudWatchEvidenceBinding::new(
        finding,
        check,
        bind_unbound_fixture_to_finding(evidence, finding),
    )
}

fn debug_log(age: i128) -> DebugLogEvidence {
    DebugLogEvidence {
        supplier_resource_digest: [0; 32],
        supplier_source_digest: [0; 32],
        environment_tag: Some(EnvironmentTag::Debug),
        retention_status: DebugRetentionStatus::Eligible,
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
        supplier_resource_digest: [0; 32],
        supplier_source_digest: [0; 32],
        primary_fingerprint: 7,
        primary_group_id: Some(1),
        link_coverage: LinkCoverage::Complete,
        replication_status: ReplicationStatus::ConfirmedNotReplicated,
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

fn ingestion_with_replication(
    groups: &[(i128, i128)],
    replication_status: ReplicationStatus,
) -> DuplicateIngestionEvidence {
    let mut evidence = ingestion(groups);
    evidence.replication_status = replication_status;
    evidence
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
    let mut debug_active_retention = debug_log(31);
    debug_active_retention.retention_status = DebugRetentionStatus::ActiveRetention;
    let mut debug_security_exception = debug_log(31);
    debug_security_exception.retention_status = DebugRetentionStatus::SecurityOrDebuggingException;
    let mut debug_unknown_retention = debug_log(31);
    debug_unknown_retention.retention_status = DebugRetentionStatus::Unknown;

    let mut duplicate_missing_period = ingestion(&[(1, 2), (2, 1)]);
    duplicate_missing_period.observation_period_day = None;
    let mut duplicate_missing_scope = ingestion(&[(1, 2), (2, 1)]);
    duplicate_missing_scope.link_coverage = LinkCoverage::Partial;
    let mut duplicate_missing_quantity = ingestion(&[(1, 2), (2, 1)]);
    if let Some(destination) = duplicate_missing_quantity.destinations.get_mut(1) {
        destination.billed_gb_month = None;
    }

    [
        PolicyCase {
            check: CheckId::OldDebugRetention,
            source: b"logs://debug-deployed",
            valid: debug_evidence(),
            rate: 3,
            expected_savings: 6,
            adverse: vec![
                (
                    CloudWatchEvidence::DebugLog(debug_active_retention),
                    NotAssessedReason::ProtectedOrExempt,
                ),
                (
                    CloudWatchEvidence::DebugLog(debug_security_exception),
                    NotAssessedReason::ProtectedOrExempt,
                ),
                (
                    CloudWatchEvidence::DebugLog(debug_unknown_retention),
                    NotAssessedReason::ProtectionStateUnknown,
                ),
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
    let scoped_subject = resource.id.as_str().as_bytes();
    let old_finding = finding(old_source, &scoped_subject, 17)?;
    let current_finding = finding(current_source, &scoped_subject, 18)?;

    let old_view = view(&old_finding, &resource, old_source)?;
    let old_candidate = candidate(&old_view, debug_evidence(), CleanupSafety::Clear)?;
    let initial_safe = safe_report(&old_view)?;
    ensure!(
        encode_savings_candidates(
            &old_view,
            &initial_safe,
            std::slice::from_ref(&old_candidate),
            "USD",
            BillingPeriod::Monthly,
        )?
        .ends_with("123456789012,6,USD,monthly,known\r\n")
    );

    let old_coverage = [ResourceCoverageEvidence::new(
        &resource,
        Eligibility::Eligible,
        true,
        old_source,
    )];
    let current_coverage = [ResourceCoverageEvidence::new(
        &resource,
        Eligibility::Eligible,
        true,
        current_source,
    )];
    let mut builder = ViewBuilder::new();
    let old_findings = [&old_finding];
    let old_source_links = [(&resource, &old_source[..])];
    let old_bindings = [FindingResourceBinding::new(&old_finding, &resource)];
    let mut old_input = input(&old_findings, &old_source_links);
    old_input.eligible_resources = ResourceDenominator::Known {
        eligible: 1,
        observed: 1,
    };
    old_input.resource_coverage = &old_coverage;
    builder.add_section_with_finding_resources(old_input, &old_bindings)?;
    let current_findings = [&current_finding];
    let current_source_links = [(&resource, &current_source[..])];
    let mut replacement = input(&current_findings, &current_source_links);
    replacement.eligible_resources = ResourceDenominator::Known {
        eligible: 1,
        observed: 1,
    };
    replacement.resource_coverage = &current_coverage;
    let current_bindings = [FindingResourceBinding::new(&current_finding, &resource)];
    builder.replace_section_with_finding_resources(replacement, &current_bindings)?;
    let recovered_view = builder.finish();
    ensure_eq!(recovered_view.historical_sections().len(), 1);
    let recovered_safe = safe_report(&recovered_view)?;
    ensure_eq!(
        encode_savings_candidates(
            &recovered_view,
            &recovered_safe,
            std::slice::from_ref(&old_candidate),
            "USD",
            BillingPeriod::Monthly,
        )?,
        SAVINGS_CSV_HEADER,
    );
    let recovered_candidate = candidate(&recovered_view, debug_evidence(), CleanupSafety::Clear)?;
    ensure!(
        encode_savings_candidates(
            &recovered_view,
            &recovered_safe,
            std::slice::from_ref(&recovered_candidate),
            "USD",
            BillingPeriod::Monthly,
        )?
        .ends_with("123456789012,6,USD,monthly,known\r\n")
    );
    let guard_evidence = debug_evidence();
    ensure_eq!(
        classify(CheckId::OldDebugRetention, guard_evidence.clone(), 3)?,
        Classification::Priced { monthly_savings: 6 },
    );
    let clear_baseline = candidate(
        &recovered_view,
        guard_evidence.clone(),
        CleanupSafety::Clear,
    )?;
    let clear_csv = encode_savings_candidates(
        &recovered_view,
        &recovered_safe,
        std::slice::from_ref(&clear_baseline),
        "USD",
        BillingPeriod::Monthly,
    )?;
    ensure!(clear_csv.ends_with("123456789012,6,USD,monthly,known\r\n"));

    for safety in [CleanupSafety::Protected, CleanupSafety::RetentionExempt] {
        let blocked = candidate(&recovered_view, guard_evidence.clone(), safety)?;
        let blocked_csv = encode_savings_candidates(
            &recovered_view,
            &recovered_safe,
            std::slice::from_ref(&blocked),
            "USD",
            BillingPeriod::Monthly,
        )?;
        ensure!(blocked_csv.ends_with("123456789012,,USD,monthly,unknown\r\n"));

        let recovered = candidate(
            &recovered_view,
            guard_evidence.clone(),
            CleanupSafety::Clear,
        )?;
        ensure_eq!(
            encode_savings_candidates(
                &recovered_view,
                &recovered_safe,
                std::slice::from_ref(&recovered),
                "USD",
                BillingPeriod::Monthly,
            )?,
            clear_csv,
        );
    }
    let unknown = candidate(&recovered_view, guard_evidence, CleanupSafety::Unknown)?;
    ensure!(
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
fn public_policy_cases_price_adverse_and_recover_without_stale_rows() -> Result<(), Box<dyn Error>>
{
    for case in policy_cases() {
        let resource = key()?;
        let subject = resource.id.as_str().as_bytes();
        let valid = bind_unbound_fixture_to_supplier(case.valid.clone(), &resource, case.source);
        let finding = finding_for_evidence_at(
            case.check,
            case.source,
            &subject,
            40,
            b"aws/123456789012",
            &resource,
            &valid,
        )?;
        let view = view(&finding, &resource, case.source)?;
        let safe = safe_report(&view)?;
        let bound = view.findings().next().ok_or("one policy finding")?;
        let expected_rule: &[u8] = match case.check {
            CheckId::OldDebugRetention => b"aws.cloudwatch.old_debug_retention",
            CheckId::DuplicateIngestion => b"aws.cloudwatch.duplicate_ingestion",
        };
        ensure_eq!(bound.finding().rule_id(), expected_rule);
        ensure_eq!(bound.finding().evidence_source(), case.source);
        ensure_eq!(
            expected_rule.strip_prefix(b"aws."),
            Some(case.check.as_str().as_bytes()),
        );
        ensure_eq!(
            classify(case.check, case.valid.clone(), case.rate)?,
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
            valid.clone(),
            case.rate,
            CleanupSafety::Clear,
        )?;
        ensure_eq!(
            project(&view, &safe, std::slice::from_ref(&accepted))?,
            expected
        );

        for (evidence, reason) in &case.adverse {
            ensure_eq!(
                classify(case.check, evidence.clone(), case.rate)?,
                Classification::NotAssessed(*reason)
            );
            ensure_eq!(
                project_fixture_evidence(
                    &resource,
                    case.source,
                    case.check,
                    evidence.clone(),
                    case.rate,
                )?,
                format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
            );
            let recovered = candidate_for(
                &view,
                case.check,
                valid.clone(),
                case.rate,
                CleanupSafety::Clear,
            )?;
            ensure_eq!(
                project(&view, &safe, std::slice::from_ref(&recovered))?,
                expected
            );
        }

        ensure_eq!(
            classify(case.check, case.counterexample.clone(), case.rate)?,
            case.counterexample_classification
        );
        ensure_eq!(
            project_fixture_evidence(
                &resource,
                case.source,
                case.check,
                case.counterexample.clone(),
                case.rate,
            )?,
            SAVINGS_CSV_HEADER
        );

        ensure_eq!(
            classify(case.check, case.hygiene.clone(), case.rate)?,
            Classification::HygieneOnly
        );
        ensure_eq!(
            project_fixture_evidence(
                &resource,
                case.source,
                case.check,
                case.hygiene.clone(),
                case.rate,
            )?,
            SAVINGS_CSV_HEADER
        );

        let recovered = candidate_for(&view, case.check, valid, case.rate, CleanupSafety::Clear)?;
        ensure_eq!(
            project(&view, &safe, std::slice::from_ref(&recovered))?,
            expected
        );
    }
    Ok(())
}

#[test]
fn duplicate_primary_identity_is_evidence_bound_at_public_boundary() -> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let source = b"logs://primary-identity";
    let mut primary_is_group_nine = ingestion(&[(1, 2), (9, 8)]);
    primary_is_group_nine.primary_group_id = Some(9);
    let ingestion_primary_is_group_nine = CloudWatchEvidence::Ingestion(primary_is_group_nine);
    let finding = finding_for_evidence_at(
        CheckId::DuplicateIngestion,
        source,
        resource.id.as_str().as_bytes(),
        41,
        b"aws/123456789012",
        &resource,
        &ingestion_primary_is_group_nine,
    )?;
    let view = raw_view(&finding, &resource, source)?;
    let safe = safe_report(&view)?;

    let accepted = candidate_for(
        &view,
        CheckId::DuplicateIngestion,
        ingestion_primary_is_group_nine,
        1,
        CleanupSafety::Clear,
    )?;
    ensure_eq!(
        project(&view, &safe, &[accepted])?,
        format!("{SAVINGS_CSV_HEADER}123456789012,2,USD,monthly,known\r\n"),
    );
    let bound = view.findings().next().ok_or("duplicate policy binding")?;
    ensure_eq!(
        bound.finding().rule_id(),
        b"aws.cloudwatch.duplicate_ingestion"
    );
    ensure_eq!(bound.finding().evidence_source(), source);

    let missing_primary = DuplicateIngestionEvidence {
        primary_group_id: None,
        ..ingestion(&[(9, 8), (1, 2)])
    };
    let rejected = candidate_for(
        &view,
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(missing_primary),
        1,
        CleanupSafety::Clear,
    )?;
    ensure_eq!(
        project(&view, &safe, &[rejected])?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n"),
    );
    Ok(())
}

#[test]
fn duplicate_evidence_collapses_per_subject_and_id_without_cross_policy_collapse()
-> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let source = b"logs://shared-deployed";
    let resource_subject = resource.id.as_str().as_bytes();
    let debug_finding = finding_for(CheckId::OldDebugRetention, source, resource_subject, 41)?;
    let duplicate_finding = finding_for(CheckId::DuplicateIngestion, source, resource_subject, 41)?;
    let findings = [&debug_finding, &duplicate_finding];
    let view = view_for(&findings, &resource, source)?;
    let safe = safe_report(&view)?;
    let mut bound = view.findings();
    let first = bound.next().ok_or("first policy finding")?;
    let second = bound.next().ok_or("second policy finding")?;
    ensure!(bound.next().is_none());
    ensure_ne!(first.stable_id(), second.stable_id());

    let candidates = [
        candidate_for(
            &view,
            CheckId::OldDebugRetention,
            debug_evidence(),
            3,
            CleanupSafety::Clear,
        )?,
        candidate_for(
            &view,
            CheckId::OldDebugRetention,
            debug_evidence(),
            3,
            CleanupSafety::Clear,
        )?,
        candidate_for(
            &view,
            CheckId::DuplicateIngestion,
            duplicate_evidence(),
            3,
            CleanupSafety::Clear,
        )?,
        candidate_for(
            &view,
            CheckId::DuplicateIngestion,
            duplicate_evidence(),
            3,
            CleanupSafety::Clear,
        )?,
    ];
    let csv = project(&view, &safe, &candidates)?;
    ensure_eq!(csv.lines().count(), 3);
    ensure_eq!(csv.matches("123456789012,").count(), 2);
    ensure_eq!(
        csv,
        format!(
            "{SAVINGS_CSV_HEADER}123456789012,6,USD,monthly,known\r\n123456789012,3,USD,monthly,known\r\n"
        ),
    );
    Ok(())
}

#[test]
fn same_named_resources_in_separate_finding_logs_keep_independent_results()
-> Result<(), Box<dyn Error>> {
    let first = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Logs::LogGroup")?,
        id: ResourceId::parse("/aws/lambda/shared-log-group")?,
    };
    let second = ResourceKey {
        account: AccountId::parse("210987654321")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Logs::LogGroup")?,
        id: ResourceId::parse("/aws/lambda/shared-log-group")?,
    };
    ensure_eq!(first.id, second.id);
    let first_source: &[u8] = b"logs://account-123456789012";
    let second_source: &[u8] = b"logs://account-210987654321";

    let first_finding = finding_for_evidence_at(
        CheckId::OldDebugRetention,
        first_source,
        first.id.as_str().as_bytes(),
        41,
        b"aws/123456789012",
        &first,
        &debug_evidence(),
    )?;
    let mut second_debug = debug_log(31);
    second_debug.billed_gb_month = Some(3);
    let second_evidence = bind_evidence_to_supplier(
        CloudWatchEvidence::DebugLog(second_debug),
        &second,
        second_source,
    );
    let second_finding = finding_for_evidence_at(
        CheckId::OldDebugRetention,
        second_source,
        second.id.as_str().as_bytes(),
        42,
        b"aws/210987654321",
        &second,
        &second_evidence,
    )?;

    let first_view = view(&first_finding, &first, first_source)?;
    let second_view = view(&second_finding, &second, second_source)?;
    let first_section = first_view
        .sections()
        .first()
        .ok_or("first account section")?;
    let second_section = second_view
        .sections()
        .first()
        .ok_or("second account section")?;
    ensure_eq!(first_section.status(), SectionStatus::Partial);
    ensure_eq!(second_section.status(), SectionStatus::Partial);
    ensure_eq!(first_section.observed_resources(), Some(1));
    ensure_eq!(second_section.observed_resources(), Some(1));
    let first_bound = first_view
        .findings()
        .next()
        .ok_or("first account finding")?;
    let second_bound = second_view
        .findings()
        .next()
        .ok_or("second account finding")?;
    ensure_eq!(
        first_bound.amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    ensure_eq!(
        second_bound.amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    ensure_eq!(
        first_bound.finding().subject_key(),
        first.id.as_str().as_bytes()
    );
    ensure_eq!(
        second_bound.finding().subject_key(),
        second.id.as_str().as_bytes()
    );
    ensure_eq!(first_bound.resource(), &first);
    ensure_eq!(second_bound.resource(), &second);

    let first_safe = safe_report(&first_view)?;
    let second_safe = safe_report(&second_view)?;
    let first_candidate = candidate_for(
        &first_view,
        CheckId::OldDebugRetention,
        debug_evidence(),
        3,
        CleanupSafety::Clear,
    )?;
    let second_candidate = candidate_for(
        &second_view,
        CheckId::OldDebugRetention,
        second_evidence,
        3,
        CleanupSafety::Clear,
    )?;
    let first_csv = project(
        &first_view,
        &first_safe,
        std::slice::from_ref(&first_candidate),
    )?;
    let second_csv = project(
        &second_view,
        &second_safe,
        std::slice::from_ref(&second_candidate),
    )?;
    ensure!(first_csv.contains("123456789012,6,USD,monthly,known\r\n"));
    ensure!(second_csv.contains("210987654321,9,USD,monthly,known\r\n"));
    ensure!(!first_csv.contains("210987654321,"));
    ensure!(!second_csv.contains("123456789012,"));
    Ok(())
}

#[test]
fn same_named_resources_replay_independently_with_scoped_suppliers() -> Result<(), Box<dyn Error>> {
    let first = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse(CW_REGION)?,
        kind: Kind::parse("AWS::Logs::LogGroup")?,
        id: ResourceId::parse("/aws/lambda/shared-log-group")?,
    };
    let second = ResourceKey {
        account: AccountId::parse("210987654321")?,
        ..first.clone()
    };
    ensure_eq!(first.id, second.id);

    let first_source: &[u8] = b"logs://account-123456789012/current";
    let second_source: &[u8] = b"logs://account-210987654321/current";
    let first_evidence = bind_evidence_to_supplier(debug_evidence(), &first, first_source);
    let mut second_debug = debug_log(31);
    second_debug.billed_gb_month = Some(3);
    let second_evidence = bind_evidence_to_supplier(
        CloudWatchEvidence::DebugLog(second_debug),
        &second,
        second_source,
    );
    let first_subject = first.id.as_str().as_bytes();
    let second_subject = second.id.as_str().as_bytes();
    let first_finding = finding_for_evidence_at(
        CheckId::OldDebugRetention,
        first_source,
        first_subject,
        80,
        b"aws/123456789012",
        &first,
        &first_evidence,
    )?;
    let second_finding = finding_for_evidence_at(
        CheckId::OldDebugRetention,
        second_source,
        second_subject,
        81,
        b"aws/210987654321",
        &second,
        &second_evidence,
    )?;
    let findings = [&first_finding, &second_finding];
    let resources = [&first, &second];
    let sources = [&first_source[..], &second_source[..]];
    let initial_view = scoped_view_pair(&findings, &resources, &sources)?;
    let initial_safe = safe_report(&initial_view)?;
    let mut initial_bound = initial_view.findings();
    let first_bound = initial_bound
        .find(|finding| finding.resource().account == first.account)
        .ok_or("first account finding")?;
    let second_bound = initial_bound
        .find(|finding| finding.resource().account == second.account)
        .ok_or("second account finding")?;

    let first_candidate = candidate_from_finding(
        first_bound,
        CheckId::OldDebugRetention,
        first_evidence.clone(),
        3,
        CleanupSafety::Clear,
    )?;
    let second_candidate = candidate_from_finding(
        second_bound,
        CheckId::OldDebugRetention,
        second_evidence.clone(),
        3,
        CleanupSafety::Clear,
    )?;
    let initial_csv = encode_savings_candidates(
        &initial_view,
        &initial_safe,
        &[first_candidate, second_candidate],
        "USD",
        BillingPeriod::Monthly,
    )?;
    ensure!(initial_csv.contains("123456789012,6,USD,monthly,known\r\n"));
    ensure!(initial_csv.contains("210987654321,9,USD,monthly,known\r\n"));

    let conflicting = [
        candidate_from_finding(
            first_bound,
            CheckId::OldDebugRetention,
            first_evidence.clone(),
            3,
            CleanupSafety::Clear,
        )?,
        candidate_from_finding(
            first_bound,
            CheckId::OldDebugRetention,
            first_evidence.clone(),
            3,
            CleanupSafety::Protected,
        )?,
    ];
    ensure!(matches!(
        encode_savings_candidates(
            &initial_view,
            &initial_safe,
            &conflicting,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchSavingsError::ConflictingOutcome),
    ));

    let replay_source: &[u8] = b"logs://account-123456789012/replayed";
    let unknown_evidence = bind_evidence_to_supplier(
        CloudWatchEvidence::DebugLog(debug_log(31)),
        &first,
        replay_source,
    );
    let replayed_finding = finding_for_evidence_at(
        CheckId::OldDebugRetention,
        replay_source,
        first_subject,
        81,
        b"aws/123456789012",
        &first,
        &unknown_evidence,
    )?;
    let replay_findings = [&replayed_finding, &second_finding];
    let replay_resources = [&first, &second];
    let replay_sources = [&replay_source[..], &second_source[..]];
    let replay_view = scoped_view_pair(&replay_findings, &replay_resources, &replay_sources)?;
    let replay_safe = safe_report(&replay_view)?;
    let replay_first_bound = replay_view
        .findings()
        .find(|finding| finding.resource().account == first.account)
        .ok_or("replayed first account finding")?;
    let replay_second_bound = replay_view
        .findings()
        .find(|finding| finding.resource() == &second)
        .ok_or("unchanged sibling finding")?;
    let stale_and_sibling = [
        candidate_from_finding(
            first_bound,
            CheckId::OldDebugRetention,
            first_evidence.clone(),
            3,
            CleanupSafety::Clear,
        )?,
        candidate_from_finding(
            replay_second_bound,
            CheckId::OldDebugRetention,
            second_evidence.clone(),
            3,
            CleanupSafety::Clear,
        )?,
    ];
    let after_replay_csv = encode_savings_candidates(
        &replay_view,
        &replay_safe,
        &stale_and_sibling,
        "USD",
        BillingPeriod::Monthly,
    )?;
    ensure!(!after_replay_csv.contains("123456789012,6,USD,monthly,known\r\n"));
    ensure!(
        after_replay_csv.contains("210987654321,9,USD,monthly,known\r\n"),
        "CSV after replay: {after_replay_csv:?}"
    );

    let mut unknown_debug = debug_log(31);
    unknown_debug.retention_status = DebugRetentionStatus::Unknown;
    let next_unknown_evidence = bind_evidence_to_supplier(
        CloudWatchEvidence::DebugLog(unknown_debug),
        &first,
        replay_source,
    );
    let adverse_first = candidate_from_finding(
        replay_first_bound,
        CheckId::OldDebugRetention,
        next_unknown_evidence,
        3,
        CleanupSafety::Clear,
    )?;
    let unchanged_sibling = candidate_from_finding(
        replay_second_bound,
        CheckId::OldDebugRetention,
        second_evidence.clone(),
        3,
        CleanupSafety::Clear,
    )?;
    let adverse_csv = encode_savings_candidates(
        &replay_view,
        &replay_safe,
        &[adverse_first, unchanged_sibling],
        "USD",
        BillingPeriod::Monthly,
    )?;
    ensure!(adverse_csv.contains("123456789012,,USD,monthly,unknown\r\n"));
    ensure!(adverse_csv.contains("210987654321,9,USD,monthly,known\r\n"));

    let cross_supplied_first = candidate_from_finding(
        replay_first_bound,
        CheckId::OldDebugRetention,
        second_evidence.clone(),
        3,
        CleanupSafety::Clear,
    )?;
    let cross_supply_sibling = candidate_from_finding(
        replay_second_bound,
        CheckId::OldDebugRetention,
        second_evidence.clone(),
        3,
        CleanupSafety::Clear,
    )?;
    let cross_supply_csv = encode_savings_candidates(
        &replay_view,
        &replay_safe,
        &[cross_supplied_first, cross_supply_sibling],
        "USD",
        BillingPeriod::Monthly,
    )?;
    ensure!(cross_supply_csv.contains("123456789012,,USD,monthly,unknown\r\n"));
    ensure!(cross_supply_csv.contains("210987654321,9,USD,monthly,known\r\n"));

    let recovery_source: &[u8] = b"logs://account-123456789012/recovered";
    let recovery_evidence = bind_evidence_to_supplier(debug_evidence(), &first, recovery_source);
    let recovered_finding = finding_for_evidence_at(
        CheckId::OldDebugRetention,
        recovery_source,
        first_subject,
        82,
        b"aws/123456789012",
        &first,
        &recovery_evidence,
    )?;
    let recovered_findings = [&recovered_finding, &second_finding];
    let recovered_sources = [&recovery_source[..], &second_source[..]];
    let recovered_view =
        scoped_view_pair(&recovered_findings, &replay_resources, &recovered_sources)?;
    let recovered_safe = safe_report(&recovered_view)?;
    let mut recovered_bound = recovered_view.findings();
    let recovered_first_bound = recovered_bound
        .find(|finding| finding.resource().account == first.account)
        .ok_or("recovered first account finding")?;
    let recovered_second_bound = recovered_bound
        .find(|finding| finding.resource().account == second.account)
        .ok_or("recovered sibling finding")?;
    let recovered_first = candidate_from_finding(
        recovered_first_bound,
        CheckId::OldDebugRetention,
        recovery_evidence,
        3,
        CleanupSafety::Clear,
    )?;
    let recovered_sibling = candidate_from_finding(
        recovered_second_bound,
        CheckId::OldDebugRetention,
        second_evidence,
        3,
        CleanupSafety::Clear,
    )?;
    let recovered_csv = encode_savings_candidates(
        &recovered_view,
        &recovered_safe,
        &[recovered_first, recovered_sibling],
        "USD",
        BillingPeriod::Monthly,
    )?;
    ensure!(recovered_csv.contains("123456789012,6,USD,monthly,known\r\n"));
    ensure!(recovered_csv.contains("210987654321,9,USD,monthly,known\r\n"));
    Ok(())
}
#[test]
fn typed_cloudwatch_quote_binds_currency_unit_date_and_sku() -> Result<(), Box<dyn Error>> {
    let evidence = debug_evidence();
    let region = Region::parse(CW_REGION)?;
    let candidates = [RateCandidate {
        sku: CW_SKU,
        dimension_code: CW_DIMENSION,
    }];
    let valid_query = quote_query(&region, &candidates, Currency::USD)?;
    let usd_index = price_index(30_000_000_000, "USD", "GB-Mo")?;
    ensure_eq!(
        quote_with_prices(
            CheckId::OldDebugRetention,
            evidence.clone(),
            &usd_index,
            valid_query,
        )
        .classification(),
        Classification::Priced {
            monthly_savings: 60_000_000_000
        },
    );

    let fractional_rate = price_index(2_500_000_000, "USD", "GB-Mo")?;
    ensure_eq!(
        quote_with_prices(
            CheckId::OldDebugRetention,
            evidence.clone(),
            &fractional_rate,
            valid_query,
        )
        .classification(),
        Classification::Priced {
            monthly_savings: 5_000_000_000
        },
    );
    let eur_index = price_index(30_000_000_000, "EUR", "GB-Mo")?;
    ensure_eq!(
        quote_with_prices(
            CheckId::OldDebugRetention,
            evidence.clone(),
            &eur_index,
            valid_query,
        )
        .classification(),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let eur_quote = quote_with_prices(
        CheckId::OldDebugRetention,
        evidence.clone(),
        &eur_index,
        quote_query(&region, &candidates, Currency::EUR)?,
    );
    ensure_eq!(eur_quote.currency(), Currency::EUR);
    ensure_eq!(
        eur_quote.classification(),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    ensure_eq!(
        quote_with_prices(
            CheckId::OldDebugRetention,
            evidence.clone(),
            &eur_index,
            quote_query(&region, &candidates, Currency::EUR)?,
        )
        .classification(),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let wrong_unit = price_index(30_000_000_000, "USD", "Requests")?;
    ensure_eq!(
        quote_with_prices(
            CheckId::OldDebugRetention,
            evidence.clone(),
            &wrong_unit,
            valid_query,
        )
        .classification(),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let wrong_currency = quote_query(&region, &candidates, Currency::EUR)?;
    ensure_eq!(
        quote_with_prices(
            CheckId::OldDebugRetention,
            evidence.clone(),
            &usd_index,
            wrong_currency,
        )
        .classification(),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    ensure_eq!(
        quote_with_prices(
            CheckId::OldDebugRetention,
            evidence.clone(),
            &eur_index,
            wrong_currency,
        )
        .classification(),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let mut future_publication = valid_query;
    future_publication.at = PriceInstant::parse("2026-03-01T12:30:44Z")?;
    ensure_eq!(
        quote_with_prices(
            CheckId::OldDebugRetention,
            evidence.clone(),
            &usd_index,
            future_publication,
        )
        .classification(),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let mut wrong_date = valid_query;
    wrong_date.at = PriceInstant::parse("2025-12-01T00:00:00Z")?;
    ensure_eq!(
        quote_with_prices(
            CheckId::OldDebugRetention,
            evidence.clone(),
            &usd_index,
            wrong_date,
        )
        .classification(),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let mut unpublished_source_date = valid_query;
    unpublished_source_date.at = PriceInstant::parse("2026-02-15T00:00:00Z")?;
    ensure_eq!(
        quote_with_prices(
            CheckId::OldDebugRetention,
            evidence.clone(),
            &usd_index,
            unpublished_source_date,
        )
        .classification(),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let wrong_sku = [RateCandidate {
        sku: "UNKNOWN",
        dimension_code: CW_DIMENSION,
    }];
    ensure_eq!(
        quote_with_prices(
            CheckId::OldDebugRetention,
            evidence.clone(),
            &usd_index,
            quote_query(&region, &wrong_sku, Currency::USD)?,
        )
        .classification(),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let wrong_dimension = [RateCandidate {
        sku: CW_SKU,
        dimension_code: "CWTESTSKU.OtherRate",
    }];
    ensure_eq!(
        quote_with_prices(
            CheckId::OldDebugRetention,
            evidence.clone(),
            &usd_index,
            quote_query(&region, &wrong_dimension, Currency::USD)?,
        )
        .classification(),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let wrong_region = Region::parse("us-west-2")?;
    ensure_eq!(
        quote_with_prices(
            CheckId::OldDebugRetention,
            evidence.clone(),
            &usd_index,
            quote_query(&wrong_region, &candidates, Currency::USD)?,
        )
        .classification(),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let mut wrong_service = valid_query;
    wrong_service.service_code = "AmazonEC2";
    ensure_eq!(
        quote_with_prices(
            CheckId::OldDebugRetention,
            evidence.clone(),
            &usd_index,
            wrong_service,
        )
        .classification(),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let mut wrong_term = valid_query;
    wrong_term.term_type = "Reserved";
    ensure_eq!(
        quote_with_prices(CheckId::OldDebugRetention, evidence, &usd_index, wrong_term)
            .classification(),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let duplicate = duplicate_evidence();
    ensure_eq!(
        quote_with_prices(
            CheckId::DuplicateIngestion,
            duplicate.clone(),
            &usd_index,
            valid_query,
        )
        .classification(),
        Classification::Priced {
            monthly_savings: 30_000_000_000
        },
    );
    let CloudWatchEvidence::Ingestion(mut incomplete_duplicate) = duplicate else {
        return Err("duplicate fixture has debug-log evidence".into());
    };
    incomplete_duplicate.observation_period_day = None;
    ensure_eq!(
        quote_with_prices(
            CheckId::DuplicateIngestion,
            CloudWatchEvidence::Ingestion(incomplete_duplicate),
            &usd_index,
            valid_query,
        )
        .classification(),
        Classification::NotAssessed(NotAssessedReason::MissingObservationPeriod),
    );
    Ok(())
}

#[test]
fn failed_quote_stays_explicitly_unpriced_in_candidate() -> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let source = b"logs://unpriced-quote";
    let subject = resource.id.as_str().as_bytes();
    let finding = finding(source, subject, 53)?;
    let view = view(&finding, &resource, source)?;
    let safe = safe_report(&view)?;
    let bound = view.findings().next().ok_or("fixture finding")?;
    let eur_index = price_index(30_000_000_000, "EUR", "GB-Mo")?;
    let region = Region::parse(CW_REGION)?;
    let candidates = [RateCandidate {
        sku: CW_SKU,
        dimension_code: CW_DIMENSION,
    }];
    let mismatched_query = quote_query(&region, &candidates, Currency::USD)?;
    ensure_eq!(
        classify_with_prices(
            CheckId::OldDebugRetention,
            debug_evidence(),
            &eur_index,
            mismatched_query,
        ),
        Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    );
    let candidate = SavingsCandidate::new(
        bound,
        CheckId::OldDebugRetention,
        bind_evidence_to_supplier(debug_evidence(), bound.resource(), source),
        &eur_index,
        mismatched_query,
        CleanupSafety::Clear,
    );
    ensure_eq!(
        project(&view, &safe, std::slice::from_ref(&candidate))?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n"),
    );
    Ok(())
}

#[test]
fn quote_after_finding_observation_is_unpriced() -> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let source = b"logs://future-quote";
    let subject = resource.id.as_str().as_bytes();
    let finding = finding(source, subject, 54)?;
    let view = view(&finding, &resource, source)?;
    let safe = safe_report(&view)?;
    let bound = view.findings().next().ok_or("fixture finding")?;
    let index = price_index(30_000_000_000, "USD", "GB-Mo")?;
    let region = Region::parse(CW_REGION)?;
    let candidates = [RateCandidate {
        sku: CW_SKU,
        dimension_code: CW_DIMENSION,
    }];
    let mut future_query = quote_query(&region, &candidates, Currency::USD)?;
    future_query.at = PriceInstant::parse("2026-03-23T00:00:00Z")?;
    let candidate = SavingsCandidate::new(
        bound,
        CheckId::OldDebugRetention,
        bind_evidence_to_supplier(debug_evidence(), bound.resource(), source),
        &index,
        future_query,
        CleanupSafety::Clear,
    );
    ensure_eq!(
        project(&view, &safe, std::slice::from_ref(&candidate))?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n"),
    );
    let recovered_query = quote_query(&region, &candidates, Currency::USD)?;
    let recovered_finding = view.findings().next().ok_or("fixture finding")?;
    let recovered = SavingsCandidate::new(
        recovered_finding,
        CheckId::OldDebugRetention,
        bind_evidence_to_supplier(debug_evidence(), recovered_finding.resource(), source),
        &index,
        recovered_query,
        CleanupSafety::Clear,
    );
    ensure_eq!(
        project(&view, &safe, std::slice::from_ref(&recovered))?,
        format!("{SAVINGS_CSV_HEADER}123456789012,6,USD,monthly,known\r\n"),
    );
    Ok(())
}

#[test]
fn cloudwatch_prices_and_savings_output_require_usd() -> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let source = b"logs://eur-quote";
    let subject = resource.id.as_str().as_bytes();
    let finding = finding(source, subject, 52)?;
    let view = view(&finding, &resource, source)?;
    let safe = safe_report(&view)?;
    let bound = view.findings().next().ok_or("fixture finding")?;
    let index = price_index(30_000_000_000, "EUR", "GB-Mo")?;
    let region = Region::parse(CW_REGION)?;
    let rate_candidates = [RateCandidate {
        sku: CW_SKU,
        dimension_code: CW_DIMENSION,
    }];
    let candidate = SavingsCandidate::new(
        bound,
        CheckId::OldDebugRetention,
        bind_evidence_to_supplier(debug_evidence(), bound.resource(), source),
        &index,
        quote_query(&region, &rate_candidates, Currency::EUR)?,
        CleanupSafety::Clear,
    );
    ensure_eq!(
        project(&view, &safe, std::slice::from_ref(&candidate))?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n"),
    );
    ensure_eq!(
        encode_savings_candidates(
            &view,
            &safe,
            std::slice::from_ref(&candidate),
            "EUR",
            BillingPeriod::Monthly,
        )?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,EUR,monthly,unknown\r\n"),
    );
    Ok(())
}

#[test]
fn priced_candidate_requires_monthly_and_usd_before_period() -> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let source = b"logs://fractional-quote";
    let subject = resource.id.as_str().as_bytes();
    let finding = finding(source, subject, 53)?;
    let view = view(&finding, &resource, source)?;
    let safe = safe_report(&view)?;
    let bound = view.findings().next().ok_or("fixture finding")?;
    let index = price_index(2_500_000_000, "USD", "GB-Mo")?;
    let region = Region::parse(CW_REGION)?;
    let rate_candidates = [RateCandidate {
        sku: CW_SKU,
        dimension_code: CW_DIMENSION,
    }];
    let candidate = SavingsCandidate::new(
        bound,
        CheckId::OldDebugRetention,
        bind_evidence_to_supplier(debug_evidence(), bound.resource(), source),
        &index,
        quote_query(&region, &rate_candidates, Currency::USD)?,
        CleanupSafety::Clear,
    );
    ensure!(matches!(
        encode_savings_candidates(
            &view,
            &safe,
            std::slice::from_ref(&candidate),
            "USD",
            BillingPeriod::Annual,
        ),
        Err(CloudWatchSavingsError::BillingPeriodMismatch),
    ));
    ensure!(matches!(
        encode_savings_candidates(
            &view,
            &safe,
            std::slice::from_ref(&candidate),
            "EUR",
            BillingPeriod::Annual,
        ),
        Err(CloudWatchSavingsError::CurrencyMismatch),
    ));
    Ok(())
}

#[test]
fn fractional_cloudwatch_quote_preserves_priced_precision() -> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let source = b"logs://fractional-quote";
    let subject = resource.id.as_str().as_bytes();
    let finding = finding(source, subject, 53)?;
    let view = view(&finding, &resource, source)?;
    let safe = safe_report(&view)?;
    let bound = view.findings().next().ok_or("fixture finding")?;
    let index = price_index(2_500_000_000, "USD", "GB-Mo")?;
    let region = Region::parse(CW_REGION)?;
    let rate_candidates = [RateCandidate {
        sku: CW_SKU,
        dimension_code: CW_DIMENSION,
    }];
    let candidate = SavingsCandidate::new(
        bound,
        CheckId::OldDebugRetention,
        bind_evidence_to_supplier(debug_evidence(), bound.resource(), source),
        &index,
        quote_query(&region, &rate_candidates, Currency::USD)?,
        CleanupSafety::Clear,
    );
    ensure_eq!(
        project(&view, &safe, std::slice::from_ref(&candidate))?,
        format!("{SAVINGS_CSV_HEADER}123456789012,0.5,USD,monthly,known\r\n"),
    );
    Ok(())
}

#[test]
fn priced_usd_monthly_accepted_eur_and_annual_refused_unpriced_unchanged()
-> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let source = b"logs://fractional-quote";
    let subject = resource.id.as_str().as_bytes();
    let finding = finding(source, subject, 53)?;
    let view = view(&finding, &resource, source)?;
    let safe = safe_report(&view)?;
    let bound = view.findings().next().ok_or("fixture finding")?;
    let index = price_index(2_500_000_000, "USD", "GB-Mo")?;
    let region = Region::parse(CW_REGION)?;
    let rate_candidates = [RateCandidate {
        sku: CW_SKU,
        dimension_code: CW_DIMENSION,
    }];
    let candidate = SavingsCandidate::new(
        bound,
        CheckId::OldDebugRetention,
        bind_evidence_to_supplier(debug_evidence(), bound.resource(), source),
        &index,
        quote_query(&region, &rate_candidates, Currency::USD)?,
        CleanupSafety::Clear,
    );
    ensure_eq!(
        project(&view, &safe, std::slice::from_ref(&candidate))?,
        format!("{SAVINGS_CSV_HEADER}123456789012,0.5,USD,monthly,known\r\n"),
    );
    ensure!(matches!(
        encode_savings_candidates(
            &view,
            &safe,
            std::slice::from_ref(&candidate),
            "EUR",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchSavingsError::CurrencyMismatch),
    ));
    ensure!(matches!(
        encode_savings_candidates(
            &view,
            &safe,
            std::slice::from_ref(&candidate),
            "USD",
            BillingPeriod::Annual,
        ),
        Err(CloudWatchSavingsError::BillingPeriodMismatch),
    ));
    let unpriced = unpriced_candidate(
        &view,
        CheckId::OldDebugRetention,
        debug_evidence(),
        CleanupSafety::Clear,
    )?;
    ensure_eq!(
        project(&view, &safe, std::slice::from_ref(&unpriced))?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n"),
    );
    Ok(())
}

#[test]
fn failed_typed_quote_projects_unknown_instead_of_savings() -> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let source = b"logs://currency-mismatch";
    let subject = resource.id.as_str().as_bytes();
    let finding = finding(source, subject, 51)?;
    let view = view(&finding, &resource, source)?;
    let safe = safe_report(&view)?;
    let unpriced = unpriced_candidate(
        &view,
        CheckId::OldDebugRetention,
        debug_evidence(),
        CleanupSafety::Clear,
    )?;
    ensure_eq!(
        project(&view, &safe, std::slice::from_ref(&unpriced))?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n"),
    );
    Ok(())
}

#[test]
fn batch_rejects_evidence_bound_to_another_same_check_finding() -> Result<(), Box<dyn Error>> {
    let first_resource = key()?;
    let second_resource = ResourceKey {
        id: ResourceId::parse("/aws/lambda/other")?,
        ..first_resource.clone()
    };
    let first_source = b"logs://first-duplicate";
    let second_source = b"logs://second-duplicate";
    let first_evidence =
        bind_evidence_to_supplier(duplicate_evidence(), &first_resource, first_source);
    let second_evidence =
        bind_evidence_to_supplier(duplicate_evidence(), &second_resource, second_source);
    let first_subject = first_resource.id.as_str().as_bytes();
    let second_subject = second_resource.id.as_str().as_bytes();
    let first_finding = finding_for_evidence_at(
        CheckId::DuplicateIngestion,
        first_source,
        &first_subject,
        81,
        b"aws/123456789012",
        &first_resource,
        &first_evidence,
    )?;
    let second_finding = finding_for_evidence_at(
        CheckId::DuplicateIngestion,
        second_source,
        &second_subject,
        82,
        b"aws/123456789012",
        &second_resource,
        &second_evidence,
    )?;
    let findings = [&first_finding, &second_finding];
    let resources = [&first_resource, &second_resource];
    let sources = [&first_source[..], &second_source[..]];
    let view = scoped_view_pair(&findings, &resources, &sources)?;
    let safe = safe_report(&view)?;
    let mut bindings = view.findings();
    let first = bindings.next().ok_or("first duplicate finding")?;
    let second = bindings.next().ok_or("second duplicate finding")?;
    let index = price_index(30_000_000_000, "USD", "GB-Mo")?;
    let region = Region::parse(CW_REGION)?;
    let rate_candidates = [RateCandidate {
        sku: CW_SKU,
        dimension_code: CW_DIMENSION,
    }];
    let query = quote_query(&region, &rate_candidates, Currency::USD)?;
    let mismatched = [CloudWatchSavingsInput {
        check: CheckId::DuplicateIngestion,
        evidence: evidence_binding(second, second_evidence).ok_or("matching evidence")?,
        finding_stable_id: *first.stable_id().as_bytes(),
        subject_key: first.finding().subject_key(),
        evidence_source: first.finding().evidence_source(),
        query,
        cleanup_safety: CleanupSafety::Clear,
    }];
    ensure!(matches!(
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
    Ok(())
}

#[test]
fn batch_rejects_cross_pairs_and_duplicate_copies_without_stale_savings()
-> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let duplicate_source = b"logs://batch-duplicate";
    let debug_source = b"logs://batch-debug";
    let other_resource = ResourceKey {
        id: ResourceId::parse("/aws/lambda/other")?,
        ..resource.clone()
    };
    let duplicate_supplier_evidence =
        bind_evidence_to_supplier(duplicate_evidence(), &resource, duplicate_source);
    let debug_evidence = bind_evidence_to_supplier(debug_evidence(), &other_resource, debug_source);
    let duplicate_subject = resource.id.as_str().as_bytes();
    let debug_subject = other_resource.id.as_str().as_bytes();
    let duplicate_finding = finding_for_evidence_at(
        CheckId::DuplicateIngestion,
        duplicate_source,
        &duplicate_subject,
        71,
        b"aws/123456789012",
        &resource,
        &duplicate_supplier_evidence,
    )?;
    let debug_finding = finding_for_evidence_at(
        CheckId::OldDebugRetention,
        debug_source,
        &debug_subject,
        71,
        b"aws/123456789012",
        &other_resource,
        &debug_evidence,
    )?;
    let findings = [&duplicate_finding, &debug_finding];
    let resources = [&resource, &other_resource];
    let sources = [&duplicate_source[..], &debug_source[..]];
    let view = scoped_view_pair(&findings, &resources, &sources)?;
    let safe = safe_report(&view)?;
    let duplicate_view = view
        .findings()
        .find(|finding| finding.finding().rule_id() == rule_id(CheckId::DuplicateIngestion))
        .ok_or("duplicate finding is in view")?;
    let debug_view = view
        .findings()
        .find(|finding| finding.finding().rule_id() == rule_id(CheckId::OldDebugRetention))
        .ok_or("debug finding is in view")?;
    ensure_ne!(duplicate_view.stable_id(), debug_view.stable_id());
    let index = price_index(30_000_000_000, "USD", "GB-Mo")?;
    let region = Region::parse(CW_REGION)?;
    let rate_candidates = [RateCandidate {
        sku: CW_SKU,
        dimension_code: CW_DIMENSION,
    }];
    let query = quote_query(&region, &rate_candidates, Currency::USD)?;
    let crossed_candidate = SavingsCandidate::new(
        duplicate_view,
        CheckId::OldDebugRetention,
        bind_evidence_to_supplier(
            CloudWatchEvidence::DebugLog(debug_log(31)),
            duplicate_view.resource(),
            duplicate_view.finding().evidence_source(),
        ),
        &index,
        query,
        CleanupSafety::Clear,
    );
    ensure_eq!(
        encode_savings_candidates(
            &view,
            &safe,
            std::slice::from_ref(&crossed_candidate),
            "USD",
            BillingPeriod::Monthly,
        )?,
        SAVINGS_CSV_HEADER,
    );
    let cross_paired = [CloudWatchSavingsInput {
        check: CheckId::OldDebugRetention,
        evidence: evidence_binding(duplicate_view, duplicate_supplier_evidence.clone())
            .ok_or("matching evidence")?,
        finding_stable_id: *debug_view.stable_id().as_bytes(),
        subject_key: debug_view.finding().subject_key(),
        evidence_source: debug_view.finding().evidence_source(),
        query,
        cleanup_safety: CleanupSafety::Clear,
    }];
    ensure!(matches!(
        publish_savings_batch(
            &view,
            &safe,
            &cross_paired,
            &index,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchSavingsError::UnboundFinding),
    ));
    let cross_resource = [CloudWatchSavingsInput {
        check: CheckId::OldDebugRetention,
        evidence: evidence_binding(debug_view, debug_evidence.clone())
            .ok_or("matching evidence")?,
        finding_stable_id: *duplicate_view.stable_id().as_bytes(),
        subject_key: debug_view.finding().subject_key(),
        evidence_source: debug_view.finding().evidence_source(),
        query,
        cleanup_safety: CleanupSafety::Clear,
    }];
    ensure!(matches!(
        publish_savings_batch(
            &view,
            &safe,
            &cross_resource,
            &index,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchSavingsError::UnboundFinding),
    ));

    let cross_subject = [CloudWatchSavingsInput {
        check: CheckId::DuplicateIngestion,
        evidence: evidence_binding(duplicate_view, duplicate_supplier_evidence.clone())
            .ok_or("matching evidence")?,
        finding_stable_id: *duplicate_view.stable_id().as_bytes(),
        subject_key: debug_view.finding().subject_key(),
        evidence_source: duplicate_view.finding().evidence_source(),
        query,
        cleanup_safety: CleanupSafety::Clear,
    }];
    ensure!(matches!(
        publish_savings_batch(
            &view,
            &safe,
            &cross_subject,
            &index,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchSavingsError::UnboundFinding),
    ));
    let cross_source = [CloudWatchSavingsInput {
        check: CheckId::DuplicateIngestion,
        evidence: evidence_binding(duplicate_view, duplicate_supplier_evidence.clone())
            .ok_or("matching evidence")?,
        finding_stable_id: *duplicate_view.stable_id().as_bytes(),
        subject_key: duplicate_view.finding().subject_key(),
        evidence_source: debug_view.finding().evidence_source(),
        query,
        cleanup_safety: CleanupSafety::Clear,
    }];
    ensure!(matches!(
        publish_savings_batch(
            &view,
            &safe,
            &cross_source,
            &index,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchSavingsError::UnboundFinding),
    ));

    let valid_debug = [CloudWatchSavingsInput {
        check: CheckId::OldDebugRetention,
        evidence: evidence_binding(debug_view, debug_evidence.clone())
            .ok_or("matching evidence")?,
        finding_stable_id: *debug_view.stable_id().as_bytes(),
        subject_key: debug_view.finding().subject_key(),
        evidence_source: debug_view.finding().evidence_source(),
        query,
        cleanup_safety: CleanupSafety::Clear,
    }];
    ensure_eq!(
        publish_savings_batch(
            &view,
            &safe,
            &valid_debug,
            &index,
            "USD",
            BillingPeriod::Monthly,
        )?,
        format!("{SAVINGS_CSV_HEADER}123456789012,6,USD,monthly,known\r\n"),
    );

    let mut missing_debug_age = debug_log(31);
    missing_debug_age.last_event_age_days = None;
    let missing_debug_evidence = bind_evidence_to_supplier(
        CloudWatchEvidence::DebugLog(missing_debug_age),
        &other_resource,
        debug_source,
    );
    let missing_debug_finding = finding_for_evidence_at(
        CheckId::OldDebugRetention,
        debug_source,
        &debug_subject,
        71,
        b"aws/123456789012",
        &other_resource,
        &missing_debug_evidence,
    )?;
    let missing_debug_view = self::view(&missing_debug_finding, &other_resource, debug_source)?;
    let missing_debug_safe = safe_report(&missing_debug_view)?;
    let missing_debug_bound = missing_debug_view
        .findings()
        .next()
        .ok_or("missing-debug finding is in view")?;
    let invalid_debug = [CloudWatchSavingsInput {
        check: CheckId::OldDebugRetention,
        evidence: evidence_binding(missing_debug_bound, missing_debug_evidence)
            .ok_or("matching evidence")?,
        finding_stable_id: *missing_debug_bound.stable_id().as_bytes(),
        subject_key: missing_debug_bound.finding().subject_key(),
        evidence_source: missing_debug_bound.finding().evidence_source(),
        query,
        cleanup_safety: CleanupSafety::Clear,
    }];
    ensure_eq!(
        publish_savings_batch(
            &missing_debug_view,
            &missing_debug_safe,
            &invalid_debug,
            &index,
            "USD",
            BillingPeriod::Monthly,
        )?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n"),
    );
    ensure_eq!(
        publish_savings_batch(
            &view,
            &safe,
            &valid_debug,
            &index,
            "USD",
            BillingPeriod::Monthly,
        )?,
        format!("{SAVINGS_CSV_HEADER}123456789012,6,USD,monthly,known\r\n"),
    );
    let valid_before_rejection = [CloudWatchSavingsInput {
        check: CheckId::DuplicateIngestion,
        evidence: evidence_binding(duplicate_view, duplicate_evidence())
            .ok_or("matching evidence")?,
        finding_stable_id: *duplicate_view.stable_id().as_bytes(),
        subject_key: duplicate_view.finding().subject_key(),
        evidence_source: duplicate_view.finding().evidence_source(),
        query,
        cleanup_safety: CleanupSafety::Clear,
    }];
    let valid_before_rejection_csv = publish_savings_batch(
        &view,
        &safe,
        &valid_before_rejection,
        &index,
        "USD",
        BillingPeriod::Monthly,
    )?;
    let valid_before_rejection_expected =
        format!("{SAVINGS_CSV_HEADER}123456789012,3,USD,monthly,known\r\n");
    ensure!(
        valid_before_rejection_csv == valid_before_rejection_expected,
        "actual CSV: {valid_before_rejection_csv:?}; expected: {valid_before_rejection_expected:?}"
    );
    let duplicate_batch = [
        CloudWatchSavingsInput {
            check: CheckId::DuplicateIngestion,
            evidence: evidence_binding(duplicate_view, duplicate_evidence())
                .ok_or("matching evidence")?,
            finding_stable_id: *duplicate_view.stable_id().as_bytes(),
            subject_key: duplicate_view.finding().subject_key(),
            evidence_source: duplicate_view.finding().evidence_source(),
            query,
            cleanup_safety: CleanupSafety::Clear,
        },
        CloudWatchSavingsInput {
            check: CheckId::DuplicateIngestion,
            evidence: evidence_binding(duplicate_view, duplicate_evidence())
                .ok_or("matching evidence")?,
            finding_stable_id: *duplicate_view.stable_id().as_bytes(),
            subject_key: duplicate_view.finding().subject_key(),
            evidence_source: duplicate_view.finding().evidence_source(),
            query,
            cleanup_safety: CleanupSafety::Clear,
        },
    ];
    let duplicate_batch_csv = publish_savings_batch(
        &view,
        &safe,
        &duplicate_batch,
        &index,
        "USD",
        BillingPeriod::Monthly,
    )?;
    let duplicate_batch_expected =
        format!("{SAVINGS_CSV_HEADER}123456789012,3,USD,monthly,known\r\n");
    ensure!(
        duplicate_batch_csv == duplicate_batch_expected,
        "actual CSV: {duplicate_batch_csv:?}; expected: {duplicate_batch_expected:?}"
    );
    ensure_eq!(duplicate_batch_csv.lines().count(), 2);
    ensure_eq!(
        duplicate_batch_csv.matches(",3,USD,monthly,known").count(),
        1
    );

    let intentional_evidence = CloudWatchEvidence::Ingestion(ingestion_with_replication(
        &[(1, 2), (2, 1)],
        ReplicationStatus::IntentionallyReplicated,
    ));
    let intentional_finding = finding_for_evidence_at(
        CheckId::DuplicateIngestion,
        duplicate_source,
        &duplicate_subject,
        71,
        b"aws/123456789012",
        &resource,
        &intentional_evidence,
    )?;
    let intentional_view = self::view(&intentional_finding, &resource, duplicate_source)?;
    let intentional_safe = safe_report(&intentional_view)?;
    let intentional_bound = intentional_view
        .findings()
        .next()
        .ok_or("intentional replication finding is in view")?;
    let intentional_replication = [CloudWatchSavingsInput {
        check: CheckId::DuplicateIngestion,
        evidence: evidence_binding(intentional_bound, intentional_evidence)
            .ok_or("matching evidence")?,
        finding_stable_id: *intentional_bound.stable_id().as_bytes(),
        subject_key: intentional_bound.finding().subject_key(),
        evidence_source: intentional_bound.finding().evidence_source(),
        query,
        cleanup_safety: CleanupSafety::Clear,
    }];
    let intentional_csv = publish_savings_batch(
        &intentional_view,
        &intentional_safe,
        &intentional_replication,
        &index,
        "USD",
        BillingPeriod::Monthly,
    )?;
    ensure_eq!(
        intentional_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n"),
    );

    let unknown_evidence = CloudWatchEvidence::Ingestion(ingestion_with_replication(
        &[(1, 2), (2, 1)],
        ReplicationStatus::Unknown,
    ));
    let unknown_finding = finding_for_evidence_at(
        CheckId::DuplicateIngestion,
        duplicate_source,
        &duplicate_subject,
        71,
        b"aws/123456789012",
        &resource,
        &unknown_evidence,
    )?;
    let unknown_view = self::view(&unknown_finding, &resource, duplicate_source)?;
    let unknown_safe = safe_report(&unknown_view)?;
    let unknown_bound = unknown_view
        .findings()
        .next()
        .ok_or("unknown replication finding is in view")?;
    let unknown_replication = [CloudWatchSavingsInput {
        check: CheckId::DuplicateIngestion,
        evidence: evidence_binding(unknown_bound, unknown_evidence).ok_or("matching evidence")?,
        finding_stable_id: *unknown_bound.stable_id().as_bytes(),
        subject_key: unknown_bound.finding().subject_key(),
        evidence_source: unknown_bound.finding().evidence_source(),
        query,
        cleanup_safety: CleanupSafety::Clear,
    }];
    let unknown_csv = publish_savings_batch(
        &unknown_view,
        &unknown_safe,
        &unknown_replication,
        &index,
        "USD",
        BillingPeriod::Monthly,
    )?;
    ensure_eq!(
        unknown_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n"),
    );

    let rejected_evidence = CloudWatchEvidence::Ingestion(ingestion(&[(1, 2), (2, 1), (2, 4)]));
    let rejected_duplicate_finding = finding_for_evidence_at(
        CheckId::DuplicateIngestion,
        duplicate_source,
        &duplicate_subject,
        71,
        b"aws/123456789012",
        &resource,
        &rejected_evidence,
    )?;
    let rejected_duplicate_view =
        self::view(&rejected_duplicate_finding, &resource, duplicate_source)?;
    let rejected_duplicate_safe = safe_report(&rejected_duplicate_view)?;
    let rejected_duplicate_bound = rejected_duplicate_view
        .findings()
        .next()
        .ok_or("rejected duplicate finding is in view")?;
    let rejected = [CloudWatchSavingsInput {
        check: CheckId::DuplicateIngestion,
        evidence: evidence_binding(rejected_duplicate_bound, rejected_evidence)
            .ok_or("matching evidence")?,
        finding_stable_id: *rejected_duplicate_bound.stable_id().as_bytes(),
        subject_key: rejected_duplicate_bound.finding().subject_key(),
        evidence_source: rejected_duplicate_bound.finding().evidence_source(),
        query,
        cleanup_safety: CleanupSafety::Clear,
    }];
    let rejected_csv = publish_savings_batch(
        &rejected_duplicate_view,
        &rejected_duplicate_safe,
        &rejected,
        &index,
        "USD",
        BillingPeriod::Monthly,
    )?;
    ensure_eq!(
        rejected_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n"),
    );
    let recovered = [CloudWatchSavingsInput {
        check: CheckId::DuplicateIngestion,
        evidence: evidence_binding(duplicate_view, duplicate_supplier_evidence.clone())
            .ok_or("matching evidence")?,
        finding_stable_id: *duplicate_view.stable_id().as_bytes(),
        subject_key: duplicate_view.finding().subject_key(),
        evidence_source: duplicate_view.finding().evidence_source(),
        query,
        cleanup_safety: CleanupSafety::Clear,
    }];
    ensure_eq!(
        publish_savings_batch(
            &view,
            &safe,
            &recovered,
            &index,
            "USD",
            BillingPeriod::Monthly,
        )?,
        format!("{SAVINGS_CSV_HEADER}123456789012,3,USD,monthly,known\r\n"),
    );

    let empty_candidates: [SavingsCandidate<'_>; 0] = [];
    ensure!(matches!(
        encode_savings_candidates(
            &view,
            &safe,
            &empty_candidates,
            "EUR",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchSavingsError::CurrencyMismatch),
    ));
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xC10D_0202),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_cloudwatch_batch_matches_independent_duplicate_aggregation_oracle(
        matching_rows in prop::collection::vec(0_u16..=1000, 2..=8),
        decoys in prop::collection::vec(
            (0_u16..=1000, any::<bool>(), any::<bool>(), any::<bool>()),
            0..=8,
        ),
    ) {
        let resource = key().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let source = b"logs://generated-duplicate";
        let resource_subject = resource.id.as_str().as_bytes();
        let debug_finding = finding_for(
            CheckId::OldDebugRetention,
            source,
            resource_subject,
            72,
        )
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let mut destinations: Vec<_> = matching_rows
            .iter()
            .enumerate()
            .map(|(index, gb)| {
                Ok(DestinationIngestion {
                    group_id: i128::try_from(index)
                        .map_err(|error| TestCaseError::fail(error.to_string()))?
                        .checked_add(1)
                        .ok_or_else(|| TestCaseError::fail("generated group ID overflowed"))?,
                    source_fingerprint: 7,
                    billed: true,
                    period_day: 100,
                    ingested_bytes: 1000,
                    billed_gb_month: Some(i128::from(*gb)),
                })
            })
            .collect::<Result<_, TestCaseError>>()?;
        destinations.reverse();
        let next_group = i128::try_from(destinations.len())
            .map_err(|error| TestCaseError::fail(error.to_string()))?
            .checked_add(1)
            .ok_or_else(|| TestCaseError::fail("next group ID overflowed"))?;
        let decoy_destinations = decoys
            .iter()
            .enumerate()
            .map(|(index, (gb, billed, matching_fingerprint, matching_period))| {
                Ok(DestinationIngestion {
                    group_id: next_group
                        .checked_add(
                            i128::try_from(index)
                                .map_err(|error| TestCaseError::fail(error.to_string()))?,
                        )
                        .ok_or_else(|| TestCaseError::fail("decoy group ID overflowed"))?,
                    source_fingerprint: if *matching_fingerprint { 7 } else { 99 },
                    billed: *billed,
                    period_day: if *matching_period { 100 } else { 99 },
                    ingested_bytes: 1000,
                    billed_gb_month: Some(i128::from(*gb)),
                })
            })
            .collect::<Result<Vec<_>, TestCaseError>>()?;
        destinations.extend(decoy_destinations);

        let matching: Vec<_> = destinations
            .iter()
            .filter(|destination| {
                destination.billed
                    && destination.source_fingerprint == 7
                    && destination.period_day == 100
            })
            .collect();
        let groups: BTreeSet<_> = matching
            .iter()
            .map(|destination| destination.group_id)
            .collect();
        let primary_group_id = matching.first().map(|destination| destination.group_id);
        let expected_duplicate_savings = if matching.len() < 2 {
            None
        } else if groups.len() != matching.len() {
            Some(None)
        } else {
            let primary = primary_group_id.ok_or_else(|| {
                TestCaseError::fail("matching evidence omitted its primary group")
            })?;
            let invalid_quantity = matching.iter().any(|destination| {
                destination.ingested_bytes < 0
                    || destination
                        .billed_gb_month
                        .is_none_or(|quantity| quantity < 0)
            });
            if invalid_quantity {
                Some(None)
            } else {
                let incremental_gb = matching
                    .iter()
                    .filter(|destination| destination.group_id != primary)
                    .try_fold(0_i128, |total, destination| {
                        total.checked_add(destination.billed_gb_month?)
                    });
                match incremental_gb {
                    None => Some(None),
                    Some(value) if value > 0 => Some(Some(
                        value
                            .checked_mul(30)
                            .ok_or_else(|| TestCaseError::fail("monthly savings overflowed"))?,
                    )),
                    Some(_) => None,
                }
            }
        };

        let index = price_index(300_000_000_000, "USD", "GB-Mo")
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let region = Region::parse(CW_REGION)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let rate_candidates = [RateCandidate {
            sku: CW_SKU,
            dimension_code: CW_DIMENSION,
        }];
        let query = quote_query(&region, &rate_candidates, Currency::USD)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let duplicate_case_evidence = CloudWatchEvidence::Ingestion(DuplicateIngestionEvidence {
            supplier_resource_digest: *resource.digest().as_bytes(),
            supplier_source_digest: *blake3::hash(source).as_bytes(),
            primary_fingerprint: 7,
            primary_group_id,
            link_coverage: LinkCoverage::Complete,
            replication_status: ReplicationStatus::ConfirmedNotReplicated,
            observation_period_day: Some(100),
            destinations,
        });
        let duplicate_finding = finding_for_evidence_at(
            CheckId::DuplicateIngestion,
            source,
            resource_subject,
            72,
            b"aws/123456789012",
            &resource,
            &duplicate_case_evidence,
        )
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let findings = [&debug_finding, &duplicate_finding];
        let view = view_for(&findings, &resource, source)?;
        let safe = safe_report(&view).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let bound_debug = view
            .findings()
            .find(|finding| finding.finding().rule_id() == rule_id(CheckId::OldDebugRetention))
            .ok_or_else(|| TestCaseError::fail("missing deployed debug-retention finding"))?;
        let bound_duplicate = view
            .findings()
            .find(|finding| finding.finding().rule_id() == rule_id(CheckId::DuplicateIngestion))
            .ok_or_else(|| TestCaseError::fail("missing deployed duplicate-ingestion finding"))?;
        let inputs = [
            CloudWatchSavingsInput {
                check: CheckId::OldDebugRetention,
                evidence: evidence_binding(
                    bound_debug,
                    bind_evidence_to_supplier(
                        debug_evidence(),
                        bound_debug.resource(),
                        bound_debug.finding().evidence_source(),
                    ),
                )
                .ok_or_else(|| TestCaseError::fail("missing matching debug evidence"))?,
                finding_stable_id: *bound_debug.stable_id().as_bytes(),
                subject_key: bound_debug.finding().subject_key(),
                evidence_source: bound_debug.finding().evidence_source(),
                query,
                cleanup_safety: CleanupSafety::Clear,
            },
            CloudWatchSavingsInput {
                check: CheckId::DuplicateIngestion,
                evidence: evidence_binding(bound_duplicate, duplicate_case_evidence)
                    .ok_or_else(|| TestCaseError::fail("missing matching duplicate evidence"))?,
                finding_stable_id: *bound_duplicate.stable_id().as_bytes(),
                subject_key: bound_duplicate.finding().subject_key(),
                evidence_source: bound_duplicate.finding().evidence_source(),
                query,
                cleanup_safety: CleanupSafety::Clear,
            },
        ];

        let expected_duplicate_row = match expected_duplicate_savings {
            None => String::new(),
            Some(None) => "123456789012,,USD,monthly,unknown\r\n".to_owned(),
            Some(Some(amount)) => format!("123456789012,{amount},USD,monthly,known\r\n"),
        };
        let expected_csv = format!(
            "{SAVINGS_CSV_HEADER}123456789012,60,USD,monthly,known\r\n{expected_duplicate_row}"
        );
        let csv = publish_savings_batch(
            &view,
            &safe,
            &inputs,
            &index,
            "USD",
            BillingPeriod::Monthly,
        ).map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(csv, expected_csv);
    }
}

#[test]
fn duplicate_protection_and_retention_block_cleanup_guidance() -> Result<(), Box<dyn Error>> {
    let resource = key()?;
    let source = b"logs://duplicate-protection";
    let subject = resource.id.as_str().as_bytes();
    let finding = finding_for(CheckId::DuplicateIngestion, source, subject, 42)?;
    let view = view(&finding, &resource, source)?;
    let safe = safe_report(&view)?;
    let evidence = duplicate_evidence();
    ensure_eq!(
        classify(CheckId::DuplicateIngestion, evidence.clone(), 3)?,
        Classification::Priced { monthly_savings: 3 },
    );
    let clear_baseline = candidate_for(
        &view,
        CheckId::DuplicateIngestion,
        evidence.clone(),
        3,
        CleanupSafety::Clear,
    )?;
    let clear_csv = project(&view, &safe, std::slice::from_ref(&clear_baseline))?;
    ensure_eq!(
        clear_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,3,USD,monthly,known\r\n"),
    );
    for safety in [CleanupSafety::Protected, CleanupSafety::RetentionExempt] {
        let blocked = candidate_for(
            &view,
            CheckId::DuplicateIngestion,
            evidence.clone(),
            3,
            safety,
        )?;
        ensure_eq!(
            project(&view, &safe, std::slice::from_ref(&blocked))?,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
        );
        let recovered = candidate_for(
            &view,
            CheckId::DuplicateIngestion,
            evidence.clone(),
            3,
            CleanupSafety::Clear,
        )?;
        ensure_eq!(
            project(&view, &safe, std::slice::from_ref(&recovered))?,
            clear_csv,
        );
    }
    let unknown = candidate_for(
        &view,
        CheckId::DuplicateIngestion,
        evidence,
        3,
        CleanupSafety::Unknown,
    )?;
    ensure_eq!(
        project(&view, &safe, std::slice::from_ref(&unknown))?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
    );
    Ok(())
}
