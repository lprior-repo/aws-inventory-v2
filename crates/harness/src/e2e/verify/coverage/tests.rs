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
            (
                "AWS::EC2::VPC".into(),
                BTreeSet::from(["ec2:DescribeVpcs".into()]),
            ),
            (
                "AWS::S3::Bucket".into(),
                BTreeSet::from(["s3:ListBuckets".into()]),
            ),
        ]),
        scope_plans: BTreeMap::from([
            (
                "ec2:DescribeVpcs".into(),
                vec![scope_plan("ec2", "DescribeVpcs")],
            ),
            (
                "s3:ListBuckets".into(),
                vec![scope_plan("s3", "ListBuckets")],
            ),
        ]),
        deferred: BTreeMap::new(),
        steps: BTreeMap::new(),
    }
}

#[test]
fn given_unseeded_catalog_operation_when_strict_coverage_is_checked_then_its_missing_scope_rejects_the_report()
-> TestResult {
    let coverage = scope_coverage();
    let expected = oracle_keys("resource\tAWS::EC2::VPC\t123456789012\tus-east-1\teast\n")?;
    let selection = super::super::coverage_status::Selection::default();
    let contexts = BTreeSet::from([
        ("123456789012".into(), "global".into()),
        ("123456789012".into(), "us-east-1".into()),
    ]);
    let enabled_regions = BTreeSet::from(["us-east-1".into(), "us-west-2".into()]);
    let account_coverage = Coverage {
        callable: Plans::from([(
            "AWS::Test::Global".into(),
            BTreeSet::from(["ec2:ListVpcs".into()]),
        )]),
        scope_plans: BTreeMap::from([(
            "ec2:ListVpcs".into(),
            vec![ScopePlan {
                service: "ec2".into(),
                operation: "ListVpcs".into(),
                scope: PlanScope::Account,
                branch: None,
            }],
        )]),
        deferred: BTreeMap::new(),
        steps: BTreeMap::new(),
    };
    let account_enabled = BTreeSet::new();
    let account_expected =
        oracle_keys("resource\tAWS::Test::Global\t123456789012\tglobal\tresource\n")?;
    let account_obligations = account_coverage.scope_obligations(
        &account_expected,
        selection,
        "us-east-1",
        &contexts,
        &account_enabled,
    )?;
    let global_scopes = account_obligations
        .get("ec2:ListVpcs")
        .ok_or("account operation has no obligations")?;
    assert_eq!(global_scopes.len(), 1);
    assert_eq!(
        global_scopes
            .iter()
            .next()
            .map(ScopeKey::region)
            .map(Region::as_str),
        Some("global")
    );
    let obligations = coverage.scope_obligations(
        &expected,
        selection,
        "us-east-1",
        &contexts,
        &enabled_regions,
    )?;
    assert_eq!(obligations["s3:ListBuckets"].len(), 2);
    let observed_only = BTreeSet::from(["us-east-1".into()]);
    let observed_obligations =
        coverage.scope_obligations(&expected, selection, "us-east-1", &contexts, &observed_only)?;
    assert_eq!(observed_obligations["s3:ListBuckets"].len(), 1);
    let mut evidence = super::super::coverage_status::Evidence::default();
    evidence.set_obligations(obligations.clone());
    let zero_result_scope = obligations
        .get("s3:ListBuckets")
        .and_then(|scopes| scopes.iter().next())
        .cloned()
        .ok_or("zero-result operation has no scope obligation")?;
    let mut missing = super::super::coverage_status::Evidence::default();
    missing.set_obligations(obligations.clone());
    missing.scope_probe(
        zero_result_scope.clone(),
        super::super::coverage_status::Probe::Complete,
    );
    let remaining: BTreeSet<_> = obligations["s3:ListBuckets"]
        .difference(&BTreeSet::from([zero_result_scope]))
        .cloned()
        .collect();
    assert_eq!(remaining.len(), 1);
    assert!(missing.require_exact_complete().is_err());
    assert_eq!(
        missing.scope_status(
            &obligations["s3:ListBuckets"],
            &BTreeSet::from(["s3:ListBuckets".into()]),
        ),
        Some(super::super::coverage_status::Status::Missing)
    );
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
    let first_unseeded = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("s3")?,
        OperationId::parse("ListBuckets")?,
        None,
    )?;
    let expected_unseeded = BTreeSet::from([
        first_unseeded.clone(),
        ScopeKey::new(
            AccountId::parse("123456789012")?,
            Region::parse("us-west-2")?,
            ServiceId::parse("s3")?,
            OperationId::parse("ListBuckets")?,
            None,
        )?,
    ]);
    let mut replaced = super::super::coverage_status::Evidence::default();
    replaced.set_obligations(super::super::coverage_status::ScopeObligations::from([(
        "s3:ListBuckets".into(),
        expected_unseeded,
    )]));
    replaced.scope_probe(
        first_unseeded,
        super::super::coverage_status::Probe::Complete,
    );
    replaced.scope_probe(
        ScopeKey::new(
            AccountId::parse("123456789013")?,
            Region::parse("us-west-2")?,
            ServiceId::parse("s3")?,
            OperationId::parse("ListBuckets")?,
            None,
        )?,
        super::super::coverage_status::Probe::Complete,
    );
    replaced.observe("AWS::S3::Bucket", "s3:ListBuckets");
    assert!(replaced.require_exact_complete().is_err());
    assert!(matches!(
        replaced.scope_status(
            &obligations["s3:ListBuckets"],
            &BTreeSet::from(["s3:ListBuckets".into()]),
        ),
        Some(super::super::coverage_status::Status::Mismatch)
    ));

    let work = tempfile::tempdir()?;
    let report = work.path().join("strict.report");
    super::super::coverage_status::publish(&report, &coverage.callable, &evidence, selection)?;
    let rendered = std::fs::read_to_string(&report)?;
    assert!(rendered.contains("AWS::S3::Bucket\timplemented\tmissing scope"));
    let error = super::super::coverage_status::publish_strict(
        &report,
        &coverage.callable,
        &evidence,
        selection,
    )
    .err()
    .ok_or("strict report accepted an unseeded missing catalog scope")?;
    assert!(error.to_string().contains("planned scope is not complete"));
    Ok(())
}

#[test]
fn given_complete_and_partial_regions_for_one_operation_then_report_and_strict_check_show_partial()
-> TestResult {
    let mut coverage = scope_coverage();
    coverage.callable.remove("AWS::S3::Bucket");
    coverage.scope_plans.remove("s3:ListBuckets");
    let expected = oracle_keys("resource\tAWS::EC2::VPC\t123456789012\tus-east-1\teast\n")?;
    let selection = super::super::coverage_status::Selection::default();
    let contexts = BTreeSet::from([
        ("123456789012".into(), "us-east-1".into()),
        ("123456789012".into(), "us-west-2".into()),
    ]);
    let enabled_regions = BTreeSet::from(["us-east-1".into(), "us-west-2".into()]);
    let obligations = coverage.scope_obligations(
        &expected,
        selection,
        "us-east-1",
        &contexts,
        &enabled_regions,
    )?;
    let mut evidence = super::super::coverage_status::Evidence::default();
    evidence.set_obligations(obligations.clone());
    let scopes = obligations
        .get("ec2:DescribeVpcs")
        .ok_or("missing VPC obligations")?;
    let mut scopes = scopes.iter();
    evidence.scope_probe(
        scopes
            .next()
            .cloned()
            .ok_or("missing first region obligation")?,
        super::super::coverage_status::Probe::Complete,
    );
    evidence.scope_probe(
        scopes
            .next()
            .cloned()
            .ok_or("missing second region obligation")?,
        super::super::coverage_status::Probe::Partial,
    );
    evidence.observe("AWS::EC2::VPC", "ec2:DescribeVpcs");

    let work = tempfile::tempdir()?;
    let report = work.path().join("strict.report");
    super::super::coverage_status::publish(&report, &coverage.callable, &evidence, selection)?;
    assert_eq!(
        std::fs::read_to_string(&report)?,
        concat!(
            "totals\tcallable=1\temulator_verified=0\timplemented=1\n",
            "AWS::EC2::VPC\timplemented\tpartial: scope incomplete\n",
        ),
    );
    let error = super::super::coverage_status::publish_strict(
        &report,
        &coverage.callable,
        &evidence,
        selection,
    )
    .err()
    .ok_or("strict report accepted a partial regional scope")?;
    assert!(error.to_string().contains("planned scope is not complete"));

    let scopes = obligations
        .get("ec2:DescribeVpcs")
        .ok_or("missing VPC obligations")?;
    let mut complete_evidence = super::super::coverage_status::Evidence::default();
    complete_evidence.set_obligations(obligations.clone());
    for scope in scopes {
        complete_evidence.scope_probe(
            scope.clone(),
            super::super::coverage_status::Probe::Complete,
        );
    }
    complete_evidence.observe("AWS::EC2::VPC", "ec2:DescribeVpcs");
    super::super::coverage_status::publish_strict(
        &report,
        &coverage.callable,
        &complete_evidence,
        selection,
    )?;
    Ok(())
}
#[test]
fn given_enabled_region_without_persisted_context_when_coverage_is_reported_then_missing_region_stays_an_obligation()
-> TestResult {
    let mut coverage = scope_coverage();
    coverage.callable.remove("AWS::S3::Bucket");
    coverage.scope_plans.remove("s3:ListBuckets");
    let expected = oracle_keys("resource\tAWS::EC2::VPC\t123456789012\tus-east-1\teast\n")?;
    let selection = super::super::coverage_status::Selection::default();

    let contexts = BTreeSet::from([("123456789012".into(), "us-east-1".into())]);
    let enabled_regions = BTreeSet::from(["us-east-1".into(), "us-west-2".into()]);
    let obligations = coverage.scope_obligations(
        &expected,
        selection,
        "us-east-1",
        &contexts,
        &enabled_regions,
    )?;
    let scopes = obligations
        .get("ec2:DescribeVpcs")
        .ok_or("missing VPC obligations")?;
    assert_eq!(scopes.len(), 2);

    let derived: BTreeSet<String> = contexts
        .iter()
        .map(|(_, region)| region.clone())
        .filter(|region| region != "global")
        .collect();
    assert_eq!(derived.len(), 1);
    let derived_obligations = coverage.scope_obligations(
        &expected,
        selection,
        "us-east-1",
        &contexts,
        &derived,
    )?;
    assert_eq!(derived_obligations["ec2:DescribeVpcs"].len(), 1);

    let east = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeVpcs")?,
        None,
    )?;
    let west = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-west-2")?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeVpcs")?,
        None,
    )?;
    let mut partial = super::super::coverage_status::Evidence::default();
    partial.set_obligations(obligations.clone());
    partial.scope_probe(
        east.clone(),
        super::super::coverage_status::Probe::Complete,
    );
    partial.observe("AWS::EC2::VPC", "ec2:DescribeVpcs");
    let work = tempfile::tempdir()?;
    let report = work.path().join("strict.report");
    super::super::coverage_status::publish(&report, &coverage.callable, &partial, selection)?;
    let error = super::super::coverage_status::publish_strict(
        &report,
        &coverage.callable,
        &partial,
        selection,
    )
    .err()
    .ok_or("strict coverage accepted the enabled region without a persisted scope")?;
    assert!(error.to_string().contains("planned scope is not complete"));

    let mut complete = super::super::coverage_status::Evidence::default();
    complete.set_obligations(obligations);
    complete.scope_probe(east, super::super::coverage_status::Probe::Complete);
    complete.scope_probe(west, super::super::coverage_status::Probe::Complete);
    complete.observe("AWS::EC2::VPC", "ec2:DescribeVpcs");
    super::super::coverage_status::publish_strict(
        &report,
        &coverage.callable,
        &complete,
        selection,
    )?;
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
