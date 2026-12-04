use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn response_member() -> crate::model::FieldModel {
    crate::model::FieldModel {
        id: 1,
        name: "analyzer".to_owned(),
        json_name: None,
        xml_name: None,
        http_payload: false,
        sdk_name: None,
        sdk_field_name: "analyzer".to_owned(),
        sdk_field_optional: false,
        sdk_storage_type: "String".to_owned(),
        sdk_variant_name: None,
        sdk_variant_payload_type: None,
        shape: crate::model::ShapeRef {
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

fn public_response() -> Result<Declaration, syn::Error> {
    Ok(Declaration {
        path: PathBuf::from("fixture.rs"),
        item: StorageItem::Struct(syn::parse_str(
            "pub struct GetAnalyzerResponse { pub analyzer: String }",
        )?),
        aliases: BTreeMap::new(),
        builder_methods: BTreeSet::new(),
        deprecated_builder_methods: BTreeSet::new(),
        build_fallible: false,
        deprecated: false,
    })
}

#[test]
fn shared_operation_root_resolves_nested_public_type_but_keeps_root_storage() -> TestResult {
    let operation = SdkOperation {
        method: "get_analyzer".to_owned(),
        module: "get_analyzer".to_owned(),
        input_type: "GetAnalyzerInput".to_owned(),
        output_type: "GetAnalyzerOutput".to_owned(),
        deprecated: false,
    };
    let roots = [OperationRoots {
        operation: &operation,
        input_shape: "Unit".to_owned(),
        output_shape: "GetAnalyzerResponse".to_owned(),
    }];
    let root_bindings = root_index(&roots);
    let shape = ShapeModel {
        name: "GetAnalyzerResponse".to_owned(),
        kind: "structure".to_owned(),
        sdk_type: "aws_sdk_accessanalyzer::types::GetAnalyzerResponse".to_owned(),
        members: vec![response_member()],
        member: None,
        key: None,
        value: None,
        streaming: false,
        enum_values: Vec::new(),
        build_fallible: false,
        deprecated: false,
    };
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sdk/aws-sdk-accessanalyzer");
    let mut parser = SourceParser {
        root: &root,
        types_index: Some(BTreeMap::new()),
        public_declarations: Some(vec![("GetAnalyzerResponse".to_owned(), public_response()?)]),
        cache: BTreeMap::new(),
    };
    let (_, nested_type) = parser.resolve_shape(&shape, &root_bindings, true)?;
    assert_eq!(
        nested_type,
        "aws_sdk_accessanalyzer::types::GetAnalyzerResponse"
    );
    let operation_output = parser.operation_declaration("get_analyzer", "GetAnalyzerOutput")?;
    let output_fields = source_fields(&operation_output, &shape.members)?;
    assert!(
        output_fields
            .iter()
            .find(|field| field.field_name == "analyzer")
            .is_some_and(|field| field.is_optional)
    );
    Ok(())
}
