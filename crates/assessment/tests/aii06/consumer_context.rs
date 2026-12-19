use super::*;
use inventory_assessment::iac::terraform_coverage::read_state_source;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

struct FileFixture(PathBuf);

impl FileFixture {
    fn new() -> io::Result<Self> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "assessment-aii06-consumer-{}-{stamp}",
            std::process::id()
        ));
        fs::create_dir(&root)?;
        Ok(Self(root))
    }
}

impl Drop for FileFixture {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("failed to remove Terraform consumer fixture: {error}");
        }
    }
}

fn consumer_state_with_outputs(serial: u64, lineage: &str, outputs: Value) -> Vec<u8> {
    json!({
        "version": 4,
        "serial": serial,
        "lineage": lineage,
        "outputs": outputs,
        "resources": []
    })
    .to_string()
    .into_bytes()
}

#[test]
fn provider_mismatch_is_rejected_on_repeated_parser_and_consumer_admission() {
    let mut document = json!({
        "version": 4,
        "serial": 16,
        "lineage": "provider-mismatch-replay",
        "resources": [resource("assets", "first-instance")]
    });
    document["resources"][0]["provider"] = json!("hashicorp/aws.regional");
    document["resources"][0]["instances"] = json!([
        {
            "index_key": 0,
            "provider": "hashicorp/aws.regional",
            "attributes": {"id": "first-instance"}
        },
        {
            "index_key": 1,
            "provider": "hashicorp/aws.regional",
            "attributes": {"id": "second-instance"}
        }
    ]);
    let valid_bytes = document.to_string().into_bytes();
    let parsed = TfCapturedState::parse(&valid_bytes).expect("valid provider state parses");
    let accepted = classify_state_source(StateFileEvidence::Readable(&valid_bytes));
    assert_eq!(accepted, TerraformCoverage::Complete(parsed.clone()));
    assert!(matches!(
        &accepted,
        TerraformCoverage::Complete(state)
            if state.state().serial() == 16
                && state.state().lineage() == "provider-mismatch-replay"
                && matches!(state.state().resources(), [first, second]
                    if first.provider() == "hashicorp/aws.regional"
                        && first.id().map(String::as_str) == Some("first-instance")
                        && second.provider() == "hashicorp/aws.regional"
                        && second.id().map(String::as_str) == Some("second-instance"))
    ));

    document["resources"][0]["instances"][1]["provider"] = json!("hashicorp/aws.other");
    let mismatch_bytes = document.to_string().into_bytes();
    let rejected =
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::InvalidIdentity));
    assert_eq!(
        TfCapturedState::parse(&mismatch_bytes),
        Err(TfStateError::InvalidIdentity)
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&mismatch_bytes)),
        rejected
    );
    assert_eq!(
        TfCapturedState::parse(&mismatch_bytes),
        Err(TfStateError::InvalidIdentity)
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&mismatch_bytes)),
        rejected
    );

    document["resources"][0]["instances"][1]["provider"] = json!("hashicorp/aws.regional");
    let recovered_bytes = document.to_string().into_bytes();
    assert_eq!(TfCapturedState::parse(&recovered_bytes), Ok(parsed));
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&recovered_bytes)),
        accepted
    );
}

#[test]
fn numeric_instance_identity_is_rejected_and_parser_recovers_to_distinct_state() {
    let mut document: serde_json::Value =
        serde_json::from_slice(&valid_state(19, "parser-first-state", "parser-first-id"))
            .expect("valid nonempty state fixture");
    let first_bytes = document.to_string().into_bytes();
    let first = TfCapturedState::parse(&first_bytes).expect("valid state parses");
    assert!(matches!(
        &first,
        state if state.state().serial() == 19
            && state.state().lineage() == "parser-first-state"
            && matches!(state.state().resources(), [resource]
                if resource.id().map(String::as_str) == Some("parser-first-id"))
    ));
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&first_bytes)),
        TerraformCoverage::Complete(first.clone())
    );

    document["resources"][0]["instances"][0]["id"] = json!(42);
    let invalid_bytes = document.to_string().into_bytes();
    assert_eq!(
        TfCapturedState::parse(&invalid_bytes),
        Err(TfStateError::MalformedState)
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&invalid_bytes)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );

    document["serial"] = json!(20);
    document["lineage"] = json!("parser-recovered-state");
    assert_eq!(
        document["resources"][0]["instances"][0]
            .as_object_mut()
            .expect("instance remains an object")
            .remove("id"),
        Some(json!(42))
    );
    document["resources"][0]["instances"][0]["attributes"]["id"] = json!("parser-recovered-id");
    let recovered_bytes = document.to_string().into_bytes();
    let recovered = TfCapturedState::parse(&recovered_bytes).expect("distinct state parses");
    assert_ne!(recovered, first);
    assert!(matches!(
        &recovered,
        state if state.state().serial() == 20
            && state.state().lineage() == "parser-recovered-state"
            && matches!(state.state().resources(), [resource]
                if resource.id().map(String::as_str) == Some("parser-recovered-id"))
    ));
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&recovered_bytes)),
        TerraformCoverage::Complete(recovered)
    );
}

#[test]
fn numeric_overflow_cannot_reuse_the_prior_file_capture() -> io::Result<()> {
    let fixture = FileFixture::new()?;
    let path = fixture.0.join("index.tfstate");
    for (typed, quoted) in [(false, false), (true, false), (true, true)] {
        for (serial, token) in [
            (40, "8e646456992"),
            (41, "9e646456992"),
            (42, "0e1000000000"),
        ] {
            let bytes = state_with_sensitive_numeric_index(
                typed,
                quoted,
                token,
                serial,
                "index-lineage",
                "hidden-index-id",
            );
            let text = std::str::from_utf8(&bytes).map_err(io::Error::other)?;
            let raw = if quoted {
                format!("\"{token}\"")
            } else {
                token.to_owned()
            };
            assert!(text.contains(&format!("\"value\":{raw}")));
            fs::write(&path, bytes)?;
            let result = read_state_source(Some(&path));
            if serial == 41 {
                assert_eq!(
                    result,
                    TerraformCoverage::Failed(CoverageFailure::InvalidState(
                        TfStateError::MalformedState,
                    ))
                );
            } else {
                assert!(matches!(&result, TerraformCoverage::Complete(state)
                    if state.state().serial() == serial
                        && matches!(state.state().resources(), [row] if row.id().is_none())));
            }
            assert!(!format!("{result:?}").contains("hidden-index-id"));
        }
    }
    Ok(())
}

#[test]
fn opentofu_depends_on_rejects_late_wrong_shape_and_recovers_on_both_consumers() -> io::Result<()> {
    let fixture = FileFixture::new()?;
    let path = fixture.0.join("state.tfstate");
    let outputs = json!({
        "bucket_name": {"value": "assets", "type": "string", "sensitive": false}
    });
    let check_results = json!([{
        "object_kind": "output",
        "config_addr": "output.bucket_name",
        "status": "pass",
        "objects": [{"object_addr": "output.bucket_name", "status": "pass"}]
    }]);
    let mut document = json!({
        "version": 4,
        "terraform_version": "1.10.0",
        "serial": 80,
        "lineage": "depends-on-valid",
        "outputs": outputs,
        "check_results": check_results,
        "resources": [{
            "mode": "managed",
            "type": "aws_s3_bucket",
            "name": "assets",
            "provider": "registry.terraform.io/hashicorp/aws",
            "instances": [
                {
                    "schema_version": 0,
                    "index_key": 0,
                    "private": "",
                    "dependencies": ["module.net[0].aws_s3_bucket.source"],
                    "depends_on": ["aws_s3_bucket.source"],
                    "attributes": {"id": "first-depends-on-id"}
                },
                {
                    "schema_version": 0,
                    "index_key": 1,
                    "private": "",
                    "dependencies": ["module.net[0].aws_s3_bucket.source"],
                    "depends_on": ["aws_s3_bucket.source"],
                    "attributes": {"id": "later-depends-on-id"}
                }
            ]
        }]
    });
    let assert_complete = |coverage: &TerraformCoverage, serial, lineage, ids: [&str; 2]| {
        assert!(matches!(coverage, TerraformCoverage::Complete(state)
            if state.state().serial() == serial
                && state.state().lineage().as_str() == lineage
                && matches!(state.state().resources(), [first, later]
                    if first.address() == "aws_s3_bucket.assets[0]"
                        && first.id().map(String::as_str) == Some(ids[0])
                        && later.address() == "aws_s3_bucket.assets[1]"
                        && later.id().map(String::as_str) == Some(ids[1]))));
    };
    let valid_bytes = document.to_string().into_bytes();
    let valid = classify_state_source(StateFileEvidence::Readable(&valid_bytes));
    assert_complete(
        &valid,
        80,
        "depends-on-valid",
        ["first-depends-on-id", "later-depends-on-id"],
    );
    assert_eq!(document["terraform_version"], "1.10.0");
    assert_eq!(document["outputs"], outputs);
    assert_eq!(document["check_results"], check_results);

    document["resources"][0]["instances"][1]["depends_on"] = json!(42);
    let invalid_bytes = document.to_string().into_bytes();
    let invalid =
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState));
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&invalid_bytes)),
        invalid
    );

    document["serial"] = json!(81);
    document["lineage"] = json!("depends-on-recovered");
    document["resources"][0]["instances"][0]["attributes"]["id"] =
        json!("recovered-first-depends-on-id");
    document["resources"][0]["instances"][1]["attributes"]["id"] =
        json!("recovered-later-depends-on-id");
    document["resources"][0]["instances"][1]["depends_on"] =
        json!(["aws_s3_bucket.recovered_source"]);
    let recovered_bytes = document.to_string().into_bytes();
    let recovered = classify_state_source(StateFileEvidence::Readable(&recovered_bytes));
    assert_complete(
        &recovered,
        81,
        "depends-on-recovered",
        [
            "recovered-first-depends-on-id",
            "recovered-later-depends-on-id",
        ],
    );
    assert_eq!(document["terraform_version"], "1.10.0");
    assert_eq!(document["outputs"], outputs);
    assert_eq!(document["check_results"], check_results);

    fs::write(&path, &valid_bytes)?;
    let file_valid = read_state_source(Some(&path));
    assert_complete(
        &file_valid,
        80,
        "depends-on-valid",
        ["first-depends-on-id", "later-depends-on-id"],
    );
    fs::remove_file(&path)?;
    fs::create_dir(&path)?;
    assert_eq!(
        read_state_source(Some(&path)),
        TerraformCoverage::Failed(CoverageFailure::ReadFailed)
    );

    fs::remove_dir(&path)?;
    fs::write(&path, &invalid_bytes)?;
    assert_eq!(read_state_source(Some(&path)), invalid);
    fs::write(&path, &recovered_bytes)?;
    let file_recovered = read_state_source(Some(&path));
    assert_complete(
        &file_recovered,
        81,
        "depends-on-recovered",
        [
            "recovered-first-depends-on-id",
            "recovered-later-depends-on-id",
        ],
    );
    assert_eq!(file_recovered, recovered);

    document["resources"][0]["instances"][1]["dependencies"] =
        json!(["module.net[0].aws_s3_bucket.source[0]"]);
    document["resources"][0]["instances"][1]["depends_on"] =
        json!(["module.net[0].aws_s3_bucket.source[9223372036854775807]"]);
    fs::write(&path, document.to_string())?;
    assert_eq!(
        read_state_source(Some(&path)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );

    document["serial"] = json!(82);
    document["lineage"] = json!("depends-on-range-recovered");
    document["resources"][0]["instances"][1]["dependencies"] =
        json!(["module.net[0].aws_s3_bucket.source"]);
    document["resources"][0]["instances"][1]["depends_on"] =
        json!(["aws_s3_bucket.source[9223372036854775807]"]);
    let signed_max_bytes = document.to_string().into_bytes();
    fs::write(&path, &signed_max_bytes)?;
    let signed_max = read_state_source(Some(&path));
    assert_complete(
        &signed_max,
        82,
        "depends-on-range-recovered",
        [
            "recovered-first-depends-on-id",
            "recovered-later-depends-on-id",
        ],
    );

    document["serial"] = json!(83);
    document["lineage"] = json!("depends-on-overflow-rejected");
    document["resources"][0]["instances"][1]["depends_on"] =
        json!(["aws_s3_bucket.source[9223372036854775808]"]);
    fs::write(&path, document.to_string())?;
    assert_eq!(
        read_state_source(Some(&path)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );
    fs::write(&path, &signed_max_bytes)?;
    assert_eq!(read_state_source(Some(&path)), signed_max);
    Ok(())
}

#[test]
fn file_consumer_preserves_root_module_parity_and_rejects_invalid_version_after_success()
-> io::Result<()> {
    let fixture = FileFixture::new()?;
    let path = fixture.0.join("state.tfstate");
    let mut document = json!({
        "version": 4,
        "terraform_version": "1.10.0",
        "serial": 84,
        "lineage": "root-module-file-parity",
        "resources": [resource("assets", "root-module-file-id")]
    });
    fs::write(&path, document.to_string())?;
    let absent_module = read_state_source(Some(&path));
    assert_exact_single_resource_state(
        &absent_module,
        84,
        "root-module-file-parity",
        "assets",
        "root-module-file-id",
    );

    document["resources"][0]["module"] = json!("");
    fs::write(&path, document.to_string())?;
    let empty_module = read_state_source(Some(&path));
    assert_eq!(empty_module, absent_module);

    document["terraform_version"] = json!(false);
    fs::write(&path, document.to_string())?;
    assert_eq!(
        read_state_source(Some(&path)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );

    document["serial"] = json!(85);
    document["lineage"] = json!("root-module-file-recovered");
    document["terraform_version"] = json!("1.10.1");
    document["resources"][0]["instances"][0]["attributes"]["id"] =
        json!("root-module-file-recovered-id");
    let recovered_bytes = document.to_string().into_bytes();
    fs::write(&path, &recovered_bytes)?;
    let recovered = read_state_source(Some(&path));
    assert_exact_single_resource_state(
        &recovered,
        85,
        "root-module-file-recovered",
        "assets",
        "root-module-file-recovered-id",
    );
    assert_eq!(
        recovered,
        classify_state_source(StateFileEvidence::Readable(&recovered_bytes))
    );
    Ok(())
}

#[test]
fn file_consumer_rechecks_same_path_after_unreadable_and_invalid_evidence() -> io::Result<()> {
    let fixture = FileFixture::new()?;
    let path = fixture.0.join("state.tfstate");

    let first = valid_state(17, "file-consumer-first", "first-file-id");
    fs::write(&path, &first)?;
    let accepted = read_state_source(Some(&path));
    assert!(matches!(
        &accepted,
        TerraformCoverage::Complete(state)
            if state.state().serial() == 17
                && state.state().lineage() == "file-consumer-first"
                && state.state().resources().len() == 1
                && state.state().resources()[0].id().map(String::as_str) == Some("first-file-id")
    ));
    assert_eq!(read_state_source(Some(&path)), accepted);

    fs::remove_file(&path)?;
    fs::create_dir(&path)?;
    assert_eq!(
        read_state_source(Some(&path)),
        TerraformCoverage::Failed(CoverageFailure::ReadFailed)
    );

    fs::remove_dir(&path)?;
    let mut malformed: serde_json::Value =
        serde_json::from_slice(&first).expect("valid nonempty state fixture");
    malformed["resources"][0]["instances"][0]["id"] = json!(42);
    fs::write(&path, malformed.to_string())?;
    assert_eq!(
        read_state_source(Some(&path)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );

    let replacement = valid_state(18, "file-consumer-replacement", "replacement-file-id");
    fs::write(&path, &replacement)?;
    let recovered = read_state_source(Some(&path));
    assert!(matches!(
        &recovered,
        TerraformCoverage::Complete(state)
            if state.state().serial() == 18
                && state.state().lineage() == "file-consumer-replacement"
                && matches!(state.state().resources(), [resource]
                    if resource.id().map(String::as_str) == Some("replacement-file-id"))
    ));
    assert_eq!(
        recovered,
        classify_state_source(StateFileEvidence::Readable(&replacement))
    );
    assert_eq!(read_state_source(Some(&path)), recovered);

    Ok(())
}

#[test]
fn file_consumer_rejects_later_scalar_identity_and_recovers_same_path() -> io::Result<()> {
    let fixture = FileFixture::new()?;
    let path = fixture.0.join("state.tfstate");
    let mut document = json!({
        "version": 4,
        "serial": 68,
        "lineage": "identity-replay-first",
        "resources": [resource("assets", "unused")]
    });
    document["resources"][0]["instances"] = json!([
        {"index_key": 0, "id": "retired-id", "deposed": "zzzzzzzz"},
        {"index_key": 0, "attributes": {"id": "active-id"}},
        {"index_key": 1, "attributes": {"id": "later-id"}, "identity": {"id": "provider-id"}}
    ]);
    fs::write(&path, document.to_string())?;
    let accepted = read_state_source(Some(&path));
    let TerraformCoverage::Complete(captured) = &accepted else {
        panic!("object-valued later instance identity must be accepted");
    };
    assert_eq!(captured.state().serial(), 68);
    assert_eq!(captured.state().lineage(), "identity-replay-first");
    assert!(!format!("{accepted:?}").contains("provider-id"));
    assert!(matches!(
        captured.state().resources(),
        [deposed, active, later]
            if deposed.address() == "aws_s3_bucket.assets[0]"
                && deposed.deposed().map(|key| key.as_str()) == Some("zzzzzzzz")
                && deposed.id().map(String::as_str) == Some("retired-id")
                && active.address() == "aws_s3_bucket.assets[0]"
                && active.deposed().is_none()
                && active.id().map(String::as_str) == Some("active-id")
                && later.address() == "aws_s3_bucket.assets[1]"
                && later.id().map(String::as_str) == Some("later-id")
    ));
    assert!(matches!(
        captured.lookup_resource("aws_s3_bucket.assets[0]"),
        inventory_assessment::iac::terraform_state::TfResourceLookup::Managed(resource)
            if resource.id().map(String::as_str) == Some("active-id")
                && resource.deposed().is_none()
    ));

    for identity in [Some(Value::Null), None] {
        let instance = document["resources"][0]["instances"][2]
            .as_object_mut()
            .expect("later instance remains an object");
        if let Some(identity) = identity {
            instance.insert("identity".to_owned(), identity);
        } else {
            instance.remove("identity");
        }
        fs::write(&path, document.to_string())?;
        let coverage = read_state_source(Some(&path));
        assert!(matches!(
            &coverage,
            TerraformCoverage::Complete(state)
                if state.state().serial() == 68
                    && state.state().lineage() == "identity-replay-first"
                    && matches!(state.state().resources(), [deposed, active, later]
                        if deposed.address() == "aws_s3_bucket.assets[0]"
                            && deposed.deposed().map(|key| key.as_str()) == Some("zzzzzzzz")
                            && deposed.id().map(String::as_str) == Some("retired-id")
                            && active.address() == "aws_s3_bucket.assets[0]"
                            && active.deposed().is_none()
                            && active.id().map(String::as_str) == Some("active-id")
                            && later.address() == "aws_s3_bucket.assets[1]"
                            && later.id().map(String::as_str) == Some("later-id"))
        ));
    }
    document["resources"][0]["instances"][2]["identity"] = json!(42);
    fs::write(&path, document.to_string())?;
    assert_eq!(
        read_state_source(Some(&path)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );

    document["serial"] = json!(69);
    document["lineage"] = json!("identity-replay-recovered");
    document["resources"][0]["instances"][0]["id"] = json!("recovered-retired-id");
    document["resources"][0]["instances"][2]["attributes"]["id"] = json!("recovered-later-id");
    document["resources"][0]["instances"][2]["identity"] = json!({"id": "new-provider-id"});
    let recovered_bytes = document.to_string().into_bytes();
    fs::write(&path, &recovered_bytes)?;
    let recovered = read_state_source(Some(&path));
    let TerraformCoverage::Complete(state) = &recovered else {
        panic!("valid state after malformed identity must recover at the same path");
    };
    assert_eq!(state.state().serial(), 69);
    assert_eq!(state.state().lineage(), "identity-replay-recovered");
    assert!(matches!(
        state.state().resources(),
        [deposed, active, later]
            if deposed.address() == "aws_s3_bucket.assets[0]"
                && deposed.deposed().map(|key| key.as_str()) == Some("zzzzzzzz")
                && deposed.id().map(String::as_str) == Some("recovered-retired-id")
                && active.address() == "aws_s3_bucket.assets[0]"
                && active.deposed().is_none()
                && active.id().map(String::as_str) == Some("active-id")
                && later.address() == "aws_s3_bucket.assets[1]"
                && later.id().map(String::as_str) == Some("recovered-later-id")
    ));
    assert!(matches!(
        state.lookup_resource("aws_s3_bucket.assets[0]"),
        inventory_assessment::iac::terraform_state::TfResourceLookup::Managed(resource)
            if resource.id().map(String::as_str) == Some("active-id")
                && resource.deposed().is_none()
    ));
    assert_eq!(
        recovered,
        classify_state_source(StateFileEvidence::Readable(&recovered_bytes))
    );
    Ok(())
}

#[test]
fn file_consumer_validates_each_wire_field_for_terraform_and_opentofu() -> io::Result<()> {
    let fixture = FileFixture::new()?;
    let path = fixture.0.join("state.tfstate");

    for (engine, serial, provider, id) in [
        (
            "terraform",
            50,
            "registry.terraform.io/hashicorp/aws",
            "terraform-each-id",
        ),
        (
            "opentofu",
            60,
            "registry.opentofu.org/hashicorp/aws",
            "opentofu-each-id",
        ),
    ] {
        let valid_lineage = format!("{engine}-each-valid");
        let mut document = json!({
            "version": 4,
            "serial": serial,
            "lineage": valid_lineage,
            "resources": [resource("assets", id)]
        });
        document["resources"][0]["provider"] = json!(provider);
        document["resources"][0]["each"] = json!("each-key");
        fs::write(&path, document.to_string())?;
        let accepted = read_state_source(Some(&path));
        assert!(matches!(
            &accepted,
            TerraformCoverage::Complete(state)
                if state.state().serial() == serial
                    && state.state().lineage().as_str() == valid_lineage
                    && matches!(state.state().resources(), [row]
                        if row.address() == "aws_s3_bucket.assets[0]"
                            && row.provider() == provider
                            && row.id().map(String::as_str) == Some(id))
        ));

        let invalid_lineage = format!("{engine}-each-invalid");
        document["serial"] = json!(serial + 1);
        document["lineage"] = json!(invalid_lineage);
        document["resources"][0]["each"] = json!(42);
        fs::write(&path, document.to_string())?;
        assert_eq!(
            read_state_source(Some(&path)),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
        );

        let recovered_lineage = format!("{engine}-each-recovered");
        document["serial"] = json!(serial + 2);
        document["lineage"] = json!(recovered_lineage);
        document["resources"][0]["each"] = Value::Null;
        document["resources"][0]["instances"][0]["create_before_destroy"] = Value::Null;
        document["resources"][0]["instances"][0]["identity_schema_version"] = Value::Null;
        document["resources"][0]["instances"][0]["private"] = Value::Null;
        fs::write(&path, document.to_string())?;
        let recovered = read_state_source(Some(&path));
        assert!(matches!(
            &recovered,
            TerraformCoverage::Complete(state)
                if state.state().serial() == serial + 2
                    && state.state().lineage().as_str() == recovered_lineage
                    && matches!(state.state().resources(), [row]
                        if row.address() == "aws_s3_bucket.assets[0]"
                            && row.provider() == provider
                            && row.id().map(String::as_str) == Some(id))
        ));

        let omitted_lineage = format!("{engine}-each-omitted-recovered");
        document["serial"] = json!(serial + 3);
        document["lineage"] = json!(omitted_lineage);
        assert_eq!(
            document["resources"][0]
                .as_object_mut()
                .expect("resource remains an object")
                .remove("each"),
            Some(Value::Null)
        );
        fs::write(&path, document.to_string())?;
        let omitted_recovered = read_state_source(Some(&path));
        assert!(matches!(
            &omitted_recovered,
            TerraformCoverage::Complete(state)
                if state.state().serial() == serial + 3
                    && state.state().lineage().as_str() == omitted_lineage
                    && matches!(state.state().resources(), [row]
                        if row.address() == "aws_s3_bucket.assets[0]"
                            && row.provider() == provider
                            && row.id().map(String::as_str) == Some(id))
        ));
    }

    Ok(())
}

fn homogeneous_dynamic_collection_outputs() -> Value {
    json!({
        "list": {
            "type": ["list", "dynamic"],
            "value": [
                {"type": "string", "value": "alpha"},
                {"type": "string", "value": "beta"}
            ]
        },
        "map": {
            "type": ["map", "dynamic"],
            "value": {
                "west": {"type": "string", "value": "alpha"},
                "east": {"type": "string", "value": "beta"}
            }
        },
        "set": {
            "type": ["set", "dynamic"],
            "value": [
                {"type": "string", "value": "alpha"},
                {"type": "string", "value": "beta"}
            ]
        },
        "tuple": {
            "type": ["tuple", ["dynamic", "dynamic"]],
            "value": [
                {"type": "string", "value": "alpha"},
                {"type": "number", "value": 2}
            ]
        }
    })
}

fn assert_dynamic_collection_complete(
    path: &std::path::Path,
    bytes: &[u8],
    serial: u64,
    lineage: &str,
) -> io::Result<()> {
    fs::write(path, bytes)?;
    let coverage = read_state_source(Some(path));
    assert!(matches!(
        &coverage,
        TerraformCoverage::Complete(state)
            if state.state().serial() == serial
                && state.state().lineage().as_str() == lineage
                && state.state().resources().is_empty()
    ));
    assert_eq!(
        coverage,
        classify_state_source(StateFileEvidence::Readable(bytes))
    );
    Ok(())
}

fn assert_dynamic_collection_invalid(path: &std::path::Path, bytes: &[u8]) -> io::Result<()> {
    let rejected =
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState));
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(bytes)),
        rejected
    );
    fs::write(path, bytes)?;
    assert_eq!(read_state_source(Some(path)), rejected);
    Ok(())
}

fn replay_dynamic_collection_case(
    path: &std::path::Path,
    serial: u64,
    name: &str,
    descriptor: Value,
    value: Value,
) -> io::Result<()> {
    let lineage = format!("dynamic-{name}-mixed");
    let outputs = Value::Object(
        [(name.to_owned(), json!({"type": descriptor, "value": value}))]
            .into_iter()
            .collect(),
    );
    let invalid_bytes = consumer_state_with_outputs(serial, &lineage, outputs);
    assert_dynamic_collection_invalid(path, &invalid_bytes)?;

    let recovery_serial = serial + 1;
    let recovery_lineage = format!("dynamic-{name}-recovered");
    let recovered_bytes = consumer_state_with_outputs(
        recovery_serial,
        &recovery_lineage,
        homogeneous_dynamic_collection_outputs(),
    );
    assert_dynamic_collection_complete(path, &recovered_bytes, recovery_serial, &recovery_lineage)
}

#[test]
fn dynamic_collections_require_homogeneous_elements_and_recover_at_file_boundary() -> io::Result<()>
{
    let fixture = FileFixture::new()?;
    let path = fixture.0.join("state.tfstate");
    let initial_bytes = consumer_state_with_outputs(
        90,
        "dynamic-collections-initial",
        homogeneous_dynamic_collection_outputs(),
    );
    assert_dynamic_collection_complete(&path, &initial_bytes, 90, "dynamic-collections-initial")?;

    let mixed_values = [
        (
            91,
            "list",
            json!(["list", "dynamic"]),
            json!([
                {"type": "string", "value": "alpha"},
                {"type": "bool", "value": true}
            ]),
        ),
        (
            93,
            "map",
            json!(["map", "dynamic"]),
            json!({
                "west": {"type": "string", "value": "alpha"},
                "east": {"type": "bool", "value": true}
            }),
        ),
        (
            95,
            "set",
            json!(["set", "dynamic"]),
            json!([
                {"type": "string", "value": "alpha"},
                {"type": "bool", "value": true}
            ]),
        ),
    ];
    for (serial, name, descriptor, value) in mixed_values {
        replay_dynamic_collection_case(&path, serial, name, descriptor, value)?;
    }
    Ok(())
}

#[test]
fn file_consumer_normalizes_unset_deposed_markers_and_recovers_after_faults() -> io::Result<()> {
    let fixture = FileFixture::new()?;
    let path = fixture.0.join("state.tfstate");
    let mut document = json!({
        "version": 4,
        "serial": 70,
        "lineage": "deposed-normalization",
        "resources": [resource("assets", "unused")]
    });
    document["resources"][0]["instances"] = json!([
        {"index_key": 0, "id": "retired-id", "deposed": "zzzzzzzz"},
        {"index_key": 0, "id": "empty-current-id", "deposed": ""},
        {"index_key": 1, "id": "null-current-id", "deposed": null},
        {"index_key": 2, "id": "omitted-current-id"}
    ]);
    let valid_bytes = document.to_string().into_bytes();
    fs::write(&path, &valid_bytes)?;
    let accepted = read_state_source(Some(&path));
    let TerraformCoverage::Complete(captured) = &accepted else {
        panic!("nonempty deposed keys and unset current markers are valid wire state");
    };
    assert_eq!(captured.state().serial(), 70);
    assert_eq!(captured.state().lineage(), "deposed-normalization");
    let [retired, empty, null, omitted] = captured.state().resources() else {
        panic!("all current and deposed instances must be retained");
    };
    assert_eq!(retired.deposed().map(|key| key.as_str()), Some("zzzzzzzz"));
    assert_eq!(retired.id().map(String::as_str), Some("retired-id"));
    for (resource, expected_id) in [
        (empty, "empty-current-id"),
        (null, "null-current-id"),
        (omitted, "omitted-current-id"),
    ] {
        assert_eq!(resource.deposed(), None);
        assert_eq!(resource.id().map(String::as_str), Some(expected_id));
    }
    assert!(matches!(
        captured.lookup_resource("aws_s3_bucket.assets[0]"),
        inventory_assessment::iac::terraform_state::TfResourceLookup::Managed(resource)
            if resource.id().map(String::as_str) == Some("empty-current-id")
                && resource.deposed().is_none()
    ));
    assert_eq!(
        accepted,
        classify_state_source(StateFileEvidence::Readable(&valid_bytes))
    );

    let mut malformed_type = document.clone();
    malformed_type["resources"][0]["instances"][1]["deposed"] = json!(true);
    let mut malformed_key = document.clone();
    malformed_key["resources"][0]["instances"][1]["deposed"] = json!("seven!!");
    let mut conflicting_keys = document;
    conflicting_keys["resources"][0]["instances"][2]["deposed"] = json!("zzzzzzzz");
    assert!(matches!(
        classify_state_source(StateFileEvidence::Readable(&serde_json::to_vec(
            &conflicting_keys
        )?)),
        TerraformCoverage::Complete(_)
    ));
    conflicting_keys["resources"][0]["instances"][2]["index_key"] = json!(0);

    for (mut invalid, expected, serial, lineage) in [
        (
            malformed_type,
            TfStateError::MalformedState,
            71,
            "deposed-malformed-type",
        ),
        (
            malformed_key,
            TfStateError::InvalidIdentity,
            73,
            "deposed-malformed-key",
        ),
        (
            conflicting_keys,
            TfStateError::InvalidIdentity,
            75,
            "deposed-conflicting-keys",
        ),
    ] {
        invalid["serial"] = json!(serial);
        invalid["lineage"] = json!(lineage);
        fs::write(&path, invalid.to_string())?;
        assert_eq!(
            read_state_source(Some(&path)),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(expected))
        );

        let recovery_serial = serial + 1;
        let recovery_lineage = format!("{lineage}-fresh");
        let recovery_id = format!("{lineage}-fresh-id");
        let mut recovery: Value = serde_json::from_slice(&valid_state(
            recovery_serial,
            &recovery_lineage,
            &recovery_id,
        ))?;
        recovery["resources"][0]["instances"][0]["deposed"] = json!("zzzzzzzz");
        let recovered_bytes = recovery.to_string().into_bytes();
        fs::write(&path, &recovered_bytes)?;
        let recovered = read_state_source(Some(&path));
        assert!(matches!(
            &recovered,
            TerraformCoverage::Complete(state)
                if state.state().serial() == recovery_serial
                    && state.state().lineage().as_str() == recovery_lineage
                    && matches!(state.state().resources(), [resource]
                        if resource.id().map(String::as_str) == Some(recovery_id.as_str())
                            && resource.deposed().map(|key| key.as_str()) == Some("zzzzzzzz"))
        ));
        assert_eq!(
            recovered,
            classify_state_source(StateFileEvidence::Readable(&recovered_bytes))
        );
    }

    Ok(())
}
