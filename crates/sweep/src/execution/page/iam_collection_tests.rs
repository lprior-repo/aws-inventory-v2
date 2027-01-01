#![expect(
    clippy::panic_in_result_fn,
    reason = "tests assert after decoding packaged plans and checkpoints"
)]

use super::cursor::Cursor;
use crate::input::{InputField, empty_record, merge_input};
use inventory_core::catalog::runtime::{
    BindingSource, IdentityPlan, RelationScope, RelationSource, ResourceProjectionPlan,
    RuntimeCatalog,
};
use inventory_core::record::{FieldId, Value, ValueRef};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn catalog() -> TestResult<RuntimeCatalog<'static>> {
    Ok(RuntimeCatalog::from_bytes(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    )))?)
}

fn field(catalog: &RuntimeCatalog<'_>, name: &str) -> TestResult<FieldId> {
    catalog
        .catalog()
        .field_id(name)?
        .ok_or_else(|| format!("missing {name}").into())
}

#[test]
fn lambda_alias_and_version_pages_resume_with_the_current_function_binding() -> TestResult {
    let catalog = catalog()?;
    let name = field(&catalog, "FunctionName")?;
    let marker = field(&catalog, "Marker")?;
    let next_marker = field(&catalog, "NextMarker")?;
    let headers = http::HeaderMap::new();
    for (operation, kind, identity) in [
        ("ListAliases", "AWS::Lambda::Alias", "AliasArn"),
        (
            "ListVersionsByFunction",
            "AWS::Lambda::Version",
            "FunctionArn",
        ),
    ] {
        let plan = catalog
            .lookup("lambda", operation)
            .ok_or("missing Lambda plan")?;
        assert_eq!(plan.kind().as_str(), kind);
        assert_eq!(
            plan.identity(),
            &IdentityPlan::Arn(Box::new([field(&catalog, identity)?]))
        );
        assert!(plan.bindings().iter().any(|binding| binding.path.as_ref() == [name]
            && matches!(&binding.source, BindingSource::Operation {service, operation: next_operation, path}
                if service.as_ref() == "lambda" && next_operation.as_ref() == "ListFunctions" && path.as_ref() == [name])));
        let page = plan.pagination();
        assert_eq!(page.page_size.as_ref().map(|size| size.max), Some(50));
        let base = merge_input(
            &empty_record()?,
            &[InputField {
                path: Box::new([name]),
                value: Value::Text("batch-worker".into()),
            }],
        )?;
        let response = merge_input(
            &empty_record()?,
            &[InputField {
                path: Box::new([next_marker]),
                value: Value::Text("page-two".into()),
            }],
        )?;
        let next = Cursor::default()
            .next(page, &response, &headers, 10)?
            .ok_or("missing continuation")?;
        let resumed = Cursor::decode(Some(next.cursor.as_bytes()))?;
        assert_eq!(resumed.pages, 1);
        assert!(!resumed.partial);
        let request = merge_input(&base, &resumed.request_fields(page)?)?;
        assert!(matches!(
            request.root().get_field(marker)?,
            Some(ValueRef::Text("page-two"))
        ));
        assert!(matches!(
            request.root().get_field(name)?,
            Some(ValueRef::Text("batch-worker"))
        ));
        assert!(
            resumed
                .next(page, &empty_record()?, &headers, 10)?
                .is_none()
        );
        let stopped = Cursor::default()
            .next(page, &response, &headers, 1)?
            .ok_or("missing partial checkpoint")?;
        assert!(Cursor::decode(Some(stopped.cursor.as_bytes()))?.partial);
    }
    Ok(())
}

#[test]
fn packaged_collection_keeps_role_ownership_and_content_restrictions_explicit() -> TestResult {
    let catalog = catalog()?;
    for (source_kind, source, path, target, relation) in [
        (
            "AWS::Lambda::Function",
            RelationSource::SelectedOutput,
            "Role",
            "Arn",
            "ASSUMES_ROLE",
        ),
        (
            "AWS::IAM::InstanceProfile",
            RelationSource::Request,
            "RoleName",
            "RoleName",
            "HAS_ROLE",
        ),
        (
            "AWS::IAM::RolePolicy",
            RelationSource::Request,
            "RoleName",
            "RoleName",
            "POLICY_OF",
        ),
    ] {
        let resolved_path = field(&catalog, path)?;
        let resolved_target = field(&catalog, target)?;
        assert!(catalog.relationships().iter().any(|rule| {
            rule.source_kind.as_str() == source_kind
                && rule.scope == RelationScope::Account
                && rule.source == source
                && rule.source_path.as_ref() == [resolved_path]
                && rule.relation.as_str() == relation
                && rule.target_kind.as_str() == "AWS::IAM::Role"
                && rule.target_path.as_ref() == [resolved_target]
        }));
    }
    let roles = field(&catalog, "RoleName")?;
    for operation in ["ListRolePolicies", "ListInstanceProfilesForRole"] {
        let plan = catalog
            .lookup("iam", operation)
            .ok_or("missing owner-bound IAM plan")?;
        assert!(plan.bindings().iter().any(|binding| binding.path.as_ref() == [roles]
            && matches!(&binding.source, BindingSource::Operation {service, operation: next_operation, path}
                if service.as_ref() == "iam" && next_operation.as_ref() == "ListRoles" && path.as_ref() == [roles])));
    }
    let trust = field(&catalog, "AssumeRolePolicyDocument")?;
    for operation in ["ListRoles", "GetRole"] {
        let plan = catalog
            .lookup("iam", operation)
            .ok_or("missing IAM role plan")?;
        assert!(
            matches!(plan.projection(),Some(ResourceProjectionPlan::IamTrustSummary {path}) if path.as_ref() == [trust])
        );
    }
    let list = catalog
        .lookup("ecs", "ListTaskDefinitions")
        .ok_or("missing ECS list")?;
    assert_eq!(list.kind().as_str(), "AWS::ECS::TaskDefinition");
    assert!(matches!(list.identity(), IdentityPlan::Arn(path) if path.is_empty()));
    assert_eq!(
        list.branches()
            .iter()
            .map(|branch| branch.discriminator.as_str())
            .collect::<Vec<_>>(),
        ["ACTIVE", "INACTIVE", "DELETE_IN_PROGRESS"]
    );
    assert!(catalog.lookup("ecs", "DescribeTaskDefinition").is_none());
    assert!(catalog.lookup("sfn", "DescribeStateMachine").is_none());
    Ok(())
}
