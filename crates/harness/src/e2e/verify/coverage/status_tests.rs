use super::*;
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn catalog() -> Plans {
    BTreeMap::from([
        (
            "AWS::Test::Empty".into(),
            BTreeSet::from(["test:ListEmpty".into()]),
        ),
        (
            "AWS::Test::Failed".into(),
            BTreeSet::from(["test:ListFailed".into()]),
        ),
        (
            "AWS::Test::None".into(),
            BTreeSet::from(["test:ListNone".into()]),
        ),
        (
            "AWS::Test::Rejected".into(),
            BTreeSet::from(["test:ListRejected".into()]),
        ),
        (
            "AWS::Test::Unsupported".into(),
            BTreeSet::from(["test:ListUnsupported".into()]),
        ),
        (
            "AWS::Test::Verified".into(),
            BTreeSet::from(["test:ListVerified".into(), "test:ListOther".into()]),
        ),
    ])
}

fn scope(account: &str, region: &str) -> Result<ScopeKey, Box<dyn std::error::Error>> {
    Ok(ScopeKey::new(
        AccountId::parse(account)?,
        Region::parse(region)?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeVpcs")?,
        None,
    )?)
}

fn evidence(reverse: bool) -> Evidence {
    let mut evidence = Evidence::default();
    let mut probes = [
        ("test:ListEmpty", Probe::Complete),
        ("test:ListFailed", Probe::Failed("ZError")),
        ("test:ListFailed", Probe::Failed("AError")),
        ("test:ListUnsupported", Probe::Unsupported),
        ("test:ListRejected", Probe::Unsupported),
        ("test:ListOther", Probe::Failed("OtherFailure")),
    ];
    if reverse {
        probes.reverse();
    }
    probes
        .into_iter()
        .for_each(|(operation, probe)| evidence.probe(operation.into(), probe));
    evidence.observe("AWS::Test::None", "other:NotACatalogPlan");
    evidence.observe("AWS::Test::Verified", "test:ListVerified");
    evidence.reject("AWS::Test::Rejected", "DeniedException");
    evidence
}

#[test]
fn given_plan_kinds_and_mixed_evidence_when_reported_then_each_kind_has_its_exact_status()
-> TestResult {
    let root = tempfile::tempdir()?;
    let file = root.path().join("coverage-status.report");
    publish(&file, &catalog(), &evidence(false), Selection::default())?;
    assert_eq!(
        std::fs::read_to_string(file)?,
        concat!(
            "totals\tcallable=6\temulator_verified=1\timplemented=5\n",
            "AWS::Test::Empty\timplemented\tempty: nothing seeded\n",
            "AWS::Test::Failed\timplemented\tfailed: AError\n",
            "AWS::Test::None\timplemented\tempty: nothing seeded\n",
            "AWS::Test::Rejected\timplemented\tseed rejected: DeniedException\n",
            "AWS::Test::Unsupported\timplemented\tunsupported\n",
            "AWS::Test::Verified\temulator-verified\ttest:ListVerified\n",
        )
    );
    Ok(())
}

#[test]
fn given_one_complete_and_one_failed_region_for_same_operation_then_failure_wins() -> TestResult {
    let first = scope("123456789012", "us-east-1")?;
    let second = scope("123456789012", "us-west-2")?;
    let mut evidence = Evidence::default();
    evidence.set_obligations(ScopeObligations::from([(
        "ec2:DescribeVpcs".into(),
        BTreeSet::from([first.clone(), second.clone()]),
    )]));
    evidence.scope_probe(first, Probe::Complete);
    evidence.scope_probe(second, Probe::Failed("AccessDenied"));
    evidence.observe("AWS::EC2::VPC", "ec2:DescribeVpcs");
    assert!(matches!(
        evidence.status(
            "AWS::EC2::VPC",
            &BTreeSet::from(["ec2:DescribeVpcs".into()]),
            Selection::default(),
        ),
        Status::Failed("AccessDenied")
    ));
    Ok(())
}

#[test]
fn given_planned_scopes_when_one_region_fails_or_is_replaced_then_none_is_verified() -> TestResult {
    let first = scope("123456789012", "us-east-1")?;
    let second = scope("123456789012", "us-west-2")?;
    let replacement = scope("123456789013", "us-west-2")?;
    let obligations = ScopeObligations::from([(
        "ec2:DescribeVpcs".into(),
        BTreeSet::from([first.clone(), second.clone()]),
    )]);
    let mut evidence = Evidence::default();
    evidence.set_obligations(obligations);
    evidence.scope_probe(first.clone(), Probe::Complete);
    evidence.scope_probe(second.clone(), Probe::Failed("AccessDenied"));
    evidence.observe("AWS::EC2::VPC", "ec2:DescribeVpcs");
    assert!(evidence.require_exact_complete().is_err());
    assert!(matches!(
        evidence.status(
            "AWS::EC2::VPC",
            &BTreeSet::from(["ec2:DescribeVpcs".into()]),
            Selection::default(),
        ),
        Status::Failed("AccessDenied")
    ));

    let mut replaced = Evidence::default();
    replaced.set_obligations(ScopeObligations::from([(
        "ec2:DescribeVpcs".into(),
        BTreeSet::from([first.clone(), second.clone()]),
    )]));
    replaced.scope_probe(first.clone(), Probe::Complete);
    replaced.scope_probe(replacement.clone(), Probe::Complete);
    replaced.observe("AWS::EC2::VPC", "ec2:DescribeVpcs");
    assert!(replaced.require_exact_complete().is_err());
    assert!(matches!(
        replaced.status(
            "AWS::EC2::VPC",
            &BTreeSet::from(["ec2:DescribeVpcs".into()]),
            Selection::default(),
        ),
        Status::Mismatch
    ));

    let replacement_other_account = scope("123456789013", "us-west-2")?;
    let mut cross_account_replacement = Evidence::default();
    cross_account_replacement.set_obligations(ScopeObligations::from([(
        "ec2:DescribeVpcs".into(),
        BTreeSet::from([first.clone(), second.clone()]),
    )]));
    cross_account_replacement.scope_probe(first.clone(), Probe::Complete);
    cross_account_replacement.scope_probe(replacement_other_account, Probe::Complete);
    cross_account_replacement.observe("AWS::EC2::VPC", "ec2:DescribeVpcs");
    assert!(cross_account_replacement.require_exact_complete().is_err());
    assert!(matches!(
        cross_account_replacement.status(
            "AWS::EC2::VPC",
            &BTreeSet::from(["ec2:DescribeVpcs".into()]),
            Selection::default(),
        ),
        Status::Mismatch
    ));

    let mut same_count_missing = Evidence::default();
    same_count_missing.set_obligations(ScopeObligations::from([(
        "ec2:DescribeVpcs".into(),
        BTreeSet::from([first.clone(), second.clone()]),
    )]));
    same_count_missing.scope_probe(first.clone(), Probe::Complete);
    same_count_missing.scope_probe(replacement.clone(), Probe::Complete);
    same_count_missing.observe("AWS::EC2::VPC", "ec2:DescribeVpcs");
    assert!(same_count_missing.require_exact_complete().is_err());
    assert!(matches!(
        same_count_missing.status(
            "AWS::EC2::VPC",
            &BTreeSet::from(["ec2:DescribeVpcs".into()]),
            Selection::default(),
        ),
        Status::Mismatch
    ));

    let zero_replacement = scope("123456789012", "us-east-2")?;
    let mut same_count = Evidence::default();
    same_count.set_obligations(ScopeObligations::from([(
        "ec2:DescribeVpcs".into(),
        BTreeSet::from([first.clone(), second.clone()]),
    )]));
    same_count.scope_probe(first.clone(), Probe::Complete);
    same_count.scope_probe(zero_replacement, Probe::Complete);
    same_count.observe("AWS::EC2::VPC", "ec2:DescribeVpcs");
    assert!(same_count.require_exact_complete().is_err());
    assert!(matches!(
        same_count.status(
            "AWS::EC2::VPC",
            &BTreeSet::from(["ec2:DescribeVpcs".into()]),
            Selection::default(),
        ),
        Status::Mismatch
    ));

    let missing_scope = scope("123456789012", "us-east-1")?;
    let mut missing = Evidence::default();
    missing.set_obligations(ScopeObligations::from([(
        "ec2:DescribeVpcs".into(),
        BTreeSet::from([missing_scope]),
    )]));
    assert!(missing.require_exact_complete().is_err());
    assert!(matches!(
        missing.status(
            "AWS::EC2::VPC",
            &BTreeSet::from(["ec2:DescribeVpcs".into()]),
            Selection::default(),
        ),
        Status::Missing
    ));
    Ok(())
}

#[test]
fn given_unobserved_or_unsupported_expected_scopes_then_status_is_not_verified() -> TestResult {
    use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
    let scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeVpcs")?,
        None,
    )?;
    let plans = Plans::from([(
        "AWS::EC2::VPC".into(),
        BTreeSet::from(["ec2:DescribeVpcs".into()]),
    )]);
    for (probe, status) in [
        (Probe::Unsupported, Status::Unsupported),
        (Probe::Inaccessible, Status::Inaccessible),
        (Probe::Unobserved, Status::Unobserved),
        (Probe::Partial, Status::Partial),
        (
            Probe::Failed("AccessDenied"),
            Status::Failed("AccessDenied"),
        ),
    ] {
        let mut evidence = Evidence::default();
        evidence.set_obligations(ScopeObligations::from([(
            "ec2:DescribeVpcs".into(),
            BTreeSet::from([scope.clone()]),
        )]));
        evidence.scope_probe(scope.clone(), probe);
        evidence.observe("AWS::EC2::VPC", "ec2:DescribeVpcs");
        assert!(!matches!(
            evidence.status(
                "AWS::EC2::VPC",
                plans.get("AWS::EC2::VPC").ok_or("missing plan")?,
                Selection::default(),
            ),
            Status::Verified(_)
        ));
        assert_eq!(
            evidence.status(
                "AWS::EC2::VPC",
                plans.get("AWS::EC2::VPC").ok_or("missing plan")?,
                Selection::default(),
            ),
            status
        );
    }
    Ok(())
}

#[test]
fn given_same_evidence_in_different_orders_when_regenerated_then_report_bytes_are_identical()
-> TestResult {
    let root = tempfile::tempdir()?;
    let first = root.path().join("first");
    let second = root.path().join("second");
    let plans = catalog();
    publish(&first, &plans, &evidence(false), Selection::default())?;
    publish(
        &second,
        &plans.into_iter().rev().collect(),
        &evidence(true),
        Selection::default(),
    )?;
    assert_eq!(std::fs::read(first)?, std::fs::read(second)?);
    Ok(())
}

#[test]
fn given_written_report_with_missing_and_extra_kinds_when_read_back_then_both_are_named()
-> TestResult {
    let plans = catalog();
    let root = tempfile::tempdir()?;
    let path = root.path().join("coverage-status.report");
    publish(&path, &plans, &evidence(false), Selection::default())?;
    let content = std::fs::read_to_string(&path)?;
    let missing_row = content
        .lines()
        .filter(|line| !line.starts_with("AWS::Test::None\t"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    let cases = [
        (
            missing_row,
            "coverage-status kind set differs: missing=[AWS::Test::None] extra=[]",
        ),
        (
            format!("{content}AWS::Test::Extra\timplemented\tnot run\n"),
            "coverage-status kind set differs: missing=[] extra=[AWS::Test::Extra]",
        ),
    ];
    for (changed, expected) in cases {
        std::fs::write(&path, changed)?;
        let error = require_kinds(&path, &plans)
            .err()
            .ok_or("bad report accepted")?;
        assert_eq!(error.to_string(), expected);
    }
    Ok(())
}

#[test]
fn given_service_filter_when_reported_then_unselected_kinds_are_not_run() -> TestResult {
    let work = tempfile::tempdir()?;
    let output = work.path().join("coverage-status.report");
    let plans = Plans::from([
        (
            "AWS::A::Selected".into(),
            BTreeSet::from(["a:ListSelected".into()]),
        ),
        (
            "AWS::B::Prerequisite".into(),
            BTreeSet::from(["b:ListDependency".into()]),
        ),
        (
            "AWS::A::Other".into(),
            BTreeSet::from(["a:ListOther".into()]),
        ),
        (
            "AWS::C::Unselected".into(),
            BTreeSet::from(["c:ListThings".into()]),
        ),
    ]);
    publish(
        &output,
        &plans,
        &Evidence::default(),
        Selection {
            requested: &["a:ListSelected".into()],
            executed: &["a:ListSelected".into(), "b".into()],
        },
    )?;
    assert_eq!(
        std::fs::read_to_string(output)?,
        concat!(
            "totals\tcallable=4\temulator_verified=0\timplemented=4\tpartial selected=a:ListSelected\n",
            "AWS::A::Other\timplemented\tnot run\n",
            "AWS::A::Selected\timplemented\tempty: nothing seeded\n",
            "AWS::B::Prerequisite\timplemented\tempty: nothing seeded\n",
            "AWS::C::Unselected\timplemented\tnot run\n",
        )
    );
    Ok(())
}
