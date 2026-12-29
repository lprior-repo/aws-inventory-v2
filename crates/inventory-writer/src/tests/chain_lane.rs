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

use super::{Mode, TestResult, backend::Controlled};
use crate::{WriterOptions, options::Options, owner::Owner};
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};

fn scope(account: &str, region: &str, service: &str, operation: &str) -> TestResult<ScopeKey> {
    Ok(ScopeKey::new(
        AccountId::parse(account)?,
        Region::parse(region)?,
        ServiceId::parse(service)?,
        OperationId::parse(operation)?,
        None,
    )?)
}

#[tokio::test]
async fn standalone_chain_lane_requires_exact_service_and_operation() -> TestResult {
    let options = Options::standalone(&[("example", "ListThings0")])?;
    check_eq!(options.lanes, 3);
    let owner = Owner::start(Controlled::new(Mode::Success, 0), options)?;

    for (account, region) in [
        ("123456789012", "us-east-1"),
        ("210987654321", "eu-west-1"),
        ("999999999999", "ap-southeast-2"),
    ] {
        let exact = scope(account, region, "example", "ListThings0")?;
        check_eq!(owner.producer.lane(&exact)?, 2);

        let other_operation = scope(account, region, "example", "ListThings1")?;
        check!(owner.producer.lane(&other_operation)? < 2);

        let other_service = scope(account, region, "example2", "ListThings0")?;
        check!(owner.producer.lane(&other_service)? < 2);
    }

    owner.drain(std::time::Duration::from_secs(1)).await?;
    Ok(())
}

#[tokio::test]
async fn standalone_priority_preserves_bulk_hash_and_empty_priority_is_generic() -> TestResult {
    let baseline = Owner::start(
        Controlled::new(Mode::Success, 0),
        WriterOptions::default().checked()?,
    )?;
    let prioritized = Owner::start(
        Controlled::new(Mode::Success, 0),
        Options::standalone(&[("example", "ListThings0")])?,
    )?;
    let generic = Owner::start(Controlled::new(Mode::Success, 0), Options::standalone(&[])?)?;

    for (account, region) in [
        ("123456789012", "us-east-1"),
        ("210987654321", "eu-west-1"),
        ("999999999999", "ap-southeast-2"),
    ] {
        for (service, operation) in [
            ("example", "ListThings1"),
            ("example2", "ListThings0"),
            ("example3", "DescribeOther"),
        ] {
            let scope = scope(account, region, service, operation)?;
            let original = baseline.producer.lane(&scope)?;
            check!(original < 2);
            check_eq!(prioritized.producer.lane(&scope)?, original);
            check_eq!(generic.producer.lane(&scope)?, original);
        }

        let target = scope(account, region, "example", "ListThings0")?;
        check_eq!(
            generic.producer.lane(&target)?,
            baseline.producer.lane(&target)?
        );
    }

    baseline.drain(std::time::Duration::from_secs(1)).await?;
    prioritized.drain(std::time::Duration::from_secs(1)).await?;
    generic.drain(std::time::Duration::from_secs(1)).await?;
    Ok(())
}
