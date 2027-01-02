use super::{
    MAX_CAPTURE, ReplayTransport, TestResult, body, catalog_bytes, load_wire_catalog,
    operation_input, request_context, response,
};
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_wire::UriSegment;

#[tokio::test]
async fn transcribe_preserves_the_complete_legacy_status_query_name() -> TestResult {
    use inventory_core::record::{Key, Value};

    let bytes = catalog_bytes()?;
    let (services, _) = load_wire_catalog(&bytes)?;
    let service = services.get("transcribe")?;
    assert!(service.legacy);
    let operation = service
        .operation("ListLanguageModels")
        .ok_or("missing ListLanguageModels")?;
    let (_, status) = service
        .shape(operation.input)?
        .member_by_name("StatusEquals")
        .ok_or("missing status member")?;
    let input = Value::Map([(Key::Field(status.field), Value::Text("COMPLETED".into()))].into());
    let transport = ReplayTransport::new();
    let context = request_context(transport.clone()).await?;
    transport.set_response(response(service, operation)?)?;
    let scoped = context.with_call_scope(
        "us-east-1",
        "http://wire-coverage.invalid",
        Default::default(),
        MAX_CAPTURE,
    )?;
    let result = inventory_wire::invoke(
        &services,
        &scoped,
        inventory_wire::OperationTarget {
            service: &service.name,
            operation: &operation.name,
            signing_name: None,
        },
        input.clone(),
    )
    .await;
    let mut capture = transport.take_capture(&result)?;
    result.map_err(|error| format!("Transcribe invocation failed: {error:?}"))?;
    assert_eq!(
        capture.uri.query(),
        Some("%20%20%20%20%20%20%20%20%20StatusEquals=COMPLETED")
    );
    body::verify_request(service, operation, &input, &capture)?;
    capture.uri = capture.uri.to_string().replacen("%20", "", 1).parse()?;
    let error = body::verify_request(service, operation, &input, &capture)
        .err()
        .ok_or("missing leading space went undetected")?;
    assert!(
        error.to_string().contains("StatusEquals has 0 values"),
        "{error}"
    );
    Ok(())
}

async fn route_mutation_is_rejected(change_method: bool) -> TestResult {
    let bytes = catalog_bytes()?;
    let (services, cases) = load_wire_catalog(&bytes)?;
    let (service_name, operation_name) = cases
        .iter()
        .find(|(service_name, operation_name)| {
            services.get(service_name).is_ok_and(|service| {
                matches!(
                    service.protocol,
                    RuntimeProtocol::RestJson1 | RuntimeProtocol::RestXml
                ) && service.operation(operation_name).is_some_and(|operation| {
                    operation
                        .uri
                        .segments
                        .iter()
                        .any(|segment| matches!(segment, UriSegment::Label { .. }))
                })
            })
        })
        .ok_or("runtime catalog has no labeled REST operation")?;
    let service = services.get(service_name)?;
    let operation = service
        .operation(operation_name)
        .ok_or("selected REST operation disappeared")?;
    let input = operation_input(service, operation)?;
    let transport = ReplayTransport::new();
    let context = request_context(transport.clone()).await?;
    transport.set_response(response(service, operation)?)?;
    let scoped = context.with_call_scope(
        "us-east-1",
        "http://wire-coverage.invalid",
        Default::default(),
        MAX_CAPTURE,
    )?;
    let result = inventory_wire::invoke(
        &services,
        &scoped,
        inventory_wire::OperationTarget {
            service: service_name,
            operation: operation_name,
            signing_name: None,
        },
        input.clone(),
    )
    .await;
    let mut capture = transport.take_capture(&result)?;
    result.map_err(|error| format!("REST route fixture invocation failed: {error:?}"))?;
    if change_method {
        capture.method = if capture.method == http::Method::GET {
            http::Method::POST
        } else {
            http::Method::GET
        };
    } else {
        let uri = format!(
            "{}://{}{}",
            capture
                .uri
                .scheme_str()
                .ok_or("fixture URI has no scheme")?,
            capture
                .uri
                .authority()
                .ok_or("fixture URI has no authority")?,
            if capture.uri.path() == "/wrong-slot" {
                "/other-slot"
            } else {
                "/wrong-slot"
            }
        );
        capture.uri = uri.parse()?;
    }
    let error = body::verify_request(service, operation, &input, &capture)
        .err()
        .ok_or("REST route verifier accepted a mutated request")?;
    let expected = if change_method {
        "REST method"
    } else {
        "REST route path"
    };
    if !error.to_string().contains(expected) {
        return Err(format!("route mutation failed for unrelated reason: {error}").into());
    }
    Ok(())
}

#[tokio::test]
async fn rest_route_rejects_a_path_outside_the_modeled_route() -> TestResult {
    route_mutation_is_rejected(false).await
}

#[tokio::test]
async fn rest_route_rejects_a_method_that_differs_from_the_http_trait() -> TestResult {
    route_mutation_is_rejected(true).await
}
