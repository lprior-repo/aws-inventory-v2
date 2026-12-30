use super::*;
use crate::e2e::verify::coverage_status::publish;
use crate::e2e::verify::coverage_status::{Evidence, Plans, Probe, ScopeObligations, Status};
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn given_persisted_failure_details_when_read_then_only_valid_codes_are_reported() {
    let long = format!("AWS service failure: {}", "x".repeat(129));
    for (detail, code) in [
        (
            Some("AWS service failure: AccessDenied (SecretAccessDenied)"),
            "SecretAccessDenied",
        ),
        (Some("AWS service failure: AccessDenied"), "AccessDenied"),
        (Some("Prefix: x"), "Prefix"),
        (Some("denied: access denied: private"), "denied"),
        (Some("scope-failure:v1:decode"), "decode"),
        (Some("scope-failure:v1:service_error"), "service_error"),
        (Some("scope-failure:v1:not_found"), "not_found"),
        (Some("scope-failure:v1:service_error:private"), "unknown"),
        (Some("scope-failure:v1:denied"), "denied"),
        (
            Some("scope-failure:v1:denied:AccessDeniedException"),
            "AccessDeniedException",
        ),
        (
            Some("scope-failure:v1:disabled:OptInRequired"),
            "OptInRequired",
        ),
        (Some("scope-failure:v1:denied:OptInRequired"), "unknown"),
        (Some("scope-failure:v1:absent"), "absent"),
        (None, "unknown"),
        (Some(""), "unknown"),
        (Some("AWS service failure: dénié"), "unknown"),
        (Some(long.as_str()), "unknown"),
    ] {
        assert_eq!(failed_code(detail), code, "{detail:?}");
    }
}

pub(super) fn scope(account: &str, region: &str) -> Result<ScopeKey, Box<dyn std::error::Error>> {
    Ok(ScopeKey::new(
        AccountId::parse(account)?,
        Region::parse(region)?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeVpcs")?,
        None,
    )?)
}

#[test]
fn given_zero_result_planned_scope_without_terminal_probe_then_consumer_rejects_missing()
-> TestResult {
    let planned = scope("123456789012", "us-east-1")?;
    let mut evidence = Evidence::default();
    evidence.set_obligations(ScopeObligations::from([(
        "ec2:DescribeVpcs".into(),
        BTreeSet::from([planned.clone()]),
    )]));
    assert!(evidence.require_exact_complete().is_err());
    assert!(matches!(
        evidence.scope_status(
            &BTreeSet::from([planned]),
            &BTreeSet::from(["ec2:DescribeVpcs".into()]),
        ),
        Some(Status::Missing)
    ));
    Ok(())
}

#[test]
fn given_same_count_replacement_scope_identity_then_consumer_rejects_it() -> TestResult {
    let expected_scope = scope("123456789012", "us-east-1")?;
    let replacement = scope("123456789013", "us-east-1")?;
    let mut evidence = Evidence::default();
    evidence.set_obligations(ScopeObligations::from([(
        "ec2:DescribeVpcs".into(),
        BTreeSet::from([expected_scope.clone()]),
    )]));
    evidence.scope_probe(replacement, Probe::Complete);
    assert!(evidence.require_exact_complete().is_err());
    assert!(matches!(
        evidence.scope_status(
            &BTreeSet::from([expected_scope]),
            &BTreeSet::from(["ec2:DescribeVpcs".into()]),
        ),
        Some(Status::Mismatch)
    ));
    Ok(())
}

#[test]
fn given_failed_and_complete_region_for_same_operation_then_failure_is_reported() -> TestResult {
    let failed = scope("123456789012", "us-east-1")?;
    let complete = scope("123456789012", "us-west-2")?;
    let expected = BTreeSet::from([failed.clone(), complete.clone()]);
    let mut evidence = Evidence::default();
    evidence.set_obligations(ScopeObligations::from([(
        "ec2:DescribeVpcs".into(),
        expected.clone(),
    )]));
    evidence.scope_probe(failed, Probe::Failed("AccessDenied"));
    evidence.scope_probe(complete, Probe::Complete);
    evidence.observe("AWS::EC2::VPC", "ec2:DescribeVpcs");
    assert_eq!(
        evidence.scope_status(&expected, &BTreeSet::from(["ec2:DescribeVpcs".into()])),
        Some(Status::Failed("AccessDenied"))
    );
    Ok(())
}

#[test]
fn given_same_count_missing_zero_result_scope_then_consumer_rejects_it() -> TestResult {
    let expected = scope("123456789012", "us-east-1")?;
    let replacement = scope("123456789012", "us-west-2")?;
    let mut evidence = Evidence::default();
    evidence.set_obligations(ScopeObligations::from([(
        "ec2:DescribeVpcs".into(),
        BTreeSet::from([expected.clone()]),
    )]));
    evidence.scope_probe(replacement, Probe::Complete);
    assert!(evidence.require_exact_complete().is_err());
    assert!(matches!(
        evidence.scope_status(
            &BTreeSet::from([expected]),
            &BTreeSet::from(["ec2:DescribeVpcs".into()]),
        ),
        Some(Status::Mismatch)
    ));
    Ok(())
}

fn read_text(path: &Path) -> Result<String, Box<dyn std::error::Error>> {
    Ok(std::fs::read_to_string(path)?)
}

fn operation_scope(
    account: &str,
    region: &str,
    service: &str,
    operation: &str,
) -> Result<ScopeKey, Box<dyn std::error::Error>> {
    Ok(ScopeKey::new(
        AccountId::parse(account)?,
        Region::parse(region)?,
        ServiceId::parse(service)?,
        OperationId::parse(operation)?,
        None,
    )?)
}

#[test]
fn given_unseeded_callable_operation_when_seeded_scope_is_complete_then_strict_report_fails()
-> TestResult {
    let plans = Plans::from([
        (
            "AWS::EC2::VPC".into(),
            BTreeSet::from(["ec2:DescribeVpcs".into()]),
        ),
        (
            "AWS::S3::Bucket".into(),
            BTreeSet::from(["s3:ListBuckets".into()]),
        ),
    ]);
    let seeded = operation_scope("123456789012", "us-east-1", "ec2", "DescribeVpcs")?;
    let unseeded = operation_scope("123456789012", "us-east-1", "s3", "ListBuckets")?;
    let mut evidence = Evidence::default();
    evidence.set_obligations(ScopeObligations::from([
        ("ec2:DescribeVpcs".into(), BTreeSet::from([seeded.clone()])),
        ("s3:ListBuckets".into(), BTreeSet::from([unseeded])),
    ]));
    evidence.scope_probe(seeded, Probe::Complete);
    evidence.observe("AWS::EC2::VPC", "ec2:DescribeVpcs");
    let root = tempfile::tempdir()?;
    let report = root.path().join("coverage-status.report");
    publish(&report, &plans, &evidence, Selection::default())?;
    let rendered = read_text(&report)?;
    assert!(rendered.contains("AWS::S3::Bucket\timplemented\tmissing scope"));
    let error = super::super::super::coverage_status::publish_strict(
        &report,
        &plans,
        &evidence,
        Selection::default(),
    )
    .err()
    .ok_or("strict report accepted an unseeded missing operation")?;
    assert!(error.to_string().contains("planned scope is not complete"));

    Ok(())
}

#[test]
fn given_empty_planned_scope_input_then_strict_coverage_is_rejected() {
    let mut evidence = Evidence::default();
    evidence.set_obligations(ScopeObligations::from([(
        "ec2:ListVpcs".into(),
        BTreeSet::new(),
    )]));
    assert!(evidence.require_exact_complete().is_err());
}

#[test]
fn given_seed_matrix_file_when_reported_then_rejection_is_joined_and_unknown_steps_fail()
-> TestResult {
    let work = tempfile::tempdir()?;
    let matrix = work.path().join("seed-matrix.tsv");
    let report = work.path().join("coverage-status.report");
    let step = "test\tCreateThing\tthing";
    let kind = "AWS::Test::Thing";
    let coverage = Coverage {
        callable: Plans::from([(kind.into(), BTreeSet::from(["test:ListThings".into()]))]),
        scope_plans: BTreeMap::new(),
        deferred: BTreeMap::new(),
        steps: BTreeMap::from([(step.into(), kind.into())]),
    };
    let mut evidence = Evidence::default();
    std::fs::write(&matrix, format!("{step}\trejected\tBadRequest\tdetail\n"))?;
    coverage.rejected(&read_text(&matrix)?, &mut evidence)?;
    coverage_status::publish(&report, &coverage.callable, &evidence, Selection::default())?;
    assert_eq!(
        std::fs::read_to_string(&report)?,
        concat!(
            "totals\tcallable=1\temulator_verified=0\timplemented=1\n",
            "AWS::Test::Thing\timplemented\tseed rejected: BadRequest\n",
        )
    );
    std::fs::write(
        &matrix,
        "test\tCreateThing\tunknown\trejected\tBadRequest\tdetail\n",
    )?;
    let error = coverage
        .rejected(&read_text(&matrix)?, &mut evidence)
        .err()
        .ok_or("unknown rejection step passed")?;
    assert_eq!(
        error.to_string(),
        "rejected seed matrix step is not in recipes"
    );
    Ok(())
}

#[test]
fn full_seed_matrix_identifies_setup_and_observed_resources_unambiguously() -> TestResult {
    let workspace = crate::e2e::workspace_root();
    let catalog = workspace.join("catalog/aws-api.catalog");
    let seeds = workspace.join("crates/harness/seeds");
    let coverage = Coverage::load(&catalog, &seeds, &[])?;
    let steps = &coverage.steps;
    assert_eq!(
        steps.get("ec2\tCreateVpc\tvpc").map(String::as_str),
        Some("AWS::EC2::VPC")
    );
    assert_eq!(
        steps.get("ec2\tCreateVpc\tsetup_vpc").map(String::as_str),
        Some("")
    );
    Ok(())
}
