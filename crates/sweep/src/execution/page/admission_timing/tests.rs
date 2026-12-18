use super::*;
use inventory_core::{catalog::runtime::RuntimeCatalog, inventory::{Region, RegionId}};

#[test]
fn page_dispatch_and_gate_waits_keep_operation_region_and_distinct_kinds() -> TestResult {
    let catalog = crate::execution::test_catalog::compile(
        "iam",
        "2010-05-08",
        &["ListRoles"],
        None,
        |_, _| Ok(()),
    )?;
    let runtime = RuntimeCatalog::from_bytes(&catalog)?;
    let plan = runtime.lookup("iam", "ListRoles").ok_or("IAM plan absent")?;
    let region = Region::Regional(RegionId::parse("eu-west-1")?);
    let dispatch = wait(
        "schedule_queue",
        plan,
        &region,
        Duration::from_micros(17),
        false,
    );
    let gate = wait(
        "page_admission",
        plan,
        &region,
        Duration::from_micros(29),
        true,
    );
    assert_eq!(
        (dispatch.service, dispatch.operation, dispatch.region),
        ("iam", "ListRoles", "eu-west-1")
    );
    assert_eq!((dispatch.kind, dispatch.wait_us, dispatch.succeeded), ("schedule_queue", 17, false));
    assert_eq!((gate.kind, gate.wait_us, gate.succeeded), ("page_admission", 29, true));
    Ok(())
}

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
