#[path = "../src/response/json/fixture_catalog.rs"]
mod fixture_catalog;

use aws_wire::{
    request::Protocol,
    response::{self, DecodeError, DecodeLimits, ResponseContext},
};
use inventory_core::{
    catalog::Catalog,
    record::{FieldId, MemberExclusions, Record, Value},
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn catalog() -> TestResult<Vec<u8>> {
    let model = serde_json::json!({"smithy":"2.0","shapes":{
        "n#ChunkLimits":{"type":"service","version":"1","operations":[{"target":"n#Read"}],"traits":{"aws.api#service":{"sdkId":"ChunkLimits","endpointPrefix":"chunks"},"smithy.protocols#rpcv2Cbor":{}}},
        "n#Read":{"type":"operation","output":{"target":"n#Output"}},
        "n#Output":{"type":"structure","members":{"Blob":{"target":"smithy.api#Blob"},"Text":{"target":"smithy.api#String"}}}
    }});
    fixture_catalog::compile_service(&model, "n#ChunkLimits")
}

fn decode(body: &[u8], limits: DecodeLimits) -> TestResult<Result<Record, DecodeError>> {
    let bytes = catalog()?;
    let catalog = Catalog::borrow(&bytes)?;
    let service = catalog.service("ChunkLimits")?.ok_or("service missing")?;
    let operation = service.operations()?.next().ok_or("operation missing")??;
    Ok(response::decode(ResponseContext {
        service,
        operation,
        protocol: Protocol::RpcV2Cbor,
        body,
        headers: &http::HeaderMap::new(),
        status: http::StatusCode::OK,
        limits,
    }))
}

fn assert_budget(body: &[u8], expected: Option<Value>, excluded: MemberExclusions) -> TestResult {
    for nodes in [3, 4] {
        let result = decode(
            body,
            DecodeLimits::new(1024, nodes, 32)?.excluding_members(excluded),
        )?;
        assert!(
            matches!(result, Err(DecodeError::Limit("response nodes"))),
            "{nodes}-node budget accepted chunked body: {result:?}"
        );
    }
    let record = decode(
        body,
        DecodeLimits::new(1024, 5, 32)?.excluding_members(excluded),
    )??;
    let values = record
        .root()
        .iter()?
        .map(|entry| entry?.1.to_value())
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(values, expected.into_iter().collect::<Vec<_>>());
    Ok(())
}

#[test]
fn modeled_text_chunks_consume_the_response_node_budget() -> TestResult {
    assert_budget(
        b"\xa1\x64Text\x7f\x61a\x61b\xff",
        Some(Value::Text("ab".into())),
        MemberExclusions::default(),
    )
}

#[test]
fn modeled_blob_chunks_consume_the_response_node_budget() -> TestResult {
    assert_budget(
        b"\xa1\x64Blob\x5f\x41a\x41b\xff",
        Some(Value::Bytes(b"ab".to_vec())),
        MemberExclusions::default(),
    )
}

#[test]
fn unknown_scalar_chunks_consume_the_response_node_budget() -> TestResult {
    for body in [
        b"\xa1\x67Unknown\x7f\x60\x60\xff".as_slice(),
        b"\xa1\x67Unknown\x5f\x40\x40\xff".as_slice(),
    ] {
        assert_budget(body, None, MemberExclusions::default())?;
    }
    Ok(())
}

#[test]
fn excluded_scalar_chunks_consume_the_response_node_budget() -> TestResult {
    let excluded = MemberExclusions::new([FieldId::new(1)?, FieldId::new(2)?])?;
    for body in [
        b"\xa1\x64Text\x7f\x60\x60\xff".as_slice(),
        b"\xa1\x64Blob\x5f\x40\x40\xff".as_slice(),
    ] {
        assert_budget(body, None, excluded)?;
    }
    Ok(())
}

#[test]
fn definite_scalars_do_not_spend_an_extra_chunk_node() -> TestResult {
    for (body, expected) in [
        (
            b"\xa1\x64Text\x62ab".as_slice(),
            Some(Value::Text("ab".into())),
        ),
        (
            b"\xa1\x64Blob\x42ab".as_slice(),
            Some(Value::Bytes(b"ab".to_vec())),
        ),
        (b"\xa1\x67Unknown\x62ab".as_slice(), None),
        (b"\xa1\x67Unknown\x42ab".as_slice(), None),
    ] {
        let record = decode(body, DecodeLimits::new(1024, 3, 32)?)??;
        let values = record
            .root()
            .iter()?
            .map(|entry| entry?.1.to_value())
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(values, expected.into_iter().collect::<Vec<_>>());
    }
    Ok(())
}

#[test]
fn empty_chunk_sequences_do_not_spend_a_chunk_node() -> TestResult {
    for (body, expected) in [
        (
            b"\xa1\x64Text\x7f\xff".as_slice(),
            Some(Value::Text(String::new())),
        ),
        (
            b"\xa1\x64Blob\x5f\xff".as_slice(),
            Some(Value::Bytes(Vec::new())),
        ),
        (b"\xa1\x67Unknown\x7f\xff".as_slice(), None),
        (b"\xa1\x67Unknown\x5f\xff".as_slice(), None),
    ] {
        let record = decode(body, DecodeLimits::new(1024, 3, 32)?)??;
        let values = record
            .root()
            .iter()?
            .map(|entry| entry?.1.to_value())
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(values, expected.into_iter().collect::<Vec<_>>());
    }
    Ok(())
}

#[test]
fn chunk_budget_is_shared_by_sibling_scalars() -> TestResult {
    let body = b"\xa2\x64Text\x7f\x61a\xff\x64Blob\x5f\x41b\xff";
    assert!(matches!(
        decode(body, DecodeLimits::new(1024, 6, 32)?)?,
        Err(DecodeError::Limit("response nodes"))
    ));
    let record = decode(body, DecodeLimits::new(1024, 7, 32)?)??;
    let values = record
        .root()
        .iter()?
        .map(|entry| entry?.1.to_value())
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(
        values,
        [Value::Bytes(b"b".to_vec()), Value::Text("a".into())]
    );
    Ok(())
}

#[test]
fn malformed_chunk_sequences_are_rejected() -> TestResult {
    for body in [
        b"\xa1\x64Text\x7f\x61a".as_slice(),
        b"\xa1\x64Text\x7f\x41a\xff".as_slice(),
        b"\xa1\x64Text\x7f\x7f\x60\xff\xff".as_slice(),
        b"\xa1\x64Blob\x5f\x41a".as_slice(),
        b"\xa1\x64Blob\x5f\x61a\xff".as_slice(),
        b"\xa1\x64Blob\x5f\x5f\x40\xff\xff".as_slice(),
        b"\xa1\x67Unknown\x7f\x41a\xff".as_slice(),
        b"\xa1\x67Unknown\x5f\x61a\xff".as_slice(),
    ] {
        assert!(matches!(
            decode(body, DecodeLimits::new(1024, 64, 32)?)?,
            Err(DecodeError::Invalid("malformed CBOR"))
        ));
    }
    Ok(())
}
