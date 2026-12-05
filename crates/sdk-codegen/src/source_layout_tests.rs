use super::*;
use crate::sdk_names::pascal_case;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Pinned excerpt of `aws-sdk-accessanalyzer` 1.132.0 holding the `GetAnalyzer` operation.
fn accessanalyzer_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sdk/aws-sdk-accessanalyzer")
}

fn declaration(source: &str, name: &str) -> Result<Declaration, Box<dyn std::error::Error>> {
    let file = syn::parse_file(source)?;
    let item = file
        .items
        .iter()
        .find_map(|item| match item {
            Item::Struct(item) if item.ident == name => Some(StorageItem::Struct(item.clone())),
            Item::Enum(item) if item.ident == name => Some(StorageItem::Enum(item.clone())),
            _ => None,
        })
        .ok_or_else(|| std::io::Error::other("named declaration does not exist"))?;
    let aliases = file
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Type(alias) => Some((alias.ident.to_string(), (*alias.ty).clone())),
            _ => None,
        })
        .collect();
    let (builder_methods, deprecated_builder_methods) = builder_methods(&file, name);
    let deprecated = declaration_is_deprecated(&file, name);
    Ok(Declaration {
        path: PathBuf::from("fixture.rs"),
        item,
        aliases,
        builder_methods,
        deprecated_builder_methods,
        build_fallible: builder_build_fallible(&file, name)?,
        deprecated,
    })
}

fn field<'a>(
    fields: &'a [FieldStorageLayout],
    name: &str,
) -> Result<&'a FieldStorageLayout, Box<dyn std::error::Error>> {
    fields
        .iter()
        .find(|field| field.field_name == name)
        .ok_or_else(|| std::io::Error::other("fixture field does not exist").into())
}

fn member(name: &str) -> crate::model::FieldModel {
    crate::model::FieldModel {
        id: 0,
        name: name.to_owned(),
        json_name: None,
        xml_name: None,
        http_payload: false,
        sdk_name: None,
        sdk_field_name: String::new(),
        sdk_field_optional: false,
        sdk_storage_type: String::new(),
        sdk_variant_name: None,
        sdk_variant_payload_type: None,
        shape: crate::model::ShapeRef {
            name: String::new(),
            kind: String::new(),
            sdk_type: String::new(),
            streaming: false,
        },
        required: false,
        deprecated: false,
        setter_deprecated: false,
    }
}

fn shape(name: &str, sdk_type: &str, members: Vec<crate::model::FieldModel>) -> ShapeModel {
    ShapeModel {
        name: name.to_owned(),
        kind: "structure".to_owned(),
        sdk_type: sdk_type.to_owned(),
        members,
        member: None,
        key: None,
        value: None,
        streaming: false,
        enum_values: Vec::new(),
        build_fallible: false,
        deprecated: false,
    }
}

fn get_analyzer() -> SdkOperation {
    SdkOperation {
        method: "get_analyzer".to_owned(),
        module: "get_analyzer".to_owned(),
        input_type: "GetAnalyzerInput".to_owned(),
        output_type: "GetAnalyzerOutput".to_owned(),
        deprecated: false,
    }
}

#[test]
fn smithy_response_identity_binds_exact_operation_output_declaration() -> TestResult {
    let operation = get_analyzer();
    let shapes = [
        shape(
            "GetAnalyzerRequest",
            "aws_sdk_accessanalyzer::types::GetAnalyzerRequest",
            vec![member("analyzerName")],
        ),
        shape(
            "GetAnalyzerResponse",
            "aws_sdk_accessanalyzer::types::GetAnalyzerResponse",
            vec![member("analyzer")],
        ),
    ];
    let layout = inspect(
        &accessanalyzer_root(),
        &[OperationRoots {
            operation: &operation,
            input_shape: "GetAnalyzerRequest".to_owned(),
            output_shape: "GetAnalyzerResponse".to_owned(),
        }],
        &shapes,
    )?;
    assert_eq!(
        layout
            .shapes
            .get("GetAnalyzerResponse")
            .map(|shape| shape.sdk_type.as_str()),
        Some("aws_sdk_accessanalyzer::operation::get_analyzer::GetAnalyzerOutput")
    );
    let layout_op = layout
        .operations
        .get("get_analyzer")
        .ok_or_else(|| std::io::Error::other("get_analyzer operation is not indexed"))?;
    let analyzer = field(&layout_op.output, "analyzer")?;
    assert!(analyzer.is_optional);
    assert_eq!(analyzer.smithy_name, "analyzer");
    let request_id = field(&layout_op.output, "_request_id")?;
    assert!(request_id.is_optional);
    assert_eq!(request_id.sdk_name, None);
    let input_name = field(&layout_op.input, "analyzer_name")?;
    assert_eq!(input_name.smithy_name, "analyzerName");
    Ok(())
}

#[test]
fn smithy_member_absent_from_bound_sdk_declaration_fails_instead_of_guessing() -> TestResult {
    let operation = get_analyzer();
    let shapes = [
        shape(
            "GetAnalyzerRequest",
            "aws_sdk_accessanalyzer::types::GetAnalyzerRequest",
            vec![member("analyzerName")],
        ),
        shape(
            "GetAnalyzerResponse",
            "aws_sdk_accessanalyzer::types::GetAnalyzerResponse",
            vec![member("analyzer"), member("noSuchMember")],
        ),
    ];
    let error = inspect(
        &accessanalyzer_root(),
        &[OperationRoots {
            operation: &operation,
            input_shape: "GetAnalyzerRequest".to_owned(),
            output_shape: "GetAnalyzerResponse".to_owned(),
        }],
        &shapes,
    );
    assert!(
        matches!(&error, Err(SourceLayoutError::Missing(detail)) if detail.contains("noSuchMember")),
        "expected a Missing error naming noSuchMember, got {error:?}"
    );
    Ok(())
}

#[test]
fn operation_root_shape_missing_from_catalog_is_reported_by_name() -> TestResult {
    let operation = get_analyzer();
    let shapes = [shape(
        "GetAnalyzerRequest",
        "aws_sdk_accessanalyzer::types::GetAnalyzerRequest",
        vec![member("analyzerName")],
    )];
    let error = inspect(
        &accessanalyzer_root(),
        &[OperationRoots {
            operation: &operation,
            input_shape: "GetAnalyzerRequest".to_owned(),
            output_shape: "GetAnalyzerResponse".to_owned(),
        }],
        &shapes,
    );
    assert!(
        matches!(&error, Err(SourceLayoutError::Missing(detail)) if detail.contains("GetAnalyzerResponse")),
        "expected a Missing error naming GetAnalyzerResponse, got {error:?}"
    );
    Ok(())
}

#[test]
fn one_smithy_shape_shared_by_distinct_declarations_keeps_every_binding() {
    let get = get_analyzer();
    let other = SdkOperation {
        method: "other".to_owned(),
        module: "other".to_owned(),
        input_type: "OtherInput".to_owned(),
        output_type: "OtherOutput".to_owned(),
        deprecated: false,
    };
    let roots = [
        OperationRoots {
            operation: &get,
            input_shape: "SharedShape".to_owned(),
            output_shape: "GetAnalyzerResponse".to_owned(),
        },
        OperationRoots {
            operation: &other,
            input_shape: "SharedShape".to_owned(),
            output_shape: "Unit".to_owned(),
        },
    ];
    let index = root_index(&roots);
    let bindings = index.get("SharedShape").map(BTreeSet::len);
    assert_eq!(bindings, Some(2));
    assert!(!index.contains_key("Unit"));
}

#[test]
fn option_alias_and_getter_default_do_not_change_backing_storage() -> TestResult {
    let source = r#"
        type MaybeBuckets = ::std::option::Option<::std::vec::Vec<crate::types::Bucket>>;
        pub struct ListBucketsOutput {
            pub buckets: MaybeBuckets,
            pub owner: crate::types::Owner,
        }
        impl ListBucketsOutput {
            pub fn buckets(&self) -> &[crate::types::Bucket] {
                match self.buckets.as_deref() {
                    Some(buckets) => buckets,
                    None => &[],
                }
            }
        }
    "#;
    let declaration = declaration(source, "ListBucketsOutput")?;
    let fields = source_fields(&declaration, &[])?;
    let buckets = field(&fields, "buckets")?;
    assert!(buckets.is_optional);
    assert_eq!(buckets.storage_type, "MaybeBuckets");
    assert!(!field(&fields, "owner")?.is_optional);
    Ok(())
}

#[test]
fn required_smithy_member_with_optional_sdk_storage_stays_optional() -> TestResult {
    let source = r#"
        pub struct CreateLaunchTemplateInput {
            pub launch_template_name: ::std::option::Option<::std::string::String>,
        }
    "#;
    let mut declaration = declaration(source, "CreateLaunchTemplateInput")?;
    declaration
        .builder_methods
        .insert("set_launch_template_name".to_owned());
    let mut required = member("launchTemplateName");
    required.required = true;
    let fields = source_fields(&declaration, &[required])?;
    let name = field(&fields, "launch_template_name")?;
    assert!(name.is_optional);
    assert!(name.storage_type.contains("Option"));
    Ok(())
}

#[test]
fn keyword_field_and_boxed_union_payload_are_preserved() -> TestResult {
    let source = r#"
        pub struct KeywordShape { pub r#type: ::std::boxed::Box<crate::types::Type>, }
        pub enum Event { Empty, Records(::std::boxed::Box<::std::vec::Vec<crate::types::Record>>) }
    "#;
    let struct_decl = declaration(source, "KeywordShape")?;
    let fields = source_fields(&struct_decl, &[])?;
    let field = field(&fields, "r#type")?;
    assert!(field.storage_type.contains("Box"));
    let union = declaration(source, "Event")?;
    let variants = source_variants(&union, &[])?;
    assert_eq!(variants.len(), 2);
    assert_eq!(variants[0].payload_type, None);
    assert!(
        variants[1]
            .payload_type
            .as_deref()
            .is_some_and(|payload| payload.contains("Box"))
    );
    Ok(())
}

#[test]
fn event_stream_union_keeps_unknown_without_payload() -> TestResult {
    let source = r#"
        pub enum SelectObjectContentEventStream {
            Records(crate::types::RecordsEvent),
            Unknown,
        }
    "#;
    let union = declaration(source, "SelectObjectContentEventStream")?;
    let variants = source_variants(&union, &[])?;
    assert!(
        variants
            .iter()
            .any(|variant| variant.rust_name == "Unknown" && variant.payload_type.is_none())
    );
    assert!(variants.iter().any(|variant| {
        variant.rust_name == "Records"
            && variant
                .payload_type
                .as_deref()
                .is_some_and(|payload| payload.contains("RecordsEvent"))
    }));
    Ok(())
}

#[test]
fn builder_build_signature_is_recorded_as_fallible() -> TestResult {
    let direct = declaration(
        "struct Direct; struct DirectBuilder; impl DirectBuilder { fn build(self) -> Direct { Direct } }",
        "Direct",
    )?;
    let fallible = declaration(
        "struct Fallible; struct FallibleBuilder; impl FallibleBuilder { fn build(self) -> Result<Fallible, BuildError> { Ok(Fallible) } }",
        "Fallible",
    )?;
    assert!(!direct.build_fallible);
    assert!(fallible.build_fallible);
    Ok(())
}

#[test]
fn sdk_deprecation_attributes_are_recorded_on_shapes_and_members() -> TestResult {
    let declaration = declaration(
        "#[deprecated] struct Legacy { #[deprecated] pub name: String, pub alias: String }
         struct LegacyBuilder;
         impl LegacyBuilder {
             fn set_name(self, _: Option<String>) -> Self { self }
             #[deprecated] fn set_alias(self, _: Option<String>) -> Self { self }
             fn build(self) -> Legacy {
                 Legacy { name: String::new(), alias: String::new() }
             }
         }",
        "Legacy",
    )?;
    let fields = source_fields(&declaration, &[member("name"), member("alias")])?;
    assert!(declaration.deprecated);
    assert!(field(&fields, "name")?.deprecated);
    assert!(!field(&fields, "name")?.setter_deprecated);
    assert!(!field(&fields, "alias")?.deprecated);
    assert!(field(&fields, "alias")?.setter_deprecated);
    Ok(())
}

#[test]
fn case_conversions_preserve_word_boundaries() {
    assert_eq!(snake_case("NextToken"), "next_token");
    assert_eq!(snake_case("HTTPHeaders"), "http_headers");
    assert_eq!(pascal_case("next_token"), "NextToken");
}
