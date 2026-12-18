use super::decision::{self, InstanceSelector};
use super::{
    DeposedKey, TfCapturedState, TfInstanceKey, TfMode, TfResource, TfResourceLookup, TfState,
    TfStateError, addresses_unique, assemble_resource, parse_tf_state,
};
use crate::iac::terraform_coverage::{
    CoverageFailure, StateFileEvidence, TerraformCoverage, classify_state_source,
};

macro_rules! managed_bucket_state {
    ($instances:literal $(, $resource_field:literal)?) => {
        concat!(
            r#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"hashicorp/aws","#,
            $($resource_field, ",",)?
            r#""instances":["#,
            $instances,
            "]}]}"
        )
        .as_bytes()
    };
}

const MANAGED_BUCKET_CAPTURE: &[u8] =
    managed_bucket_state!(r#"{"index_key":0,"schema_version":0,"attributes":{"name":"bucket"}}"#);
const EMPTY_MODULE_BUCKET_CAPTURE: &[u8] = managed_bucket_state!(
    r#"{"index_key":0,"schema_version":0,"attributes":{"name":"bucket"}}"#,
    r#""module":"""#
);
const ROOT_REDACTED_BUCKET_CAPTURE: &[u8] =
    managed_bucket_state!(r#"{"id":"secret-id","sensitive_attributes":[[]]}"#);
const MALFORMED_CAPTURE: &[u8] = b"not json";
const UNSUPPORTED_CAPTURE: &[u8] = br#"{"version":99,"serial":1,"lineage":"L","resources":[]}"#;

#[kani::proof]
#[kani::unwind(512)]
fn production_constructor_symbolically_admits_complete_resource_identity() {
    let mode_code: u8 = kani::any();
    let case: u8 = kani::any();
    let index: u8 = kani::any();
    let (resource_type, name, provider, module, key, id) = match case {
        0 => (
            "aws_bucket",
            "bucket",
            "hashicorp/aws",
            None,
            InstanceSelector::Index(u64::from(index)),
            Some("bucket-id"),
        ),
        1 => (
            "aws_bucket",
            "bucket",
            "hashicorp/aws",
            Some("module.network[0]"),
            InstanceSelector::Key("west"),
            Some("bucket-id"),
        ),
        3 => (
            "aws_bucket",
            "",
            "hashicorp/aws",
            None,
            InstanceSelector::None,
            Some("bucket-id"),
        ),
        4 => (
            "aws_bucket",
            "bucket",
            "provider[",
            None,
            InstanceSelector::None,
            Some("bucket-id"),
        ),
        5 => (
            "aws_bucket",
            "bucket",
            "hashicorp/aws",
            Some("module.network["),
            InstanceSelector::None,
            Some("bucket-id"),
        ),
        6 => (
            "aws_bucket",
            "bucket",
            "hashicorp/aws",
            None,
            InstanceSelector::None,
            Some("bad\nid"),
        ),
        _ => (
            "bad.type",
            "bucket",
            "hashicorp/aws",
            None,
            InstanceSelector::None,
            Some("bucket-id"),
        ),
    };
    let parsed = assemble_resource(mode_code, resource_type, name, provider, module, key, id);
    let mode_valid = mode_code == 1 || mode_code == 2;
    let fields_valid = case == 0 || case == 1;
    if !mode_valid || !fields_valid {
        let rejected = parsed == Err(TfStateError::InvalidIdentity);
        kani::cover!(
            rejected && mode_code == 0 && case == 0,
            "invalid mode rejected"
        );
        kani::cover!(
            rejected && mode_code == 1 && case == 2,
            "invalid type rejected"
        );
        kani::cover!(
            rejected && mode_code == 1 && case == 3,
            "empty name rejected"
        );
        kani::cover!(
            rejected && mode_code == 1 && case == 4,
            "malformed provider rejected"
        );
        kani::cover!(
            rejected && mode_code == 1 && case == 5,
            "malformed module rejected"
        );
        kani::cover!(
            rejected && mode_code == 1 && case == 6,
            "malformed id rejected"
        );
        kani::cover!(
            rejected && mode_code == 1 && case > 6,
            "fallback malformed type rejected"
        );
        assert!(rejected);
    } else {
        let mode = if mode_code == 1 {
            TfMode::Managed
        } else {
            TfMode::DataSource
        };
        let mode_prefix = if mode_code == 1 { "" } else { "data." };
        let (address, instance_key) = if case == 0 {
            (
                format!("{mode_prefix}aws_bucket.bucket[{index}]"),
                Some(TfInstanceKey::Index(u64::from(index))),
            )
        } else {
            (
                format!("module.network[0].{mode_prefix}aws_bucket.bucket[\"west\"]"),
                Some(TfInstanceKey::Key("west".to_owned())),
            )
        };
        let expected = Ok(TfResource {
            address,
            provider: "hashicorp/aws".to_owned(),
            resource_type: "aws_bucket".to_owned(),
            mode,
            instance_key,
            id: Some("bucket-id".to_owned()),
            deposed: None,
        });
        let retained = parsed == expected;
        kani::cover!(
            retained && mode_code == 1 && case == 0,
            "managed indexed constructor admitted"
        );
        kani::cover!(
            retained && mode_code == 2 && case == 0,
            "data indexed constructor admitted"
        );
        kani::cover!(
            retained && mode_code == 1 && case == 1,
            "managed nested constructor admitted"
        );
        kani::cover!(
            retained && mode_code == 2 && case == 1,
            "data nested constructor admitted"
        );
        kani::cover!(
            retained && mode_code == 1 && case == 0 && index == 0,
            "zero instance index admitted"
        );
        kani::cover!(
            retained && mode_code == 1 && case == 0 && index == u8::MAX,
            "largest symbolic byte index admitted"
        );
        assert_eq!(parsed, expected);
    }
}

#[kani::proof]
#[kani::unwind(512)]
fn production_decoder_symbolically_admits_or_rejects_state_fields() {
    let version: u8 = kani::any();
    let mode_case: u8 = kani::any();
    let key_case: u8 = kani::any();
    let (mode, mode_valid) = match mode_case {
        0 => ("managed", true),
        1 => ("data", true),
        _ => ("invalid", false),
    };
    let key_json = match key_case {
        1 => "0",
        2 => r#""west""#,
        3 => "-1",
        4 => "true",
        _ => "null",
    };
    let bytes = format!(
        r#"{{"version":{version},"serial":7,"lineage":"L","resources":[{{"mode":"{mode}","type":"aws_bucket","name":"bucket","provider":"hashicorp/aws","instances":[{{"index_key":{key_json},"schema_version":0,"attributes":{{"id":"bucket-id"}}}}]}}]}}"#
    );
    let decoded = TfCapturedState::parse(bytes.as_bytes());
    if version != 4 {
        let expected = Err(TfStateError::UnsupportedVersion(u64::from(version)));
        kani::cover!(
            version == 3 && decoded == expected,
            "version three rejected"
        );
        kani::cover!(version == 5 && decoded == expected, "version five rejected");
        assert_eq!(decoded, expected);
    } else if !mode_valid {
        kani::cover!(
            decoded == Err(TfStateError::InvalidIdentity),
            "invalid resource mode rejected"
        );
        assert_eq!(decoded, Err(TfStateError::InvalidIdentity));
    } else if key_case == 3 {
        kani::cover!(
            decoded == Err(TfStateError::InvalidIdentity),
            "negative instance index rejected"
        );
        assert_eq!(decoded, Err(TfStateError::InvalidIdentity));
    } else if key_case == 4 {
        kani::cover!(
            decoded == Err(TfStateError::MalformedState),
            "boolean instance key rejected"
        );
        assert_eq!(decoded, Err(TfStateError::MalformedState));
    } else {
        let resource_mode = if mode_case == 0 {
            TfMode::Managed
        } else {
            TfMode::DataSource
        };
        let mode_prefix = if mode_case == 0 { "" } else { "data." };
        let (key_suffix, key) = match key_case {
            1 => ("[0]", Some(TfInstanceKey::Index(0))),
            2 => (r#"["west"]"#, Some(TfInstanceKey::Key("west".to_owned()))),
            _ => ("", None),
        };
        let expected = TfState {
            version: 4,
            serial: 7,
            lineage: "L".to_owned(),
            resources: vec![TfResource {
                address: format!("{mode_prefix}aws_bucket.bucket{key_suffix}"),
                provider: "hashicorp/aws".to_owned(),
                resource_type: "aws_bucket".to_owned(),
                mode: resource_mode,
                instance_key: key,
                id: Some("bucket-id".to_owned()),
                deposed: None,
            }]
            .into(),
        };
        let retained = decoded
            .as_ref()
            .is_ok_and(|capture| capture.state() == &expected);
        kani::cover!(retained && mode_case == 0, "managed state admitted");
        kani::cover!(retained && mode_case == 1, "data source state admitted");
        kani::cover!(retained && key_case == 0, "unkeyed resource admitted");
        kani::cover!(retained && key_case == 1, "indexed resource admitted");
        kani::cover!(retained && key_case == 2, "string-keyed resource admitted");
        kani::cover!(retained && key_case > 4, "unkeyed fallback admitted");
        assert!(retained);
    }
}

#[kani::proof]
#[kani::unwind(512)]
fn production_decoder_symbolically_admits_metadata_or_rejects_invalid_values() {
    let schema_case: u8 = kani::any();
    let status_case: u8 = kani::any();
    let schema_field = match schema_case {
        0 => "",
        1 => r#","schema_version":0"#,
        2 => r#","schema_version":-1"#,
        3 => r#","schema_version":"0""#,
        4 => r#","schema_version":true"#,
        _ => "",
    };
    let status_field = match status_case {
        0 => "",
        1 => r#","status":"""#,
        2 => r#","status":"tainted""#,
        3 => r#","status":"unknown""#,
        4 => r#","status":7"#,
        5 => r#","status":"ready""#,
        _ => "",
    };
    let bytes = format!(
        r#"{{"version":4,"serial":7,"lineage":"L","resources":[{{"mode":"managed","type":"aws_bucket","name":"bucket","provider":"hashicorp/aws","instances":[{{"index_key":0{schema_field}{status_field},"attributes":{{"id":"bucket-id"}}}}]}}]}}"#
    );
    let decoded = parse_tf_state(bytes.as_bytes());
    let schema_valid = !matches!(schema_case, 2..=4);
    kani::cover!(
        schema_case == 0 && decoded.is_ok(),
        "absent schema version admitted"
    );
    kani::cover!(
        schema_case == 1 && decoded.is_ok(),
        "unsigned schema version admitted"
    );
    kani::cover!(
        schema_case == 2 && decoded == Err(TfStateError::InvalidIdentity),
        "negative schema version rejected"
    );
    kani::cover!(
        schema_case == 3 && decoded == Err(TfStateError::MalformedState),
        "string schema version rejected"
    );
    kani::cover!(
        schema_case == 4 && decoded == Err(TfStateError::MalformedState),
        "boolean schema version rejected"
    );
    kani::cover!(
        status_case == 0 && decoded.is_ok(),
        "absent status admitted"
    );
    kani::cover!(
        status_case == 1 && decoded.is_ok(),
        "empty wire status admitted"
    );
    kani::cover!(
        schema_valid && status_case == 5 && decoded == Err(TfStateError::InvalidIdentity),
        "literal ready rejected"
    );
    kani::cover!(
        status_case == 2 && decoded.is_ok(),
        "tainted status admitted"
    );
    kani::cover!(
        schema_valid && status_case == 3 && decoded == Err(TfStateError::InvalidIdentity),
        "unknown status rejected"
    );
    kani::cover!(
        schema_valid && status_case == 4 && decoded == Err(TfStateError::MalformedState),
        "numeric status rejected"
    );
    let expected_error = match schema_case {
        2 => Some(TfStateError::InvalidIdentity),
        3 | 4 => Some(TfStateError::MalformedState),
        _ => match status_case {
            3 | 5 => Some(TfStateError::InvalidIdentity),
            4 => Some(TfStateError::MalformedState),
            _ => None,
        },
    };
    if let Some(error) = expected_error {
        assert_eq!(decoded, Err(error));
    } else {
        let expected = TfState {
            version: 4,
            serial: 7,
            lineage: "L".to_owned(),
            resources: vec![TfResource {
                address: "aws_bucket.bucket[0]".to_owned(),
                provider: "hashicorp/aws".to_owned(),
                resource_type: "aws_bucket".to_owned(),
                mode: TfMode::Managed,
                instance_key: Some(TfInstanceKey::Index(0)),
                id: Some("bucket-id".to_owned()),
                deposed: None,
            }]
            .into(),
        };
        assert_eq!(decoded, Ok(expected));
    }
}

#[kani::proof]
#[kani::unwind(16)]
fn production_deposed_key_constructor_preserves_exactly_eight_bytes() {
    let variant: u8 = kani::any();
    let raw = match variant {
        0 => "deadbeef",
        1 => "DEADBEEF",
        2 => "deadbeeG",
        3 => "deadbee",
        _ => "deadbeef0",
    };
    let result = DeposedKey::try_from(raw.to_owned());
    if variant <= 2 {
        kani::cover!(
            variant == 2 && result.as_ref().is_ok_and(|key| key.as_str() == raw),
            "opaque eight-byte key accepted"
        );
        assert!(result.as_ref().is_ok_and(|key| key.as_str() == raw));
    } else {
        kani::cover!(
            result == Err(TfStateError::InvalidIdentity),
            "invalid deposed identity rejected"
        );
        assert_eq!(result, Err(TfStateError::InvalidIdentity));
    }
}

fn unkeyed_bucket_capture_is_exact(capture: &TfCapturedState, expected_id: Option<&str>) -> bool {
    bucket_capture_is_exact(
        capture,
        "aws_bucket.b",
        TfMode::Managed,
        InstanceSelector::None,
        expected_id,
    )
}

#[kani::proof]
#[kani::unwind(512)]
fn production_decoder_suppresses_sensitive_instance_ids() {
    let case: u8 = kani::any();
    let bytes = match case {
        0 => managed_bucket_state!(
            r#"{"attributes":{"id":"secret-id"},"sensitive_attributes":[[{"type":"get_attr","value":"id"}]]}"#
        ),
        1 => ROOT_REDACTED_BUCKET_CAPTURE,
        2 => managed_bucket_state!(
            r#"{"attributes_flat":{"id":"secret-id"},"sensitive_attributes":[[{"type":"get_attr","value":"id"}]]}"#
        ),
        3 => managed_bucket_state!(r#"{"attributes":{"id":42}}"#),
        4 => managed_bucket_state!(r#"{"attributes":{"id":42},"sensitive_attributes":[[]]}"#),
        _ => managed_bucket_state!(r#"{"attributes":{"id":"public-id"}}"#),
    };
    let expected_id = if case > 4 { Some("public-id") } else { None };
    let retained = TfCapturedState::parse(bytes)
        .is_ok_and(|capture| unkeyed_bucket_capture_is_exact(&capture, expected_id));
    kani::cover!(case == 0 && retained, "sensitive attributes.id suppressed");
    kani::cover!(case == 1 && retained, "sensitive root ID suppressed");
    kani::cover!(
        case == 2 && retained,
        "sensitive attributes_flat.id suppressed"
    );
    kani::cover!(
        case == 3 && retained,
        "unmarked numeric attributes.id treated as absent"
    );
    kani::cover!(
        case == 4 && retained,
        "root-marked numeric attributes.id treated as absent"
    );
    kani::cover!(case > 4 && retained, "unmarked string ID retained");
    assert!(retained);
}

#[kani::proof]
#[kani::unwind(512)]
fn production_decoder_rejects_invalid_explicit_ids_before_redaction_and_recovers() {
    let case: u8 = kani::any();
    let accepted = TfCapturedState::parse(ROOT_REDACTED_BUCKET_CAPTURE)
        .is_ok_and(|capture| unkeyed_bucket_capture_is_exact(&capture, None));
    assert!(accepted);

    let (bytes, error) = match case {
        0 => (
            managed_bucket_state!(r#"{"id":42,"sensitive_attributes":[[]]}"#),
            TfStateError::MalformedState,
        ),
        1 => (
            managed_bucket_state!(r#"{"id":"","sensitive_attributes":[[]]}"#),
            TfStateError::InvalidIdentity,
        ),
        _ => (
            managed_bucket_state!(r#"{"id":" ","sensitive_attributes":[[]]}"#),
            TfStateError::InvalidIdentity,
        ),
    };
    let rejected = TfCapturedState::parse(bytes) == Err(error);
    assert!(rejected);

    let recovered = TfCapturedState::parse(ROOT_REDACTED_BUCKET_CAPTURE)
        .is_ok_and(|capture| unkeyed_bucket_capture_is_exact(&capture, None));
    let replayed = accepted && rejected && recovered;
    kani::cover!(
        case == 0 && replayed,
        "exact recovery after explicit numeric ID rejected"
    );
    kani::cover!(
        case == 1 && replayed,
        "exact recovery after explicit empty ID rejected"
    );
    kani::cover!(
        case > 1 && replayed,
        "exact recovery after explicit blank ID rejected"
    );
    assert!(recovered);
}

#[kani::proof]
#[kani::unwind(512)]
fn production_decoder_accepts_typed_boolean_sensitive_index_and_rejects_bare_boolean() {
    let typed: bool = kani::any();
    let bytes = if typed {
        managed_bucket_state!(
            r#"{"attributes":{"id":"bucket-id"},"sensitive_attributes":[[{"type":"index","value":{"type":"bool","value":true}}]]}"#
        )
    } else {
        managed_bucket_state!(
            r#"{"attributes":{"id":"bucket-id"},"sensitive_attributes":[[{"type":"index","value":true}]]}"#
        )
    };
    let parsed = parse_tf_state(bytes);
    if typed {
        let retained = parsed.as_ref().is_ok_and(|state| {
            matches!(state.resources.as_ref(), [resource]
                if resource.address == "aws_bucket.b" && resource.id.as_deref() == Some("bucket-id"))
        });
        kani::cover!(
            retained,
            "typed boolean index key accepted without hiding ID"
        );
        assert!(retained);
    } else {
        kani::cover!(
            parsed == Err(TfStateError::MalformedState),
            "bare boolean index key rejected"
        );
        assert_eq!(parsed, Err(TfStateError::MalformedState));
    }
}

#[kani::proof]
#[kani::unwind(512)]
fn production_decoder_validates_deposed_keys_and_lookup_skips_deposed_instances() {
    let case: u8 = kani::any();
    kani::cover!(case > 8, "distinct deposed keys selected");
    let bytes = match case {
        0 => managed_bucket_state!(
            r#"{"index_key":0,"deposed":"deadbeef","attributes":{"id":"old-id"}},{"index_key":0,"attributes":{"id":"active-id"}}"#
        ),
        1 => managed_bucket_state!(
            r#"{"index_key":0,"deposed":"deadbeef","attributes":{"id":"old-id"}}"#
        ),
        2 => managed_bucket_state!(r#"{"deposed":"zzzzzzzz","attributes":{"id":"old-id"}}"#),
        3 => managed_bucket_state!(
            r#"{"deposed":"deadbeef","attributes":{"id":"old-one"}},{"deposed":"deadbeef","attributes":{"id":"old-two"}}"#
        ),
        4 => managed_bucket_state!(
            r#"{"index_key":0,"attributes":{"id":"one"}},{"index_key":0,"attributes":{"id":"two"}}"#
        ),
        5 => managed_bucket_state!(r#"{"deposed":true}"#),
        6 => managed_bucket_state!(
            r#"{"index_key":0,"deposed":"deadbeef","attributes":{"id":"old-id"}},{"index_key":0,"deposed":"","attributes":{"id":"active-id"}}"#
        ),
        7 => managed_bucket_state!(
            r#"{"index_key":0,"deposed":"deadbeef","attributes":{"id":"old-id"}},{"index_key":0,"deposed":null,"attributes":{"id":"active-id"}}"#
        ),
        8 => managed_bucket_state!(
            r#"{"index_key":0,"deposed":"","attributes":{"id":"one"}},{"index_key":0,"deposed":null,"attributes":{"id":"two"}}"#
        ),
        _ => managed_bucket_state!(
            r#"{"index_key":0,"deposed":"deadbeef","attributes":{"id":"old-one"}},{"index_key":0,"deposed":"cafebabe","attributes":{"id":"old-two"}}"#
        ),
    };
    let parsed = TfCapturedState::parse(bytes);
    let address = "aws_bucket.b[0]";
    match case {
        0 | 6 | 7 => {
            let retained = parsed.as_ref().is_ok_and(|capture| {
                matches!(capture.state().resources.as_ref(), [old, active]
                    if old.address == address && old.deposed.as_deref() == Some("deadbeef")
                        && old.id.as_deref() == Some("old-id")
                        && active.address == address && active.deposed.is_none()
                        && active.id.as_deref() == Some("active-id")
                        && capture.lookup_resource(address) == TfResourceLookup::Managed(active))
            });
            kani::cover!(
                case == 0 && retained,
                "lookup skips an earlier deposed instance at the same address"
            );
            kani::cover!(case == 6 && retained, "empty deposed value is current");
            kani::cover!(case == 7 && retained, "null deposed value is current");
            assert!(retained);
        }
        1 => {
            let retained = parsed.as_ref().is_ok_and(|capture| {
                matches!(capture.state().resources.as_ref(), [old]
                    if old.address == address && old.deposed.as_deref() == Some("deadbeef")
                        && old.id.as_deref() == Some("old-id")
                        && capture.lookup_resource(address) == TfResourceLookup::Absent)
            });
            kani::cover!(
                retained,
                "deposed-only indexed instance retained but absent from lookup"
            );
            assert!(retained);
        }
        2 => {
            let retained = parsed.as_ref().is_ok_and(|capture| {
                matches!(capture.state().resources.as_ref(), [old]
                    if old.address == "aws_bucket.b" && old.deposed.as_deref() == Some("zzzzzzzz")
                        && old.id.as_deref() == Some("old-id")
                        && capture.lookup_resource("aws_bucket.b") == TfResourceLookup::Absent)
            });
            kani::cover!(retained, "opaque deposed key is retained but never current");
            assert!(retained);
        }
        3 | 4 | 8 => {
            let rejected = parsed == Err(TfStateError::InvalidIdentity);
            kani::cover!(case == 3 && rejected, "duplicate deposed identity rejected");
            kani::cover!(case == 4 && rejected, "duplicate active identity rejected");
            kani::cover!(
                case == 8 && rejected,
                "duplicate normalized current identity rejected"
            );
            assert!(rejected);
        }
        5 => {
            kani::cover!(
                parsed == Err(TfStateError::MalformedState),
                "nonstring deposed key rejected"
            );
            assert_eq!(parsed, Err(TfStateError::MalformedState));
        }
        _ => {
            let retained = parsed.as_ref().is_ok_and(|capture| {
                matches!(capture.state().resources.as_ref(), [old_one, old_two]
                    if old_one.address == address && old_one.deposed.as_deref() == Some("deadbeef")
                        && old_one.id.as_deref() == Some("old-one")
                        && old_two.address == address && old_two.deposed.as_deref() == Some("cafebabe")
                        && old_two.id.as_deref() == Some("old-two")
                        && capture.lookup_resource(address) == TfResourceLookup::Absent)
            });
            kani::cover!(
                retained,
                "distinct deposed identities share an inactive address"
            );
            assert!(retained);
        }
    }
}

#[kani::proof]
#[kani::unwind(96)]
fn symbolic_mode_and_index_build_exact_identity() {
    let mode_code: u8 = kani::any();
    let index = u64::from(kani::any::<u8>());
    let parsed = assemble_resource(
        mode_code,
        "aws_s3_bucket",
        "b",
        "hashicorp/aws",
        None,
        InstanceSelector::Index(index),
        Some("b-1"),
    );
    match mode_code {
        1 => {
            let expected = Ok(TfResource {
                address: format!("aws_s3_bucket.b[{index}]"),
                provider: "hashicorp/aws".to_owned(),
                resource_type: "aws_s3_bucket".to_owned(),
                mode: TfMode::Managed,
                instance_key: Some(TfInstanceKey::Index(index)),
                id: Some("b-1".to_owned()),
                deposed: None,
            });
            kani::cover!(parsed == expected, "managed identity accepted");
            assert_eq!(parsed, expected);
        }
        2 => {
            let expected = Ok(TfResource {
                address: format!("data.aws_s3_bucket.b[{index}]"),
                provider: "hashicorp/aws".to_owned(),
                resource_type: "aws_s3_bucket".to_owned(),
                mode: TfMode::DataSource,
                instance_key: Some(TfInstanceKey::Index(index)),
                id: Some("b-1".to_owned()),
                deposed: None,
            });
            kani::cover!(parsed == expected, "data source identity retained");
            kani::cover!(
                index == 0
                    && matches!(&parsed, Ok(resource)
                    if resource.address == "data.aws_s3_bucket.b[0]"),
                "data at index zero retained"
            );
            kani::cover!(
                index == u64::from(u8::MAX)
                    && matches!(&parsed, Ok(resource)
                    if resource.address == "data.aws_s3_bucket.b[255]"),
                "data at maximum byte index retained"
            );
            assert_eq!(parsed, expected);
        }
        _ => {
            let rejected = parsed == Err(TfStateError::InvalidIdentity);
            kani::cover!(rejected, "invalid mode rejected");
            kani::cover!(
                rejected && mode_code == 0,
                "code immediately below managed rejected"
            );
            kani::cover!(
                rejected && mode_code == 3,
                "code immediately above data rejected"
            );
            assert!(rejected);
        }
    }
}

#[kani::proof]
#[kani::unwind(96)]
fn symbolic_key_escape_and_nested_indexed_module_preserve_address() {
    let nested: bool = kani::any();
    let (module, key, expected_address) = if nested {
        (
            Some("module.net[0].module.app[\"blue\"]"),
            "a\"b\\c",
            "module.net[0].module.app[\"blue\"].aws_s3_bucket.b[\"a\\\"b\\\\c\"]",
        )
    } else {
        (None, "plain", "aws_s3_bucket.b[\"plain\"]")
    };
    let parsed = assemble_resource(
        1,
        "aws_s3_bucket",
        "b",
        "hashicorp/aws",
        module,
        InstanceSelector::Key(key),
        Some("b-1"),
    );
    let expected = Ok(TfResource {
        address: expected_address.to_owned(),
        provider: "hashicorp/aws".to_owned(),
        resource_type: "aws_s3_bucket".to_owned(),
        mode: TfMode::Managed,
        instance_key: Some(TfInstanceKey::Key(key.to_owned())),
        id: Some("b-1".to_owned()),
        deposed: None,
    });
    kani::cover!(
        nested && parsed == expected,
        "escaped nested module accepted"
    );
    kani::cover!(!nested && parsed == expected, "plain key accepted");
    assert_eq!(parsed, expected);
}

#[kani::proof]
#[kani::unwind(96)]
fn production_assembler_retains_managed_identity_without_provider_id() {
    let parsed = assemble_resource(
        1,
        "kubernetes_manifest",
        "object",
        "hashicorp/kubernetes",
        None,
        InstanceSelector::Key("west"),
        None,
    );
    kani::cover!(
        matches!(&parsed, Ok(resource) if resource.mode == TfMode::Managed && resource.id.is_none()),
        "managed identity without provider id is retained"
    );
    assert!(matches!(
        parsed,
        Ok(TfResource {
            address,
            provider,
            resource_type,
            mode: TfMode::Managed,
            instance_key: Some(TfInstanceKey::Key(key)),
            id: None,
            deposed: None,
        }) if address == "kubernetes_manifest.object[\"west\"]"
            && provider == "hashicorp/kubernetes"
            && resource_type == "kubernetes_manifest"
            && key == "west"
    ));
}

#[kani::proof]
#[kani::unwind(96)]
fn symbolic_provider_explicit_registry_hosts_are_preserved_and_distinguished() {
    let short = assemble_resource(
        1,
        "aws_s3_bucket",
        "b",
        "hashicorp/aws",
        None,
        InstanceSelector::None,
        Some("b-1"),
    );
    let terraform = assemble_resource(
        1,
        "aws_s3_bucket",
        "b",
        "provider[\"registry.terraform.io/hashicorp/aws\"].west",
        None,
        InstanceSelector::None,
        Some("b-1"),
    );
    let opentofu = assemble_resource(
        1,
        "aws_s3_bucket",
        "b",
        "provider[\"registry.opentofu.org/hashicorp/aws\"].west",
        None,
        InstanceSelector::None,
        Some("b-1"),
    );
    kani::cover!(
        matches!(&short, Ok(resource) if resource.provider == "hashicorp/aws"),
        "short provider source remains short"
    );
    kani::cover!(
        matches!(&terraform, Ok(resource) if resource.provider == "registry.terraform.io/hashicorp/aws.west"),
        "Terraform registry hostname and alias retained"
    );
    kani::cover!(
        matches!(&opentofu, Ok(resource) if resource.provider == "registry.opentofu.org/hashicorp/aws.west"),
        "OpenTofu registry hostname and alias retained"
    );
    let short_provider = short.as_ref().map(|resource| resource.provider.as_str());
    let terraform_provider = terraform
        .as_ref()
        .map(|resource| resource.provider.as_str());
    let opentofu_provider = opentofu.as_ref().map(|resource| resource.provider.as_str());
    assert_eq!(short_provider, Ok("hashicorp/aws"));
    assert_eq!(
        terraform_provider,
        Ok("registry.terraform.io/hashicorp/aws.west")
    );
    assert_eq!(
        opentofu_provider,
        Ok("registry.opentofu.org/hashicorp/aws.west")
    );
    assert_ne!(terraform_provider, opentofu_provider);
}

#[kani::proof]
#[kani::unwind(96)]
fn symbolic_builtin_custom_and_instance_provider_addresses_are_retained() {
    let choice: u8 = kani::any();
    let (provider, expected) = match choice {
        0 => (
            r#"provider["terraform.io/builtin/terraform"]"#,
            "terraform.io/builtin/terraform",
        ),
        1 => (
            r#"provider["registry.example.com/acme/widget"].blue"#,
            "registry.example.com/acme/widget.blue",
        ),
        2 => (
            r#"provider["registry.opentofu.org/hashicorp/aws"].regional["west"]"#,
            r#"registry.opentofu.org/hashicorp/aws.regional["west"]"#,
        ),
        _ => (
            r#"module.child.provider["registry.terraform.io/hashicorp/aws"].west"#,
            r#"module.child.provider["registry.terraform.io/hashicorp/aws"].west"#,
        ),
    };
    let parsed = assemble_resource(
        1,
        "terraform_data",
        "state",
        provider,
        None,
        InstanceSelector::None,
        Some("state-1"),
    );
    kani::cover!(
        parsed
            .as_ref()
            .is_ok_and(|resource| resource.provider == expected)
    );
    assert_eq!(
        parsed.map(|resource| resource.provider),
        Ok(expected.to_owned())
    );
}

#[kani::proof]
#[kani::unwind(96)]
fn symbolic_id_boundary_rejects_malformed_identity() {
    let valid: bool = kani::any();
    let id = if valid { "b-1" } else { "bad\nid" };
    let parsed = assemble_resource(
        1,
        "aws_s3_bucket",
        "b",
        "hashicorp/aws",
        None,
        InstanceSelector::None,
        Some(id),
    );
    if valid {
        kani::cover!(
            matches!(&parsed, Ok(resource) if resource.id.as_deref() == Some(id)),
            "valid id retained"
        );
        assert_eq!(parsed.map(|resource| resource.id), Ok(Some(id.to_owned())));
    } else {
        kani::cover!(
            parsed == Err(TfStateError::InvalidIdentity),
            "malformed id rejected"
        );
        assert_eq!(parsed, Err(TfStateError::InvalidIdentity));
    }
}

#[kani::proof]
#[kani::unwind(32)]
fn symbolic_state_publication_tracks_validation() {
    const RESOURCES: [decision::ResourceIdentity<&str, &str>; 2] = [
        decision::ResourceIdentity {
            address: "data.aws_bucket.lookup",
            provider: "hashicorp/aws",
            resource_type: "aws_bucket",
            mode: TfMode::DataSource,
            instance_key: None,
            id: None,
            deposed: None,
        },
        decision::ResourceIdentity {
            address: "aws_bucket.b[0]",
            provider: "hashicorp/aws",
            resource_type: "aws_bucket",
            mode: TfMode::Managed,
            instance_key: Some(decision::InstanceKey::Index(0)),
            id: Some("bucket-id"),
            deposed: Some("deadbeef"),
        },
    ];
    let case: u8 = kani::any();
    let serial: u64 = kani::any();
    let lineage: u8 = kani::any();
    let (version, count, expected_error) = match case {
        0 => (Some(4), 2, None),
        1 => (None, 2, Some(TfStateError::MalformedState)),
        2 => (Some(99), 2, Some(TfStateError::UnsupportedVersion(99))),
        3 => (Some(4), 1, Some(TfStateError::InvalidIdentity)),
        _ => (Some(4), 3, Some(TfStateError::InvalidIdentity)),
    };
    let prepared = decision::capture_header(version, Some(serial), Some(lineage)).and_then(
        |(header, lineage)| {
            let resources = decision::retain_resources(count, true, RESOURCES.into())?;
            Ok(decision::PreparedState {
                header,
                lineage,
                resources,
            })
        },
    );
    let publication = decision::publish_state(prepared);
    if let Some(error) = expected_error {
        let rejected = publication == Err(error);
        kani::cover!(case == 1 && rejected, "missing version rejected");
        kani::cover!(case == 2 && rejected, "unsupported version rejected");
        kani::cover!(case == 3 && rejected, "excess retained resource rejected");
        kani::cover!(case > 3 && rejected, "missing retained resource rejected");
        assert!(rejected);
    } else {
        let published = publication.as_ref().is_ok_and(|state| {
            state.version == 4
                && state.serial == serial
                && state.lineage == lineage
                && state.resources.as_ref() == RESOURCES
        });
        kani::cover!(
            published,
            "header and ordered resource identities published"
        );
        assert!(published);
    }
}

#[kani::proof]
#[kani::unwind(32)]
fn symbolic_duplicate_addresses_are_rejected() {
    let duplicate: bool = kani::any();
    let second_address = if duplicate {
        "aws_s3_bucket.b[0]"
    } else {
        "aws_s3_bucket.b[1]"
    };
    let resources = vec![
        TfResource {
            address: "aws_s3_bucket.b[0]".to_owned(),
            provider: "hashicorp/aws".to_owned(),
            resource_type: "aws_s3_bucket".to_owned(),
            mode: TfMode::Managed,
            instance_key: Some(TfInstanceKey::Index(0)),
            id: Some("b-2".to_owned()),
            deposed: None,
        },
        TfResource {
            address: second_address.to_owned(),
            provider: "hashicorp/aws".to_owned(),
            resource_type: "aws_s3_bucket".to_owned(),
            mode: TfMode::Managed,
            instance_key: if duplicate {
                Some(TfInstanceKey::Index(0))
            } else {
                Some(TfInstanceKey::Index(1))
            },
            id: Some("b-2".to_owned()),
            deposed: None,
        },
    ];
    let unique = addresses_unique(&resources);
    assert_eq!(unique, !duplicate);
    let prepared =
        decision::capture_header(Some(4), Some(1), Some("L")).and_then(|(header, lineage)| {
            let resources = decision::retain_resources(2, unique, resources)?;
            Ok(decision::PreparedState {
                header,
                lineage,
                resources,
            })
        });
    let published = decision::publish_state(prepared);
    if duplicate {
        let rejected = published == Err(TfStateError::InvalidIdentity);
        kani::cover!(rejected, "duplicate address prevents publication");
        assert!(rejected);
    } else {
        let retained = published.as_ref().is_ok_and(|state| {
            matches!(state.resources.as_ref(), [first, second]
                if first.address == "aws_s3_bucket.b[0]" && second.address == "aws_s3_bucket.b[1]")
        });
        kani::cover!(retained, "distinct addresses published in order");
        assert!(retained);
    }
}

#[kani::proof]
#[kani::unwind(96)]
fn symbolic_provider_reference_conflicting_aliases_are_rejected() {
    let conflict: bool = kani::any();
    let provider = if conflict {
        r#"provider["registry.terraform.io/hashicorp/aws.west"].provider["east"]"#
    } else {
        r#"provider["registry.terraform.io/hashicorp/aws"].provider["west"]"#
    };
    let parsed = assemble_resource(
        1,
        "aws_s3_bucket",
        "regional",
        provider,
        None,
        InstanceSelector::None,
        None,
    );
    if conflict {
        kani::cover!(
            parsed == Err(TfStateError::InvalidIdentity),
            "two provider aliases rejected"
        );
        assert_eq!(parsed, Err(TfStateError::InvalidIdentity));
    } else {
        kani::cover!(
            matches!(&parsed, Ok(resource) if resource.provider == r#"registry.terraform.io/hashicorp/aws.provider["west"]"#),
            "single provider alias retained"
        );
        assert!(
            matches!(parsed, Ok(resource) if resource.provider == r#"registry.terraform.io/hashicorp/aws.provider["west"]"#)
        );
    }
}

#[kani::proof]
#[kani::unwind(96)]
fn symbolic_provider_config_alias_grammar_is_retained() {
    let aliases: bool = kani::any();
    let raw = if aliases {
        r#"provider["registry.opentofu.org/hashicorp/aws"].provider["west"]"#
    } else {
        r#"provider["registry.terraform.io/hashicorp/aws"].provider["east"]"#
    };
    let expected = if aliases {
        r#"registry.opentofu.org/hashicorp/aws.provider["west"]"#
    } else {
        r#"registry.terraform.io/hashicorp/aws.provider["east"]"#
    };
    let parsed = assemble_resource(
        1,
        "aws_s3_bucket",
        "regional",
        raw,
        None,
        InstanceSelector::None,
        None,
    );
    kani::cover!(matches!(&parsed, Ok(resource) if resource.provider == expected));
    assert!(matches!(parsed, Ok(resource) if resource.provider == expected));
}

#[kani::proof]
fn symbolic_instance_metadata_dispositions_reject_invalid_values() {
    let numeric: bool = kani::any();
    let unsigned: bool = kani::any();
    let schema = decision::schema_version_disposition(true, numeric, unsigned);
    if numeric && unsigned {
        kani::cover!(
            schema == decision::MetadataDisposition::Valid,
            "unsigned schema version accepted"
        );
        assert_eq!(schema, decision::MetadataDisposition::Valid);
    } else if numeric {
        kani::cover!(
            schema == decision::MetadataDisposition::InvalidIdentity,
            "negative schema version rejected"
        );
        assert_eq!(schema, decision::MetadataDisposition::InvalidIdentity);
    } else {
        kani::cover!(
            schema == decision::MetadataDisposition::Malformed,
            "nonnumeric schema version rejected"
        );
        assert_eq!(schema, decision::MetadataDisposition::Malformed);
    }
    let string: bool = kani::any();
    let recognized: bool = kani::any();
    let status = decision::status_disposition(true, string, recognized);
    if string && recognized {
        kani::cover!(
            status == decision::MetadataDisposition::Valid,
            "known status accepted"
        );
        assert_eq!(status, decision::MetadataDisposition::Valid);
    } else if string {
        kani::cover!(
            status == decision::MetadataDisposition::InvalidIdentity,
            "unknown status rejected"
        );
        assert_eq!(status, decision::MetadataDisposition::InvalidIdentity);
    } else {
        kani::cover!(
            status == decision::MetadataDisposition::Malformed,
            "nonstr status rejected"
        );
        assert_eq!(status, decision::MetadataDisposition::Malformed);
    }
    assert!(decision::schema_version_valid(false, false, false));
    assert!(decision::schema_version_valid(true, true, true));
    assert!(!decision::schema_version_valid(true, false, false));
    assert!(!decision::schema_version_valid(true, true, false));
    assert!(decision::status_valid(false, false, false));
    assert!(decision::status_valid(true, true, true));
    assert!(!decision::status_valid(true, false, false));
    assert!(!decision::status_valid(true, true, false));
}

fn managed_bucket_capture_is_exact(capture: &TfCapturedState) -> bool {
    bucket_capture_is_exact(
        capture,
        "aws_bucket.b[0]",
        TfMode::Managed,
        InstanceSelector::Index(0),
        None,
    )
}

#[kani::proof]
#[kani::unwind(512)]
fn publication_preserves_decoder_success_and_failure() {
    let case: u8 = kani::any();
    let accepted = classify_state_source(StateFileEvidence::Readable(MANAGED_BUCKET_CAPTURE));
    let published = matches!(&accepted, TerraformCoverage::Complete(capture)
        if managed_bucket_capture_is_exact(capture));
    kani::cover!(published, "consumer publishes exact managed state");
    assert!(published);

    let (invalid, error) = match case {
        0 => (MALFORMED_CAPTURE, TfStateError::MalformedState),
        1 => (UNSUPPORTED_CAPTURE, TfStateError::UnsupportedVersion(99)),
        2 => (
            managed_bucket_state!(r#"{"index_key":0},{"index_key":18446744073709551616}"#),
            TfStateError::InvalidIdentity,
        ),
        3 => (
            managed_bucket_state!(r#"{"index_key":0},{"index_key":true}"#),
            TfStateError::MalformedState,
        ),
        _ => (
            br#"{"version":"4","serial":1,"lineage":"L","resources":[]}"#,
            TfStateError::MalformedState,
        ),
    };
    assert!(invalid.len() <= 256);
    let rejected = classify_state_source(StateFileEvidence::Readable(invalid));
    let rejected_exactly =
        rejected == TerraformCoverage::Failed(CoverageFailure::InvalidState(error));
    assert!(rejected_exactly);

    let replay = classify_state_source(StateFileEvidence::Readable(MANAGED_BUCKET_CAPTURE));
    let replayed = published && rejected_exactly && replay == accepted;
    kani::cover!(
        case == 0 && replayed,
        "exact rejection and replay after malformed JSON"
    );
    kani::cover!(
        case == 1 && replayed,
        "exact rejection and replay after unsupported version"
    );
    kani::cover!(
        case == 2 && replayed,
        "overflowing index rejects a state with a valid prefix"
    );
    kani::cover!(
        case == 3 && replayed,
        "boolean key rejects a state with a valid prefix"
    );
    kani::cover!(
        case > 3 && replayed,
        "exact rejection and replay after string version"
    );
    assert_eq!(replay, accepted);
}

fn classified_bucket_is_exact(
    bytes: &[u8],
    address: &str,
    mode: TfMode,
    key: InstanceSelector<&str>,
) -> bool {
    assert!(bytes.len() <= 256);
    match classify_state_source(StateFileEvidence::Readable(bytes)) {
        TerraformCoverage::Complete(capture) => {
            bucket_capture_is_exact(&capture, address, mode, key, None)
        }
        _ => false,
    }
}

fn bucket_capture_is_exact(
    capture: &TfCapturedState,
    address: &str,
    mode: TfMode,
    key: InstanceSelector<&str>,
    id: Option<&str>,
) -> bool {
    let state = capture.state();
    let [resource] = state.resources.as_ref() else {
        return false;
    };
    let exact_key = match (key, resource.instance_key.as_ref()) {
        (InstanceSelector::None, None) => true,
        (InstanceSelector::Index(expected), Some(TfInstanceKey::Index(actual))) => {
            expected == *actual
        }
        (InstanceSelector::Key(expected), Some(TfInstanceKey::Key(actual))) => {
            expected == actual.as_str()
        }
        _ => false,
    };
    let lookup = match mode {
        TfMode::Managed => TfResourceLookup::Managed(resource),
        TfMode::DataSource => TfResourceLookup::DataSource(resource),
    };
    state.version == 4
        && state.serial == 1
        && state.lineage == "L"
        && resource.address == address
        && resource.mode == mode
        && resource.resource_type == "aws_bucket"
        && resource.provider == "hashicorp/aws"
        && resource.id.as_deref() == id
        && resource.deposed.is_none()
        && exact_key
        && capture.lookup_resource(address) == lookup
}

#[kani::proof]
#[kani::unwind(512)]
fn classification_preserves_exact_address_and_key_at_edges() {
    let case: u8 = kani::any();
    let exact = match case {
        0 => classified_bucket_is_exact(
            managed_bucket_state!("{}"),
            "aws_bucket.b",
            TfMode::Managed,
            InstanceSelector::None,
        ),
        1 => classified_bucket_is_exact(
            managed_bucket_state!(r#"{"index_key":null}"#),
            "aws_bucket.b",
            TfMode::Managed,
            InstanceSelector::None,
        ),
        2 => classified_bucket_is_exact(
            managed_bucket_state!(r#"{"index_key":""}"#),
            r#"aws_bucket.b[""]"#,
            TfMode::Managed,
            InstanceSelector::Key(""),
        ),
        3 => classified_bucket_is_exact(
            managed_bucket_state!(r#"{"index_key":18446744073709551615}"#),
            "aws_bucket.b[18446744073709551615]",
            TfMode::Managed,
            InstanceSelector::Index(u64::MAX),
        ),
        5 => classified_bucket_is_exact(
            EMPTY_MODULE_BUCKET_CAPTURE,
            "aws_bucket.b[0]",
            TfMode::Managed,
            InstanceSelector::Index(0),
        ),
        _ => classified_bucket_is_exact(
            concat!(
                r#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"data","type":"aws_bucket","name":"b","provider":"hashicorp/aws","#,
                r#""module":"module.net[0].module.app[\"\\u0078\"]","instances":[{"index_key":"a\"\\${x}"}]}]}"#,
            )
            .as_bytes(),
            r#"module.net[0].module.app["x"].data.aws_bucket.b["a\"\\$${x}"]"#,
            TfMode::DataSource,
            InstanceSelector::Key(r#"a"\${x}"#),
        ),
    };
    assert!(exact);
    kani::cover!(
        case == 0 && exact,
        "omitted key classifies without a suffix"
    );
    kani::cover!(case == 1 && exact, "null key classifies without a suffix");
    kani::cover!(
        case == 2 && exact,
        "empty string key classifies with a quoted suffix"
    );
    kani::cover!(
        case == 3 && exact,
        "largest unsigned key classifies with all digits"
    );
    kani::cover!(case == 5 && exact, "empty module classifies at root");
    kani::cover!(
        (case == 4 || case > 5) && exact,
        "nested data lookup retains spelling and raw key"
    );
}

#[kani::proof]
#[kani::unwind(512)]
fn public_capture_parser_preserves_managed_data_and_rejection() {
    let data = br#"{"version":4,"serial":2,"lineage":"L","resources":[{"mode":"data","type":"aws_bucket","name":"lookup","provider":"hashicorp/aws","instances":[{"index_key":"west","attributes":{"name":"bucket"}}]}]}"#;
    let first = TfCapturedState::parse(MANAGED_BUCKET_CAPTURE);
    let managed_retained = first.as_ref().is_ok_and(managed_bucket_capture_is_exact);
    kani::cover!(
        managed_retained,
        "public parser retains exact managed state"
    );
    assert!(managed_retained);

    let malformed = TfCapturedState::parse(MALFORMED_CAPTURE);
    kani::cover!(
        malformed == Err(TfStateError::MalformedState),
        "public parser rejects malformed JSON"
    );
    assert_eq!(malformed, Err(TfStateError::MalformedState));

    let unsupported = TfCapturedState::parse(UNSUPPORTED_CAPTURE);
    kani::cover!(
        unsupported == Err(TfStateError::UnsupportedVersion(99)),
        "public parser rejects unsupported version"
    );
    assert_eq!(unsupported, Err(TfStateError::UnsupportedVersion(99)));

    let explicit_root: bool = kani::any();
    let replay_bytes = if explicit_root {
        EMPTY_MODULE_BUCKET_CAPTURE
    } else {
        MANAGED_BUCKET_CAPTURE
    };
    let replay = TfCapturedState::parse(replay_bytes);
    let replayed = replay == first;
    kani::cover!(
        !explicit_root && replayed,
        "public parser replays exact managed state after rejection"
    );
    kani::cover!(
        explicit_root && replayed,
        "public parser retains the exact root state with an empty module"
    );
    assert!(replayed);

    let address = r#"data.aws_bucket.lookup["west"]"#;
    let data_result = TfCapturedState::parse(data);
    let data_retained = data_result.as_ref().is_ok_and(|capture| {
        let state = capture.state();
        state.version == 4
            && state.serial == 2
            && state.lineage == "L"
            && matches!(state.resources.as_ref(), [resource]
                if resource.address == address
                    && resource.provider == "hashicorp/aws"
                    && resource.resource_type == "aws_bucket"
                    && resource.mode == TfMode::DataSource
                    && matches!(&resource.instance_key, Some(TfInstanceKey::Key(key)) if key == "west")
                    && resource.id.is_none()
                    && resource.deposed.is_none()
                    && capture.lookup_resource(address) == TfResourceLookup::DataSource(resource)
                    && capture.lookup_resource(r#"aws_bucket.lookup["west"]"#) == TfResourceLookup::Absent)
    });
    kani::cover!(
        data_retained,
        "public parser retains and distinguishes data source"
    );
    assert!(data_retained);
}

#[kani::proof]
fn symbolic_version_predicate_accepts_only_v4() {
    let version = u64::from(kani::any::<u8>());
    let disposition = decision::version_disposition(version);
    let checked = decision::capture_header(Some(version), Some(0), Some("lineage")).map(|_| ());
    if version == 4 {
        assert_eq!(disposition, decision::VersionDisposition::Supported);
        kani::cover!(checked == Ok(()), "version four accepted");
        assert_eq!(checked, Ok(()));
    } else {
        assert_eq!(disposition, decision::VersionDisposition::Unsupported);
        kani::cover!(
            checked == Err(TfStateError::UnsupportedVersion(version)),
            "unsupported version rejected"
        );
        assert_eq!(checked, Err(TfStateError::UnsupportedVersion(version)));
    }
    kani::cover!(version == 99, "version ninety nine rejected");
    kani::cover!(version != 4 && version != 99, "other version rejected");
}

#[kani::proof]
#[kani::unwind(512)]
fn production_decoder_retains_managed_and_data_and_rejects_invalid_inputs() {
    let case: u8 = kani::any();
    let bytes: &[u8] = match case {
        0 => br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"hashicorp/aws","instances":[{"index_key":0,"schema_version":0,"attributes":{"name":"bucket"}}]}]}"#,
        1 => br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"data","type":"aws_bucket","name":"lookup","provider":"hashicorp/aws","instances":[{"index_key":"west","attributes":{"name":"bucket"}}]}]}"#,
        2 => br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"invalid","type":"aws_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":"bucket-1"}]}]}"#,
        3 => br#"{"version":99,"serial":1,"lineage":"L","resources":[]}"#,
        4 => br#"{"version":4,"serial":1,"lineage":"L","resources":[]}"#,
        5 => br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":"bucket-1","schema_version":0,"status":"tainted"}]}]}"#,
        6 => br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":"bucket-1","schema_version":"0"}]}]}"#,
        7 => br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":"bucket-1","status":"unknown"}]}]}"#,
        8 => br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":"bucket-1","status":7}]}]}"#,
        9 => br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":"bucket-1","schema_version":-1}]}]}"#,
        10 => br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"b","instances":[{"index_key":"west","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].provider[\"west\"]"}]}]}"#,
        11 => br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"hashicorp/aws","instances":[{"index_key":"west","attributes":{"id":""}}]}]}"#,
        12 => br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"hashicorp/aws","instances":[{"index_key":"west","attributes_flat":{"id":""}}]}]}"#,
        13 => br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"hashicorp/aws","instances":[{"index_key":"west","id":""}]}]}"#,
        14 => br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"provider[\"registry.terraform.io/hashicorp/aws\"].west","instances":[{"id":"b-1"}]}]}"#,
        15 => br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].west","instances":[{"id":"b-1"}]}]}"#,
        _ => b"not json",
    };
    let parsed = parse_tf_state(bytes);
    match case {
        0 => {
            let retained = matches!(
                parsed,
                Ok(TfState { resources, .. }) if resources.as_ref() == [TfResource {
                    address: "aws_bucket.b[0]".to_owned(),
                    provider: "hashicorp/aws".to_owned(),
                    resource_type: "aws_bucket".to_owned(),
                    mode: TfMode::Managed,
                    instance_key: Some(TfInstanceKey::Index(0)),
                    id: None,
                    deposed: None,
                }]
            );
            kani::cover!(retained, "managed decoder result retained");
            assert!(retained);
        }
        1 => {
            let retained = matches!(
                parsed,
                Ok(TfState { resources, .. }) if resources.as_ref() == [TfResource {
                    address: "data.aws_bucket.lookup[\"west\"]".to_owned(),
                    provider: "hashicorp/aws".to_owned(),
                    resource_type: "aws_bucket".to_owned(),
                    mode: TfMode::DataSource,
                    instance_key: Some(TfInstanceKey::Key("west".to_owned())),
                    id: None,
                    deposed: None,
                }]
            );
            kani::cover!(retained, "data source decoder result retained");
            assert!(retained);
        }
        2 => {
            kani::cover!(
                parsed == Err(TfStateError::InvalidIdentity),
                "invalid resource rejected"
            );
            assert_eq!(parsed, Err(TfStateError::InvalidIdentity));
        }
        3 => {
            kani::cover!(
                parsed == Err(TfStateError::UnsupportedVersion(99)),
                "unsupported version rejected"
            );
            assert_eq!(parsed, Err(TfStateError::UnsupportedVersion(99)));
        }
        4 => {
            let empty = TfState {
                version: 4,
                serial: 1,
                lineage: "L".to_owned(),
                resources: Vec::new().into(),
            };
            let expected = Ok(empty);
            kani::cover!(parsed == expected, "valid empty state retained");
            assert_eq!(parsed, expected);
        }
        7 | 9 => {
            let rejected = parsed == Err(TfStateError::InvalidIdentity);
            kani::cover!(case == 7 && rejected, "unknown instance status rejected");
            kani::cover!(case == 9 && rejected, "negative schema version rejected");
            assert!(rejected);
        }
        5 => {
            let retained = matches!(
                parsed,
                Ok(TfState { resources, .. }) if resources.as_ref() == [TfResource {
                    address: "aws_bucket.b".to_owned(),
                    provider: "hashicorp/aws".to_owned(),
                    resource_type: "aws_bucket".to_owned(),
                    mode: TfMode::Managed,
                    instance_key: None,
                    id: Some("bucket-1".to_owned()),
                    deposed: None,
                }]
            );
            kani::cover!(retained, "tainted managed instance retained");
            assert!(retained);
        }
        10 => {
            let retained = matches!(
                parsed,
                Ok(TfState { resources, .. }) if resources.as_ref() == [TfResource {
                    address: "aws_bucket.b[\"west\"]".to_owned(),
                    provider: r#"registry.opentofu.org/hashicorp/aws.provider["west"]"#.to_owned(),
                    resource_type: "aws_bucket".to_owned(),
                    mode: TfMode::Managed,
                    instance_key: Some(TfInstanceKey::Key("west".to_owned())),
                    id: None,
                    deposed: None,
                }]
            );
            kani::cover!(retained, "instance provider alias retained");
            assert!(retained);
        }
        11 | 12 => {
            let retained = matches!(
                parsed,
                Ok(TfState { resources, .. }) if resources.as_ref() == [TfResource {
                    address: "aws_bucket.b[\"west\"]".to_owned(),
                    provider: "hashicorp/aws".to_owned(),
                    resource_type: "aws_bucket".to_owned(),
                    mode: TfMode::Managed,
                    instance_key: Some(TfInstanceKey::Key("west".to_owned())),
                    id: None,
                    deposed: None,
                }]
            );
            kani::cover!(
                case == 11 && retained,
                "empty attributes ID treated as absent"
            );
            kani::cover!(
                case == 12 && retained,
                "empty flat attributes ID treated as absent"
            );
            assert!(retained);
        }
        13 => {
            kani::cover!(
                parsed == Err(TfStateError::InvalidIdentity),
                "empty explicit top-level id rejected"
            );
            assert_eq!(parsed, Err(TfStateError::InvalidIdentity));
        }
        14 => {
            kani::cover!(
                matches!(&parsed, Ok(TfState { resources, .. }) if resources[0].provider == "registry.terraform.io/hashicorp/aws.west"),
                "Terraform registry host survives public decoder"
            );
            assert!(matches!(
                parsed,
                Ok(TfState { resources, .. }) if resources[0].provider == "registry.terraform.io/hashicorp/aws.west"
            ));
        }
        15 => {
            kani::cover!(
                matches!(&parsed, Ok(TfState { resources, .. }) if resources[0].provider == "registry.opentofu.org/hashicorp/aws.west"),
                "OpenTofu registry host survives public decoder"
            );
            assert!(matches!(
                parsed,
                Ok(TfState { resources, .. }) if resources[0].provider == "registry.opentofu.org/hashicorp/aws.west"
            ));
        }
        6 | 8 => {
            let rejected = parsed == Err(TfStateError::MalformedState);
            kani::cover!(case == 6 && rejected, "string schema version rejected");
            kani::cover!(case == 8 && rejected, "numeric instance status rejected");
            assert!(rejected);
        }
        _ => {
            kani::cover!(
                parsed == Err(TfStateError::MalformedState),
                "malformed JSON rejected"
            );
            assert_eq!(parsed, Err(TfStateError::MalformedState));
        }
    }
}

#[kani::proof]
fn symbolic_lookup_distinguishes_absent_data_and_managed() {
    let present: bool = kani::any();
    let managed: bool = kani::any();
    let found = present.then_some(7_u16);
    let outcome = decision::lookup_state(found, managed);
    match (found, managed) {
        (None, _) => {
            kani::cover!(outcome == decision::Lookup::Absent, "absent retained");
            assert_eq!(outcome, decision::Lookup::Absent);
        }
        (Some(value), true) => {
            kani::cover!(
                outcome == decision::Lookup::Managed(value),
                "managed retained"
            );
            assert_eq!(outcome, decision::Lookup::Managed(value));
        }
        (Some(value), false) => {
            kani::cover!(
                outcome == decision::Lookup::DataSource(value),
                "data retained"
            );
            assert_eq!(outcome, decision::Lookup::DataSource(value));
        }
    }
}

#[kani::proof]
#[kani::unwind(512)]
fn production_lookup_returns_managed_data_and_absent_resources() {
    let bytes = br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"managed","provider":"hashicorp/aws","instances":[{"id":"managed-id"}]},{"mode":"data","type":"aws_s3_bucket","name":"lookup","provider":"hashicorp/aws","instances":[{"id":"data-id"}]}]}"#;
    let Ok(captured) = TfCapturedState::parse(bytes) else {
        panic!("managed and data lookup fixture did not parse");
    };
    let managed = matches!(captured.lookup_resource("aws_s3_bucket.managed"),
        TfResourceLookup::Managed(resource) if resource.address == "aws_s3_bucket.managed"
            && resource.mode == TfMode::Managed && resource.id.as_deref() == Some("managed-id"));
    let data = matches!(captured.lookup_resource("data.aws_s3_bucket.lookup"),
        TfResourceLookup::DataSource(resource) if resource.address == "data.aws_s3_bucket.lookup"
            && resource.mode == TfMode::DataSource && resource.id.as_deref() == Some("data-id"));
    let absent = captured.lookup_resource("aws_s3_bucket.absent") == TfResourceLookup::Absent;
    kani::cover!(managed, "production managed lookup reached");
    kani::cover!(data, "production data lookup reached");
    kani::cover!(absent, "production absent lookup reached");
    assert!(managed && data && absent);
}

#[kani::proof]
#[kani::unwind(512)]
fn public_decoder_keeps_terraform_and_opentofu_provider_identities_distinct() {
    let terraform = br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"terraform","provider":"provider[\"registry.terraform.io/hashicorp/aws\"].west","instances":[{"id":"b-1"}]}]}"#;
    let opentofu = br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"opentofu","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].west","instances":[{"id":"b-1"}]}]}"#;
    let terraform_state = parse_tf_state(terraform);
    let opentofu_state = parse_tf_state(opentofu);
    kani::cover!(
        matches!(&terraform_state, Ok(state) if state.resources[0].provider == "registry.terraform.io/hashicorp/aws.west"),
        "Terraform registry identity decoded"
    );
    kani::cover!(
        matches!(&opentofu_state, Ok(state) if state.resources[0].provider == "registry.opentofu.org/hashicorp/aws.west"),
        "OpenTofu registry identity decoded"
    );
    let terraform_provider = terraform_state
        .as_ref()
        .map(|state| state.resources[0].provider.as_str());
    let opentofu_provider = opentofu_state
        .as_ref()
        .map(|state| state.resources[0].provider.as_str());
    assert_eq!(
        terraform_provider,
        Ok("registry.terraform.io/hashicorp/aws.west")
    );
    assert_eq!(
        opentofu_provider,
        Ok("registry.opentofu.org/hashicorp/aws.west")
    );
    assert_ne!(terraform_provider, opentofu_provider);
}

#[kani::proof]
#[kani::unwind(96)]
fn symbolic_provider_parser_accepts_valid_and_rejects_malformed_references() {
    let valid: bool = kani::any();
    let raw = if valid {
        r#"provider["registry.terraform.io/hashicorp/aws"].west"#
    } else {
        r#"provider["registry.terraform.io/hashicorp/aws"].1west"#
    };
    let parsed = super::parse_provider(raw);
    if valid {
        kani::cover!(
            parsed.as_ref().is_ok_and(|provider| {
                provider.address == "registry.terraform.io/hashicorp/aws.west"
                    && provider.configuration.1 == "registry.terraform.io/hashicorp/aws"
                    && provider.configuration.2 == Some("west")
            }),
            "valid provider reference accepted"
        );
        assert!(parsed.as_ref().is_ok_and(|provider| {
            provider.address == "registry.terraform.io/hashicorp/aws.west"
                && provider.configuration.1 == "registry.terraform.io/hashicorp/aws"
                && provider.configuration.2 == Some("west")
        }));
    } else {
        kani::cover!(
            parsed == Err(TfStateError::InvalidIdentity),
            "malformed provider reference rejected"
        );
        assert_eq!(parsed, Err(TfStateError::InvalidIdentity));
    }
}

#[kani::proof]
fn symbolic_identity_byte_admission_enforces_exact_limit() {
    let current: usize = kani::any();
    let additional: usize = kani::any();
    let limit: usize = kani::any();
    let total = current.checked_add(additional);
    let admitted = decision::admit_identity_bytes(current, additional, limit);
    let expected = total.filter(|value| *value <= limit);
    assert_eq!(admitted, expected);
    kani::cover!(
        total == Some(limit) && admitted == Some(limit),
        "identity byte total at the limit is admitted"
    );
    kani::cover!(
        limit
            .checked_add(1)
            .is_some_and(|one_over| total == Some(one_over))
            && admitted.is_none(),
        "first identity byte over the limit is rejected"
    );
    kani::cover!(
        total.is_some_and(|value| value < limit) && admitted.is_some(),
        "identity byte total below the limit is admitted"
    );
    kani::cover!(
        total.is_none() && admitted.is_none(),
        "identity byte overflow rejected"
    );
}

macro_rules! segment {
    ($block:literal) => {
        concat!(
            $block, $block, $block, $block, $block, $block, $block, $block
        )
    };
}

#[kani::proof]
#[kani::unwind(160)]
fn symbolic_provider_inner_alias_segment_limit() {
    let at_limit: bool = kani::any();
    let canonical = if at_limit {
        concat!("hashicorp/aws.", segment!("wwwwwwwwwwwwwwww"))
    } else {
        concat!("hashicorp/aws.", segment!("wwwwwwwwwwwwwwww"), "w")
    };
    let parsed = super::parse_provider(canonical);
    if at_limit {
        let alias = segment!("wwwwwwwwwwwwwwww");
        let retained = parsed.as_ref().is_ok_and(|provider| {
            let (scope, source, actual_alias) = &provider.configuration;
            provider.address.as_ref() == canonical
                && scope.is_none()
                && source.as_ref() == "hashicorp/aws"
                && *actual_alias == Some(alias)
        });
        kani::cover!(retained, "maximum provider alias length accepted by parser");
        assert!(retained);
    } else {
        kani::cover!(
            parsed == Err(TfStateError::InvalidIdentity),
            "first over-limit provider alias rejected"
        );
        assert_eq!(parsed, Err(TfStateError::InvalidIdentity));
    }
}

#[kani::proof]
#[kani::unwind(96)]
fn symbolic_provider_inner_alias_parser_accepts_numeric_namespaces() {
    let numeric_namespace: bool = kani::any();
    let provider_valid: bool = kani::any();
    let alias_valid: bool = kani::any();
    let (canonical, expected_body) = match (numeric_namespace, provider_valid, alias_valid) {
        (false, true, true) => (
            "registry.terraform.io/hashicorp/aws.west",
            "registry.terraform.io/hashicorp/aws",
        ),
        (false, true, false) => (
            "registry.terraform.io/hashicorp/aws.1west",
            "registry.terraform.io/hashicorp/aws",
        ),
        (false, false, true) => (
            "registry.terraform.io/hashicorp/aws_.west",
            "registry.terraform.io/hashicorp/aws_",
        ),
        (false, false, false) => (
            "registry.terraform.io/hashicorp/aws_.1west",
            "registry.terraform.io/hashicorp/aws_",
        ),
        (true, true, true) => (
            "registry.terraform.io/123hashicorp/aws.west",
            "registry.terraform.io/123hashicorp/aws",
        ),
        (true, true, false) => (
            "registry.terraform.io/123hashicorp/aws.1west",
            "registry.terraform.io/123hashicorp/aws",
        ),
        (true, false, true) => (
            "registry.terraform.io/123hashicorp/aws_.west",
            "registry.terraform.io/123hashicorp/aws_",
        ),
        (true, false, false) => (
            "registry.terraform.io/123hashicorp/aws_.1west",
            "registry.terraform.io/123hashicorp/aws_",
        ),
    };
    let parsed = super::parse_provider(canonical);
    if provider_valid && alias_valid {
        let expected_address = format!("{expected_body}.west");
        kani::cover!(
            parsed.as_ref().is_ok_and(|provider| {
                provider.address == expected_address
                    && provider.configuration.1 == expected_body
                    && provider.configuration.2 == Some("west")
            }),
            "numeric and alphabetic namespaces accept valid provider aliases"
        );
        assert!(parsed.as_ref().is_ok_and(|provider| {
            provider.address == expected_address
                && provider.configuration.1 == expected_body
                && provider.configuration.2 == Some("west")
        }));
    } else {
        kani::cover!(
            parsed == Err(TfStateError::InvalidIdentity),
            "invalid provider or alias component rejected"
        );
        assert_eq!(parsed, Err(TfStateError::InvalidIdentity));
    }
}
