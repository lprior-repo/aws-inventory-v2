use super::*;

#[tokio::test]
async fn cloudformation_capture_uses_requested_stack_and_redacts_template()
-> Result<(), Box<dyn Error>> {
    let fixture = scalar_fixture(Some(RESOURCE_ID), true)?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let endpoint = format!("http://{}", listener.local_addr()?);
    let credentials = SharedCredentialsProvider::new(Credentials::new(
        "aii14-test",
        "aii14-secret",
        None,
        None,
        "aii14-loopback",
    ));
    let region = aws_types::region::Region::new(REGION);
    let config = aws_types::SdkConfig::builder()
        .region(region.clone())
        .credentials_provider(credentials.clone())
        .build();
    let context = Context::new(
        ContextOptions {
            region,
            endpoint_url: Some(endpoint),
            credentials_provider: credentials,
            regional_call_scopes: Vec::new(),
            timeout: Duration::from_secs(5),
            max_body_bytes: 1_048_576,
            cancellation: CancellationToken::new(),
            statistics: None,
            http_client: Some(shared_http_client(HttpClientOptions::default())?),
        },
        config,
    )
    .await?;
    let stack = captured_stack()?;
    if stack.stack_id().as_str() != STACK_ID {
        return Err("loopback stack identifier differs from the exact expected ARN".into());
    }
    let catalog = RuntimeCatalog::from_bytes(CATALOG)?;
    let server = tokio::spawn(async move {
        serve_capture(
            listener,
            fixture.source.into_bytes(),
            vec!["Bucket=bucket-1".to_owned()],
        )
        .await
    });
    let capture = CloudFormationTemplateCapture::capture(
        CloudFormationReadOnlyOptIn::explicitly_allow(),
        &context,
        &catalog,
        &stack,
    )
    .await?;
    server.await?.map_err(|error| -> Box<dyn Error> { error })?;
    assert!(format!("{capture:?}").contains("<redacted>"));
    Ok(())
}
