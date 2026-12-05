use crate::model::CodegenError;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug)]
pub(crate) struct SdkOperation {
    pub(crate) method: String,
    pub(crate) module: String,
    pub(crate) input_type: String,
    pub(crate) output_type: String,
    pub(crate) deprecated: bool,
}

pub(crate) fn sdk_operations(
    sdk_root: &Path,
) -> Result<BTreeMap<String, SdkOperation>, CodegenError> {
    let directory = sdk_root.join("src/client");
    let files = fs::read_dir(&directory)
        .map_err(|source| io_error(&directory, source))?
        .map(|entry| {
            entry
                .map(|entry| entry.path())
                .map_err(|source| io_error(&directory, source))
        })
        .collect::<Result<Vec<_>, _>>()?;
    files
        .into_iter()
        .filter(|path| path.is_file())
        .map(|path| read_client_operation(&path, sdk_root))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .try_fold(BTreeMap::new(), |mut operations, (name, operation)| {
            if operations.insert(name.clone(), operation).is_some() {
                return Err(invalid(
                    &name,
                    "SDK source declares duplicate client operation",
                ));
            }
            Ok(operations)
        })
}

fn read_client_operation(
    path: &Path,
    sdk_root: &Path,
) -> Result<Option<(String, SdkOperation)>, CodegenError> {
    let source = fs::read_to_string(path).map_err(|source| io_error(path, source))?;
    let Some((name, method, module)) = parse_client_operation(&source) else {
        return Ok(None);
    };
    let deprecated = client_method_is_deprecated(&source, &method);
    let operation_path = sdk_root.join("src/operation").join(format!("{module}.rs"));
    let operation_source =
        fs::read_to_string(&operation_path).map_err(|source| io_error(&operation_path, source))?;
    let (input_type, output_type) = orchestrate_types(&operation_source, &module, &name)?;
    Ok(Some((
        name,
        SdkOperation {
            method,
            module,
            input_type,
            output_type,
            deprecated,
        },
    )))
}

fn parse_client_operation(source: &str) -> Option<(String, String, String)> {
    let line = source
        .lines()
        .find(|line| line.contains("crate::operation::"))?;
    let name = line.split_once("[`")?.1.split_once("`]")?.0;
    let module = line
        .split_once("crate::operation::")?
        .1
        .split("::")
        .next()?;
    let method = source
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("pub fn "))?
        .split_once("pub fn ")?
        .1
        .split_once('(')?
        .0;
    Some((name.to_owned(), method.to_owned(), module.to_owned()))
}

fn client_method_is_deprecated(source: &str, method: &str) -> bool {
    if !source.contains("deprecated") {
        return false;
    }
    syn::parse_file(source).ok().is_some_and(|file| {
        file.items.iter().any(|item| {
            let syn::Item::Impl(item) = item else {
                return false;
            };
            let is_client = match item.self_ty.as_ref() {
                syn::Type::Path(path) => path
                    .path
                    .segments
                    .last()
                    .is_some_and(|segment| segment.ident == "Client"),
                _ => false,
            };
            is_client
                && item.items.iter().any(|item| match item {
                    syn::ImplItem::Fn(method_item) => {
                        method_item.sig.ident == method
                            && method_item
                                .attrs
                                .iter()
                                .any(|attribute| attribute.path().is_ident("deprecated"))
                    }
                    _ => false,
                })
        })
    })
}

/// The input and output types an operation module declares in its `orchestrate` signature
/// (`input: crate::operation::<module>::<Input>` and `-> Result<crate::operation::<module>::<Output>, _>`).
/// Both are read from the declared paths, not built from the operation name, and each must be a
/// public re-export of the module.
fn orchestrate_types(
    source: &str,
    module: &str,
    operation: &str,
) -> Result<(String, String), CodegenError> {
    let signature: String = source
        .split_once("pub(crate) async fn orchestrate(")
        .and_then(|(_, rest)| rest.split_once('{'))
        .map(|(signature, _)| signature.split_whitespace().collect())
        .ok_or_else(|| {
            invalid(
                operation,
                "SDK operation module declares no orchestrate signature",
            )
        })?;
    let prefix = format!("crate::operation::{module}::");
    let input = signature
        .split_once("input:")
        .and_then(|(_, rest)| rest.split_once(','))
        .and_then(|(path, _)| path.strip_prefix(&prefix))
        .ok_or_else(|| invalid(operation, "orchestrate input is not a module type path"))?;
    let output = signature
        .split_once("->")
        .and_then(|(_, rest)| rest.split_once("Result<"))
        .and_then(|(_, rest)| rest.split_once(','))
        .and_then(|(path, _)| path.strip_prefix(&prefix))
        .ok_or_else(|| invalid(operation, "orchestrate output is not a module type path"))?;
    let exported: Vec<&str> = reexported_types(source).collect();
    for ident in [input, output] {
        if !exported.contains(&ident) {
            return Err(invalid(
                operation,
                &format!("{ident} is not a public re-export of the operation module"),
            ));
        }
    }
    Ok((input.to_owned(), output.to_owned()))
}

/// Last path segment of every `pub use` line in the operation module.
fn reexported_types(source: &str) -> impl Iterator<Item = &str> {
    source.lines().filter_map(|line| {
        line.trim()
            .strip_prefix("pub use ")?
            .strip_suffix(';')?
            .rsplit("::")
            .next()
    })
}

fn io_error(path: &Path, source: std::io::Error) -> CodegenError {
    CodegenError::Io {
        path: path.to_owned(),
        source,
    }
}

fn invalid(service: &str, detail: &str) -> CodegenError {
    CodegenError::InvalidModel {
        service: service.to_owned(),
        detail: detail.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mediaconnect_operation_names_are_not_input_or_output_types() -> Result<(), CodegenError> {
        for (module, operation, input, output) in [
            (
                "get_router_input",
                "GetRouterInput",
                "GetRouterInputInput",
                "GetRouterInputOutput",
            ),
            (
                "get_router_output",
                "GetRouterOutput",
                "GetRouterOutputInput",
                "GetRouterOutputOutput",
            ),
        ] {
            let source = format!(
                "pub struct {operation};\n\
                 pub use _input::{input};\n\
                 pub use _output::{output};\n\
                 pub(crate) async fn orchestrate(input: crate::operation::{module}::{input}, config: &Config) \
                 -> Result<crate::operation::{module}::{output}, Error> {{ run(input, config).await }}"
            );
            let bound = orchestrate_types(&source, module, operation)?;
            assert_eq!((bound.0.as_str(), bound.1.as_str()), (input, output));
        }
        Ok(())
    }
    #[test]
    fn client_deprecation_is_read_from_the_operation_method_attribute() {
        assert!(client_method_is_deprecated(
            "impl Client { #[deprecated(note = \"old API\")] pub fn old_api(&self) {} pub fn current(&self) {} }",
            "old_api"
        ));
        assert!(!client_method_is_deprecated(
            "impl Client { #[deprecated] pub fn old_api(&self) {} pub fn current(&self) {} }",
            "current"
        ));
        assert!(!client_method_is_deprecated(
            "impl Client { pub fn current(&self) {} }",
            "current"
        ));
    }

    #[test]
    fn client_deprecation_detection_handles_generic_client_methods() {
        let source = "impl Client {
            #[deprecated(note = \"old API\")]
            pub fn old_api<'a>(&'a self) {}
        }
        impl Other {
            #[deprecated]
            pub fn current(&self) {}
        }";
        assert!(client_method_is_deprecated(source, "old_api"));
        assert!(!client_method_is_deprecated(source, "current"));
    }
}
