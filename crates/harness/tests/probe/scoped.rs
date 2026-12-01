use super::{
    context::Context,
    server::{Server, TestResult},
};
use inventory_core::{catalog::runtime::RuntimeCatalog, inventory::AccountId};

fn catalog_bytes() -> TestResult<Vec<u8>> {
    Ok(super::catalog::cognito_account_catalog()?)
}

async fn probe(
    catalog: &RuntimeCatalog<'_>,
    server: &Server,
    account: &AccountId,
) -> TestResult<(inventory_sweep::ProbeAnswer, Vec<String>)> {
    let context = Context::new(server)?;
    let call = async {
        Ok(context
            .once(
                catalog,
                "cognito-identity-provider",
                "DescribeUserPool",
                Some(account),
            )
            .await??)
    };
    server
        .capture_with(call, |_| {
            Ok((
                200,
                r#"{"UserPool":{"Id":"pool-1","Name":"account-scoped"}}"#,
            ))
        })
        .await
}

#[tokio::test]
async fn given_account_bound_root_when_probed_then_signed_body_contains_real_account() -> TestResult
{
    let bytes = catalog_bytes()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let server = Server::new().await?;
    let account = AccountId::parse("111122223333")?;
    let (answer, requests) = probe(&catalog, &server, &account).await?;
    assert_eq!(answer.items, 1);
    assert_eq!(requests.len(), 1);
    assert!(
        requests
            .first()
            .is_some_and(|request| request.contains(r#""UserPoolId":"111122223333""#))
    );
    Ok(())
}

#[tokio::test]
async fn given_account_bound_root_without_account_when_probed_then_no_request_is_sent() -> TestResult
{
    let bytes = catalog_bytes()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let server = Server::new().await?;
    let context = Context::new(&server)?;
    let result = context
        .once(
            &catalog,
            "cognito-identity-provider",
            "DescribeUserPool",
            None,
        )
        .await?;
    assert!(matches!(
        result,
        Err(inventory_sweep::SweepError::Operation(
            "account binding unavailable during bootstrap"
        ))
    ));
    Ok(())
}
