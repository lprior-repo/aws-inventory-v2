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
        .map(|operation| {
            format!(
                "#[path = \"{}/op_{}.rs\"]\nmod op_{};\n",
                service.sdk_module, operation.method, operation.method
            )
        })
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
        "super::client(context).await?"
    } else {
        "super::client(context)?"
    };
    let (output_binding, converter_call) = if operation.output.fields.is_empty() {
        ("", format!("convert_{}()", operation.method))
    } else {
        (
            "let output = ",
            format!(
                "convert_{}(&output, &context.exclusions())",
                operation.method
            ),
        )
    };
    let source = format!(
        "use inventory_core::record::Value;\nuse inventory_sdk_runtime::{{Context, Page, SdkServiceError}};\n\n{}\n{converter}\n{deprecation}pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {{\n    let client = {client_call};\n    let builder = client.{}();\n{}\n    let (capture, interceptor) = inventory_sdk_runtime::response_capture();\n    {output_binding}context.await_sdk(async {{\n        builder.customize().interceptor(interceptor).send().await\n            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))\n    }}).await?;\n    let response = capture.take()?;\n    let record = {converter_call}?;\n    Ok(Page::new(record, response.headers, response.http_version))\n}}\n",
        input.support_source, operation.method, input.setter_source
    );
    Ok(OperationSource {
        source,
        support_files: input.support_files,
    })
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
            "async fn client(context: &Context) -> Result<{client_type}, SdkServiceError> {{\n    if context.endpoint_url().is_some() {{\n        return context.sdk_client::<{client_type}>({}, context.max_body_bytes(), || {{\n            let config = {config_builder}::from(context.sdk_config())\n                .region(context.region().clone()){service_config}\n            let config = match context.endpoint_url() {{\n                {endpoint_builder}\n            }};\n            {client_type}::from_conf(config.build())\n        }});\n    }}\n    context.sdk_client_with_reloader({}, context.max_body_bytes(), || async {{\n        let config = {config_builder}::from(context.sdk_config())\n            .region(context.region().clone()){service_config}\n        let client = {client_type}::from_conf(config.build());\n        let (client, reloader) = client.with_endpoint_discovery_enabled().await\n            .map_err(|error| SdkServiceError::internal(error.to_string()))?;\n        Ok((client, reloader.reload_task()))\n    }}).await\n}}\n",
            rust_literal(&service.sdk_crate),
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
    use crate::model::{CodegenError, InputShape, OperationModel, OutputShape, ServiceModel};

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
                .contains("let record = convert_read_value()?;")
        );
        assert!(!source.source.contains("let output ="));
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
