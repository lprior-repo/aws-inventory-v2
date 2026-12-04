use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::GeneratedFile;
use crate::dispatch::manifest::accepted_operation_names;
use crate::inputs::{InputSupportFile, emit_input_setters};
use crate::model::{CodegenError, OperationModel, ServiceModel};
use crate::outputs::{emit_output_conversion, emit_service_output_helpers};

pub(super) fn root_source(
    services: &[&ServiceModel],
    field_registry_digest: [u8; 32],
    group_crate_prefix: &str,
) -> String {
    let groups = services
        .chunks(5)
        .enumerate()
        .map(|(index, _)| format!("{group_crate_prefix}_{index:02}"))
        .collect::<Vec<_>>();
    let modules = groups
        .iter()
        .map(|group| format!("extern crate {group};\n"))
        .collect::<String>();
    let arms = services
        .chunks(5)
        .enumerate()
        .flat_map(|(index, group)| {
            group.iter().map(move |service| {
                format!(
                    "{} => {group_crate_prefix}_{index:02}::invoke(context, service, operation, input).await,\n",
                    rust_literal(&service.catalog_name)
                )
            })
        })
        .collect::<String>();
    let support_arms = services
        .chunks(5)
        .enumerate()
        .flat_map(|(index, group)| {
            group.iter().map(move |service| {
                format!(
                    "{} => {group_crate_prefix}_{index:02}::supports(service, operation),\n",
                    rust_literal(&service.catalog_name)
                )
            })
        })
        .collect::<String>();
    let digest = field_registry_digest
        .iter()
        .map(|byte| format!("0x{byte:02x}"))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "use inventory_sdk_runtime::{{Context, Page, SdkServiceError}};\nuse inventory_core::record::Value;\n{modules}\npub const FIELD_REGISTRY_DIGEST: [u8; 32] = [{digest}];\npub const DISPATCH_MANIFEST: &str = include_str!(\"../dispatch-manifest.tsv\");\n\npub fn supports(service: &str, operation: &str) -> bool {{\n    match service {{\n{support_arms}        _ => false,\n    }}\n}}\n\npub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {{\n    match service {{\n{arms}        _ => Err(SdkServiceError::invalid_input(format!(\"unsupported AWS SDK service {{service}}\"))),\n    }}\n}}\n"
    )
}

pub(super) fn group_source(services: &[&ServiceModel]) -> String {
    let modules = services
        .iter()
        .map(|service| format!("pub(crate) mod {};\n", service.sdk_module))
        .collect::<String>();
    let arms = services
        .iter()
        .map(|service| {
            format!(
                "{} => services::{}::invoke(context, operation, input).await,\n",
                rust_literal(&service.catalog_name),
                service.sdk_module
            )
        })
        .collect::<String>();
    let support_arms = services
        .iter()
        .map(|service| {
            format!(
                "{} => services::{}::supports(operation),\n",
                rust_literal(&service.catalog_name),
                service.sdk_module
            )
        })
        .collect::<String>();
    format!(
        "mod services {{\n{modules}}}\nuse inventory_sdk_runtime::{{Context, Page, SdkServiceError}};\nuse inventory_core::record::Value;\n\npub fn supports(service: &str, operation: &str) -> bool {{\n    match service {{\n{support_arms}        _ => false,\n    }}\n}}\n\npub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {{\n    match service {{\n{arms}        _ => Err(SdkServiceError::invalid_input(format!(\"unsupported AWS SDK service {{service}}\"))),\n    }}\n}}\n"
    )
}

pub(super) fn service_files(
    service: &ServiceModel,
    group_path: &str,
) -> Result<Vec<GeneratedFile>, CodegenError> {
    validate_operation_names(service)?;
    let helpers = emit_service_output_helpers(service)?;
    let has_helpers = !helpers.is_empty();
    let router = service_source(service, has_helpers)?;
    let router = GeneratedFile {
        path: PathBuf::from(format!(
            "{group_path}/src/services/{}.rs",
            service.sdk_module
        )),
        contents: bounded_source(service, "service router", router)?,
    };
    Ok(std::iter::once(router)
        .chain(shared_files(service, group_path, helpers)?)
        .chain(operation_files(service, group_path)?)
        .collect())
}

fn operation_files(
    service: &ServiceModel,
    group_path: &str,
) -> Result<Vec<GeneratedFile>, CodegenError> {
    service
        .operations
        .iter()
        .try_fold(Vec::new(), |mut files, operation| {
            let emitted = operation_source(service, operation)?;
            files.push(GeneratedFile {
                path: PathBuf::from(format!(
                    "{group_path}/src/services/{}/op_{}.rs",
                    service.sdk_module, operation.method
                )),
                contents: bounded_source(service, "operation", emitted.source)?,
            });
            let operation_directory = PathBuf::from(format!(
                "{group_path}/src/services/{}/op_{}",
                service.sdk_module, operation.method
            ));
            let support_files = emitted
                .support_files
                .into_iter()
                .map(|support| support_file(service, &operation_directory, support))
                .collect::<Result<Vec<_>, _>>()?;
            files.extend(support_files);
            Ok(files)
        })
}

fn support_file(
    service: &ServiceModel,
    operation_directory: &std::path::Path,
    support: InputSupportFile,
) -> Result<GeneratedFile, CodegenError> {
    Ok(GeneratedFile {
        path: operation_directory.join(support.relative_path),
        contents: bounded_source(service, "input converter helper", support.contents)?,
    })
}

fn shared_files(
    service: &ServiceModel,
    group_path: &str,
    helpers: Vec<(String, String)>,
) -> Result<Vec<GeneratedFile>, CodegenError> {
    let module_source = helpers
        .iter()
        .map(|(module, _)| format!("pub(super) mod {module};\n"))
        .collect::<String>();
    let module_file = if helpers.is_empty() {
        Vec::new()
    } else {
        vec![GeneratedFile {
            path: PathBuf::from(format!(
                "{group_path}/src/services/{}/shared/mod.rs",
                service.sdk_module
            )),
            contents: bounded_source(service, "shared module index", module_source)?,
        }]
    };
    let helper_files = helpers
        .into_iter()
        .map(|(module, contents)| {
            Ok(GeneratedFile {
                path: PathBuf::from(format!(
                    "{group_path}/src/services/{}/shared/{module}.rs",
                    service.sdk_module
                )),
                contents: bounded_source(service, "shared shape helpers", contents)?,
            })
        })
        .collect::<Result<Vec<_>, CodegenError>>()?;
    Ok(module_file.into_iter().chain(helper_files).collect())
}

fn service_source(service: &ServiceModel, has_helpers: bool) -> Result<String, CodegenError> {
    let operation_modules = service
        .operations
        .iter()
        .map(|operation| format!("mod op_{};\n", operation.method))
        .collect::<String>();
    let arms = service
        .operations
        .iter()
        .map(operation_route)
        .collect::<Vec<_>>()
        .join("");
    let support_patterns = service
        .operations
        .iter()
        .map(operation_name_pattern)
        .collect::<Vec<_>>()
        .join(" | ");
    let support_body = if support_patterns.is_empty() {
        "false".to_owned()
    } else {
        format!("matches!(operation, {support_patterns})")
    };
    let cache = client_cache_source(service);
    let shared_module = if has_helpers { "mod shared;\n" } else { "" };
    Ok(format!(
        "use inventory_core::record::Value;\nuse inventory_sdk_runtime::{{Context, Page, SdkServiceError}};\n\n{shared_module}{operation_modules}\n{cache}\npub(crate) fn supports(operation: &str) -> bool {{\n    {support_body}\n}}\n\npub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {{\n    match operation {{\n{arms}        _ => Err(SdkServiceError::invalid_input(format!(\"unsupported operation {{operation}} for {{}}\", {}))),\n    }}\n}}\n",
        rust_literal(&service.catalog_name)
    ))
}

/// Each operation future is boxed behind `InvokeFuture`: an unboxed `match`
/// makes every caller's future as large as the largest SDK operation future
/// across thousands of operations (stack overflow in unoptimized builds), and
/// erasing the type keeps `Send` proofs from nesting through every dispatch level.
fn operation_route(operation: &OperationModel) -> String {
    format!(
        "        {} => {{ let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_{}::invoke(context, input)); future.await }}\n",
        operation_name_pattern(operation),
        operation.method
    )
}

fn operation_name_pattern(operation: &OperationModel) -> String {
    accepted_operation_names(operation)
        .iter()
        .map(|name| rust_literal(name))
        .collect::<Vec<_>>()
        .join(" | ")
}

struct OperationSource {
    source: String,
    support_files: Vec<InputSupportFile>,
}

fn operation_source(
    service: &ServiceModel,
    operation: &OperationModel,
) -> Result<OperationSource, CodegenError> {
    let deprecated = operation.deprecated
        || operation
            .input
            .fields
            .iter()
            .any(|field| field.setter_deprecated && field.sdk_name.is_some());
    let deprecation = if deprecated {
        "#[expect(deprecated, reason = \"AWS marks this API deprecated; inventory still exercises it\")]\n"
    } else {
        ""
    };
    let input = emit_input_setters(&operation.input, &service.shapes)?;
    let converter = emit_output_conversion(service, operation)?;
    let client_call = if uses_timestream_endpoint_discovery(service) {
        if operation.method == "describe_endpoints" {
            "super::client_without_discovery(context)?"
        } else {
            "super::client(context).await?"
        }
    } else {
        "super::client(context)?"
    };
    let converter_callback = operation_converter_callback(operation);
    let presence_setup = presence_setup(operation)?;
    let customizer = if presence_setup.is_empty() {
        "builder.customize().interceptor(interceptor)"
    } else {
        "builder.customize().interceptor(interceptor).interceptor(presence_interceptor)"
    };
    let output_binding = if operation.output.fields.is_empty() {
        ""
    } else {
        "let output = "
    };
    let source = format!(
        "use inventory_core::record::Value;\nuse inventory_sdk_runtime::{{Context, Page, SdkServiceError}};\n\n{}\n{converter}\n{deprecation}pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {{\n    let client = {client_call};\n    let builder = client.{}();\n{}\n    let (capture, interceptor) = inventory_sdk_runtime::response_capture();\n{presence_setup}    {output_binding}context.await_sdk(async {{\n        {customizer}.send().await\n            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))\n    }}).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;\n    capture.finish_page({converter_callback})\n}}\n",
        input.support_source, operation.method, input.setter_source,
    );
    Ok(OperationSource {
        source,
        support_files: input.support_files,
    })
}

fn operation_converter_callback(operation: &OperationModel) -> String {
    if operation.output.fields.is_empty() {
        return format!("convert_{}", operation.method);
    }
    let has_presence =
        !operation.snapshot_source_fields.is_empty() || operation.completion_flag_field.is_some();
    let presence_arg = if has_presence {
        ", &presence".to_owned()
    } else {
        String::new()
    };
    format!(
        "|| convert_{}(&output, &context.exclusions(){presence_arg})",
        operation.method
    )
}

fn presence_setup(operation: &OperationModel) -> Result<String, CodegenError> {
    let mut members = operation.snapshot_wire_fields.clone();
    if let Some(completion) = operation.completion_wire_field.as_ref()
        && !members.contains(completion)
    {
        members.push(completion.clone());
    }
    if members.is_empty() {
        return Ok(String::new());
    }
    let protocol =
        operation
            .wire_protocol
            .as_deref()
            .ok_or_else(|| CodegenError::InvalidModel {
                service: operation.service.clone(),
                detail: "wire presence metadata has no protocol".to_owned(),
            })?;
    let protocol = format!("inventory_sdk_runtime::WireProtocol::{protocol}");
    Ok(format!(
        "    let (presence, presence_interceptor) = inventory_sdk_runtime::wire_presence({protocol}, &{:?});\n",
        members
    ))
}

fn uses_timestream_endpoint_discovery(service: &ServiceModel) -> bool {
    matches!(
        service.catalog_name.as_str(),
        "timestream-query" | "timestream-write"
    )
}

fn bounded_source(
    service: &ServiceModel,
    kind: &str,
    source: String,
) -> Result<String, CodegenError> {
    let lines = source.lines().count();
    if lines > 950 {
        return Err(CodegenError::InvalidModel {
            service: service.catalog_name.clone(),
            detail: format!("generated {kind} source is {lines} lines (limit 950)"),
        });
    }
    Ok(source)
}

fn validate_operation_names(service: &ServiceModel) -> Result<(), CodegenError> {
    let mut names = BTreeSet::new();
    service.operations.iter().try_for_each(|operation| {
        accepted_operation_names(operation)
            .iter()
            .try_for_each(|name| {
                if names.insert(*name) {
                    Ok(())
                } else {
                    Err(CodegenError::InvalidModel {
                        service: service.catalog_name.clone(),
                        detail: format!("operation alias {name:?} is not unique"),
                    })
                }
            })
    })
}

fn client_cache_source(service: &ServiceModel) -> String {
    let client_type = format!("{}::Client", service.sdk_crate);
    let config_builder = format!("{}::config::Builder", service.sdk_crate);
    let service_config = if service.sdk_module == "s3" {
        ".disable_s3_express_session_auth(true); // Inventory only uses S3 control-plane reads; session auth is unnecessary."
    } else {
        ";"
    };
    let endpoint_builder = if service.sdk_module == "s3" {
        "Some(endpoint) => config.endpoint_url(endpoint.to_owned()).force_path_style(true),\n        None => config,"
    } else {
        "Some(endpoint) => config.endpoint_url(endpoint.to_owned()),\n        None => config,"
    };
    if uses_timestream_endpoint_discovery(service) {
        return format!(
            "fn client_without_discovery(context: &Context) -> Result<{client_type}, SdkServiceError> {{\n    context.sdk_client::<{client_type}>({}, context.max_body_bytes(), || {{\n        let config = {config_builder}::from(context.sdk_config())\n            .region(context.region().clone()){service_config}\n        let config = match context.endpoint_url() {{\n            {endpoint_builder}\n        }};\n        {client_type}::from_conf(config.build())\n    }})\n}}\nasync fn client(context: &Context) -> Result<{client_type}, SdkServiceError> {{\n    if context.endpoint_url().is_some() {{\n        return client_without_discovery(context);\n    }}\n    context.sdk_client_with_reloader({}, context.max_body_bytes(), || async {{\n        let config = {config_builder}::from(context.sdk_config())\n            .region(context.region().clone()){service_config}\n        let client = {client_type}::from_conf(config.build());\n        let (client, reloader) = client.with_endpoint_discovery_enabled().await\n            .map_err(|error| SdkServiceError::internal(error.to_string()))?;\n        Ok((client, reloader.reload_task()))\n    }}).await\n}}\n",
            rust_literal(&format!("{}:without-endpoint-discovery", service.sdk_crate)),
            rust_literal(&service.sdk_crate),
        );
    }
    format!(
        "fn client(context: &Context) -> Result<{client_type}, SdkServiceError> {{\n    context.sdk_client::<{client_type}>({}, context.max_body_bytes(), || {{\n        let config = {config_builder}::from(context.sdk_config())\n            .region(context.region().clone()){service_config}\n        let config = match context.endpoint_url() {{\n            {endpoint_builder}\n        }};\n        {client_type}::from_conf(config.build())\n    }})\n}}\n",
        rust_literal(&service.sdk_crate)
    )
}

fn rust_literal(value: &str) -> String {
    format!("{value:?}")
}
#[cfg(test)]
mod tests {
    use super::{operation_source, service_source};
    use crate::model::{
        CodegenError, FieldModel, InputShape, OperationModel, OutputShape, ServiceModel,
        ShapeModel, ShapeRef,
    };

    fn operation() -> OperationModel {
        OperationModel {
            service: "example".to_owned(),
            operation: "ReadValue".to_owned(),
            aliases: vec!["ReadValueV1".to_owned()],
            excluded_fields: Vec::new(),
            deprecated: false,
            sdk_crate: "aws_sdk_example".to_owned(),
            sdk_module: "example".to_owned(),
            method: "read_value".to_owned(),
            input: InputShape {
                operation: "ReadValue".to_owned(),
                method: "read_value".to_owned(),
                sdk_type: "aws_sdk_example::operation::read_value::ReadValueInput".to_owned(),
                fields: Vec::new(),
            },
            output: OutputShape {
                operation: "ReadValue".to_owned(),
                method: "read_value".to_owned(),
                sdk_type: "aws_sdk_example::operation::read_value::ReadValueOutput".to_owned(),
                fields: Vec::new(),
                deprecated: false,
            },
            snapshot_wire_fields: Vec::new(),
            snapshot_source_fields: Vec::new(),
            completion_flag_field: None,
            completion_wire_field: None,
            wire_protocol: None,
        }
    }

    fn service(operations: Vec<OperationModel>) -> ServiceModel {
        ServiceModel {
            catalog_name: "example".to_owned(),
            sdk_package: "aws-sdk-example".to_owned(),
            sdk_crate: "aws_sdk_example".to_owned(),
            sdk_version: None,
            sdk_module: "example".to_owned(),
            model_path: std::path::PathBuf::new(),
            operations,
            shapes: Vec::new(),
        }
    }
    fn optional_string_field(id: u32, name: &str, sdk_field_name: &str) -> FieldModel {
        FieldModel {
            id,
            name: name.to_owned(),
            json_name: None,
            xml_name: None,
            http_payload: false,
            sdk_name: None,
            sdk_field_name: sdk_field_name.to_owned(),
            sdk_field_optional: true,
            sdk_storage_type: "Option<String>".to_owned(),
            sdk_variant_name: None,
            sdk_variant_payload_type: None,
            shape: ShapeRef {
                name: "String".to_owned(),
                kind: "string".to_owned(),
                sdk_type: "String".to_owned(),
                streaming: false,
            },
            required: false,
            deprecated: false,
            setter_deprecated: false,
        }
    }
    fn required_bool_field(id: u32, name: &str, sdk_field_name: &str) -> FieldModel {
        FieldModel {
            id,
            name: name.to_owned(),
            json_name: None,
            xml_name: None,
            http_payload: false,
            sdk_name: None,
            sdk_field_name: sdk_field_name.to_owned(),
            sdk_field_optional: false,
            sdk_storage_type: "bool".to_owned(),
            sdk_variant_name: None,
            sdk_variant_payload_type: None,
            shape: ShapeRef {
                name: "Boolean".to_owned(),
                kind: "boolean".to_owned(),
                sdk_type: "bool".to_owned(),
                streaming: false,
            },
            required: false,
            deprecated: false,
            setter_deprecated: false,
        }
    }

    #[test]
    fn wire_presence_guards_snapshots_and_preserves_completion_evidence() -> Result<(), CodegenError>
    {
        let mut service = service(vec![operation()]);
        service.shapes.push(ShapeModel {
            name: "Boolean".to_owned(),
            kind: "boolean".to_owned(),
            sdk_type: "bool".to_owned(),
            members: Vec::new(),
            member: None,
            key: None,
            value: None,
            streaming: false,
            enum_values: Vec::new(),
            build_fallible: false,
            deprecated: false,
        });
        let mut operation = operation();
        let mut tags = optional_string_field(1, "Tags", "tags");
        tags.xml_name = Some("tags-wire".to_owned());
        operation.output.fields = vec![
            tags,
            optional_string_field(2, "NextToken", "next_token"),
            required_bool_field(3, "IsTruncated", "is_truncated"),
        ];
        operation.snapshot_source_fields = vec!["Tags".to_owned()];
        operation.snapshot_wire_fields = vec!["tags-wire".to_owned()];
        operation.completion_flag_field = Some("IsTruncated".to_owned());
        operation.completion_wire_field = Some("IsTruncated".to_owned());
        operation.wire_protocol = Some("QueryXml".to_owned());
        service.operations = vec![operation.clone()];
        let conversion = crate::outputs::emit_output_conversion(&service, &operation)?;
        let source = operation_source(&service, &operation)?.source;
        assert!(conversion.contains("presence: &inventory_sdk_runtime::WirePresence"));
        assert!(conversion.contains("if presence.contains(\"tags-wire\")"));
        assert!(conversion.contains("if presence.contains(\"IsTruncated\")"));
        assert!(source.contains("WireProtocol::QueryXml"));
        assert!(!source.contains("output.next_token.is_some()"));
        assert!(source.contains(
            "capture.finish_page(|| convert_read_value(&output, &context.exclusions(), &presence))"
        ));
        assert!(source.contains("error.with_decode_ns(capture.decode_ns())"));
        Ok(())
    }
    #[test]
    fn describe_endpoints_uses_the_cached_non_discovery_client() -> Result<(), CodegenError> {
        let mut operation = operation();
        operation.operation = "DescribeEndpoints".to_owned();
        operation.method = "describe_endpoints".to_owned();
        let mut service = service(vec![operation.clone()]);
        service.catalog_name = "timestream-query".to_owned();

        let operation_source = operation_source(&service, &operation)?.source;
        let module_source = service_source(&service, false)?;
        assert!(operation_source.contains("super::client_without_discovery(context)?"));
        assert!(module_source.contains("fn client_without_discovery(context: &Context)"));
        assert!(module_source.contains("aws_sdk_example:without-endpoint-discovery"));
        assert!(module_source.contains("sdk_client_with_reloader(\"aws_sdk_example\""));
        assert!(!operation_source.contains("super::client(context).await?"));
        Ok(())
    }

    #[test]
    fn support_patterns_match_primary_legacy_and_sdk_names() -> Result<(), CodegenError> {
        let source = service_source(&service(vec![operation()]), false)?;
        assert!(
            source
                .contains("matches!(operation, \"ReadValue\" | \"ReadValueV1\" | \"read_value\")")
        );
        Ok(())
    }

    #[test]
    fn service_without_operations_reports_no_support() -> Result<(), CodegenError> {
        let source = service_source(&service(Vec::new()), false)?;
        assert!(source.contains("pub(crate) fn supports(operation: &str) -> bool {\n    false\n}"));
        Ok(())
    }

    #[test]
    fn empty_output_emits_no_unused_converter_bindings() -> Result<(), CodegenError> {
        let service = service(vec![operation()]);
        let operation = operation();
        let source = operation_source(&service, &operation)?;
        let output = crate::outputs::emit_output_conversion(&service, &operation)?;
        assert!(output.contains("fn convert_read_value()"));
        assert!(!output.contains("output: &"));
        assert!(!output.contains("exclusions:"));
        assert!(!output.contains("excluded_fields"));
        assert!(!output.contains("let mut fields"));
        assert!(!output.contains("drop(value)"));
        assert!(!output.contains("let _"));
        assert!(
            source
                .source
                .contains("capture.finish_page(convert_read_value)")
        );
        assert!(!source.source.contains("let _"));
        Ok(())
    }

    #[test]
    fn deprecated_operation_expect_is_scoped_to_its_invoke_function() -> Result<(), CodegenError> {
        let service = service(vec![operation()]);
        let mut operation = operation();
        operation.deprecated = true;
        let source = operation_source(&service, &operation)?.source;
        assert!(source.contains(
            "#[expect(deprecated, reason = \"AWS marks this API deprecated; inventory still exercises it\")]\npub(super) async fn invoke"
        ));
        assert!(!source.contains("#[allow(deprecated)]"));
        Ok(())
    }
}
