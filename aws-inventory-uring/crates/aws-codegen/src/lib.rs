#![forbid(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented
)]

pub mod emit_cbor;
pub mod emit_json;
pub mod emit_xml;
pub mod protocol;

use protocol::{
    CodegenError, Protocol, PublishedService, ServiceModel, parse_published_tsv,
    rust_string_literal,
};
use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedFile {
    pub path: PathBuf,
    pub contents: String,
}

pub(crate) fn emit_line(out: &mut String, args: fmt::Arguments<'_>) {
    if fmt::Write::write_fmt(out, args).is_err() {
        return;
    }
    out.push('\n');
}

pub fn generate_service_module(service: &ServiceModel) -> Result<String, CodegenError> {
    let mut out = String::with_capacity(4096);
    emit_line(
        &mut out,
        format_args!("use aws_wire::{{Protocol, WireContext, WireError, WireInput, WirePage}};"),
    );
    emit_line(&mut out, format_args!(""));
    emit_line(
        &mut out,
        format_args!(
            "pub const CATALOG_NAME: &str = {};",
            rust_string_literal(&service.catalog_name)
        ),
    );
    emit_line(
        &mut out,
        format_args!(
            "pub const SERVICE_NAME: &str = {};",
            rust_string_literal(&service.service_name)
        ),
    );
    emit_line(
        &mut out,
        format_args!(
            "pub const ENDPOINT_PREFIX: &str = {};",
            rust_string_literal(&service.endpoint_prefix)
        ),
    );
    emit_line(
        &mut out,
        format_args!(
            "pub const SIGNING_NAME: &str = {};",
            rust_string_literal(&service.signing_name)
        ),
    );
    emit_line(
        &mut out,
        format_args!(
            "pub const PROTOCOL: Protocol = {};",
            service.protocol.wire_enum_variant()
        ),
    );
    emit_line(&mut out, format_args!(""));

    emit_line(&mut out, format_args!("pub mod ops {{"));
    for op in &service.operations {
        match service.protocol {
            Protocol::AwsQuery | Protocol::Ec2Query | Protocol::RestXml => {
                emit_xml::emit_operation(service, op, &mut out)?;
            }
            Protocol::AwsJson1_0 | Protocol::AwsJson1_1 | Protocol::RestJson1 => {
                emit_json::emit_operation(service, op, &mut out)?;
            }
            Protocol::RpcV2Cbor => {
                emit_cbor::emit_operation(service, op, &mut out)?;
            }
        }
        emit_line(&mut out, format_args!(""));
    }
    emit_line(&mut out, format_args!("}}"));
    emit_line(&mut out, format_args!(""));

    emit_line(
        &mut out,
        format_args!("pub fn supports(operation: &str) -> bool {{"),
    );
    emit_line(&mut out, format_args!("    match operation {{"));
    for op in &service.operations {
        emit_line(
            &mut out,
            format_args!("        {} => true,", rust_string_literal(&op.name)),
        );
    }
    emit_line(&mut out, format_args!("        _ => false,"));
    emit_line(&mut out, format_args!("    }}"));
    emit_line(&mut out, format_args!("}}"));
    emit_line(&mut out, format_args!(""));

    emit_line(
        &mut out,
        format_args!(
            "pub fn invoke(ctx: &mut WireContext<'_>, operation: &str, input: &WireInput<'_>) -> Result<WirePage, WireError> {{"
        ),
    );
    emit_line(&mut out, format_args!("    match operation {{"));
    for op in &service.operations {
        let op_lit = rust_string_literal(&op.name);
        let mod_name = &op.module_name;
        emit_line(&mut out, format_args!("        {op_lit} => {{"));
        emit_line(
            &mut out,
            format_args!("            let req = ops::{mod_name}::encode_request(input)?;"),
        );
        emit_line(
            &mut out,
            format_args!(
                "            let body = ctx.execute(ENDPOINT_PREFIX, SIGNING_NAME, PROTOCOL, &req)?;"
            ),
        );
        emit_line(
            &mut out,
            format_args!("            ops::{mod_name}::decode_response(&body)"),
        );
        emit_line(&mut out, format_args!("        }}"));
    }
    emit_line(
        &mut out,
        format_args!(
            "        _ => Err(WireError::unsupported_operation(CATALOG_NAME, operation)),"
        ),
    );
    emit_line(&mut out, format_args!("    }}"));
    emit_line(&mut out, format_args!("}}"));

    Ok(out)
}

pub fn generate_dispatch(
    services: &[ServiceModel],
    published: &[PublishedService],
) -> Result<String, CodegenError> {
    let mut out = String::with_capacity(4096);
    let total_ops: usize = services.iter().map(|s| s.operations.len()).sum();

    emit_line(&mut out, format_args!("pub mod services;"));
    emit_line(&mut out, format_args!(""));
    emit_line(
        &mut out,
        format_args!("use aws_wire::{{Protocol, WireContext, WireError, WireInput, WirePage}};"),
    );
    emit_line(&mut out, format_args!(""));
    emit_line(
        &mut out,
        format_args!("pub const SERVICE_COUNT: usize = {};", services.len()),
    );
    emit_line(
        &mut out,
        format_args!("pub const OPERATION_COUNT: usize = {total_ops};"),
    );
    emit_line(
        &mut out,
        format_args!(
            "pub const PUBLISHED_CATALOG_COUNT: usize = {};",
            published.len()
        ),
    );
    emit_line(&mut out, format_args!(""));

    emit_line(
        &mut out,
        format_args!("pub fn supports(service: &str, op: &str) -> bool {{"),
    );
    emit_line(&mut out, format_args!("    match service {{"));
    for svc in services {
        emit_line(
            &mut out,
            format_args!(
                "        {} => services::{}::supports(op),",
                rust_string_literal(&svc.catalog_name),
                svc.module_ident
            ),
        );
    }
    emit_line(&mut out, format_args!("        _ => false,"));
    emit_line(&mut out, format_args!("    }}"));
    emit_line(&mut out, format_args!("}}"));
    emit_line(&mut out, format_args!(""));

    emit_line(
        &mut out,
        format_args!("pub fn protocol_of(service: &str) -> Option<Protocol> {{"),
    );
    emit_line(&mut out, format_args!("    match service {{"));
    for svc in services {
        emit_line(
            &mut out,
            format_args!(
                "        {} => Some(services::{}::PROTOCOL),",
                rust_string_literal(&svc.catalog_name),
                svc.module_ident
            ),
        );
    }
    emit_line(&mut out, format_args!("        _ => None,"));
    emit_line(&mut out, format_args!("    }}"));
    emit_line(&mut out, format_args!("}}"));
    emit_line(&mut out, format_args!(""));

    emit_line(
        &mut out,
        format_args!(
            "pub fn invoke(ctx: &mut WireContext<'_>, service: &str, op: &str, input: &WireInput<'_>) -> Result<WirePage, WireError> {{"
        ),
    );
    emit_line(&mut out, format_args!("    match service {{"));
    for svc in services {
        emit_line(
            &mut out,
            format_args!(
                "        {} => services::{}::invoke(ctx, op, input),",
                rust_string_literal(&svc.catalog_name),
                svc.module_ident
            ),
        );
    }
    emit_line(
        &mut out,
        format_args!("        _ => Err(WireError::unsupported_service(service)),"),
    );
    emit_line(&mut out, format_args!("    }}"));
    emit_line(&mut out, format_args!("}}"));

    Ok(out)
}

pub fn generate_workspace(
    models: &[(String, String)],
    published_tsv: &str,
) -> Result<Vec<GeneratedFile>, CodegenError> {
    let published = parse_published_tsv(published_tsv)?;
    let published_order: BTreeMap<&str, usize> = published
        .iter()
        .enumerate()
        .map(|(idx, p)| (p.catalog_name.as_str(), idx))
        .collect();

    let mut parsed_services = Vec::with_capacity(models.len());
    for (catalog_name, json_text) in models {
        let model = ServiceModel::from_smithy_json(catalog_name, json_text)?;
        parsed_services.push(model);
    }

    parsed_services.sort_by(|a, b| {
        let oa = published_order
            .get(a.catalog_name.as_str())
            .copied()
            .unwrap_or(usize::MAX);
        let ob = published_order
            .get(b.catalog_name.as_str())
            .copied()
            .unwrap_or(usize::MAX);
        oa.cmp(&ob)
            .then_with(|| a.catalog_name.cmp(&b.catalog_name))
    });

    let mut files = Vec::with_capacity(parsed_services.len().saturating_add(2));
    let mut mod_rs = String::new();

    for svc in &parsed_services {
        let source = generate_service_module(svc)?;
        emit_line(&mut mod_rs, format_args!("pub mod {};", svc.module_ident));
        files.push(GeneratedFile {
            path: PathBuf::from(format!("services/{}.rs", svc.module_ident)),
            contents: source,
        });
    }

    files.push(GeneratedFile {
        path: PathBuf::from("services/mod.rs"),
        contents: mod_rs,
    });

    let dispatch_src = generate_dispatch(&parsed_services, &published)?;
    files.push(GeneratedFile {
        path: PathBuf::from("dispatch.rs"),
        contents: dispatch_src,
    });

    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{Protocol, ServiceModel, parse_published_tsv};

    const EC2_SMITHY: &str = r#"{
        "smithy": "2.0",
        "shapes": {
            "com.amazonaws.ec2#AmazonEC2": {
                "type": "service",
                "version": "2016-11-15",
                "operations": [
                    { "target": "com.amazonaws.ec2#DescribeInstances" }
                ],
                "traits": {
                    "aws.api#service": { "sdkId": "EC2", "endpointPrefix": "ec2" },
                    "aws.auth#sigv4": { "name": "ec2" },
                    "aws.protocols#ec2Query": {}
                }
            },
            "com.amazonaws.ec2#DescribeInstances": {
                "type": "operation",
                "input": { "target": "com.amazonaws.ec2#DescribeInstancesRequest" },
                "output": { "target": "com.amazonaws.ec2#DescribeInstancesResult" },
                "traits": {
                    "smithy.api#paginated": {
                        "inputToken": "NextToken",
                        "outputToken": "NextToken",
                        "items": "Reservations",
                        "pageSize": "MaxResults"
                    }
                }
            },
            "com.amazonaws.ec2#DescribeInstancesRequest": {
                "type": "structure",
                "members": {
                    "InstanceIds": {
                        "target": "com.amazonaws.ec2#InstanceIdStringList",
                        "traits": { "aws.protocols#ec2QueryName": "InstanceId" }
                    },
                    "MaxResults": { "target": "smithy.api#Integer" },
                    "NextToken": { "target": "smithy.api#String" }
                }
            },
            "com.amazonaws.ec2#InstanceIdStringList": {
                "type": "list",
                "member": { "target": "smithy.api#String", "traits": { "smithy.api#xmlName": "item" } }
            },
            "com.amazonaws.ec2#DescribeInstancesResult": {
                "type": "structure",
                "members": {
                    "Reservations": {
                        "target": "com.amazonaws.ec2#ReservationList",
                        "traits": { "smithy.api#xmlName": "reservationSet" }
                    },
                    "NextToken": {
                        "target": "smithy.api#String",
                        "traits": { "smithy.api#xmlName": "nextToken" }
                    }
                }
            },
            "com.amazonaws.ec2#ReservationList": {
                "type": "list",
                "member": {
                    "target": "com.amazonaws.ec2#Reservation",
                    "traits": { "smithy.api#xmlName": "item" }
                }
            },
            "com.amazonaws.ec2#Reservation": {
                "type": "structure",
                "members": {
                    "ReservationId": { "target": "smithy.api#String" }
                }
            }
        }
    }"#;

    const LAMBDA_REST_JSON_SMITHY: &str = r#"{
        "smithy": "2.0",
        "shapes": {
            "com.amazonaws.lambda#AWSGirApiService": {
                "type": "service",
                "version": "2015-03-31",
                "operations": [
                    { "target": "com.amazonaws.lambda#GetFunction" }
                ],
                "traits": {
                    "aws.api#service": { "sdkId": "Lambda", "endpointPrefix": "lambda" },
                    "aws.auth#sigv4": { "name": "lambda" },
                    "aws.protocols#restJson1": {}
                }
            },
            "com.amazonaws.lambda#GetFunction": {
                "type": "operation",
                "input": { "target": "com.amazonaws.lambda#GetFunctionRequest" },
                "output": { "target": "com.amazonaws.lambda#GetFunctionResponse" },
                "traits": {
                    "smithy.api#http": {
                        "method": "GET",
                        "uri": "/2015-03-31/functions/{FunctionName}"
                    }
                }
            },
            "com.amazonaws.lambda#GetFunctionRequest": {
                "type": "structure",
                "members": {
                    "FunctionName": {
                        "target": "smithy.api#String",
                        "traits": { "smithy.api#httpLabel": {}, "smithy.api#required": {} }
                    },
                    "Qualifier": {
                        "target": "smithy.api#String",
                        "traits": { "smithy.api#httpQuery": "Qualifier" }
                    },
                    "RequestTag": {
                        "target": "smithy.api#String",
                        "traits": { "smithy.api#httpHeader": "x-amz-request-tag" }
                    }
                }
            },
            "com.amazonaws.lambda#GetFunctionResponse": {
                "type": "structure",
                "members": {
                    "Configuration": {
                        "target": "com.amazonaws.lambda#FunctionConfiguration"
                    },
                    "NextMarker": {
                        "target": "smithy.api#String",
                        "traits": { "smithy.api#jsonName": "NextMarker" }
                    }
                }
            },
            "com.amazonaws.lambda#FunctionConfiguration": {
                "type": "structure",
                "members": {
                    "FunctionArn": { "target": "smithy.api#String" }
                }
            }
        }
    }"#;

    const LOGS_AWS_JSON11_SMITHY: &str = r#"{
        "smithy": "2.0",
        "shapes": {
            "com.amazonaws.logs#Logs_20140328": {
                "type": "service",
                "version": "2014-03-28",
                "operations": [
                    { "target": "com.amazonaws.logs#DescribeLogGroups" }
                ],
                "traits": {
                    "aws.api#service": { "sdkId": "CloudWatch Logs", "endpointPrefix": "logs" },
                    "aws.auth#sigv4": { "name": "logs" },
                    "aws.protocols#awsJson1_1": {}
                }
            },
            "com.amazonaws.logs#DescribeLogGroups": {
                "type": "operation",
                "input": { "target": "com.amazonaws.logs#DescribeLogGroupsRequest" },
                "output": { "target": "com.amazonaws.logs#DescribeLogGroupsResponse" },
                "traits": {
                    "smithy.api#paginated": {
                        "inputToken": "nextToken",
                        "outputToken": "nextToken",
                        "items": "logGroups",
                        "pageSize": "limit"
                    }
                }
            },
            "com.amazonaws.logs#DescribeLogGroupsRequest": {
                "type": "structure",
                "members": {
                    "logGroupNamePrefix": { "target": "smithy.api#String" },
                    "limit": { "target": "smithy.api#Integer" },
                    "nextToken": { "target": "smithy.api#String" }
                }
            },
            "com.amazonaws.logs#DescribeLogGroupsResponse": {
                "type": "structure",
                "members": {
                    "logGroups": { "target": "com.amazonaws.logs#LogGroups" },
                    "nextToken": { "target": "smithy.api#String" }
                }
            },
            "com.amazonaws.logs#LogGroups": {
                "type": "list",
                "member": { "target": "com.amazonaws.logs#LogGroup" }
            },
            "com.amazonaws.logs#LogGroup": {
                "type": "structure",
                "members": {
                    "logGroupName": { "target": "smithy.api#String" }
                }
            }
        }
    }"#;

    const CLOUDWATCH_CBOR_SMITHY: &str = r#"{
        "smithy": "2.0",
        "shapes": {
            "com.amazonaws.cloudwatch#GraniteServiceVersion20100801": {
                "type": "service",
                "version": "2010-08-01",
                "operations": [
                    { "target": "com.amazonaws.cloudwatch#ListMetrics" }
                ],
                "traits": {
                    "aws.api#service": { "sdkId": "CloudWatch", "endpointPrefix": "monitoring" },
                    "aws.auth#sigv4": { "name": "monitoring" },
                    "smithy.protocols#rpcv2Cbor": {}
                }
            },
            "com.amazonaws.cloudwatch#ListMetrics": {
                "type": "operation",
                "input": { "target": "com.amazonaws.cloudwatch#ListMetricsInput" },
                "output": { "target": "com.amazonaws.cloudwatch#ListMetricsOutput" },
                "traits": {
                    "smithy.api#paginated": {
                        "inputToken": "NextToken",
                        "outputToken": "NextToken",
                        "items": "Metrics"
                    }
                }
            },
            "com.amazonaws.cloudwatch#ListMetricsInput": {
                "type": "structure",
                "members": {
                    "Namespace": { "target": "smithy.api#String" },
                    "MetricName": { "target": "smithy.api#String" },
                    "IncludeLinkedAccounts": { "target": "smithy.api#Boolean" },
                    "NextToken": { "target": "smithy.api#String" }
                }
            },
            "com.amazonaws.cloudwatch#ListMetricsOutput": {
                "type": "structure",
                "members": {
                    "Metrics": { "target": "com.amazonaws.cloudwatch#Metrics" },
                    "NextToken": { "target": "smithy.api#String" },
                    "OwningAccounts": { "target": "com.amazonaws.cloudwatch#OwningAccounts" }
                }
            },
            "com.amazonaws.cloudwatch#Metrics": {
                "type": "list",
                "member": { "target": "com.amazonaws.cloudwatch#Metric" }
            },
            "com.amazonaws.cloudwatch#Metric": {
                "type": "structure",
                "members": {
                    "Namespace": { "target": "smithy.api#String" }
                }
            },
            "com.amazonaws.cloudwatch#OwningAccounts": {
                "type": "list",
                "member": { "target": "smithy.api#String" }
            }
        }
    }"#;

    const IAM_AWS_QUERY_SMITHY: &str = r#"{
        "smithy": "2.0",
        "shapes": {
            "com.amazonaws.iam#AWSIdentityManagementV20100508": {
                "type": "service",
                "version": "2010-05-08",
                "operations": [
                    { "target": "com.amazonaws.iam#ListUsers" }
                ],
                "traits": {
                    "aws.api#service": { "sdkId": "IAM", "endpointPrefix": "iam" },
                    "aws.auth#sigv4": { "name": "iam" },
                    "aws.protocols#awsQuery": {}
                }
            },
            "com.amazonaws.iam#ListUsers": {
                "type": "operation",
                "input": { "target": "com.amazonaws.iam#ListUsersRequest" },
                "output": { "target": "com.amazonaws.iam#ListUsersResponse" },
                "traits": {
                    "smithy.api#paginated": {
                        "inputToken": "Marker",
                        "outputToken": "Marker",
                        "items": "Users"
                    }
                }
            },
            "com.amazonaws.iam#ListUsersRequest": {
                "type": "structure",
                "members": {
                    "PathPrefix": { "target": "smithy.api#String" },
                    "Marker": { "target": "smithy.api#String" }
                }
            },
            "com.amazonaws.iam#ListUsersResponse": {
                "type": "structure",
                "members": {
                    "Users": { "target": "com.amazonaws.iam#UserList" },
                    "Marker": { "target": "smithy.api#String" }
                }
            },
            "com.amazonaws.iam#UserList": {
                "type": "list",
                "member": { "target": "com.amazonaws.iam#User" }
            },
            "com.amazonaws.iam#User": {
                "type": "structure",
                "members": {
                    "UserName": { "target": "smithy.api#String" }
                }
            }
        }
    }"#;

    const S3_REST_XML_SMITHY: &str = r#"{
        "smithy": "2.0",
        "shapes": {
            "com.amazonaws.s3#AmazonS3": {
                "type": "service",
                "version": "2006-03-01",
                "operations": [
                    { "target": "com.amazonaws.s3#ListObjectsV2" }
                ],
                "traits": {
                    "aws.api#service": { "sdkId": "S3", "endpointPrefix": "s3" },
                    "aws.auth#sigv4": { "name": "s3" },
                    "aws.protocols#restXml": {}
                }
            },
            "com.amazonaws.s3#ListObjectsV2": {
                "type": "operation",
                "input": { "target": "com.amazonaws.s3#ListObjectsV2Request" },
                "output": { "target": "com.amazonaws.s3#ListObjectsV2Output" },
                "traits": {
                    "smithy.api#http": {
                        "method": "GET",
                        "uri": "/{Bucket}?list-type=2"
                    }
                }
            },
            "com.amazonaws.s3#ListObjectsV2Request": {
                "type": "structure",
                "members": {
                    "Bucket": {
                        "target": "smithy.api#String",
                        "traits": { "smithy.api#httpLabel": {}, "smithy.api#required": {} }
                    },
                    "Prefix": {
                        "target": "smithy.api#String",
                        "traits": { "smithy.api#httpQuery": "prefix" }
                    }
                }
            },
            "com.amazonaws.s3#ListObjectsV2Output": {
                "type": "structure",
                "members": {
                    "Name": { "target": "smithy.api#String" },
                    "NextContinuationToken": { "target": "smithy.api#String" }
                }
            }
        }
    }"#;

    #[test]
    fn generates_ec2_query_operation() -> Result<(), CodegenError> {
        let model = ServiceModel::from_smithy_json("ec2", EC2_SMITHY)?;
        assert_eq!(model.protocol, Protocol::Ec2Query);
        let code = generate_service_module(&model)?;

        assert!(code.contains("pub mod describe_instances"));
        assert!(code.contains("use aws_wire::xml::XmlCursor;"));
        assert!(code.contains("WirePresenceMask::with_capacity(OUTPUT_FIELD_COUNT)"));
        assert!(code.contains("push_form_pair(&mut req.body, \"Action\", \"DescribeInstances\")"));
        assert!(code.contains("push_form_pair(&mut req.body, \"Version\", \"2016-11-15\")"));
        assert!(code.contains("push_form_indexed(&mut req.body, \"InstanceId\", \"\""));
        assert!(code.contains("cursor.open_fixed(lt, b\"reservationSet\")"));
        assert!(code.contains("cursor.open_fixed(lt, b\"nextToken\")"));
        assert!(code.contains("cursor.close_fixed(b\"DescribeInstancesResponse\")"));
        assert!(code.contains("page.set_next_token(text)"));
        assert!(!code.contains("aws_sdk_"));
        Ok(())
    }

    #[test]
    fn generates_rest_json1_operation() -> Result<(), CodegenError> {
        let model = ServiceModel::from_smithy_json("lambda", LAMBDA_REST_JSON_SMITHY)?;
        assert_eq!(model.protocol, Protocol::RestJson1);
        let code = generate_service_module(&model)?;

        assert!(code.contains("pub mod get_function"));
        assert!(code.contains("use aws_wire::json::JsonCursor;"));
        assert!(code.contains("req.path.push_str(\"/2015-03-31/functions/\")"));
        assert!(code.contains("push_uri_segment(&mut req.path, label_val)"));
        assert!(
            code.contains("push_query_pair(&mut req.query, &mut has_query, \"Qualifier\", val)")
        );
        assert!(code.contains("req.push_header(\"x-amz-request-tag\", val)"));
        assert!(code.contains("cursor.open_fixed(b\"{\")?"));
        assert!(code.contains("cursor.close_fixed(b\"}\")?"));
        assert!(code.contains("WirePresenceMask::with_capacity(OUTPUT_FIELD_COUNT)"));
        assert!(!code.contains("aws_sdk_"));
        Ok(())
    }

    #[test]
    fn generates_aws_json11_operation() -> Result<(), CodegenError> {
        let model = ServiceModel::from_smithy_json("logs", LOGS_AWS_JSON11_SMITHY)?;
        assert_eq!(model.protocol, Protocol::AwsJson1_1);
        let code = generate_service_module(&model)?;

        assert!(code.contains("pub mod describe_log_groups"));
        assert!(code.contains("X_AMZ_TARGET: &str = \"Logs_20140328.DescribeLogGroups\""));
        assert!(
            code.contains("req.push_header(\"x-amz-target\", \"Logs_20140328.DescribeLogGroups\")")
        );
        assert!(code.contains("req.push_header(\"content-type\", \"application/x-amz-json-1.1\")"));
        assert!(code.contains("aws_wire::json::write_str(&mut req.body, val)"));
        assert!(code.contains("aws_wire::json::write_i64(&mut req.body, val)"));
        assert!(code.contains("cursor.match_key_fixed(b\"logGroups\")"));
        assert!(code.contains("page.set_next_token(text)"));
        assert!(code.contains("WirePresenceMask::with_capacity(OUTPUT_FIELD_COUNT)"));
        Ok(())
    }

    #[test]
    fn generates_rpc_v2_cbor_operation() -> Result<(), CodegenError> {
        let model = ServiceModel::from_smithy_json("cloudwatch", CLOUDWATCH_CBOR_SMITHY)?;
        assert_eq!(model.protocol, Protocol::RpcV2Cbor);
        let code = generate_service_module(&model)?;

        assert!(code.contains("pub mod list_metrics"));
        assert!(code.contains("use aws_wire::cbor::{CborDecoder, CborEncoder, Major};"));
        assert!(code.contains("/service/GraniteServiceVersion20100801/operation/ListMetrics"));
        assert!(code.contains("req.push_header(\"smithy-protocol\", \"rpc-v2-cbor\")"));
        assert!(code.contains("req.push_header(\"content-type\", \"application/cbor\")"));
        assert!(code.contains("req.push_header(\"accept\", \"application/cbor\")"));
        assert!(code.contains("let frame = decoder.open_fixed(Major::Map)?;"));
        assert!(code.contains("decoder.close_fixed(frame)?;"));
        assert!(code.contains("WirePresenceMask::with_capacity(OUTPUT_FIELD_COUNT)"));
        assert!(code.contains("page.set_next_token(text)"));
        Ok(())
    }

    #[test]
    fn generates_aws_query_and_rest_xml_operations() -> Result<(), CodegenError> {
        let iam = ServiceModel::from_smithy_json("iam", IAM_AWS_QUERY_SMITHY)?;
        assert_eq!(iam.protocol, Protocol::AwsQuery);
        let iam_code = generate_service_module(&iam)?;
        assert!(iam_code.contains("cursor.open_fixed(wrap_lt, b\"ListUsersResult\")"));
        assert!(iam_code.contains("cursor.close_fixed(b\"ListUsersResult\")"));

        let s3 = ServiceModel::from_smithy_json("s3", S3_REST_XML_SMITHY)?;
        assert_eq!(s3.protocol, Protocol::RestXml);
        let s3_code = generate_service_module(&s3)?;
        assert!(s3_code.contains("push_uri_segment(&mut req.path, label_val)"));
        assert!(
            s3_code
                .contains("push_query_pair(&mut req.query, &mut has_query, \"list-type\", \"2\")")
        );
        assert!(
            s3_code.contains("push_query_pair(&mut req.query, &mut has_query, \"prefix\", val)")
        );
        Ok(())
    }

    #[test]
    fn generates_unified_dispatch_from_published_tsv() -> Result<(), CodegenError> {
        let tsv = "\
# catalog\tlegacy_crate\tversion
ec2\taws-sdk-ec2\t1.132.0
lambda\taws-sdk-lambda\t1.130.0
logs\taws-sdk-cloudwatchlogs\t1.131.0
cloudwatch\taws-sdk-cloudwatch\t1.129.0
";
        let published = parse_published_tsv(tsv)?;
        assert_eq!(published.len(), 4);

        let files = generate_workspace(
            &[
                ("cloudwatch".to_owned(), CLOUDWATCH_CBOR_SMITHY.to_owned()),
                ("ec2".to_owned(), EC2_SMITHY.to_owned()),
                ("lambda".to_owned(), LAMBDA_REST_JSON_SMITHY.to_owned()),
                ("logs".to_owned(), LOGS_AWS_JSON11_SMITHY.to_owned()),
            ],
            tsv,
        )?;

        let dispatch = files
            .iter()
            .find(|f| f.path == std::path::Path::new("dispatch.rs"))
            .ok_or_else(|| CodegenError::EmitError("missing dispatch.rs".to_owned()))?;

        assert!(
            dispatch
                .contents
                .contains("pub fn supports(service: &str, op: &str) -> bool")
        );
        assert!(dispatch.contents.contains("pub fn invoke("));
        assert!(
            dispatch
                .contents
                .contains("\"ec2\" => services::ec2::supports(op)")
        );
        assert!(
            dispatch
                .contents
                .contains("\"lambda\" => services::lambda::supports(op)")
        );
        assert!(
            dispatch
                .contents
                .contains("\"logs\" => services::logs::supports(op)")
        );
        assert!(
            dispatch
                .contents
                .contains("\"cloudwatch\" => services::cloudwatch::supports(op)")
        );
        assert!(
            dispatch
                .contents
                .contains("pub const SERVICE_COUNT: usize = 4;")
        );
        assert!(
            dispatch
                .contents
                .contains("pub const OPERATION_COUNT: usize = 4;")
        );
        assert!(!dispatch.contents.contains("aws-sdk-"));
        assert!(!dispatch.contents.contains("aws_sdk_"));
        Ok(())
    }
}
