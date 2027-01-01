use super::*;

#[test]
fn index_key_rejects_negative_fractional_and_non_numeric_values() -> Result<(), String> {
    for (index_key, expected) in [
        (json!(-1), TfStateError::InvalidIdentity),
        (json!(-0.5), TfStateError::InvalidIdentity),
        (json!(1.5), TfStateError::InvalidIdentity),
        (json!(1e30_f64), TfStateError::InvalidIdentity),
        (json!(true), TfStateError::MalformedState),
        (json!(["0"]), TfStateError::MalformedState),
        (json!({"value": 0}), TfStateError::MalformedState),
    ] {
        let bytes = encode_state(json!({
            "mode": "managed", "type": "aws_s3_bucket", "name": "b",
            "provider": "hashicorp/aws", "instances": [{"index_key": index_key, "id": "b-1"}],
        }))?;
        expect_error_after_success(&bytes, expected)?;
    }
    Ok(())
}

#[test]
fn maximum_identity_lengths_are_accepted_and_one_over_is_rejected() -> Result<(), String> {
    let max_type = filled("a", 256);
    let max_name = filled("b", 256);
    let max_key = filled("k", 256);
    let max_id = filled("i", 1024);
    let max_lineage = filled("L", 1024);
    let max_module = long_module(225);
    let bytes = encode_document(json!({
        "version": 4,
        "serial": 7,
        "lineage": max_lineage,
        "resources": [{
            "mode": "managed", "type": max_type, "name": max_name,
            "module": max_module, "provider": "hashicorp/aws",
            "instances": [{"index_key": max_key, "id": max_id}],
        }],
    }))?;
    let parsed = parse_tf_state(&bytes)
        .map_err(|error| format!("maximum-length identity fixture rejected: {error:?}"))?;
    assert_eq!(parsed.version(), 4);
    assert_eq!(parsed.serial(), 7);
    assert_eq!(parsed.lineage(), &max_lineage);
    assert_eq!(parsed.resources().len(), 1);
    assert_resource_identity(
        &parsed.resources()[0],
        &format!("{max_module}.{max_type}.{max_name}[\"{max_key}\"]"),
        "hashicorp/aws",
        &max_type,
        TfMode::Managed,
        Some(TfInstanceKey::Key(max_key)),
        Some(max_id.as_str()),
        None,
    );

    let over_type = filled("a", 257);
    let over_name = filled("b", 257);
    let over_key = filled("k", 257);
    let over_id = filled("i", 1025);
    let over_lineage = filled("L", 1025);
    let over_module = long_module(226);
    for resource in [
        json!({"mode":"managed","type":over_type,"name":"b","provider":"hashicorp/aws","instances":[{"id":"b-1"}]}),
        json!({"mode":"managed","type":"aws_s3_bucket","name":over_name,"provider":"hashicorp/aws","instances":[{"id":"b-1"}]}),
        json!({"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[{"index_key":over_key,"id":"b-1"}]}),
        json!({"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":over_id}]}),
        json!({"mode":"managed","type":"aws_s3_bucket","name":"b","module":over_module,"provider":"hashicorp/aws","instances":[{"id":"b-1"}]}),
        json!({"mode":"managed","type":"aws_s3_bucket","name":"b","module":format!("module.{}", filled("m", 257)),"provider":"hashicorp/aws","instances":[{"id":"b-1"}]}),
        json!({"mode":"managed","type":"aws_s3_bucket","name":format!("module.{}", filled("m", 257)),"module":"module.m","provider":"hashicorp/aws","instances":[{"id":"b-1"}]}),
        json!({"mode":"managed","type":format!("1{}", filled("a", 255)),"name":"b","provider":"hashicorp/aws","instances":[{"id":"b-1"}]}),
        json!({"mode":"managed","type":"aws_s3_bucket","name":format!("-{}", filled("b", 255)),"provider":"hashicorp/aws","instances":[{"id":"b-1"}]}),
        json!({"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":"   "}]}),
    ] {
        expect_error_after_success(&encode_state(resource)?, TfStateError::InvalidIdentity)?;
    }
    let lineage_bytes = encode_document(json!({
        "version": 4, "serial": 7, "lineage": over_lineage, "resources": [],
    }))?;
    expect_error_after_success(&lineage_bytes, TfStateError::InvalidIdentity)
}

#[test]
fn provider_and_module_segment_limits_are_enforced() -> Result<(), String> {
    let max_namespace = filled("n", 128);
    let max_provider = filled("p", 128);
    let max_alias = filled("w", 128);
    let max_raw =
        format!("provider[\"registry.terraform.io/{max_namespace}/{max_provider}.{max_alias}\"]");
    let max_expected = format!("registry.terraform.io/{max_namespace}/{max_provider}.{max_alias}");
    let max_provider_length =
        "provider[\"".len() + "registry.terraform.io/".len() + 3 * 128 + "/.".len() + "\"]".len();
    assert_eq!(max_raw.len(), max_provider_length);
    let bytes = encode_state(json!({
        "mode": "managed", "type": "aws_s3_bucket", "name": "b",
        "provider": max_raw, "instances": [{"id": "b-1"}],
    }))?;
    expect_parsed(parse_tf_state(&bytes), single_managed_state(&max_expected))?;
    let outer_alias_raw =
        format!("provider[\"registry.terraform.io/{max_namespace}/{max_provider}\"].{max_alias}");
    assert_eq!(outer_alias_raw.len(), max_provider_length);
    let next_bytes = encode_state(json!({
        "mode": "managed", "type": "aws_s3_bucket", "name": "b",
        "provider": outer_alias_raw, "instances": [{"id": "b-1"}],
    }))?;
    expect_parsed(
        parse_tf_state(&next_bytes),
        single_managed_state(&max_expected),
    )?;
    let max_plain = format!("{max_namespace}/{max_provider}.{max_alias}");
    let encoded_chunk = encode_state(json!({
        "mode": "managed", "type": "aws_s3_bucket", "name": "b",
        "provider": max_plain, "instances": [{"id": "b-1"}],
    }))?;
    expect_parsed(
        parse_tf_state(&encoded_chunk),
        single_managed_state(&max_plain),
    )?;
    let boundary_namespace = filled("n", 127);
    let boundary_raw = format!(
        "provider[\"registry.terraform.io/{boundary_namespace}/{max_provider}.{max_alias}\"]"
    );
    let boundary_expected =
        format!("registry.terraform.io/{boundary_namespace}/{max_provider}.{max_alias}");
    let encoded_bytes = encode_state(json!({
        "mode": "managed", "type": "aws_s3_bucket", "name": "b",
        "provider": boundary_raw, "instances": [{"id": "b-1"}],
    }))?;
    expect_parsed(
        parse_tf_state(&encoded_bytes),
        single_managed_state(&boundary_expected),
    )?;
    let pending_bytes = encode_state(json!({
        "mode": "managed", "type": "aws_s3_bucket", "name": "b",
        "provider": r#"provider["registry.terraform.io/hashicorp/aws"]"#,
        "instances": [{"id": "b-1"}],
    }))?;
    expect_parsed(
        parse_tf_state(&pending_bytes),
        single_managed_state("registry.terraform.io/hashicorp/aws"),
    )?;

    let over_segment = format!(
        "provider[\"registry.terraform.io/{}/{max_provider}\"]",
        filled("n", 129)
    );
    let over_alias = format!("provider[\"hashicorp/aws.{}\"]", filled("w", 129));
    let over_module_name = format!("module.{}", filled("m", 257));
    for provider in [
        over_segment.as_str(),
        over_alias.as_str(),
        r#"provider["registry.terraform.io/hashicorp/aws.west"].east"#,
        r#"provider["registry.terraform.io/hashicorp/aws""#,
        r#"provider["registry.terraform.io/hashicorp/aws"]east"#,
    ] {
        let json_bytes = encode_state(json!({
            "mode": "managed", "type": "aws_s3_bucket", "name": "b",
            "provider": provider, "instances": [{"id": "b-1"}],
        }))?;
        expect_error_after_success(&json_bytes, TfStateError::InvalidIdentity)?;
    }
    let buffered_bytes = encode_state(json!({
        "mode": "managed", "type": "aws_s3_bucket", "name": "b",
        "module": over_module_name, "provider": "hashicorp/aws",
        "instances": [{"id": "b-1"}],
    }))?;
    expect_error_after_success(&buffered_bytes, TfStateError::InvalidIdentity)
}
