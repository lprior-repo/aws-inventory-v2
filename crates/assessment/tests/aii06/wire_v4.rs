use super::*;
use inventory_assessment::iac::terraform_coverage::read_state_source;
use inventory_assessment::iac::terraform_state::TfResourceLookup;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture(serial: u64, lineage: &str, provider: &str) -> Value {
    json!({
        "version": 4,
        "terraform_version": "1.10.0",
        "serial": serial,
        "lineage": lineage,
        "resources": [{
            "mode": "managed",
            "type": "aws_s3_bucket",
            "name": "assets",
            "provider": provider,
            "instances": [{
                "schema_version": 0,
                "index_key": 0,
                "create_before_destroy": false,
                "identity_schema_version": 0,
                "private": "",
                "attributes": {"id": format!("{lineage}-id")}
            }]
        }]
    })
}

fn classify(document: &Value) -> TerraformCoverage {
    let bytes = document.to_string();
    classify_state_source(StateFileEvidence::Readable(bytes.as_bytes()))
}

fn assert_exact_state(
    coverage: &TerraformCoverage,
    serial: u64,
    lineage: &str,
    address: &str,
    provider: &str,
    id: &str,
) {
    assert!(matches!(coverage, TerraformCoverage::Complete(state)
        if state.state().version() == 4
            && state.state().serial() == serial
            && state.state().lineage().as_str() == lineage
            && state.state().resources().len() == 1
            && state.state().resources()[0].address() == address
            && state.state().resources()[0].provider() == provider
            && state.state().resources()[0].id().map(String::as_str) == Some(id)
    ));
}

fn assert_malformed(coverage: TerraformCoverage) {
    assert_eq!(
        coverage,
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );
}

fn assert_invalid_identity(coverage: TerraformCoverage) {
    assert_eq!(
        coverage,
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::InvalidIdentity))
    );
}

struct WireV4FileFixture(PathBuf);

impl WireV4FileFixture {
    fn new() -> io::Result<Self> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "assessment-aii06-wire-v4-{}-{stamp}",
            std::process::id()
        ));
        fs::create_dir(&root)?;
        Ok(Self(root))
    }
}

impl Drop for WireV4FileFixture {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("failed to remove Terraform wire fixture: {error}");
        }
    }
}

fn output_numeric_state(serial: u64, lineage: &str, id: &str) -> Value {
    let mut document = fixture(serial, lineage, "hashicorp/aws");
    document["terraform_version"] = json!("v1.10.0");
    document["outputs"] = json!({
        "binary": {"value": "2p3", "type": "number"},
        "signed_decimal": {"value": "+.1e+401", "type": "number"}
    });
    document["resources"][0]["instances"][0]["attributes"]["id"] = json!(id);
    document
}

fn typed_numeric_sensitivity_state(serial: u64, lineage: &str, id: &str, token: &str) -> Value {
    let mut document = fixture(serial, lineage, "hashicorp/aws");
    document["terraform_version"] = json!("v1.10.0");
    document["resources"][0]["instances"][0]["attributes"]["id"] = json!(id);
    document["resources"][0]["instances"][0]["sensitive_attributes"] = json!([[
        {"type": "get_attr", "value": "id"},
        {"type": "index", "value": {"type": "number", "value": token}}
    ]]);
    document
}

fn assert_sensitive_state(coverage: &TerraformCoverage, serial: u64, lineage: &str) {
    assert!(matches!(coverage, TerraformCoverage::Complete(state)
        if state.state().version() == 4
            && state.state().serial() == serial
            && state.state().lineage().as_str() == lineage
            && matches!(state.state().resources(), [resource]
                if resource.address() == "aws_s3_bucket.assets[0]"
                    && resource.provider() == "hashicorp/aws"
                    && resource.id().is_none())));
}

fn assert_malformed_replayed(document: &Value, path: &Path) -> io::Result<()> {
    let expected =
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState));
    assert_eq!(classify(document), expected);
    assert_eq!(classify(document), expected);
    let bytes = document.to_string().into_bytes();
    fs::write(path, bytes)?;
    assert_eq!(read_state_source(Some(path)), expected);
    assert_eq!(read_state_source(Some(path)), expected);
    Ok(())
}

#[test]
fn cty_output_numeric_strings_accept_binary_and_signed_decimal_replay() -> io::Result<()> {
    let fixture = WireV4FileFixture::new()?;
    let path = fixture.0.join("state.tfstate");
    let accepted_document = output_numeric_state(110, "cty-output-valid", "cty-output-id");
    let accepted = classify(&accepted_document);
    assert_exact_state(
        &accepted,
        110,
        "cty-output-valid",
        "aws_s3_bucket.assets[0]",
        "hashicorp/aws",
        "cty-output-id",
    );
    assert_eq!(classify(&accepted_document), accepted);
    let accepted_bytes = accepted_document.to_string().into_bytes();
    fs::write(&path, accepted_bytes)?;
    assert_eq!(read_state_source(Some(&path)), accepted);
    assert_eq!(read_state_source(Some(&path)), accepted);

    for (index, token) in ["2p", "2p+3x", "9e646456992"].into_iter().enumerate() {
        let mut invalid = accepted_document.clone();
        invalid["outputs"]["binary"]["value"] = json!(token);
        assert_malformed_replayed(&invalid, &path)?;

        let serial = 111 + index as u64;
        let recovered_document =
            output_numeric_state(serial, "cty-output-recovered", "cty-output-recovered-id");
        let recovered = classify(&recovered_document);
        assert_exact_state(
            &recovered,
            serial,
            "cty-output-recovered",
            "aws_s3_bucket.assets[0]",
            "hashicorp/aws",
            "cty-output-recovered-id",
        );
        let recovered_bytes = recovered_document.to_string().into_bytes();
        fs::write(&path, recovered_bytes)?;
        assert_eq!(read_state_source(Some(&path)), recovered);
        assert_eq!(read_state_source(Some(&path)), recovered);
    }
    Ok(())
}

#[test]
fn typed_cty_numeric_sensitivity_accepts_binary_and_signed_decimal_replay() -> io::Result<()> {
    let fixture = WireV4FileFixture::new()?;
    let path = fixture.0.join("state.tfstate");
    let accepted_tokens = ["2p3", "+.1e+401"];
    for (index, token) in accepted_tokens.into_iter().enumerate() {
        let serial = 120 + index as u64;
        let lineage = format!("typed-cty-valid-{serial}");
        let id = format!("typed-cty-secret-{serial}");
        let accepted = typed_numeric_sensitivity_state(serial, &lineage, &id, token);
        let coverage = classify(&accepted);
        assert_sensitive_state(&coverage, serial, &lineage);
        assert!(!format!("{coverage:?}").contains(&id));
        assert_eq!(classify(&accepted), coverage);
        let accepted_bytes = accepted.to_string().into_bytes();
        fs::write(&path, accepted_bytes)?;
        let file_coverage = read_state_source(Some(&path));
        assert_sensitive_state(&file_coverage, serial, &lineage);
        assert_eq!(read_state_source(Some(&path)), file_coverage);

        for (invalid_index, invalid_token) in ["2p", "2p+3x", "9e646456992"].into_iter().enumerate()
        {
            let invalid = typed_numeric_sensitivity_state(
                serial + 10 + invalid_index as u64,
                "typed-cty-invalid",
                "typed-cty-hidden-invalid-id",
                invalid_token,
            );
            assert_malformed_replayed(&invalid, &path)?;

            let recovery_serial = serial + 20 + invalid_index as u64;
            let recovery_lineage = format!("typed-cty-recovered-{recovery_serial}");
            let recovery_id = format!("typed-cty-recovered-id-{recovery_serial}");
            let recovered = typed_numeric_sensitivity_state(
                recovery_serial,
                &recovery_lineage,
                &recovery_id,
                token,
            );
            let recovered_coverage = classify(&recovered);
            assert_sensitive_state(&recovered_coverage, recovery_serial, &recovery_lineage);
            assert!(!format!("{recovered_coverage:?}").contains(&recovery_id));
            assert_eq!(classify(&recovered), recovered_coverage);
            let recovered_bytes = recovered.to_string().into_bytes();
            fs::write(&path, recovered_bytes)?;
            let file_recovered = read_state_source(Some(&path));
            assert_sensitive_state(&file_recovered, recovery_serial, &recovery_lineage);
            assert_eq!(read_state_source(Some(&path)), file_recovered);
        }
    }
    Ok(())
}

#[test]
fn terraform_v4_instance_wire_fields_reject_malformed_values_and_recover() {
    let valid = fixture(70, "wire-fields-valid", "hashicorp/aws");
    let accepted = classify(&valid);
    assert_exact_state(
        &accepted,
        70,
        "wire-fields-valid",
        "aws_s3_bucket.assets[0]",
        "hashicorp/aws",
        "wire-fields-valid-id",
    );

    for (field, value) in [
        ("create_before_destroy", json!(true)),
        ("identity_schema_version", json!(1)),
        ("skip_destroy", json!(true)),
        ("skip_destroy", json!(false)),
        ("skip_destroy", json!(null)),
    ] {
        let mut valid_with_optional_wire_field = valid.clone();
        valid_with_optional_wire_field["resources"][0]["instances"][0][field] = value;
        assert_exact_state(
            &classify(&valid_with_optional_wire_field),
            70,
            "wire-fields-valid",
            "aws_s3_bucket.assets[0]",
            "hashicorp/aws",
            "wire-fields-valid-id",
        );
    }

    let malformed_fields = [
        ("create_before_destroy", json!(42)),
        ("create_before_destroy", json!("true")),
        ("identity_schema_version", json!("1")),
        ("identity_schema_version", json!(-1)),
        ("private", json!("!")),
        ("private", json!(42)),
        ("skip_destroy", json!(42)),
        ("skip_destroy", json!("true")),
    ];
    for (index, (field, invalid_value)) in malformed_fields.into_iter().enumerate() {
        let mut invalid = valid.clone();
        invalid["resources"][0]["instances"][0][field] = invalid_value;
        assert_malformed(classify(&invalid));

        let recovery_serial = 71 + index as u64;
        let recovered = fixture(recovery_serial, "wire-fields-recovered", "hashicorp/aws");
        assert_exact_state(
            &classify(&recovered),
            recovery_serial,
            "wire-fields-recovered",
            "aws_s3_bucket.assets[0]",
            "hashicorp/aws",
            "wire-fields-recovered-id",
        );
    }
}

#[test]
fn later_instance_identity_accepts_object_null_and_omission_but_rejects_scalars() {
    let mut document = fixture(70, "later-identity-valid", "hashicorp/aws");
    document["resources"][0]["instances"] = json!([
        {"index_key": 0, "attributes": {"id": "first-id"}},
        {"index_key": 1, "attributes": {"id": "later-id"}, "identity": {"id": "provider-id"}}
    ]);
    let accepted = classify(&document);
    let is_exact_state = |coverage: &TerraformCoverage| {
        matches!(coverage, TerraformCoverage::Complete(state)
            if state.state().version() == 4
                && state.state().serial() == 70
                && state.state().lineage() == "later-identity-valid"
                && matches!(state.state().resources(), [first, later]
                    if first.address() == "aws_s3_bucket.assets[0]"
                        && first.id().map(String::as_str) == Some("first-id")
                        && later.address() == "aws_s3_bucket.assets[1]"
                        && later.id().map(String::as_str) == Some("later-id")))
    };
    assert!(is_exact_state(&accepted));
    assert!(!format!("{accepted:?}").contains("provider-id"));

    for identity in [Some(json!({"id": "provider-id"})), Some(Value::Null), None] {
        let instance = document["resources"][0]["instances"][1]
            .as_object_mut()
            .expect("later instance remains an object");
        if let Some(identity) = identity {
            instance.insert("identity".to_owned(), identity);
        } else {
            instance.remove("identity");
        }
        let coverage = classify(&document);
        assert!(is_exact_state(&coverage));
        assert_eq!(coverage, accepted);
    }

    document["resources"][0]["instances"][1]["identity"] = json!(42);
    assert_malformed(classify(&document));

    let mut recovered = fixture(71, "later-identity-recovered", "hashicorp/aws");
    recovered["resources"][0]["instances"] = json!([
        {"index_key": 0, "attributes": {"id": "recovered-first-id"}},
        {"index_key": 1, "attributes": {"id": "recovered-later-id"}, "identity": {}}
    ]);
    let recovered_coverage = classify(&recovered);
    assert!(
        matches!(recovered_coverage, TerraformCoverage::Complete(state)
        if state.state().serial() == 71
            && state.state().lineage() == "later-identity-recovered"
            && matches!(state.state().resources(), [first, later]
                if first.id().map(String::as_str) == Some("recovered-first-id")
                    && later.id().map(String::as_str) == Some("recovered-later-id")))
    );
}

#[test]
fn terraform_v4_private_bytes_accept_go_base64_and_reject_invalid_padding() {
    let valid_encodings = ["AQ==", "AQI=", "AQID", "BAUGBwgJ", "A\r\nQ==", "AQI=\r\n"];
    for (index, encoded) in valid_encodings.into_iter().enumerate() {
        let mut valid = fixture(index as u64, "private-valid", "hashicorp/aws");
        valid["resources"][0]["instances"][0]["private"] = json!(encoded);
        let accepted = classify(&valid);
        assert_exact_state(
            &accepted,
            index as u64,
            "private-valid",
            "aws_s3_bucket.assets[0]",
            "hashicorp/aws",
            "private-valid-id",
        );
    }

    let valid = fixture(80, "private-recovery", "hashicorp/aws");
    let accepted = classify(&valid);
    assert!(matches!(accepted, TerraformCoverage::Complete(_)));
    for (index, encoded) in [
        "AQ=", "AQ===", "A=AA", "AQ=Z", "AQI==", "AQID=", "AQ!D", "AQ I=", "AQ\tI=",
    ]
    .into_iter()
    .enumerate()
    {
        let mut invalid = valid.clone();
        invalid["resources"][0]["instances"][0]["private"] = json!(encoded);
        assert_malformed(classify(&invalid));

        let recovery_serial = 81 + index as u64;
        let recovered = fixture(recovery_serial, "private-recovered", "hashicorp/aws");
        assert_exact_state(
            &classify(&recovered),
            recovery_serial,
            "private-recovered",
            "aws_s3_bucket.assets[0]",
            "hashicorp/aws",
            "private-recovered-id",
        );
    }
}

#[test]
fn empty_terraform_version_is_valid_and_recovery_is_fresh() {
    let mut unset_version = fixture(90, "unset-version", "hashicorp/aws");
    unset_version["terraform_version"] = json!("");
    assert_exact_state(
        &classify(&unset_version),
        90,
        "unset-version",
        "aws_s3_bucket.assets[0]",
        "hashicorp/aws",
        "unset-version-id",
    );

    let mut invalid = fixture(91, "invalid-version", "hashicorp/aws");
    invalid["terraform_version"] = json!(false);
    assert_malformed(classify(&invalid));
    let mut recovered = fixture(92, "version-recovered", "hashicorp/aws");
    recovered["terraform_version"] = json!("");
    assert_exact_state(
        &classify(&recovered),
        92,
        "version-recovered",
        "aws_s3_bucket.assets[0]",
        "hashicorp/aws",
        "version-recovered-id",
    );
}

#[test]
fn status_empty_is_ready_and_unknown_status_is_invalid_identity() {
    let mut ready = fixture(93, "status-empty", "hashicorp/aws");
    ready["resources"][0]["instances"][0]["status"] = json!("");
    assert_exact_state(
        &classify(&ready),
        93,
        "status-empty",
        "aws_s3_bucket.assets[0]",
        "hashicorp/aws",
        "status-empty-id",
    );

    let mut not_a_wire_status = fixture(94, "status-ready", "hashicorp/aws");
    not_a_wire_status["resources"][0]["instances"][0]["status"] = json!("ready");
    assert_invalid_identity(classify(&not_a_wire_status));
}

#[test]
fn later_instance_provider_faults_reject_coverage_and_recover_exact_lookup() {
    let mut document = fixture(
        95,
        "instance-provider",
        "registry.opentofu.org/hashicorp/aws.regional",
    );
    let selected = r#"provider["registry.opentofu.org/hashicorp/aws"].regional["east"]"#;
    document["resources"][0]["instances"] = json!([
        {"index_key": "west", "attributes": {"id": "bucket-west"}},
        {"index_key": "east", "provider": selected, "attributes": {"id": "bucket-east"}},
    ]);
    let accepted = classify(&document);
    let TerraformCoverage::Complete(state) = &accepted else {
        panic!("matching provider configuration with an instance key must be complete");
    };
    assert_eq!(state.state().resources().len(), 2);
    for (address, provider, id) in [
        (
            r#"aws_s3_bucket.assets["west"]"#,
            "registry.opentofu.org/hashicorp/aws.regional",
            "bucket-west",
        ),
        (
            r#"aws_s3_bucket.assets["east"]"#,
            r#"registry.opentofu.org/hashicorp/aws.regional["east"]"#,
            "bucket-east",
        ),
    ] {
        assert!(matches!(
            state.lookup_resource(address),
            TfResourceLookup::Managed(resource)
                if resource.provider() == provider && resource.id().map(String::as_str) == Some(id)
        ));
    }

    for misplaced in [
        selected,
        r#"provider["registry.opentofu.org/hashicorp/aws"].regional[0]"#,
        r#"module.network.provider["registry.opentofu.org/hashicorp/aws"].regional["east"]"#,
    ] {
        document["resources"][0]["provider"] = json!(misplaced);
        assert_invalid_identity(classify(&document));
        document["resources"][0]["provider"] =
            json!("registry.opentofu.org/hashicorp/aws.regional");
        assert_eq!(classify(&document), accepted);
    }

    let aliasless_key = r#"provider["registry.opentofu.org/hashicorp/aws"]["east"]"#;
    document["resources"][0]["instances"][1]["provider"] = json!(aliasless_key);
    assert_invalid_identity(classify(&document));
    document["resources"][0]["instances"][1]["provider"] = json!(selected);
    assert_eq!(classify(&document), accepted);

    for (provider, expected) in [
        (Value::Null, TfStateError::MalformedState),
        (json!(7), TfStateError::MalformedState),
        (json!("provider["), TfStateError::InvalidIdentity),
        (
            json!(r#"provider["registry.opentofu.org/hashicorp/aws"].other["east"]"#),
            TfStateError::InvalidIdentity,
        ),
    ] {
        document["resources"][0]["instances"][1]["provider"] = provider;
        assert_eq!(
            classify(&document),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(expected))
        );
        document["resources"][0]["instances"][1]["provider"] = json!(selected);
        assert_eq!(classify(&document), accepted);
    }
}

#[test]
fn legacy_registry_namespace_is_specific_to_the_terraform_registry() {
    let state = fixture(
        99,
        "legacy-registry",
        r#"provider["registry.terraform.io/-/aws"]"#,
    );
    let capture = || classify(&state);
    let TerraformCoverage::Complete(valid) = capture() else {
        panic!("legacy Terraform registry namespace must be recognized");
    };
    assert_eq!(
        valid.state().resources()[0].provider(),
        "registry.terraform.io/-/aws"
    );
    for other in ["registry.example.org/-/aws", "-/aws"] {
        let invalid = fixture(100, "other-registry", other);
        assert!(matches!(classify(&invalid), TerraformCoverage::Failed(_)));
    }
    assert_eq!(capture(), TerraformCoverage::Complete(valid));
}

#[test]
fn opentofu_default_registry_and_legacy_module_provider_aliases_preserve_scope() {
    let default_registry = fixture(
        101,
        "opentofu-default-registry",
        r#"provider["registry.opentofu.org/-/aws"]"#,
    );
    let TerraformCoverage::Complete(default_state) = classify(&default_registry) else {
        panic!("OpenTofu default registry address must be recognized");
    };
    assert_eq!(
        default_state.state().resources()[0].provider(),
        "registry.opentofu.org/-/aws"
    );
    assert_eq!(
        default_state.state().resources()[0]
            .id()
            .map(String::as_str),
        Some("opentofu-default-registry-id")
    );

    for other in ["registry.example.org/-/aws", "-/aws"] {
        let invalid = fixture(102, "other-registry", other);
        assert!(matches!(classify(&invalid), TerraformCoverage::Failed(_)));
    }

    let mut document = fixture(100, "legacy-provider", "provider.aws.west");
    document["resources"][0]["instances"][0]["provider"] = json!("provider.aws.west");
    let root_resource = document["resources"][0].clone();
    let module_resource = json!({
        "mode": "managed",
        "type": "aws_s3_bucket",
        "name": "module_assets",
        "module": "module.foo",
        "provider": "module.foo.provider.aws.west",
        "instances": [{
            "schema_version": 0,
            "index_key": 0,
            "provider": "module.foo.provider.aws.west",
            "attributes": {"id": "legacy-module-id"}
        }]
    });
    document["resources"] = json!([root_resource, module_resource]);

    let coverage = classify(&document);
    let TerraformCoverage::Complete(state) = coverage else {
        panic!("legacy provider traversals must be complete state evidence");
    };
    assert_eq!(state.state().serial(), 100);
    assert_eq!(state.state().lineage(), "legacy-provider");
    assert_eq!(state.state().resources().len(), 2);
    assert_eq!(
        state.state().resources()[0].address(),
        "aws_s3_bucket.assets[0]"
    );
    assert_eq!(state.state().resources()[0].provider(), "provider.aws.west");
    assert_eq!(
        state.state().resources()[0].id().map(String::as_str),
        Some("legacy-provider-id")
    );
    assert_eq!(
        state.state().resources()[1].address(),
        "module.foo.aws_s3_bucket.module_assets[0]"
    );
    assert_eq!(
        state.state().resources()[1].provider(),
        "module.foo.provider.aws.west"
    );
    assert_eq!(
        state.state().resources()[1].id().map(String::as_str),
        Some("legacy-module-id")
    );
    assert_eq!(classify(&document), TerraformCoverage::Complete(state));
}
