use crate::model::ShapeModel;
use crate::sdk_names::snake_case;
use crate::sdk_source::SdkOperation;
use quote::ToTokens;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use syn::{Item, Type};
use thiserror::Error;

#[path = "source_layout/deprecation.rs"]
mod deprecation;
#[path = "source_type_resolution.rs"]
mod source_type_resolution;
use deprecation::{builder_methods, declaration_is_deprecated, has_deprecated_attribute};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldStorageLayout {
    pub smithy_name: String,
    pub field_name: String,
    pub storage_type: String,
    pub is_optional: bool,
    pub sdk_name: Option<String>,
    pub union_variant: Option<String>,
    pub union_payload_type: Option<String>,
    pub deprecated: bool,
    pub setter_deprecated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnionVariantLayout {
    pub smithy_name: String,
    pub rust_name: String,
    pub payload_type: Option<String>,
    pub deprecated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShapeStorageLayout {
    pub smithy_name: String,
    pub sdk_type: String,
    pub kind: String,
    pub members: Vec<FieldStorageLayout>,
    pub variants: Vec<UnionVariantLayout>,
    pub enum_values: Vec<String>,
    pub build_fallible: bool,
    pub deprecated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationStorageLayout {
    pub method: String,
    pub module: String,
    pub input: Vec<FieldStorageLayout>,
    pub output: Vec<FieldStorageLayout>,
    pub output_deprecated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SdkSourceLayout {
    pub operations: BTreeMap<String, OperationStorageLayout>,
    pub shapes: BTreeMap<String, ShapeStorageLayout>,
}

#[derive(Debug, Error)]
pub enum SourceLayoutError {
    #[error("SDK source I/O failed at {path}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("SDK source parse failed at {path}: {detail}")]
    Parse { path: PathBuf, detail: String },
    #[error("SDK source declaration is missing: {0}")]
    Missing(String),
    #[error("SDK source declaration is ambiguous: {0}")]
    Ambiguous(String),
    #[error("unsupported SDK source declaration: {0}")]
    Unsupported(String),
}

#[derive(Clone)]
enum StorageItem {
    Struct(syn::ItemStruct),
    Enum(syn::ItemEnum),
    /// A Smithy string enum rendered as `pub struct X(String)` with a `values()` literal list.
    StringEnum {
        item: syn::ItemStruct,
        values: Vec<String>,
    },
}

#[derive(Clone)]
struct Declaration {
    path: PathBuf,
    item: StorageItem,
    aliases: BTreeMap<String, Type>,
    builder_methods: BTreeSet<String>,
    deprecated_builder_methods: BTreeSet<String>,
    build_fallible: bool,
    deprecated: bool,
}

impl Declaration {
    fn name(&self) -> String {
        match &self.item {
            StorageItem::Struct(item) => item.ident.to_string(),
            StorageItem::Enum(item) => item.ident.to_string(),
            StorageItem::StringEnum { item, .. } => item.ident.to_string(),
        }
    }
}

/// One selected SDK operation with the catalog shapes that Smithy binds as its input and output.
pub(crate) struct OperationRoots<'a> {
    pub(crate) operation: &'a SdkOperation,
    pub(crate) input_shape: String,
    pub(crate) output_shape: String,
}

/// A Smithy root shape bound to one SDK operation declaration generated for it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct RootBinding {
    module: String,
    type_name: String,
}

/// Smithy shape name to every SDK operation declaration that carries it, sorted for determinism.
type RootIndex = BTreeMap<String, BTreeSet<RootBinding>>;

/// Extracts storage declarations only for operation roots and modeled reachable shapes.
pub(crate) fn inspect(
    sdk_root: &Path,
    roots: &[OperationRoots<'_>],
    shapes: &[ShapeModel],
) -> Result<SdkSourceLayout, SourceLayoutError> {
    let mut parser = SourceParser::new(sdk_root);
    let root_index = root_index(roots);
    Ok(SdkSourceLayout {
        operations: inspect_operations(&mut parser, roots, shapes)?,
        shapes: inspect_shapes(&mut parser, shapes, &root_index)?,
    })
}

fn root_index(roots: &[OperationRoots<'_>]) -> RootIndex {
    let mut index = RootIndex::new();
    for root in roots {
        let operation = root.operation;
        for (shape, type_name) in [
            (&root.input_shape, &operation.input_type),
            (&root.output_shape, &operation.output_type),
        ] {
            if shape.as_str() != "Unit" {
                index.entry(shape.clone()).or_default().insert(RootBinding {
                    module: operation.module.clone(),
                    type_name: type_name.clone(),
                });
            }
        }
    }
    index
}

fn inspect_operations(
    parser: &mut SourceParser<'_>,
    roots: &[OperationRoots<'_>],
    shapes: &[ShapeModel],
) -> Result<BTreeMap<String, OperationStorageLayout>, SourceLayoutError> {
    roots.iter().try_fold(BTreeMap::new(), |mut layouts, root| {
        let operation = root.operation;
        let input = parser.operation_declaration(&operation.module, &operation.input_type)?;
        let output = parser.operation_declaration(&operation.module, &operation.output_type)?;
        let layout = OperationStorageLayout {
            method: operation.method.clone(),
            module: operation.module.clone(),
            input: source_fields(&input, operation_members(shapes, &root.input_shape)?)?,
            output_deprecated: output.deprecated,
            output: source_fields(&output, operation_members(shapes, &root.output_shape)?)?,
        };
        if layouts.insert(operation.module.clone(), layout).is_some() {
            return Err(SourceLayoutError::Ambiguous(format!(
                "operation module {}",
                operation.module
            )));
        }
        Ok(layouts)
    })
}

/// Smithy members of a bound root shape; the prelude `Unit` root carries none.
fn operation_members<'a>(
    shapes: &'a [ShapeModel],
    smithy_name: &str,
) -> Result<&'a [crate::model::FieldModel], SourceLayoutError> {
    if smithy_name == "Unit" {
        return Ok(&[]);
    }
    shapes
        .iter()
        .find(|shape| shape.name == smithy_name)
        .map(|shape| shape.members.as_slice())
        .ok_or_else(|| {
            SourceLayoutError::Missing(format!("Smithy operation root shape {smithy_name}"))
        })
}

fn nested_shape_names(shapes: &[ShapeModel]) -> BTreeSet<String> {
    shapes
        .iter()
        .flat_map(|shape| {
            shape
                .members
                .iter()
                .map(|field| field.shape.name.as_str())
                .chain(
                    shape
                        .member
                        .iter()
                        .chain(shape.key.iter())
                        .chain(shape.value.iter())
                        .map(|reference| reference.name.as_str()),
                )
        })
        .map(str::to_owned)
        .collect()
}

fn inspect_shapes(
    parser: &mut SourceParser<'_>,
    shapes: &[ShapeModel],
    roots: &RootIndex,
) -> Result<BTreeMap<String, ShapeStorageLayout>, SourceLayoutError> {
    let nested_names = nested_shape_names(shapes);
    shapes
        .iter()
        .try_fold(BTreeMap::new(), |mut layouts, shape| {
            let is_string_enum = !shape.enum_values.is_empty();
            if !matches!(shape.kind.as_str(), "structure" | "union") && !is_string_enum {
                return Ok(layouts);
            }
            let (declaration, sdk_type) =
                parser.resolve_shape(shape, roots, nested_names.contains(&shape.name))?;
            let variants = source_variants(&declaration, &shape.members)?;
            let members = shape_members(shape, &declaration, &variants)?;
            let layout = ShapeStorageLayout {
                smithy_name: shape.name.clone(),
                sdk_type,
                kind: if is_string_enum {
                    "enum".to_owned()
                } else {
                    shape.kind.clone()
                },
                members,
                variants,
                enum_values: source_enum_values(&declaration, &shape.enum_values)?,
                deprecated: declaration.deprecated,
                build_fallible: declaration.build_fallible,
            };
            if layouts.insert(shape.name.clone(), layout).is_some() {
                return Err(SourceLayoutError::Ambiguous(format!(
                    "Smithy shape {}",
                    shape.name
                )));
            }
            Ok(layouts)
        })
}

fn shape_members(
    shape: &ShapeModel,
    declaration: &Declaration,
    variants: &[UnionVariantLayout],
) -> Result<Vec<FieldStorageLayout>, SourceLayoutError> {
    match shape.kind.as_str() {
        "structure" => source_fields(declaration, &shape.members),
        "union" => Ok(variants
            .iter()
            .map(|variant| {
                let storage_type = match variant.payload_type.clone() {
                    Some(ty) => ty,
                    None => "()".to_owned(),
                };
                FieldStorageLayout {
                    smithy_name: variant.smithy_name.clone(),
                    field_name: variant.rust_name.clone(),
                    storage_type,
                    is_optional: false,
                    sdk_name: None,
                    union_variant: Some(variant.rust_name.clone()),
                    union_payload_type: variant.payload_type.clone(),
                    setter_deprecated: false,
                    deprecated: variant.deprecated,
                }
            })
            .collect()),
        _ => Ok(Vec::new()),
    }
}

struct SourceParser<'a> {
    root: &'a Path,
    types_index: Option<BTreeMap<String, (PathBuf, String)>>,
    public_declarations: Option<Vec<(String, Declaration)>>,
    cache: BTreeMap<PathBuf, syn::File>,
}

impl<'a> SourceParser<'a> {
    fn new(root: &'a Path) -> Self {
        Self {
            root,
            types_index: None,
            public_declarations: None,
            cache: BTreeMap::new(),
        }
    }

    fn operation_declaration(
        &mut self,
        module: &str,
        type_name: &str,
    ) -> Result<Declaration, SourceLayoutError> {
        let module_path = self.root.join("src/operation").join(format!("{module}.rs"));
        let backing = backing_module(self.parse(&module_path)?, type_name, &module_path)?;
        let backing_path = self
            .root
            .join("src/operation")
            .join(module)
            .join(format!("{backing}.rs"));
        self.declaration_from_file(&backing_path, type_name)
    }

    fn build_types_index(
        &mut self,
    ) -> Result<BTreeMap<String, (PathBuf, String)>, SourceLayoutError> {
        let path = self.root.join("src/types.rs");
        let file = self.parse(&path)?;
        let mut index = BTreeMap::new();
        for item in &file.items {
            if let Item::Use(item_use) = item {
                let mut entries = Vec::new();
                flatten_use(&item_use.tree, String::new(), &mut entries);
                for (target, alias) in entries {
                    let Some((module, ident)) = type_use_target(&target) else {
                        continue;
                    };
                    let public_name = match alias {
                        Some(name) => name,
                        None => ident.clone(),
                    };
                    let location = (module, ident);
                    if let Some(previous) = index.insert(public_name.clone(), location.clone())
                        && previous != location
                    {
                        return Err(SourceLayoutError::Ambiguous(format!(
                            "SDK type export {public_name}"
                        )));
                    }
                }
            }
        }
        Ok(index)
    }

    fn declaration_from_file(
        &mut self,
        path: &Path,
        type_name: &str,
    ) -> Result<Declaration, SourceLayoutError> {
        let file = self.parse(path)?;
        let (item, aliases) = storage_item(file, type_name, path)?;
        let deprecated = declaration_is_deprecated(file, type_name);
        let (builder_methods, deprecated_builder_methods) = builder_methods(file, type_name);
        let build_fallible = builder_build_fallible(file, type_name)?;
        Ok(Declaration {
            path: path.to_owned(),
            item,
            aliases,
            builder_methods,
            deprecated_builder_methods,
            build_fallible,
            deprecated,
        })
    }

    fn parse(&mut self, path: &Path) -> Result<&syn::File, SourceLayoutError> {
        if !self.cache.contains_key(path) {
            let source = fs::read_to_string(path).map_err(|source| SourceLayoutError::Io {
                path: path.to_owned(),
                source,
            })?;
            let file = syn::parse_file(&source).map_err(|source| SourceLayoutError::Parse {
                path: path.to_owned(),
                detail: source.to_string(),
            })?;
            self.cache.insert(path.to_owned(), file);
        }
        self.cache
            .get(path)
            .ok_or_else(|| SourceLayoutError::Missing(format!("parsed source {}", path.display())))
    }
}

fn storage_item(
    file: &syn::File,
    type_name: &str,
    path: &Path,
) -> Result<(StorageItem, BTreeMap<String, Type>), SourceLayoutError> {
    let mut declarations = file
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Struct(item) if item.ident == type_name => {
                Some(StorageItem::Struct(item.clone()))
            }
            Item::Enum(item) if item.ident == type_name => Some(StorageItem::Enum(item.clone())),
            _ => None,
        })
        .collect::<Vec<_>>();
    if declarations.len() != 1 {
        let error = if declarations.is_empty() {
            SourceLayoutError::Missing(format!("type {type_name} at {}", path.display()))
        } else {
            SourceLayoutError::Ambiguous(format!("type {type_name} at {}", path.display()))
        };
        return Err(error);
    }
    let aliases = file
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Type(alias) => Some((alias.ident.to_string(), (*alias.ty).clone())),
            _ => None,
        })
        .collect();
    let item = declarations.pop().ok_or_else(|| {
        SourceLayoutError::Missing(format!("type {type_name} at {}", path.display()))
    })?;
    let item = match item {
        StorageItem::Struct(item) if is_string_newtype(&item) => {
            match string_enum_values(file, type_name) {
                Some(values) => StorageItem::StringEnum { item, values },
                None => StorageItem::Struct(item),
            }
        }
        other => other,
    };
    Ok((item, aliases))
}

/// `pub struct X(String);`, the shape smithy-rs gives an open string enum.
fn is_string_newtype(item: &syn::ItemStruct) -> bool {
    let syn::Fields::Unnamed(fields) = &item.fields else {
        return false;
    };
    fields
        .unnamed
        .first()
        .is_some_and(|field| field.ty.to_token_stream().to_string() == "String")
}

/// The literal strings returned by the inherent `values()` method of `type_name`, if it has one.
fn string_enum_values(file: &syn::File, type_name: &str) -> Option<Vec<String>> {
    file.items.iter().find_map(|item| {
        let Item::Impl(imp) = item else {
            return None;
        };
        if imp.trait_.is_some() || imp.self_ty.to_token_stream().to_string() != type_name {
            return None;
        }
        imp.items.iter().find_map(|member| {
            let syn::ImplItem::Fn(method) = member else {
                return None;
            };
            if method.sig.ident != "values" {
                return None;
            }
            let [syn::Stmt::Expr(syn::Expr::Reference(reference), None)] =
                method.block.stmts.as_slice()
            else {
                return None;
            };
            let syn::Expr::Array(array) = reference.expr.as_ref() else {
                return None;
            };
            array
                .elems
                .iter()
                .map(|elem| match elem {
                    syn::Expr::Lit(syn::ExprLit {
                        lit: syn::Lit::Str(text),
                        ..
                    }) => Some(text.value()),
                    _ => None,
                })
                .collect()
        })
    })
}

fn builder_build_fallible(file: &syn::File, type_name: &str) -> Result<bool, SourceLayoutError> {
    let methods = file
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Impl(item)
                if last_path_ident(&item.self_ty.to_token_stream().to_string())
                    .is_some_and(|name| name == format!("{type_name}Builder")) =>
            {
                Some(item.items.iter().filter_map(|member| match member {
                    syn::ImplItem::Fn(method) if method.sig.ident == "build" => Some(method),
                    _ => None,
                }))
            }
            _ => None,
        })
        .flatten()
        .collect::<Vec<_>>();
    match methods.as_slice() {
        [method] => Ok(match &method.sig.output {
            syn::ReturnType::Type(_, output) => match output.as_ref() {
                Type::Path(path) => path
                    .path
                    .segments
                    .last()
                    .is_some_and(|segment| segment.ident == "Result"),
                _ => false,
            },
            syn::ReturnType::Default => false,
        }),
        [] => Ok(false),
        _ => Err(SourceLayoutError::Ambiguous(format!(
            "build method for {type_name}Builder"
        ))),
    }
}

fn source_fields(
    declaration: &Declaration,
    expected_members: &[crate::model::FieldModel],
) -> Result<Vec<FieldStorageLayout>, SourceLayoutError> {
    let StorageItem::Struct(item) = &declaration.item else {
        return Err(SourceLayoutError::Unsupported(format!(
            "expected structure {}, found enum",
            declaration.name()
        )));
    };
    let syn::Fields::Named(fields) = &item.fields else {
        return Err(SourceLayoutError::Unsupported(format!(
            "non-struct-like storage {}",
            declaration.name()
        )));
    };
    let layouts = fields
        .named
        .iter()
        .map(|field| source_field(field, declaration, expected_members))
        .collect::<Result<Vec<_>, _>>()?;
    validate_expected_members(&layouts, expected_members, &declaration.name())?;
    Ok(layouts)
}

fn source_field(
    field: &syn::Field,
    declaration: &Declaration,
    expected_members: &[crate::model::FieldModel],
) -> Result<FieldStorageLayout, SourceLayoutError> {
    let rust_name = field
        .ident
        .as_ref()
        .map(ToString::to_string)
        .ok_or_else(|| SourceLayoutError::Unsupported("unnamed SDK field".to_owned()))?;
    // SDK-private storage (`_request_id`) sits beside the public member field; only public fields
    // carry Smithy members.
    let public = matches!(field.vis, syn::Visibility::Public(_));
    let matching = expected_members
        .iter()
        .filter(|member| public && member_matches(member, &rust_name))
        .collect::<Vec<_>>();
    let expected = match matching.as_slice() {
        [] => None,
        [member] => Some(*member),
        _ => {
            return Err(SourceLayoutError::Ambiguous(format!(
                "SDK field name for {}",
                declaration.name()
            )));
        }
    };
    let smithy_name = match expected {
        Some(member) => member.name.clone(),
        None => rust_name.trim_start_matches("r#").to_owned(),
    };
    let sdk_name = expected
        .map(|member| {
            resolve_setter(
                member,
                &rust_name,
                &declaration.builder_methods,
                &declaration.name(),
            )
        })
        .transpose()?;
    let deprecated = has_deprecated_attribute(&field.attrs);
    let setter_deprecated = sdk_name.as_ref().is_some_and(|name| {
        declaration
            .deprecated_builder_methods
            .contains(&format!("set_{name}"))
    });
    Ok(FieldStorageLayout {
        smithy_name,
        field_name: rust_name,
        is_optional: outer_container(&field.ty, &declaration.aliases, "Option"),
        storage_type: field.ty.to_token_stream().to_string(),
        sdk_name,
        union_variant: None,
        setter_deprecated,
        union_payload_type: None,
        deprecated,
    })
}

fn source_variants(
    declaration: &Declaration,
    expected_members: &[crate::model::FieldModel],
) -> Result<Vec<UnionVariantLayout>, SourceLayoutError> {
    let StorageItem::Enum(enumeration) = &declaration.item else {
        return Ok(Vec::new());
    };
    let variants = enumeration
        .variants
        .iter()
        .map(|variant| {
            let rust_name = variant.ident.to_string();
            let matching = expected_members
                .iter()
                .filter(|member| {
                    variant_matches(&member.name, member.sdk_name.as_deref(), &rust_name)
                })
                .collect::<Vec<_>>();
            let expected = match matching.as_slice() {
                [] => None,
                [member] => Some(*member),
                _ => {
                    return Err(SourceLayoutError::Ambiguous(format!(
                        "union member name for {}",
                        declaration.name()
                    )));
                }
            };
            let payload_type = match &variant.fields {
                syn::Fields::Unit => None,
                syn::Fields::Unnamed(fields) if fields.unnamed.len() == 1 => fields
                    .unnamed
                    .first()
                    .map(|field| field.ty.to_token_stream().to_string()),
                syn::Fields::Named(fields) if fields.named.len() == 1 => fields
                    .named
                    .first()
                    .map(|field| field.ty.to_token_stream().to_string()),
                _ => {
                    return Err(SourceLayoutError::Unsupported(format!(
                        "union variant {rust_name} in {}",
                        declaration.name()
                    )));
                }
            };
            let smithy_name = match expected {
                Some(member) => member.name.clone(),
                None => rust_name.clone(),
            };
            Ok(UnionVariantLayout {
                smithy_name,
                rust_name,
                payload_type,
                deprecated: has_deprecated_attribute(&variant.attrs),
            })
        })
        .collect::<Result<Vec<_>, SourceLayoutError>>()?;
    validate_variant_members(&variants, expected_members, &declaration.name())?;
    Ok(variants)
}

/// Maps each expected Smithy enum value to the SDK variant spelled from it, in Smithy order.
/// The pinned SDK may carry variants an older model snapshot lacks, so extra variants are allowed.
fn source_enum_values(
    declaration: &Declaration,
    expected_values: &[String],
) -> Result<Vec<String>, SourceLayoutError> {
    if expected_values.is_empty() {
        return Ok(Vec::new());
    }
    if let StorageItem::StringEnum { values, .. } = &declaration.item {
        return expected_values
            .iter()
            .map(|expected| {
                values
                    .contains(expected)
                    .then(|| expected.clone())
                    .ok_or_else(|| {
                        SourceLayoutError::Missing(format!(
                            "SDK value for {expected} in {}",
                            declaration.name()
                        ))
                    })
            })
            .collect();
    }
    let StorageItem::Enum(enumeration) = &declaration.item else {
        return Err(SourceLayoutError::Missing(format!(
            "enum declaration {} at {}",
            declaration.name(),
            declaration.path.display()
        )));
    };
    expected_values
        .iter()
        .map(|expected| {
            enum_variant_for(
                enumeration
                    .variants
                    .iter()
                    .filter(|variant| variant.ident != "Unknown")
                    .map(|variant| variant.ident.to_string()),
                expected,
            )
            .ok_or_else(|| {
                SourceLayoutError::Missing(format!(
                    "SDK variant for {expected} in {}",
                    declaration.name()
                ))
            })
        })
        .collect()
}

/// The SDK variant spelled from one Smithy enum value, or `None` when none or several match.
/// An exact spelling wins; the SDK's reserved-word escape (`SELF` -> `SelfValue`) is the fallback.
pub(super) fn enum_variant_for(
    idents: impl Iterator<Item = String> + Clone,
    value: &str,
) -> Option<String> {
    let key = compact_name(value);
    let exact = idents
        .clone()
        .filter(|ident| compact_name(ident) == key)
        .collect::<Vec<_>>();
    let candidates = if exact.is_empty() {
        let escaped = format!("{key}value");
        idents
            .filter(|ident| compact_name(ident) == escaped)
            .collect::<Vec<_>>()
    } else {
        exact
    };
    match candidates.as_slice() {
        [ident] => Some(ident.clone()),
        _ => None,
    }
}

fn validate_expected_members(
    found: &[FieldStorageLayout],
    expected: &[crate::model::FieldModel],
    owner: &str,
) -> Result<(), SourceLayoutError> {
    expected.iter().try_for_each(|member| {
        let matched = found
            .iter()
            .filter(|field| field.smithy_name == member.name)
            .count();
        match matched {
            1 => Ok(()),
            0 => Err(SourceLayoutError::Missing(format!(
                "field {} on {owner}",
                member.name
            ))),
            _ => Err(SourceLayoutError::Ambiguous(format!(
                "field {} on {owner}",
                member.name
            ))),
        }
    })
}

fn validate_variant_members(
    found: &[UnionVariantLayout],
    expected: &[crate::model::FieldModel],
    owner: &str,
) -> Result<(), SourceLayoutError> {
    expected.iter().try_for_each(|member| {
        let matched = found
            .iter()
            .filter(|variant| {
                variant_matches(&member.name, member.sdk_name.as_deref(), &variant.rust_name)
            })
            .count();
        match matched {
            1 => Ok(()),
            0 => Err(SourceLayoutError::Missing(format!(
                "union variant {} on {owner}",
                member.name
            ))),
            _ => Err(SourceLayoutError::Ambiguous(format!(
                "union variant {} on {owner}",
                member.name
            ))),
        }
    })
}

/// Whether an SDK field spells this member. smithy-rs renames a member named `build` to
/// `build_value`, because the generated builder already has a `build()` method.
fn member_matches(member: &crate::model::FieldModel, rust_name: &str) -> bool {
    let field = compact_name(rust_name);
    let name = compact_name(&member.name);
    let escaped = if name == "build" {
        "buildvalue".to_owned()
    } else {
        name
    };
    escaped == field
        || member
            .sdk_name
            .as_deref()
            .is_some_and(|sdk_name| compact_name(sdk_name) == field)
}

/// Identifier key that ignores case, separators (`_`, `::`), and raw-identifier prefixes. The SDK
/// spells acronym plurals and Smithy enum values differently from the model
/// (`providerARNs` -> `provider_arns`, `AWS::S3::Bucket` -> `AwsS3Bucket`).
fn compact_name(value: &str) -> String {
    value
        .trim_start_matches("r#")
        .chars()
        .filter(|character| character.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}
fn resolve_setter(
    member: &crate::model::FieldModel,
    rust_name: &str,
    methods: &BTreeSet<String>,
    owner: &str,
) -> Result<String, SourceLayoutError> {
    let mut candidates = BTreeSet::new();
    if let Some(suffix) = member.sdk_name.as_deref() {
        candidates.insert(suffix.to_owned());
    }
    candidates.insert(rust_name.trim_start_matches("r#").to_owned());
    candidates.insert(snake_case(&member.name));
    candidates.insert(crate::sdk_names::sdk_member_name(&member.name));
    let verified = candidates
        .into_iter()
        .filter(|suffix| methods.contains(&format!("set_{suffix}")))
        .collect::<Vec<_>>();
    match verified.as_slice() {
        [suffix] => Ok(suffix.clone()),
        [] => Err(SourceLayoutError::Missing(format!(
            "SDK builder setter for {} on {owner}",
            member.name
        ))),
        _ => Err(SourceLayoutError::Ambiguous(format!(
            "SDK builder setter for {} on {owner}",
            member.name
        ))),
    }
}

fn variant_matches(smithy_name: &str, sdk_name: Option<&str>, rust_name: &str) -> bool {
    let rust_name = rust_name.trim_start_matches("r#");
    sdk_name == Some(rust_name) || snake_case(smithy_name) == snake_case(rust_name)
}

fn backing_module(
    module: &syn::File,
    type_name: &str,
    module_path: &Path,
) -> Result<String, SourceLayoutError> {
    let mut matches = Vec::new();
    for item in &module.items {
        if let Item::Use(item_use) = item {
            let mut entries = Vec::new();
            flatten_use(&item_use.tree, String::new(), &mut entries);
            matches.extend(entries.into_iter().filter_map(|(target, alias)| {
                let name = alias.or_else(|| target.rsplit("::").next().map(str::to_owned));
                let module = operation_use_module(&target);
                (name.as_deref() == Some(type_name))
                    .then_some(module)
                    .flatten()
            }));
        }
    }
    matches.sort();
    matches.dedup();
    match matches.as_slice() {
        [module] => Ok(module.clone()),
        [] => Err(SourceLayoutError::Missing(format!(
            "backing module for {type_name} in {}",
            module_path.display()
        ))),
        _ => Err(SourceLayoutError::Ambiguous(format!(
            "backing module for {type_name} in {}",
            module_path.display()
        ))),
    }
}

fn flatten_use(tree: &syn::UseTree, prefix: String, entries: &mut Vec<(String, Option<String>)>) {
    let mut pending = vec![(tree, prefix)];
    while let Some((tree, prefix)) = pending.pop() {
        match tree {
            syn::UseTree::Path(path) => {
                let mut next = prefix;
                next.push_str(&path.ident.to_string());
                next.push_str("::");
                pending.push((&path.tree, next));
            }
            syn::UseTree::Name(name) => {
                let mut target = prefix;
                target.push_str(&name.ident.to_string());
                entries.push((target, None));
            }
            syn::UseTree::Rename(rename) => {
                let mut target = prefix;
                target.push_str(&rename.ident.to_string());
                entries.push((target, Some(rename.rename.to_string())));
            }
            syn::UseTree::Group(group) => {
                pending.extend(group.items.iter().map(|item| (item, prefix.clone())))
            }
            syn::UseTree::Glob(_) => {}
        }
    }
}

fn operation_use_module(target: &str) -> Option<String> {
    let tokens = target.split("::").collect::<Vec<_>>();
    let operation_index = tokens.iter().position(|token| *token == "operation")?;
    let module_index = operation_index.checked_add(2)?;
    tokens.get(module_index).map(|part| (*part).to_owned())
}

fn type_use_target(target: &str) -> Option<(PathBuf, String)> {
    let tokens = target.split("::").collect::<Vec<_>>();
    let types_index = tokens.iter().position(|token| *token == "types")?;
    let module_index = types_index.checked_add(1)?;
    let module = tokens.get(module_index)?;
    let ident = tokens.last()?;
    Some((PathBuf::from(module), (*ident).to_owned()))
}

fn last_path_ident(value: &str) -> Option<String> {
    value
        .split("::")
        .filter(|part| !part.is_empty())
        .last()
        .map(|part| part.trim_start_matches("r#").to_owned())
}

fn outer_container(ty: &Type, aliases: &BTreeMap<String, Type>, wanted: &str) -> bool {
    let mut current = ty;
    let mut visited = BTreeSet::new();
    loop {
        let Type::Path(path) = current else {
            return false;
        };
        let Some(segment) = path.path.segments.last() else {
            return false;
        };
        let name = segment.ident.to_string();
        if name == wanted {
            return true;
        }
        if !visited.insert(name.clone()) {
            return false;
        }
        let Some(alias) = aliases.get(&name) else {
            return false;
        };
        current = alias;
    }
}

#[cfg(test)]
#[path = "source_layout_tests.rs"]
mod tests;
