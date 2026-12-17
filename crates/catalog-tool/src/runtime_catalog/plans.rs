mod binding_alternatives;
pub(super) mod bindings;
use bindings::{binding_record, binding_value, binding_values};
mod capabilities;
mod compile;
pub(super) mod emissions;
mod fixed_input;
pub(super) mod identity;
mod map_exclusions;
mod member_exclusions;
mod page;
mod routing;
mod row_policy;
mod selection;
mod service;
mod tag_endpoint;
mod tags;
use super::plan_validation;
use super::{RuntimeCatalogCompileError, encode};
use crate::{
    endpoints::{DerivedEndpoint, ServiceClass, VerifiedEndpoint},
    kind_map::{BootstrapPurpose, KindMap},
    overlay::{Binding, Identity, ItemSelector, OperationOverlay, Scope},
};
pub(super) use compile::{compile, decisions};
use inventory_core::record::Value;
use page::compile as compile_page;
pub(super) use service::{catalog_operation, catalog_service};

fn scope(value: Option<Scope>) -> Result<i64, RuntimeCatalogCompileError> {
    match value {
        Some(Scope::Region) => Ok(0),
        Some(Scope::Account) => Ok(1),
        Some(Scope::HomeRegion) => Ok(2),
        _ => Err(RuntimeCatalogCompileError::Path {
            path: "scope".to_owned(),
        }),
    }
}

fn item_value(
    selector: Option<&ItemSelector>,
    services: &super::ServiceIndex<'_>,
) -> Result<Value, RuntimeCatalogCompileError> {
    match selector {
        Some(ItemSelector::Root) => encode::map([(1, Value::Int(0))]),
        Some(ItemSelector::Member(path)) => encode::map([
            (1, Value::Int(1)),
            (2, encode::path(services, &path.to_string())?),
        ]),
        Some(ItemSelector::Explicit { path, kind }) => selection::item(path, *kind, services),
        Some(ItemSelector::Nested(nested)) => nested_item_value(nested, services),
        None => Err(RuntimeCatalogCompileError::Path {
            path: "item selector".to_owned(),
        }),
    }
}

fn nested_item_value(
    nested: &crate::overlay::NestedItems,
    services: &super::ServiceIndex<'_>,
) -> Result<Value, RuntimeCatalogCompileError> {
    if nested.items.as_str().contains('.') || nested.owner.as_str().contains('.') {
        return Err(RuntimeCatalogCompileError::Path {
            path: "nested item fields must be direct members".to_owned(),
        });
    }
    let items = services.field_id(nested.items.as_str())?;
    let owner = services.field_id(nested.owner.as_str())?;
    encode::map([
        (1, Value::Int(8)),
        (2, encode::path(services, nested.parents.as_str())?),
        (3, Value::Int(i64::from(items.value()))),
        (4, Value::Int(i64::from(owner.value()))),
    ])
}

fn identity_value(
    identity: Option<&Identity>,
    service: &str,
    services: &super::ServiceIndex<'_>,
) -> Result<Value, RuntimeCatalogCompileError> {
    match identity {
        Some(Identity::Arn(path)) => encode::map([
            (1, Value::Int(0)),
            (2, selected_path(services, path.as_str())?),
        ]),
        Some(Identity::Key(paths)) => encode::map([
            (1, Value::Int(2)),
            (
                2,
                Value::List(
                    paths
                        .iter()
                        .map(|path| selected_path(services, path.as_str()))
                        .collect::<Result<_, _>>()?,
                ),
            ),
        ]),
        Some(Identity::Template(template)) => identity::compile(template, services),
        Some(
            value @ (Identity::Choice(_) | Identity::CorrelatedKey(_) | Identity::MapArn { .. }),
        ) => selection::identity(value, service, services),
        _ => Err(RuntimeCatalogCompileError::Path {
            path: "identity value".to_owned(),
        }),
    }
}

fn exclusions(
    overlay: &OperationOverlay,
    services: &super::ServiceIndex<'_>,
) -> Result<Value, RuntimeCatalogCompileError> {
    overlay
        .exclude_from_hash
        .iter()
        .map(|path| encode::path(services, &path.to_string()))
        .collect::<Result<Vec<_>, _>>()
        .map(Value::List)
}

fn endpoint_value(
    endpoint: &VerifiedEndpoint,
    operation: &str,
    routing: &crate::overlay::RequestRouting,
) -> Result<Value, RuntimeCatalogCompileError> {
    let DerivedEndpoint::Resolved {
        class,
        url_template: url,
        signing_name,
        signing_region,
    } = endpoint
        .operation_endpoint(operation)
        .ok_or(RuntimeCatalogCompileError::Path {
            path: "endpoint resolution".to_owned(),
        })?
    else {
        return Err(RuntimeCatalogCompileError::Path {
            path: "endpoint derivation".to_owned(),
        });
    };
    let class = match class {
        ServiceClass::Global => 0,
        ServiceClass::Regional => 1,
    };
    let (disable_double_encoding, disable_normalize_path) = endpoint
        .operation_path_options(operation)
        .ok_or(RuntimeCatalogCompileError::Path {
            path: "endpoint signing options".to_owned(),
        })?;
    let path_mode = endpoint_path_mode(routing, disable_double_encoding, disable_normalize_path);
    let payload_header_policy = payload_hash_header_policy(signing_name, routing);
    let exceptions = endpoint
        .exceptions()
        .iter()
        .map(encode_endpoint_exception)
        .collect::<Result<Vec<_>, _>>()?;
    let mut endpoint_map = encode::map([
        (1, Value::Text(url.clone())),
        (2, Value::Text(signing_region.clone())),
        (3, Value::Text(signing_name.clone())),
        (4, Value::Int(class)),
        (5, Value::Int(path_mode)),
        (7, Value::Int(0)),
        (8, Value::Int(payload_header_policy)),
    ])?;
    if let (true, Value::Map(fields)) = (!exceptions.is_empty(), &mut endpoint_map) {
        fields.insert(
            inventory_core::record::Key::Field(inventory_core::record::FieldId::new(6)?),
            Value::List(exceptions),
        );
    }
    Ok(endpoint_map)
}

fn endpoint_path_mode(
    routing: &crate::overlay::RequestRouting,
    disable_double_encoding: bool,
    disable_normalize_path: bool,
) -> i64 {
    if matches!(routing, crate::overlay::RequestRouting::S3) {
        return 1;
    }
    match (disable_double_encoding, disable_normalize_path) {
        (false, false) => 0,
        (true, false) => 2,
        (false, true) => 3,
        (true, true) => 1,
    }
}

fn payload_hash_header_policy(signing_name: &str, routing: &crate::overlay::RequestRouting) -> i64 {
    match routing {
        crate::overlay::RequestRouting::S3
        | crate::overlay::RequestRouting::S3MultiRegionAccessPoint { .. }
        | crate::overlay::RequestRouting::S3Control
        | crate::overlay::RequestRouting::S3Outposts
        | crate::overlay::RequestRouting::S3ExpressControl => 1,
        _ if signing_name == "s3" => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod endpoint_policy_tests {
    use super::{endpoint_path_mode, endpoint_value, payload_hash_header_policy};
    use crate::overlay::RequestRouting;
    use inventory_core::record::{FieldId, Key, Value};
    use serde_json::json;
    use std::path::Path;

    #[test]
    fn endpoint_auth_options_compile_to_exact_path_modes() {
        let regional = RequestRouting::Regional;
        assert_eq!(endpoint_path_mode(&regional, false, false), 0);
        assert_eq!(endpoint_path_mode(&regional, true, false), 2);
        assert_eq!(endpoint_path_mode(&regional, false, true), 3);
        assert_eq!(endpoint_path_mode(&regional, true, true), 1);
        assert_eq!(endpoint_path_mode(&RequestRouting::S3, false, false), 1);
    }

    #[test]
    fn endpoint_policy_fields_are_compiled_from_signed_endpoint_and_route() -> TestResult<()> {
        let s3 = compile_endpoint_value("s3", &RequestRouting::S3, false, false)?;
        assert_eq!(field(&s3, 3), Some(&Value::Text("s3".to_owned())));
        assert_eq!(field(&s3, 5), Some(&Value::Int(1)));
        assert_eq!(field(&s3, 7), Some(&Value::Int(0)));
        assert_eq!(field(&s3, 8), Some(&Value::Int(1)));

        let control =
            compile_endpoint_value("modeled-control", &RequestRouting::S3Control, true, false)?;
        assert_eq!(
            field(&control, 3),
            Some(&Value::Text("modeled-control".to_owned()))
        );
        assert_eq!(field(&control, 5), Some(&Value::Int(2)));
        assert_eq!(field(&control, 8), Some(&Value::Int(1)));

        let mrap = compile_endpoint_value(
            "modeled-mrap",
            &RequestRouting::S3MultiRegionAccessPoint {
                region: "us-west-2".to_owned(),
            },
            true,
            false,
        )?;
        assert_eq!(field(&mrap, 2), Some(&Value::Text("{region}".to_owned())));
        assert_eq!(
            field(&mrap, 3),
            Some(&Value::Text("modeled-mrap".to_owned()))
        );
        assert_eq!(field(&mrap, 5), Some(&Value::Int(2)));
        assert_eq!(field(&mrap, 8), Some(&Value::Int(1)));

        let regional = compile_endpoint_value("ec2", &RequestRouting::Regional, true, false)?;
        assert_eq!(field(&regional, 5), Some(&Value::Int(2)));
        assert_eq!(field(&regional, 8), Some(&Value::Int(0)));
        Ok(())
    }

    fn compile_endpoint_value(
        signing_name: &str,
        routing: &RequestRouting,
        disable_double: bool,
        disable_normalize: bool,
    ) -> TestResult<Value> {
        let rule = json!({"type":"endpoint","conditions":[],"endpoint":{
            "url":"https://svc.{Region}.test",
            "properties":{"authSchemes":[{
                "name":"sigv4",
                "signingName":signing_name,
                "signingRegion":"{Region}",
                "disableDoubleEncoding":disable_double,
                "disableNormalizePath":disable_normalize
            }]}
        }});
        let rules = json!({
            "version":"1.0",
            "parameters":{"Region":{"type":"string"}},
            "rules":[rule]
        });
        let parsed = crate::endpoints::RuleSet::parse(Path::new("policy.json"), &rules)?;
        let cases = ["us-east-1", "us-west-2"].map(|region| {
            json!({
                "params":{"Region":region},
                "expect":{"endpoint":{
                    "url":format!("https://svc.{region}.test"),
                    "properties":{"authSchemes":[{
                        "name":"sigv4",
                        "signingName":signing_name,
                        "signingRegion":region,
                        "disableDoubleEncoding":disable_double,
                        "disableNormalizePath":disable_normalize
                    }]}
                }}
            })
        });
        let cases: Vec<crate::endpoints::Case> = serde_json::from_value(json!(cases))?;
        let endpoint = parsed
            .run_cases(&cases)?
            .verified_endpoint(Some(signing_name))
            .map_err(|error| format!("endpoint verification failed: {error:?}"))?;
        Ok(endpoint_value(&endpoint, "ListThings", routing)?)
    }

    fn field(value: &Value, id: u32) -> Option<&Value> {
        let Value::Map(fields) = value else {
            return None;
        };
        let id = FieldId::new(id).ok()?;
        fields.get(&Key::Field(id))
    }

    type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

    #[test]
    fn signed_endpoint_and_reviewed_routing_control_payload_hash_header() {
        assert_eq!(
            payload_hash_header_policy("ec2", &RequestRouting::Regional),
            0
        );
        assert_eq!(
            payload_hash_header_policy("s3", &RequestRouting::Regional),
            1
        );
        assert_eq!(
            payload_hash_header_policy("modeled-s3-control", &RequestRouting::S3Control),
            1
        );
        assert_eq!(
            payload_hash_header_policy(
                "modeled-mrap-control",
                &RequestRouting::S3MultiRegionAccessPoint {
                    region: "us-west-2".to_owned(),
                },
            ),
            1
        );
        assert_eq!(
            payload_hash_header_policy("modeled-outposts", &RequestRouting::S3Outposts),
            1
        );
        assert_eq!(
            payload_hash_header_policy("modeled-express", &RequestRouting::S3ExpressControl),
            1
        );
        assert_eq!(
            payload_hash_header_policy(
                "ec2",
                &RequestRouting::FixedRegion {
                    region: "us-east-1".to_owned(),
                },
            ),
            0
        );
    }
}

fn encode_endpoint_exception(
    exception: &crate::endpoints::EndpointException,
) -> Result<Value, RuntimeCatalogCompileError> {
    encode::map([
        (1, Value::Text(exception.region.clone())),
        (2, Value::Text(exception.url.clone())),
        (3, Value::Text(exception.signing_name.clone())),
        (4, Value::Text(exception.signing_region.clone())),
    ])
}

fn review_value(
    review: &crate::overlay::ReviewedService,
    origin: crate::overlay::Origin,
) -> Result<Value, RuntimeCatalogCompileError> {
    let evidence = review.evidence();
    let reviewer = match origin {
        crate::overlay::Origin::Hand => review.reviewer(),
        crate::overlay::Origin::Generated => "generated",
    };
    encode::map([
        (1, Value::Text("catalog/aws-overlay".to_owned())),
        (2, Value::Text(reviewer.to_owned())),
        (3, Value::Text(review.reviewed().to_owned())),
        (4, Value::Text(env!("CARGO_PKG_VERSION").to_owned())),
        (5, Value::Int(i64::from(evidence.machine_reviewed))),
        (6, Value::Int(i64::from(evidence.manually_reviewed))),
        (7, Value::Int(i64::from(evidence.fixture_tested))),
        (8, Value::Int(i64::from(evidence.emulator_tested))),
    ])
}

fn purpose_value(
    service: &str,
    operation: &str,
    kinds: &KindMap,
    services: &super::ServiceIndex<'_>,
) -> Result<Value, RuntimeCatalogCompileError> {
    match kinds.bootstrap_for(service, operation) {
        Some(BootstrapPurpose::AccountIdentity { account_path }) => encode::map([
            (1, Value::Int(1)),
            (2, encode::path(services, account_path)?),
        ]),
        Some(purpose @ BootstrapPurpose::RegionDiscovery { .. }) => {
            region_purpose(purpose, services)
        }
        Some(BootstrapPurpose::Enumeration) | None => encode::map([(1, Value::Int(0))]),
    }
}

fn region_purpose(
    purpose: &BootstrapPurpose,
    services: &super::ServiceIndex<'_>,
) -> Result<Value, RuntimeCatalogCompileError> {
    let BootstrapPurpose::RegionDiscovery {
        regions_path,
        region_name_path,
        opt_in_status_path,
    } = purpose
    else {
        return Err(RuntimeCatalogCompileError::Path {
            path: "region purpose".to_owned(),
        });
    };
    let mut fields = vec![
        (1, Value::Int(2)),
        (2, encode::path(services, regions_path)?),
        (3, encode::path(services, region_name_path)?),
    ];
    if let Some(path) = opt_in_status_path {
        fields.push((4, encode::path(services, path)?));
    }
    encode::map(fields)
}

fn protocol(
    service: inventory_core::catalog::Service<'_>,
) -> Result<i64, RuntimeCatalogCompileError> {
    let protocols = service.protocols()?.collect::<Result<Vec<_>, _>>()?;
    [
        ("smithy.protocols#rpcv2Cbor", 2),
        ("aws.protocols#awsJson1_1", 1),
        ("aws.protocols#awsJson1_0", 0),
        ("aws.protocols#awsQuery", 3),
        ("aws.protocols#ec2Query", 4),
        ("aws.protocols#restJson1", 5),
        ("aws.protocols#restXml", 6),
    ]
    .into_iter()
    .find_map(|(name, code)| protocols.contains(&name).then_some(code))
    .ok_or(RuntimeCatalogCompileError::Path {
        path: "protocol".to_owned(),
    })
}

fn selected_path(
    services: &super::ServiceIndex<'_>,
    path: &str,
) -> Result<Value, RuntimeCatalogCompileError> {
    if path == "$" {
        return Ok(Value::List(Vec::new()));
    }
    encode::path(services, path)
}
