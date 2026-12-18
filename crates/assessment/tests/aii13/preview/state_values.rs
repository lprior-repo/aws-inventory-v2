use super::terraform_state;
use inventory_assessment::iac::declared_config::{
    DeclaredConfigError, DeclaredConfigPreview, DeclaredConfigPreviewError,
    DeclaredConfigPreviewInput, DeclaredConfigSource, DeclaredPropertyValue, DeclaredValue,
    RawValue, UnknownReason, normalize_declared_configuration_for_source,
    preview_declared_configurations,
};
use serde_json::json;
use std::error::Error;

fn terraform_state_with_number(number: &str) -> Vec<u8> {
    format!(
        r#"{{"version":4,"serial":7,"lineage":"L","resources":[{{"mode":"managed","type":"aws_s3_bucket","name":"bucket","provider":"hashicorp/aws","instances":[{{"index_key":0,"schema_version":0,"id":"bucket-1","attributes":{{"value":{number},"zero":0.0,"nullable":null}}}}]}}]}}"#
    )
    .into_bytes()
}

const STATE_UNKNOWN: DeclaredPropertyValue<'static> =
    DeclaredPropertyValue::Unknown(&UnknownReason::UnsupportedExpression);
#[test]
fn iac_i13_explicit_raw_state_sources_preserve_known_null_and_absent()
-> Result<(), DeclaredConfigError> {
    for source in [
        DeclaredConfigSource::Terraform,
        DeclaredConfigSource::OpenTofu,
    ] {
        let configuration = normalize_declared_configuration_for_source(
            source,
            "aws_s3_bucket",
            std::collections::BTreeMap::from([
                (String::from("enabled"), RawValue::boolean(true)),
                (String::from("nullable"), RawValue::null()),
            ]),
        )?;
        assert_eq!(
            configuration.property("enabled"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)))
        );
        assert_eq!(
            configuration.property("nullable"),
            Ok(DeclaredPropertyValue::ExplicitNull)
        );
        assert_eq!(
            configuration.property("omitted"),
            Ok(DeclaredPropertyValue::Absent)
        );
    }
    Ok(())
}

#[test]
fn iac_i13_state_numbers_null_and_numeric_text_remain_unknown_for_both_callers()
-> Result<(), Box<dyn Error>> {
    let sources: [fn(&[u8]) -> Result<Box<[DeclaredConfigPreview]>, DeclaredConfigPreviewError>;
        2] = [
        |bytes| preview_declared_configurations(DeclaredConfigPreviewInput::Terraform(bytes)),
        |bytes| preview_declared_configurations(DeclaredConfigPreviewInput::OpenTofu(bytes)),
    ];
    let numeric_states = [
        "0.5",
        "0.125",
        "2.5e1",
        "1e-400",
        "0.1",
        "18446744073709551617",
        "9007199254740993.0",
        "1e400",
    ]
    .map(terraform_state_with_number);
    let numeric_text = terraform_state(
        json!({ "value": "1e-400", "zero": 0, "nullable": null }),
        json!([]),
    )?;
    let oversized = terraform_state(json!({ "nested": [[[[[[[[true]]]]]]]] }), json!([]))?;

    for source in sources {
        for bytes in numeric_states
            .iter()
            .map(Vec::as_slice)
            .chain([numeric_text.as_slice()])
        {
            let previews = source(bytes)?;
            let [preview] = previews.as_ref() else {
                return Err("expected exactly one numeric state preview".into());
            };
            let configuration = preview.configuration();
            for property in ["value", "zero", "nullable"] {
                assert_eq!(
                    configuration.property(property),
                    Ok(STATE_UNKNOWN),
                    "{property}"
                );
            }
            assert_eq!(
                configuration.property("omitted"),
                Ok(STATE_UNKNOWN)
            );
        }

        let previews = source(&oversized)?;
        let [preview] = previews.as_ref() else {
            return Err("expected one nested state preview".into());
        };
        assert_eq!(
            preview.configuration().property("nested"),
            Ok(STATE_UNKNOWN)
        );
    }
    Ok(())
}
