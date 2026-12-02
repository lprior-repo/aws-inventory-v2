use super::{TestResult, context::Context, server::Server};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::AccountId,
    record::{FieldId, Key, Value, ValueRef},
};
use inventory_sweep::{ProbeScope, ProbeSession, probe_pair};
use std::time::Duration;

#[tokio::test]
async fn given_bound_parent_row_when_pair_is_probed_then_sdk_normalizes_null_and_preserves_filled_values()
-> TestResult {
    let bytes = super::catalog::apprunner_compare_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    inventory_sweep::validate_sdk_catalog(&catalog)?;
    let server = Server::new().await?;
    let test_context = Context::new(&server)?;
    let sdk_context = test_context.sdk_context().await?;
    let account = AccountId::parse("123456789012")?;
    let parent = catalog
        .lookup("apprunner", "ListVpcConnectors")
        .ok_or("parent missing")?;
    let child = catalog
        .lookup("apprunner", "DescribeVpcConnector")
        .ok_or("child missing")?;
    let session = ProbeSession::new(
        &catalog,
        &sdk_context,
        test_context.executor(),
        parent,
        ProbeScope {
            region: test_context.region(),
            account: Some(&account),
            endpoint_override: Some(test_context.endpoint()),
        },
    )?;
    let (completed, completion) = tokio::sync::oneshot::channel();
    let probe = async {
        let result = assert_sdk_values(&session, child).await;
        completed.send(()).map_err(|_| "comparison server closed")?;
        result
    };
    let bodies = [
        r#"{"VpcConnectors":[{"VpcConnectorArn":"arn-1","VpcConnectorName":null}]}"#,
        r#"{"VpcConnector":{"VpcConnectorArn":"arn-1","VpcConnectorName":"filled"}}"#,
    ];
    let (_, requests) = tokio::time::timeout(Duration::from_secs(10), async {
        tokio::try_join!(probe, server.serve_until(&bodies, completion))
    })
    .await??;
    assert_eq!(requests.len(), 2);
    Ok(())
}

async fn assert_sdk_values<'catalog>(
    session: &ProbeSession<'_, 'catalog>,
    child: &inventory_core::catalog::runtime::CallablePlan<'catalog>,
) -> TestResult {
    let page = session.root_page().await?;
    let row = page.items.first().ok_or("row missing")?;
    let (list, describe) = probe_pair(session, child, &page, row).await?;
    let Value::Map(list) = ValueRef::Map(list.root()).to_value()? else {
        return Err("list is not a structure".into());
    };
    let Value::Map(describe) = ValueRef::Map(describe.root()).to_value()? else {
        return Err("describe is not a structure".into());
    };
    let name = Key::Field(FieldId::new(30078)?);
    let listed_connector = list
        .get(&Key::Field(FieldId::new(30080)?))
        .and_then(|value| match value {
            Value::List(items) => items.first(),
            _ => None,
        })
        .and_then(|value| match value {
            Value::Map(fields) => Some(fields),
            _ => None,
        })
        .ok_or("listed connector missing")?;
    assert!(!listed_connector.contains_key(&name));
    let described_connector = describe
        .get(&Key::Field(FieldId::new(30076)?))
        .and_then(|value| match value {
            Value::Map(fields) => Some(fields),
            _ => None,
        })
        .ok_or("described connector missing")?;
    assert!(matches!(
        described_connector.get(&name),
        Some(Value::Text(value)) if value == "filled"
    ));
    Ok(())
}
