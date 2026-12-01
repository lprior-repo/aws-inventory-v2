#[path = "../src/response/json/fixture_catalog.rs"]
mod fixture_catalog;

use aws_wire::{
    request::Protocol,
    response::{self, DecodeError, DecodeLimits, ResponseContext},
};
use inventory_core::{
    catalog::Catalog,
    record::{FieldId, MemberExclusions},
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn catalog() -> TestResult<Vec<u8>> {
    let model = serde_json::json!({"smithy":"2.0","shapes":{
        "n#Depth":{"type":"service","version":"1","operations":[{"target":"n#Read"}],"traits":{"aws.api#service":{"sdkId":"Depth","endpointPrefix":"depth"},"aws.protocols#awsJson1_1":{}}},
        "n#Read":{"type":"operation","output":{"target":"n#Output"}},
        "n#Output":{"type":"structure","members":{"Items":{"target":"n#Items"},"Object":{"target":"n#Object"},"Value":{"target":"smithy.api#String"}}},
        "n#Items":{"type":"list","member":{"target":"smithy.api#String"}},
        "n#Object":{"type":"structure","members":{"Value":{"target":"smithy.api#String"}}}
    }});
    fixture_catalog::compile_service(&model, "n#Depth")
}

fn check(body: &[u8], depth: usize, excluded: bool, fields: Option<usize>) -> TestResult {
    let bytes = catalog()?;
    let catalog = Catalog::borrow(&bytes)?;
    let service = catalog.service("Depth")?.ok_or("missing service")?;
    let operation = service.operations()?.next().ok_or("missing operation")??;
    let mut limits = DecodeLimits::new(1024, 100, depth)?;
    if excluded {
        // Fixture field IDs are assigned alphabetically: Items, Object, Value.
        limits =
            limits.excluding_members(MemberExclusions::new([FieldId::new(1)?, FieldId::new(2)?])?);
    }
    for protocol in [
        Protocol::AwsJson10,
        Protocol::AwsJson11,
        Protocol::RestJson1,
    ] {
        let result = response::decode(ResponseContext {
            service,
            operation,
            protocol,
            body,
            headers: &http::HeaderMap::new(),
            status: http::StatusCode::OK,
            limits,
        });
        match fields {
            Some(fields) => assert_eq!(result?.root().iter()?.count(), fields, "{protocol:?}"),
            None => assert!(
                matches!(result, Err(DecodeError::Limit("response depth"))),
                "{protocol:?}, depth {depth}, body {body:?}: {result:?}"
            ),
        }
    }
    Ok(())
}

#[test]
fn root_and_scalar_members_fit_depth_one() -> TestResult {
    check(b"{}", 1, false, Some(0))?;
    check(br#"{"Value":"present","Unknown":1}"#, 1, false, Some(1))
}

#[test]
fn ignored_containers_count_the_root_in_their_depth() -> TestResult {
    for body in [br#"{"Unknown":{}}"#.as_slice(), br#"{"Unknown":[]}"#] {
        check(body, 1, false, None)?;
        check(body, 2, false, Some(0))?;
    }
    Ok(())
}

#[test]
fn excluded_containers_have_the_same_depth_as_modeled_containers() -> TestResult {
    for body in [br#"{"Object":{}}"#.as_slice(), br#"{"Items":[]}"#] {
        for excluded in [true, false] {
            check(body, 1, excluded, None)?;
            check(body, 2, excluded, Some(usize::from(!excluded)))?;
        }
    }
    Ok(())
}

#[test]
fn ignored_children_of_modeled_and_ignored_parents_use_the_same_boundary() -> TestResult {
    for (body, fields) in [
        (br#"{"Object":{"Unknown":[]}}"#.as_slice(), 1),
        (br#"{"Unknown":[{}]}"#.as_slice(), 0),
    ] {
        check(body, 2, false, None)?;
        check(body, 3, false, Some(fields))?;
    }
    Ok(())
}
