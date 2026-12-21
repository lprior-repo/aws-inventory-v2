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
    CheckId, Classification, NotAssessedReason, WorkloadEvidence, WorkloadKind, policy_rule_for,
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
                lookback_hours: Some(744),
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

    // One excess unit at the public price boundary is 7.44 USD for ACU-Hr
    // (744 hours) and 0.01 USD for IOPS-Mo.
    let expected = match check {
        CheckId::OversizedServerlessMinimum => "7.440000",
        CheckId::ProvisionedIopsHeadroom => "0.010000",
    };
    let valid = candidate(check, current, &dimensions, 9);
    assert_eq!(valid.evidence.evidence.observed_utilization, Some(4));
    assert_eq!(valid.evidence.evidence.lookback_hours, Some(744));
    assert_eq!(valid.evidence.evidence.configured_capacity, Some(9));
    assert_eq!(
        valid.evidence.evidence.deployed_resource_digest,
        Some(*current.resource().digest().as_bytes())
    );

    let initial = compose(&view, &index, std::slice::from_ref(&valid))?;
    let section = initial
        .presentation()
        .sections()
        .first()
        .ok_or("fixture section missing")?;
    assert_eq!(initial.presentation().sections().len(), 1);
    assert_eq!(section.findings().len(), 1);
    let safe_findings = initial.presentation().safe_json()["sections"][0]["findings"]
        .as_array()
        .ok_or("safe report findings missing")?;
    assert_eq!(safe_findings.len(), 1);
    let safe_finding = safe_findings.first().ok_or("safe finding missing")?;
    let expected_rule_id = check
        .finding_rule_id()
        .iter()
        .copied()
        .map(serde_json::Value::from)
        .collect::<Vec<_>>();
    assert_eq!(
        safe_finding["rule_id"],
        serde_json::Value::Array(expected_rule_id)
    );
    let expected_evidence = current
        .finding()
        .selected_provenance()
        .evidence_reference()
        .as_bytes()
        .iter()
        .copied()
        .map(serde_json::Value::from)
        .collect::<Vec<_>>();
    let safe_provenance = safe_finding["provenance"]
        .as_array()
        .ok_or("safe finding provenance missing")?;
    assert_eq!(safe_provenance.len(), 1);
    assert_eq!(
        safe_provenance[0]["evidence_reference"],
        serde_json::Value::Array(expected_evidence)
    );
    assert!(initial.savings_csv().contains(expected));
    assert_eq!(initial.savings_csv().matches("\r\n").count(), 2);

    let repeated = compose(&view, &index, &[valid, valid])?;
    assert_eq!(repeated.savings_csv(), initial.savings_csv());
    assert_eq!(repeated.savings_csv().matches(",USD,monthly,").count(), 1);

    let exact_threshold = candidate(check, current, &dimensions, 8);
    assert!(matches!(
        compose(&view, &index, std::slice::from_ref(&exact_threshold)),
        Err(SavingsProjectionError::NotPriced(
            Classification::BelowThreshold { headroom_units: 0 }
        ))
    ));
    let below_threshold = candidate(check, current, &dimensions, 7);
    assert!(matches!(
        compose(&view, &index, std::slice::from_ref(&below_threshold)),
        Err(SavingsProjectionError::NotPriced(
            Classification::BelowThreshold { headroom_units: -1 }
        ))
    ));
    // A conflicting second candidate for the same finding is rejected by the
    // duplicate-evidence guard before classification; no CSV is returned.
    assert!(matches!(
        compose(&view, &index, &[valid, exact_threshold]),
        Err(SavingsProjectionError::DuplicateBinding)
    ));

    let mut missing_lookback = valid;
    missing_lookback.evidence.evidence.lookback_hours = None;
    let mut missing_observation_reference = valid;
    missing_observation_reference
        .evidence
        .evidence
        .observation_evidence_reference = None;
    let mut missing_observation_time = valid;
    missing_observation_time.evidence.evidence.observed_at_ms = None;
    let mut missing_source = valid;
    missing_source.evidence.aws_source = None;
    let mut missing_scope = valid;
    missing_scope.evidence.dependency_scope = None;
    let mut missing_capacity = valid;
    missing_capacity.evidence.evidence.configured_capacity = None;

    for (adverse, reason) in [
        (missing_lookback, NotAssessedReason::MissingLookbackHours),
        (
            missing_observation_reference,
            NotAssessedReason::MissingObservationBinding,
        ),
        (
            missing_observation_time,
            NotAssessedReason::MissingObservationBinding,
        ),
        (missing_source, NotAssessedReason::MissingAwsSource),
        (missing_scope, NotAssessedReason::MissingDependencyScope),
        (
            missing_capacity,
            NotAssessedReason::MissingConfiguredCapacity,
        ),
    ] {
        assert!(matches!(
            compose(&view, &index, std::slice::from_ref(&adverse)),
            Err(SavingsProjectionError::NotPriced(
                Classification::NotAssessed(actual)
            )) if actual == reason
        ));
        // A valid row followed by an adverse row is rejected atomically; the
        // next independent call must still reproduce the valid projection.
        assert!(matches!(
            compose(&view, &index, &[valid, adverse]),
            Err(SavingsProjectionError::DuplicateBinding)
        ));
        let recovered = compose(&view, &index, std::slice::from_ref(&valid))?;
        assert_eq!(recovered.savings_csv(), initial.savings_csv());
    }

    let recovered = compose(&view, &index, std::slice::from_ref(&valid))?;
    assert_eq!(recovered.savings_csv(), initial.savings_csv());

    let mut protected = valid;
    protected.evidence.evidence.protected_duty = true;
    assert!(matches!(
        compose(&view, &index, std::slice::from_ref(&protected)),
        Err(SavingsProjectionError::NotPriced(Classification::Protected))
    ));
    Ok(())
}

#[test]
fn public_rds_thresholds_duplicates_and_recovery_are_bounded() -> Result<(), Box<dyn Error>> {
    exercise_public_boundary(CheckId::OversizedServerlessMinimum, 101)?;
    exercise_public_boundary(CheckId::ProvisionedIopsHeadroom, 102)?;
    Ok(())
}
