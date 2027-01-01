mod fixture;
mod iam;
mod iot;
mod package_assertions;
mod scenario;
mod suppressions;
use crate::execution::page::cursor;
use crate::execution::routing;

use super::*;
use crate::input;
use inventory_core::{
    catalog::runtime::{CallablePlan, PlanScope, RuntimeCatalog},
    inventory::Region,
    record::Value,
};
use scenario::{Scenario, request_contains, xml};
use serde_json::{Value as Json, json};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[test]
fn given_metadata_list_plans_when_compiled_then_no_body_credential_paid_or_mutating_plan_is_callable()
-> TestResult {
    use inventory_core::catalog::runtime::BindingSource;
    let catalog = fixture::catalog()?;
    let metadata = fixture::plan(&catalog, "kms", "DescribeKey")?;
    let [binding] = metadata.bindings() else {
        return Err("DescribeKey requires one KeyId from an existing key".into());
    };
    let BindingSource::Operation {
        service,
        operation,
        path,
    } = &binding.source
    else {
        return Err("DescribeKey must use a listed key ARN".into());
    };
    let ([input], [source]) = (binding.path.as_ref(), path.as_ref()) else {
        return Err("expected direct KMS fields".into());
    };
    assert_eq!((service.as_ref(), operation.as_ref()), ("kms", "ListKeys"));
    assert_eq!(metadata.service().field_name(*input)?, "KeyId");
    assert_eq!(metadata.service().field_name(*source)?, "KeyArn");
    assert!(metadata.branches().is_empty());
    for (current_service, operations) in [
        (
            "iot",
            &[
                "GetJobDocument",
                "DescribeJobTemplate",
                "DescribeProvisioningTemplate",
                "DescribeCertificate",
                "ListThings",
                "DescribeEndpoint",
            ][..],
        ),
        (
            "iam",
            &[
                "GetGroupPolicy",
                "GetRolePolicy",
                "GetUserPolicy",
                "GetPolicyVersion",
                "CreateServiceSpecificCredential",
                "ResetServiceSpecificCredential",
            ][..],
        ),
        ("kms", &["GetKeyPolicy"][..]),
    ] {
        for current_operation in operations {
            assert!(
                catalog.lookup(current_service, current_operation).is_none(),
                "forbidden call {current_service}.{current_operation} became callable"
            );
        }
    }
    Ok(())
}
