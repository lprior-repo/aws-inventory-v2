use crate::e2e::verify::coverage_status::{Evidence, Probe, ScopeObligations, Status};
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use std::collections::BTreeSet;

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
    let obligations = ScopeObligations::from([(
        "ec2:DescribeVpcs".into(),
        BTreeSet::from([planned.clone()]),
    )]);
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
fn given_zero_result_planned_scope_without_terminal_probe_then_consumer_rejects_missing() -> TestResult {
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

