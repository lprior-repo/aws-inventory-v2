use super::*;
use crate::consumer_fixture as fixture;
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{Kind, Observation, ResourceId},
    record::{Exclusions, Key, Value, ValueRef},
};
use std::collections::BTreeMap;

type TestResult = Result<(), Box<dyn std::error::Error>>;
const FUNCTION_ARN: &str = "arn:aws:lambda:us-east-1:123456789012:function:example";

#[test]
fn bulk_listfunctions_suppresses_only_an_unconsumed_per_function_versions_child() -> TestResult {
    let compiled = fixture::compile(
        "lambda",
        "2015-03-31",
        &[
            "ListFunctions",
            "ListVersionsByFunction",
            "GetFunctionConfiguration",
            "ListAliases",
            "ListProvisionedConcurrencyConfigs",
            "ListFunctionEventInvokeConfigs",
            "ListFunctionUrlConfigs",
        ],
    )?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let parent = catalog
        .lookup("lambda", "ListFunctions")
        .ok_or("ListFunctions plan absent")?;
    let consumers = ConsumerIndex::build(&catalog)?;
    let version_stage = consumers
        .stage_id("lambda", "ListVersionsByFunction", None)
        .ok_or("ListVersionsByFunction stage absent")?;
    assert_eq!(consumers.downstream_count(version_stage), 0);
    assert!(consumers.consumers(version_stage).next().is_none());
    let account = AccountId::parse("123456789012")?;
    let home = RegionId::parse("us-east-1")?;
    let sweep = SweepId::new("lambda-bulk-child".to_owned())?;
    let scope = ScopeKey::new(
        account.clone(),
        Region::Regional(home.clone()),
        ServiceId::parse("lambda")?,
        OperationId::parse("ListFunctions")?,
        None,
    )?;
    verify_lambda_discovery(
        &compiled, parent, &consumers, &account, &home, &sweep, &scope,
    )
}

fn verify_lambda_discovery(
    compiled: &fixture::Compiled,
    parent: &CallablePlan<'_>,
    consumers: &ConsumerIndex<'_, '_>,
    account: &AccountId,
    home: &RegionId,
    sweep: &SweepId,
    scope: &ScopeKey,
) -> TestResult {
    let request = bulk_request(parent, sweep, scope)?;
    assert!(crate::execution::lambda::is_bulk(parent, &request)?);
    let ordinary = lambda_children(
        compiled, parent, consumers, account, home, sweep, scope, false,
    )?;
    let mut expected = lambda_child_names();
    assert_eq!(ordinary.len(), expected.len());
    assert_eq!(child_operations(&ordinary), expected);
    assert_getfunction_configuration_child(&ordinary, true)?;
    assert_lambda_children_bound_to_function(compiled, &ordinary)?;
    let optimized = lambda_children(
        compiled, parent, consumers, account, home, sweep, scope, true,
    )?;
    assert_eq!(optimized.len(), expected.len() - 2);
    assert_bulk_version_child(&optimized, false)?;
    assert_getfunction_configuration_child(&optimized, false)?;
    expected.remove("ListVersionsByFunction");
    expected.remove("GetFunctionConfiguration");
    assert_eq!(optimized.len(), expected.len());
    assert_eq!(child_operations(&optimized), expected);
    assert_lambda_children_bound_to_function(compiled, &optimized)?;
    Ok(())
}

fn lambda_child_names() -> std::collections::BTreeSet<&'static str> {
    std::collections::BTreeSet::from([
        "GetFunctionConfiguration",
        "ListAliases",
        "ListFunctionEventInvokeConfigs",
        "ListFunctionUrlConfigs",
        "ListProvisionedConcurrencyConfigs",
        "ListVersionsByFunction",
    ])
}

fn child_operations(children: &[WorkSpec]) -> std::collections::BTreeSet<&str> {
    children
        .iter()
        .map(|child| child.scope().operation().as_str())
        .collect()
}

fn assert_lambda_children_bound_to_function(
    compiled: &fixture::Compiled,
    children: &[WorkSpec],
) -> TestResult {
    for child in children {
        let operation = child.scope().operation().as_str();
        let field = compiled
            .fields
            .id("FunctionName")
            .ok_or("FunctionName field absent")?;
        let bindings = Record::from_bytes(child.bindings().to_vec())?;
        assert!(
            matches!(
                bindings.root().get_field(field)?,
                Some(ValueRef::Text("example"))
            ),
            "{operation} child must be bound to the selected function name"
        );
    }
    Ok(())
}

fn assert_getfunction_configuration_child(children: &[WorkSpec], expected: bool) -> TestResult {
    let configuration = children
        .iter()
        .filter(|child| child.scope().operation().as_str() == "GetFunctionConfiguration")
        .count();
    assert_eq!(
        configuration,
        usize::from(expected),
        "bulk mode must retain a GetFunctionConfiguration producer only when the parent is not listed"
    );
    Ok(())
}

fn assert_bulk_version_child(children: &[WorkSpec], expected: bool) -> TestResult {
    let versions = children
        .iter()
        .filter(|child| child.scope().operation().as_str() == "ListVersionsByFunction")
        .count();
    assert_eq!(
        versions,
        usize::from(expected),
        "bulk mode must retain a version producer only when descendants need it"
    );
    Ok(())
}

fn bulk_request(
    parent: &CallablePlan<'_>,
    sweep: &SweepId,
    scope: &ScopeKey,
) -> Result<Record, Box<dyn std::error::Error>> {
    let field = crate::execution::lambda::version_field(parent)?;
    let mut root = WorkSpec::new(sweep.clone(), scope.clone(), None, Vec::new())?;
    crate::execution::lambda::bind_all(&mut root, field)?;
    Ok(Record::from_bytes(root.bindings().to_vec())?)
}
fn lambda_children(
    compiled: &fixture::Compiled,
    parent: &CallablePlan<'_>,
    consumers: &ConsumerIndex<'_, '_>,
    account: &AccountId,
    home: &RegionId,
    sweep: &SweepId,
    scope: &ScopeKey,
    listed: bool,
) -> Result<Vec<WorkSpec>, Box<dyn std::error::Error>> {
    let field = |name| {
        compiled.fields.id(name).map(Key::Field).ok_or_else(|| {
            Box::<dyn std::error::Error>::from(format!("missing Lambda field {name}"))
        })
    };
    let row = Record::encode(&Value::Map(BTreeMap::from([
        (field("FunctionArn")?, Value::Text(FUNCTION_ARN.to_owned())),
        (field("FunctionName")?, Value::Text("example".to_owned())),
    ])))?;
    let function = ResourceKey {
        account: account.clone(),
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Lambda::Function")?,
        id: ResourceId::parse(FUNCTION_ARN)?,
    };
    let observation = Observation::new(function, row.clone(), &Exclusions::none(), None)?;
    let ancestry = DiscoveryContext::empty();
    let contexts = [ancestry.clone()];
    let request = if listed {
        let next_field = compiled
            .fields
            .id("FunctionVersion")
            .ok_or("FunctionVersion field absent")?;
        let bindings = crate::input::root_bindings(
            parent,
            Some(account),
            Some(&Region::Regional(home.clone())),
        )?
        .into_bytes();
        let mut root = WorkSpec::new(sweep.clone(), scope.clone(), None, bindings)?;
        crate::execution::lambda::bind_all(&mut root, next_field)?;
        Record::from_bytes(root.bindings().to_vec())?
    } else {
        crate::input::empty_record()?
    };
    let context =
        Context::new(parent, sweep, account, home, consumers).with_listed_versions(listed);
    let mut budget = PageContextBudget::new(&ancestry, 1)?;
    let (children, _) = work_with_row_children(ChildWorkContext {
        context: &context,
        rows: std::slice::from_ref(&row),
        batch: WorkBatch {
            observations: &[observation],
            request: &request,
            contexts: &contexts,
            scope,
        },
        budget: &mut budget,
        observe: |_, _, _| Ok(()),
    })?;
    Ok(children)
}

#[test]
fn bulk_inventory_keeps_versions_with_downstream_consumers() -> TestResult {
    let compiled = fixture::compile_many_with(
        &[(
            "lambda",
            "2015-03-31",
            &["ListFunctions", "ListVersionsByFunction", "ListAliases"],
        )],
        with_lambda_version_consumer,
    )?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let consumers = ConsumerIndex::build(&catalog)?;
    let stage = consumers
        .stage_id("lambda", "ListVersionsByFunction", None)
        .ok_or("ListVersionsByFunction stage absent")?;
    assert!(consumers.downstream_count(stage) > 0);
    assert!(consumers.consumers(stage).next().is_some());
    let parent = catalog
        .lookup("lambda", "ListFunctions")
        .ok_or("ListFunctions plan absent")?;
    let account = AccountId::parse("123456789012")?;
    let home = RegionId::parse("us-east-1")?;
    let sweep = SweepId::new("lambda-bulk-consumer".to_owned())?;
    let scope = ScopeKey::new(
        account.clone(),
        Region::Regional(home.clone()),
        ServiceId::parse("lambda")?,
        OperationId::parse("ListFunctions")?,
        None,
    )?;
    let children = lambda_children(
        &compiled, parent, &consumers, &account, &home, &sweep, &scope, true,
    )?;
    assert_bulk_version_child(&children, true)?;
    assert_eq!(children.len(), 1);
    assert_eq!(
        child_operations(&children),
        std::collections::BTreeSet::from(["ListVersionsByFunction"])
    );
    assert_version_child_input(&compiled, &children)?;
    Ok(())
}

fn assert_version_child_input(compiled: &fixture::Compiled, children: &[WorkSpec]) -> TestResult {
    let child = children
        .iter()
        .find(|child| child.scope().operation().as_str() == "ListVersionsByFunction")
        .ok_or("ListVersionsByFunction child absent")?;
    let field = compiled
        .fields
        .id("FunctionName")
        .ok_or("FunctionName field absent")?;
    let bindings = Record::from_bytes(child.bindings().to_vec())?;
    assert!(matches!(
        bindings.root().get_field(field)?,
        Some(ValueRef::Text("example"))
    ));
    Ok(())
}

fn with_lambda_version_consumer(
    service: &str,
    policy: catalog_tool::overlay::ServiceOverlay,
) -> Result<catalog_tool::overlay::ServiceOverlay, Box<dyn std::error::Error>> {
    let operations = policy
        .operations()
        .iter()
        .map(|(name, operation)| {
            let mut operation_copy = operation.clone();
            if service == "lambda" && name.as_str() == "ListAliases" {
                operation_copy.bind.insert(
                    catalog_tool::overlay::MemberPath::new("FunctionName")?,
                    catalog_tool::overlay::Binding::FromAny(vec![
                        catalog_tool::overlay::BindingAlternative {
                            operation: catalog_tool::overlay::OperationName::new(
                                "ListVersionsByFunction",
                            )?,
                            source: catalog_tool::overlay::ContextSource::SelectedItem,
                            path: catalog_tool::overlay::MemberPath::selected("FunctionArn")?,
                        },
                    ]),
                );
            }
            Ok((name.as_str(), operation_copy))
        })
        .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
    Ok(catalog_tool::overlay::ServiceOverlay::new(
        service, operations,
    )?)
}
