use super::*;
use crate::e2e::{
    verify::{Baseline, Keys, oracle_keys, tests::compare_keys, verified_keys},
    workspace_root,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn coverage() -> Result<Coverage, HarnessError> {
    Coverage::load(
        &workspace_root().join("catalog/aws-api.catalog"),
        &workspace_root().join("crates/harness/seeds"),
        &["cloudwatch".into(), "ec2".into(), "ecs".into()],
    )
}

#[test]
fn given_catalog_deferred_ecs_capacity_provider_when_classified_then_reviewed_safety_reason_remains_visible()
-> TestResult {
    let coverage = coverage()?;
    let reason = coverage
        .reason("AWS::ECS::CapacityProvider")?
        .ok_or("missing deferral")?;
    assert!(reason.contains("ecs:DescribeCapacityProviders:"));
    assert!(reason.contains("unfiltered API mixes customer providers"));
    assert!(reason.contains("built-in FARGATE/FARGATE_SPOT providers"));
    assert!(reason.contains("No reviewed owned-provider filter"));
    assert!(coverage.reason("AWS::ECS::TaskDefinition")?.is_none());
    assert!(coverage.reason("AWS::EC2::VPC")?.is_none());
    assert!(coverage.reason("AWS::Unknown::Resource").is_err());
    Ok(())
}

#[test]
fn given_deferred_and_callable_oracle_kinds_when_verified_then_only_deferred_kind_is_not_compared()
-> TestResult {
    let expected = oracle_keys(
        "resource\tAWS::ECS::CapacityProvider\ta\tr\tprovider\nresource\tAWS::EC2::VPC\ta\tr\tseeded\n",
    )?;
    let verified = verified_keys(expected, &coverage()?)?;
    assert_eq!(verified.required.len(), 1);
    assert!(verified.required.contains_key("AWS::EC2::VPC"));
    assert!(compare_keys(&verified.required, &Keys::new()).is_err());
    let mut actual = oracle_keys(concat!(
        "resource\tAWS::EC2::VPC\ta\tr\tseeded\n",
        "resource\tAWS::ECS::CapacityProvider\ta\tr\tprovider\n",
        "resource\tAWS::ECS::CapacityProvider\ta\tr\tunexpected\n",
    ))?;
    let mut counts = super::super::Counts::from([
        ("AWS::EC2::VPC".into(), 1),
        ("AWS::ECS::CapacityProvider".into(), 2),
    ]);
    super::super::snapshot::relevant(
        &mut actual,
        &mut counts,
        &Baseline(Keys::new()),
        &verified,
        &mut Vec::new(),
    )?;
    let error = super::super::compare(&verified.required, &actual, &counts)
        .err()
        .ok_or("unexpected resource of deferred kind passed")?;
    assert!(error.to_string().contains(
        "AWS::ECS::CapacityProvider expected=0 actual=1 missing=[] unexpected=[a/r/unexpected]"
    ));
    Ok(())
}

#[test]
fn given_seeded_cloudwatch_alarm_when_verified_then_its_identity_is_compared() -> TestResult {
    let coverage = coverage()?;
    let alarm = "resource\tAWS::CloudWatch::Alarm\ta\tr\talarm\n";
    let verified = verified_keys(oracle_keys(alarm)?, &coverage)?;

    assert_eq!(coverage.reason("AWS::CloudWatch::Alarm")?, None);
    let error = compare_keys(&verified.required, &Keys::new())
        .err()
        .ok_or("missing alarm passed comparison")?;
    assert_eq!(
        error.to_string(),
        "seeded identities/counts differ for 1 of 1 kinds: AWS::CloudWatch::Alarm expected=1 actual=0 missing=[a/r/alarm] unexpected=[]"
    );
    compare_keys(&verified.required, &oracle_keys(alarm)?)?;
    Ok(())
}

fn scope_plan(service: &str, operation: &str) -> ScopePlan {
    ScopePlan {
        service: service.into(),
        operation: operation.into(),
        scope: PlanScope::Region,
        branch: None,
    }
}

fn scope_coverage() -> Coverage {
    Coverage {
        callable: Plans::from([
            ("AWS::EC2::VPC".into(), BTreeSet::from(["ec2:DescribeVpcs".into()])),
            ("AWS::S3::Bucket".into(), BTreeSet::from(["s3:ListBuckets".into()])),
        ]),
        scope_plans: BTreeMap::from([
            (
                "ec2:DescribeVpcs".into(),
                vec![scope_plan("ec2", "DescribeVpcs")],
            ),
            ("s3:ListBuckets".into(), vec![scope_plan("s3", "ListBuckets")]),
        ]),
        deferred: BTreeMap::new(),
        steps: BTreeMap::new(),
    }
}

#[test]
fn given_unseeded_catalog_operation_when_strict_coverage_is_checked_then_its_missing_scope_rejects_the_report()
-> TestResult {
    let coverage = scope_coverage();
    let global_scope = super::make_scope(
        &ScopePlan {
            service: "ec2".into(),
            operation: "ListVpcs".into(),
            scope: PlanScope::Account,
            branch: None,
        },
        "123456789012",
        "global",
    )?;
    let expected = oracle_keys(
        "resource\tAWS::EC2::VPC\t123456789012\tus-east-1\teast\n",
    )?;
    let selection = super::super::coverage_status::Selection::default();
    let contexts = BTreeSet::from([
        ("123456789012".into(), "us-east-1".into()),
        ("123456789012".into(), "us-west-2".into()),
    ]);
    let obligations = coverage.scope_obligations(&expected, selection, "us-east-1", &contexts)?;
    let mut evidence = super::super::coverage_status::Evidence::default();
    evidence.set_obligations(obligations.clone());
    evidence.scope_probe(global_scope, super::super::coverage_status::Probe::Complete);
    let seeded_scopes = obligations
        .get("ec2:DescribeVpcs")
        .ok_or("seeded operation has no scope obligation")?;
    assert_eq!(seeded_scopes.len(), 2);
    for scope in seeded_scopes {
        evidence.scope_probe(
            scope.clone(),
            super::super::coverage_status::Probe::Complete,
        );
    }
    evidence.observe("AWS::EC2::VPC", "ec2:DescribeVpcs");
    let unseeded_scopes = obligations
        .get("s3:ListBuckets")
        .ok_or("unseeded operation has no scope obligation")?;
    assert_eq!(unseeded_scopes.len(), 2);

    let work = tempfile::tempdir()?;
    let report = work.path().join("strict.report");
    super::super::coverage_status::publish(
        &report, &coverage.callable, &evidence, selection,
    )?;
    let rendered = std::fs::read_to_string(&report)?;
    assert!(rendered.contains("AWS::S3::Bucket\timplemented\tmissing scope"));
    let error = super::super::coverage_status::publish_strict(
        &report, &coverage.callable, &evidence, selection,
    )
    .err()
    .ok_or("strict report accepted an unseeded missing catalog scope")?;
    assert!(error.to_string().contains("planned scope is not complete"));
    Ok(())
}

#[tokio::test]
async fn given_only_deferred_seeded_kinds_when_counted_then_no_database_is_queried() -> TestResult {
    let coverage = Coverage {
        callable: Plans::new(),
        scope_plans: BTreeMap::new(),
        deferred: BTreeMap::from([("deferred".into(), "reviewed deferral".into())]),
        steps: BTreeMap::new(),
    };
    let root = tempfile::tempdir()?;
    let oracle = root.path().join("oracle.tsv");
    std::fs::write(&oracle, "resource\tdeferred\ta\tr\tid\n")?;
    let error = crate::e2e::verify::counts(
        "not-a-database-url",
        &oracle,
        &Baseline(Keys::new()),
        &coverage,
    )
    .await
    .err()
    .ok_or("all-deferred oracle passed verification")?;
    assert_eq!(error.to_string(), "no callable seeded kinds to verify");
    Ok(())
}
