use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p02::{PriceIndex, ingest_offer_file};
use inventory_assessment::report::filter::ReportFilter;
use inventory_assessment::report::redaction::RedactionPolicy;
use inventory_assessment::report::template::Template;
use inventory_assessment::waste::wrds04::consumer::{
    DeployedRdsEvidence, RdsRateQuery, RdsReportOutput, RdsSavingsCandidate,
    SavingsProjectionError, compose_report_with_rds_savings,
};
use inventory_assessment::waste::wrds04::{
    CheckId, NotAssessedReason, ObservationAggregation, WorkloadEvidence, WorkloadKind,
    policy_rule_for,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

const OBSERVED_MS: u64 = 1_735_689_600_000;
const DEPENDENCY_SCOPE: &[u8] = b"aws/123456789012";

fn compose(
    view: &AssessmentView<'_>,
    index: &PriceIndex,
    candidates: &[RdsSavingsCandidate<'_>],
) -> Result<RdsReportOutput, SavingsProjectionError> {
    let template = Template::parse(&["findings"])?;
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    compose_report_with_rds_savings(
        view,
        &template,
        ReportFilter::default(),
        &[],
        &policy,
        index,
        candidates,
    )
}

fn candidate<'a>(
    check: CheckId,
    finding: FindingView<'a>,
    dimensions: &'a [(&'a str, &'a str)],
    configured: i128,
) -> RdsSavingsCandidate<'a> {
    let workload_kind = match check {
        CheckId::OversizedServerlessMinimum => WorkloadKind::ServerlessCluster,
        CheckId::ProvisionedIopsHeadroom => WorkloadKind::ProvisionedInstance,
    };
    RdsSavingsCandidate {
        check,
        finding,
        evidence: DeployedRdsEvidence {
            evidence: WorkloadEvidence {
                workload_kind,
                observed_utilization: Some(4),
                lookback_hours: Some(168),
                configured_capacity: Some(configured),
                protected_duty: false,
                deployed_resource_digest: Some(*finding.resource().digest().as_bytes()),
                observation_evidence_reference: Some(
                    *finding
                        .finding()
                        .selected_provenance()
                        .evidence_reference()
                        .as_bytes(),
                ),
                observed_at_ms: Some(
                    finding
                        .finding()
                        .selected_provenance()
                        .observation()
                        .observed_at_ms(),
                ),
                observation_interval_start_ms: finding
                    .finding()
                    .selected_provenance()
                    .observation()
                    .observed_at_ms()
                    .checked_sub(7 * 24 * 3_600_000),
                observation_interval_end_ms: Some(
                    finding
                        .finding()
                        .selected_provenance()
                        .observation()
                        .observed_at_ms(),
                ),
                observation_aggregation: Some(match check {
                    CheckId::OversizedServerlessMinimum => ObservationAggregation::Average,
                    CheckId::ProvisionedIopsHeadroom => ObservationAggregation::Peak,
                }),
            },
            aws_source: Some(policy_rule_for(check).aws_source.as_bytes()),
            dependency_scope: Some(DEPENDENCY_SCOPE),
            product_dimensions: Some(dimensions),
        },
        query: RdsRateQuery {
            sku: "SKU",
            dimension_code: "SKU.TERM.RATE",
            dimensions,
        },
    }
}

fn exercise_public_boundary(check: CheckId, evidence_id: u8) -> Result<(), Box<dyn Error>> {
    let (kind, subject, engine, deployment) = match check {
        CheckId::OversizedServerlessMinimum => (
            "AWS::RDS::DBCluster",
            "cluster-test",
            "Aurora PostgreSQL",
            "Aurora",
        ),
        CheckId::ProvisionedIopsHeadroom => {
            ("AWS::RDS::DBInstance", "db-test", "MySQL", "Single-AZ")
        }
    };
    let key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(subject)?,
    };
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, DEPENDENCY_SCOPE)?,
        CoverageClass::Fresh,
        ReasonCode::None,
        OBSERVED_MS,
        1000,
        AmountBasis::Gross { usd_micros: 1 },
    )?;
    let finding = Finding::new(
        check.finding_rule_id(),
        b"1",
        key.id.as_str().as_bytes(),
        policy_rule_for(check).aws_source.as_bytes(),
        EvidenceReference::from_bytes([evidence_id; 32]),
        202412,
        envelope,
    )?;
    let findings = [&finding];
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        b"rds",
    )];
    let source_links = [(&key, b"rds".as_slice())];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "findings",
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
        observed_at_ms: OBSERVED_MS,
    })?;
    let view = builder.finish();
    let current = view.findings().next().ok_or("fixture finding missing")?;
    assert_eq!(current.resource().id.as_str(), subject);
    assert_eq!(current.finding().rule_id(), check.finding_rule_id());

    let dimensions = [
        ("databaseEngine", engine),
        ("deploymentOption", deployment),
        ("regionCode", "us-east-1"),
        ("servicecode", "AmazonRDS"),
    ];
    let unit = policy_rule_for(check).units;
    let json = format!(
        r#"{{"formatVersion":"v1.0","publicationDate":"2024-12-31T00:00:00Z","products":{{"SKU":{{"sku":"SKU","productFamily":"Database Instance","attributes":{{"databaseEngine":"{engine}","deploymentOption":"{deployment}","regionCode":"us-east-1","servicecode":"AmazonRDS"}}}}}},"terms":{{"OnDemand":{{"SKU":{{"SKU.TERM":{{"sku":"SKU","offerTermCode":"TERM","effectiveDate":"2024-01-01","termAttributes":{{}},"priceDimensions":{{"SKU.TERM.RATE":{{"rateCode":"SKU.TERM.RATE","description":"monthly RDS usage","unit":"{unit}","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{{"USD":"0.0100000000"}}}}}}}}}}}}}}}}"#
    );
    let index = ingest_offer_file(Partition::Aws, Region::parse("us-east-1")?, json.as_bytes())?;

    let report = compose(&view, &index, &[])?;
    assert_eq!(report.presentation().sections().len(), 1);
    assert_eq!(report.presentation().sections()[0].findings().len(), 1);
    assert_eq!(
        report.savings_csv(),
        "account,amount,currency,period,coverage\r\n"
    );
    assert!(report.unpriced_findings().is_empty());

    let at_threshold = candidate(check, current, &dimensions, 8);
    let boundary_report = compose(&view, &index, std::slice::from_ref(&at_threshold))?;
    assert_eq!(boundary_report.savings_csv(), report.savings_csv());
    assert!(boundary_report.priced_findings().is_empty());
    assert_eq!(boundary_report.unpriced_findings().len(), 1);
    assert_eq!(
        boundary_report.unpriced_findings()[0].reason(),
        NotAssessedReason::MissingObservationBinding
    );

    let supplied = candidate(check, current, &dimensions, 9);
    let accepted = compose(&view, &index, std::slice::from_ref(&supplied))?;
    assert_eq!(accepted.priced_findings().len(), 1);
    assert!(accepted.unpriced_findings().is_empty());
    assert_eq!(accepted.priced_findings()[0].check(), check);
    assert_eq!(
        accepted.priced_findings()[0].finding_id(),
        current.stable_id()
    );
    assert_eq!(
        accepted.priced_findings()[0].evidence_reference(),
        current.finding().selected_provenance().evidence_reference()
    );
    assert_eq!(
        accepted.priced_findings()[0].period(),
        current.finding().period()
    );
    assert_eq!(
        accepted.priced_findings()[0].resource_digest(),
        current.resource().digest().as_bytes()
    );
    let expected_amount = match check {
        CheckId::OversizedServerlessMinimum => "41.664",
        CheckId::ProvisionedIopsHeadroom => "0.056",
    };
    let mut csv_lines = accepted.savings_csv().lines();
    assert_eq!(csv_lines.next(), Some("account,amount,currency,period,coverage"));
    let priced_csv_row = csv_lines.next().ok_or("priced CSV row missing")?;
    assert_eq!(priced_csv_row.split(',').nth(1), Some(expected_amount));
    assert!(csv_lines.next().is_none());

    let mut short_interval = supplied;
    short_interval
        .evidence
        .evidence
        .observation_interval_start_ms = Some(
        short_interval
            .evidence
            .evidence
            .observed_at_ms
            .ok_or("fixture observation timestamp missing")?
            - 3_600_000,
    );
    let mut overlong_interval = supplied;
    overlong_interval.evidence.evidence.observation_interval_start_ms = Some(
        overlong_interval
            .evidence
            .evidence
            .observed_at_ms
            .ok_or("fixture observation timestamp missing")?
            - 8 * 24 * 3_600_000,
    );
    let overlong_report = compose(&view, &index, std::slice::from_ref(&overlong_interval))?;
    assert_eq!(overlong_report.savings_csv(), report.savings_csv());
    assert!(overlong_report.priced_findings().is_empty());
    assert_eq!(overlong_report.unpriced_findings().len(), 1);
    assert_eq!(
        overlong_report.unpriced_findings()[0].reason(),
        NotAssessedReason::StaleObservationBinding
    );
    let short_interval_report = compose(&view, &index, std::slice::from_ref(&short_interval))?;
    assert_eq!(short_interval_report.savings_csv(), report.savings_csv());
    assert!(short_interval_report.priced_findings().is_empty());
    assert_eq!(short_interval_report.unpriced_findings().len(), 1);
    assert_eq!(
        short_interval_report.unpriced_findings()[0].reason(),
        NotAssessedReason::StaleObservationBinding
    );

    let mut wrong_aggregation = supplied;
    wrong_aggregation.evidence.evidence.observation_aggregation = Some(match check {
        CheckId::OversizedServerlessMinimum => ObservationAggregation::Peak,
        CheckId::ProvisionedIopsHeadroom => ObservationAggregation::Average,
    });
    let wrong_aggregation_report =
        compose(&view, &index, std::slice::from_ref(&wrong_aggregation))?;
    assert_eq!(wrong_aggregation_report.savings_csv(), report.savings_csv());
    assert!(wrong_aggregation_report.priced_findings().is_empty());
    assert_eq!(wrong_aggregation_report.unpriced_findings().len(), 1);
    assert_eq!(
        wrong_aggregation_report.unpriced_findings()[0].reason(),
        NotAssessedReason::StaleObservationBinding
    );

    let mut missing_scope = supplied;
    missing_scope.evidence.dependency_scope = None;
    let missing_scope_report = compose(&view, &index, std::slice::from_ref(&missing_scope))?;
    assert_eq!(missing_scope_report.savings_csv(), report.savings_csv());
    assert!(missing_scope_report.priced_findings().is_empty());
    assert_eq!(missing_scope_report.unpriced_findings().len(), 1);
    assert_eq!(
        missing_scope_report.unpriced_findings()[0].reason(),
        NotAssessedReason::MissingDependencyScope
    );

    let mut missing_lookback = supplied;
    missing_lookback.evidence.evidence.lookback_hours = None;
    let missing_lookback_report = compose(&view, &index, std::slice::from_ref(&missing_lookback))?;
    assert_eq!(missing_lookback_report.savings_csv(), report.savings_csv());
    assert!(missing_lookback_report.priced_findings().is_empty());
    assert_eq!(missing_lookback_report.unpriced_findings().len(), 1);
    assert_eq!(
        missing_lookback_report.unpriced_findings()[0].reason(),
        NotAssessedReason::MissingLookbackHours
    );

    let mut stale = supplied;
    stale.evidence.evidence.observation_evidence_reference = Some([0; 32]);
    let stale_report = compose(&view, &index, std::slice::from_ref(&stale))?;
    assert_eq!(stale_report.savings_csv(), report.savings_csv());
    assert!(stale_report.priced_findings().is_empty());
    assert_eq!(stale_report.unpriced_findings().len(), 1);
    assert_eq!(stale_report.unpriced_findings()[0].check(), check);
    assert_eq!(
        stale_report.unpriced_findings()[0].finding_id(),
        current.stable_id()
    );
    assert_eq!(
        stale_report.unpriced_findings()[0].reason(),
        NotAssessedReason::StaleObservationBinding
    );

    let mut adverse = supplied;
    adverse.evidence.evidence.observed_utilization = Some(5);
    adverse.evidence.evidence.configured_capacity = Some(11);
    adverse.evidence.evidence.observation_evidence_reference = None;
    let adverse_report = compose(&view, &index, std::slice::from_ref(&adverse))?;
    assert_eq!(adverse_report.savings_csv(), report.savings_csv());
    assert!(adverse_report.priced_findings().is_empty());
    assert_eq!(adverse_report.unpriced_findings().len(), 1);
    assert_eq!(
        adverse_report.unpriced_findings()[0].reason(),
        NotAssessedReason::MissingObservationBinding
    );

    let mut duplicate = supplied;
    duplicate.evidence.evidence.configured_capacity = Some(10);
    assert!(matches!(
        compose(&view, &index, &[supplied, duplicate]),
        Err(SavingsProjectionError::DuplicateBinding)
    ));

    let restored = candidate(check, current, &dimensions, 9);
    let restored_report = compose(&view, &index, std::slice::from_ref(&restored))?;
    assert_eq!(restored_report.savings_csv(), accepted.savings_csv());
    assert_eq!(
        restored_report.priced_findings(),
        accepted.priced_findings()
    );
    assert!(restored_report.unpriced_findings().is_empty());
    Ok(())
}

#[test]
fn public_rds_thresholds_duplicates_and_recovery_are_bounded() -> Result<(), Box<dyn Error>> {
    exercise_public_boundary(CheckId::OversizedServerlessMinimum, 101)?;
    exercise_public_boundary(CheckId::ProvisionedIopsHeadroom, 102)?;
    Ok(())
}
