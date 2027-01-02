use super::*;
pub(super) fn page_size(service: &str, operation: &str) -> TestResult<usize> {
    Ok(match (service, operation) {
        (
            "evs",
            "ListEnvironments"
            | "ListEnvironmentHosts"
            | "ListEnvironmentConnectors"
            | "ListEnvironmentVlans",
        ) => 100,
        (
            "deadline",
            "ListFarms"
            | "ListFleets"
            | "ListQueues"
            | "ListLimits"
            | "ListBudgets"
            | "ListStorageProfiles"
            | "ListQueueEnvironments"
            | "ListQueueFleetAssociations"
            | "ListQueueLimitAssociations"
            | "ListVolumes",
        ) => 100,
        (
            "entityresolution",
            "ListIdMappingWorkflows"
            | "ListMatchingWorkflows"
            | "ListIdMappingJobs"
            | "ListMatchingJobs",
        ) => 25,
        (
            "fis",
            "ListExperimentTemplates" | "ListExperiments" | "ListTargetAccountConfigurations",
        ) => 100,
        ("frauddetector", "GetDetectors") => 10,
        ("datazone", "ListDomains") => 25,
        ("datazone", "ListProjectProfiles") => 50,
        ("secrets-manager", "ListSecrets") => 100,
        _ => return Err(format!("unknown page size for {service}.{operation}").into()),
    })
}
pub(super) fn json_target(service: &str) -> TestResult<&'static str> {
    match service {
        "evs" => Ok("AmazonElasticVMwareService"),
        "frauddetector" => Ok("AWSHawksNestServiceFacade"),
        "secrets-manager" => Ok("secretsmanager"),
        _ => Err(format!("service {service} is not AWS JSON POST protocol").into()),
    }
}
pub(super) fn is_rpc(service: &str) -> bool {
    service == "fms"
}
pub(super) fn build_rpc_expected(
    service: &str,
    operation: &str,
    second: bool,
    parent_id: Option<&str>,
) -> TestResult<Json> {
    let mut fields = serde_json::Map::new();
    if let Some(field) = json_binding(service, operation) {
        let value = parent_id.ok_or(format!("missing parent for {service}.{operation}"))?;
        fields.insert(field.to_owned(), json!(value));
    }
    if second {
        fields.insert("NextToken".to_owned(), json!("same-next-token"));
    }
    Ok(json!(fields))
}
fn rpc_path(service: &str, operation: &str) -> TestResult<String> {
    match service {
        "fms" => Ok(format!("/service/AWSFMS_20180101/operation/{operation}")),
        _ => Err(format!("unknown RPC service {service}").into()),
    }
}
pub(super) fn assert_rpc(
    wire: &http::Request<bytes::Bytes>,
    service: &str,
    operation: &str,
    expected: &Json,
) -> TestResult {
    assert_eq!(
        wire.method(),
        http::Method::POST,
        "expected POST for {service}.{operation}"
    );
    let expected_path = rpc_path(service, operation)?;
    assert_eq!(
        wire.uri().path(),
        &expected_path,
        "RPC path for {service}.{operation}"
    );
    assert!(
        wire.uri().query().is_none(),
        "RPC query must be None for {service}.{operation}"
    );
    assert!(
        wire.headers().get("x-amz-target").is_none(),
        "RPC should not have x-amz-target for {service}.{operation}"
    );
    let content_type = wire
        .headers()
        .get("content-type")
        .ok_or("RPC content-type missing")?
        .to_str()?;
    assert_eq!(
        content_type, "application/cbor",
        "RPC content-type for {service}.{operation}"
    );
    let protocol = wire
        .headers()
        .get("smithy-protocol")
        .ok_or("RPC smithy-protocol missing")?
        .to_str()?;
    assert_eq!(
        protocol, "rpc-v2-cbor",
        "RPC smithy-protocol for {service}.{operation}"
    );
    let body = wire.body();
    let expected_map = expected
        .as_object()
        .ok_or("expected RPC body is not an object")?;
    let mut decoder = minicbor::Decoder::new(body);
    let mut actual = serde_json::Map::new();
    if let Some(n) = decoder.map()? {
        let converted_n = usize::try_from(n).map_err(|_| "RPC body map size exceeds usize")?;
        for _ in 0..converted_n {
            let key = decoder.str()?.to_owned();
            ensure_new_field(&actual, &key, service, operation)?;
            let value = decode_cbor_value(&mut decoder)?;
            actual.insert(key, value);
        }
    } else {
        decode_indefinite_map(&mut decoder, &mut actual, service, operation)?;
    }
    assert_eq!(
        actual.len(),
        expected_map.len(),
        "RPC body field count mismatch for {service}.{operation}"
    );
    assert_eq!(
        decoder.position(),
        body.len(),
        "trailing CBOR data in RPC body for {service}.{operation}"
    );
    assert_eq!(expected_map, &actual, "RPC body for {service}.{operation}");
    Ok(())
}
fn decode_indefinite_map(
    decoder: &mut minicbor::Decoder<'_>,
    actual: &mut serde_json::Map<String, Json>,
    service: &str,
    operation: &str,
) -> TestResult {
    loop {
        if decoder.datatype()? == minicbor::data::Type::Break {
            decoder.skip()?;
            break Ok(());
        }
        let key = decoder.str()?.to_owned();
        ensure_new_field(actual, &key, service, operation)?;
        let value = decode_cbor_value(decoder)?;
        actual.insert(key, value);
    }
}

fn ensure_new_field(
    actual: &serde_json::Map<String, Json>,
    key: &str,
    service: &str,
    operation: &str,
) -> TestResult {
    if actual.contains_key(key) {
        return Err(format!("duplicate field {key} in RPC body for {service}.{operation}").into());
    }
    Ok(())
}

fn decode_cbor_value(decoder: &mut minicbor::Decoder<'_>) -> TestResult<Json> {
    match decoder.datatype()? {
        minicbor::data::Type::U8
        | minicbor::data::Type::U16
        | minicbor::data::Type::U32
        | minicbor::data::Type::U64 => Ok(json!(decoder.u64()?)),
        minicbor::data::Type::String => Ok(json!(decoder.str()?)),
        _ => Err("unsupported CBOR type in RPC body".into()),
    }
}
pub(super) fn json_binding(service: &str, operation: &str) -> Option<&'static str> {
    match (service, operation) {
        ("fms", "ListResourceSetResources") => Some("Identifier"),
        ("frauddetector", "DescribeDetector") => Some("detectorId"),
        _ => None,
    }
}
