use crate::e2e::verify::coverage_status::{Evidence, Probe, ScopeObligations, Status};
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use std::collections::{BTreeMap, BTreeSet};

fn census(
    scopes: &BTreeSet<ScopeKey>,
) -> Result<(u64, [u8; 32], [u8; 32]), inventory_sweep::SweepError> {
    let mut census = inventory_sweep::ChildScopeCensus::default();
    for scope in scopes {
        census.record_scope(scope)?;
    }
    Ok((census.count, census.xor, census.sum))
}

fn validate_gate(
    actual: &BTreeSet<ScopeKey>,
    outcomes: &BTreeMap<ScopeKey, String>,
    pending: &BTreeSet<ScopeKey>,
) -> Result<(), Box<dyn std::error::Error>> {
    let census = census(actual)?;
    super::validate_child_scope_evidence_parts(actual, outcomes, pending, census, census)?;
    Ok(())
}

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn scope(account: &str, region: &str) -> Result<ScopeKey, Box<dyn std::error::Error>> {
    Ok(ScopeKey::new(
        AccountId::parse(account)?,
        Region::parse(region)?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeVpcs")?,
        None,
    )?)
}

#[test]
fn given_same_count_wrong_scope_identity_then_exact_consumer_rejects_it() -> TestResult {
    let planned = scope("123456789012", "us-east-1")?;
    let replacement = scope("123456789013", "us-east-1")?;
    let obligations =
        ScopeObligations::from([("ec2:DescribeVpcs".into(), BTreeSet::from([planned.clone()]))]);
    let mut evidence = Evidence::default();
    evidence.set_obligations(obligations);
    evidence.scope_probe(replacement, Probe::Complete);
    assert!(evidence.require_exact_complete().is_err());
    assert!(matches!(
        evidence.scope_status(
            &BTreeSet::from([planned]),
            &BTreeSet::from(["ec2:DescribeVpcs".into()]),
        ),
        Some(Status::Mismatch)
    ));
    Ok(())
}
#[test]
fn given_same_count_replacement_by_another_account_and_region_then_consumer_rejects_it()
-> TestResult {
    let expected_first = scope("123456789012", "us-east-1")?;
    let expected_second = scope("123456789012", "us-west-2")?;
    let replacement = scope("123456789013", "us-east-2")?;
    let expected = BTreeSet::from([expected_first.clone(), expected_second]);
    let mut evidence = Evidence::default();
    evidence.set_obligations(ScopeObligations::from([(
        "ec2:DescribeVpcs".into(),
        expected.clone(),
    )]));
    evidence.scope_probe(expected_first, Probe::Complete);
    evidence.scope_probe(replacement, Probe::Complete);
    assert!(evidence.require_exact_complete().is_err());
    assert_eq!(
        evidence.scope_status(&expected, &BTreeSet::from(["ec2:DescribeVpcs".into()])),
        Some(Status::Mismatch)
    );
    Ok(())
}
#[test]
fn given_same_count_missing_zero_result_scope_identity_then_exact_consumer_rejects_it() -> TestResult
{
    let first = scope("123456789012", "us-east-1")?;
    let missing = scope("123456789012", "us-west-2")?;
    let actual = scope("123456789012", "us-east-2")?;
    let expected = BTreeSet::from([first.clone(), missing.clone()]);
    let mut evidence = Evidence::default();
    evidence.set_obligations(ScopeObligations::from([(
        "ec2:DescribeVpcs".into(),
        expected.clone(),
    )]));
    evidence.scope_probe(first, Probe::Complete);
    evidence.scope_probe(actual, Probe::Complete);
    assert!(evidence.require_exact_complete().is_err());
    assert_eq!(
        evidence.scope_status(&expected, &BTreeSet::from(["ec2:DescribeVpcs".into()])),
        Some(Status::Mismatch)
    );
    Ok(())
}

fn child_scope(
    account: &str,
    region: &str,
    parent_id: &str,
) -> Result<ScopeKey, Box<dyn std::error::Error>> {
    let account = AccountId::parse(account)?;
    let region = Region::parse(region)?;
    let parent = inventory_core::inventory::ResourceKey {
        account: account.clone(),
        region: region.clone(),
        kind: inventory_core::inventory::Kind::parse("AWS::EC2::VPC")?,
        id: inventory_core::inventory::ResourceId::parse(parent_id)?,
    };
    Ok(ScopeKey::new(
        account,
        region,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeVpcAttribute")?,
        Some(parent),
    )?)
}

#[test]
fn given_same_count_missing_zero_result_child_and_cross_account_region_replacement_then_durable_consumer_rejects_it()
-> TestResult {
    let first = child_scope("123456789012", "us-east-1", "vpc-first")?;
    let missing_zero_result = child_scope("123456789012", "us-west-2", "vpc-empty")?;
    let replacement = child_scope("123456789013", "us-east-2", "vpc-replacement")?;
    let expected = BTreeSet::from([first.clone(), missing_zero_result]);
    let actual = BTreeSet::from([first, replacement]);
    let outcomes = actual
        .iter()
        .cloned()
        .map(|scope| (scope, "complete".to_owned()))
        .collect();
    let reported = census(&expected)?;
    assert!(
        super::validate_child_scope_evidence_parts(
            &actual,
            &outcomes,
            &BTreeSet::new(),
            census(&actual)?,
            reported,
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn given_no_reported_child_scope_when_child_is_persisted_then_production_gate_rejects_it()
-> TestResult {
    let actual = BTreeSet::from([child_scope("123456789012", "us-east-1", "vpc-unexpected")?]);
    let outcomes = actual
        .iter()
        .cloned()
        .map(|scope| (scope, "complete".to_owned()))
        .collect();
    let no_children = census(&BTreeSet::new())?;
    assert!(
        super::validate_child_scope_evidence_parts(
            &actual,
            &outcomes,
            &BTreeSet::new(),
            census(&actual)?,
            no_children,
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn given_unsupported_unobserved_inaccessible_and_failed_scopes_keep_their_status() -> TestResult {
    for (probe, expected_status) in [
        (Probe::Unsupported, Status::Unsupported),
        (Probe::Unobserved, Status::Unobserved),
        (Probe::Inaccessible, Status::Inaccessible),
        (Probe::Failed("transport"), Status::Failed("transport")),
    ] {
        let planned = scope("123456789012", "us-east-1")?;
        let expected = BTreeSet::from([planned.clone()]);
        let obligations = ScopeObligations::from([("ec2:DescribeVpcs".into(), expected.clone())]);
        let mut evidence = Evidence::default();
        evidence.set_obligations(obligations);
        evidence.scope_probe(planned, probe);
        assert!(evidence.require_exact_complete().is_err());
        assert_eq!(
            evidence.scope_status(&expected, &BTreeSet::from(["ec2:DescribeVpcs".into()])),
            Some(expected_status),
        );
    }
    Ok(())
}

#[test]
fn given_reported_and_persisted_child_scope_census_match_then_production_gate_accepts() -> TestResult
{
    let child = child_scope("123456789012", "us-east-1", "vpc-zero-result")?;
    let actual = BTreeSet::from([child.clone()]);
    let outcomes = BTreeMap::from([(child, "complete".to_owned())]);
    assert!(
        super::validate_child_scope_evidence_parts(
            &actual,
            &outcomes,
            &BTreeSet::new(),
            census(&actual)?,
            census(&actual)?,
        )
        .is_ok()
    );
    Ok(())
}
#[test]
fn given_expected_child_scope_must_have_complete_terminal_outcome_and_no_pending_work() -> TestResult
{
    let child = child_scope("123456789012", "us-east-1", "vpc-terminal")?;
    let actual = BTreeSet::from([child.clone()]);
    let complete = BTreeMap::from([(child.clone(), "complete".to_owned())]);
    assert!(validate_gate(&actual, &complete, &BTreeSet::new()).is_ok());
    assert!(validate_gate(&actual, &BTreeMap::new(), &BTreeSet::new()).is_err());
    for outcome in [
        "partial",
        "failed",
        "inaccessible",
        "unsupported",
        "unobserved",
    ] {
        let outcomes = BTreeMap::from([(child.clone(), outcome.to_owned())]);
        assert!(validate_gate(&actual, &outcomes, &BTreeSet::new()).is_err());
    }
    assert!(validate_gate(&actual, &complete, &actual).is_err());
    Ok(())
}

#[test]
fn given_unexpected_child_terminal_failure_then_terminality_check_rejects_it() -> TestResult {
    let expected = child_scope("123456789012", "us-east-1", "vpc-expected")?;
    let unexpected = child_scope("123456789012", "us-east-1", "vpc-unexpected")?;
    let outcomes = BTreeMap::from([
        (expected.clone(), "complete".to_owned()),
        (unexpected.clone(), "failed".to_owned()),
    ]);
    let actual = BTreeSet::from([expected, unexpected]);
    assert!(validate_gate(&actual, &outcomes, &BTreeSet::new()).is_err());
    Ok(())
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
