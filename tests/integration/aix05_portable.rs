use anyhow::{Result, anyhow};
use aws_inventory::deployed_command;
use cmdb_ui::portable::{PortableConfig, PortableRejection, read};
use inventory_assessment::experience::x05::{self, Row};
use inventory_core::record::{Exclusions, Record, Value};
use inventory_read::{StoredResource, read_export_item};
use serde::Serialize;
use serde_json::json;
use std::io::Cursor;

fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    ciborium::ser::into_writer(value, &mut bytes)?;
    Ok(bytes)
}

fn fixture_row(catalog: &[u8], coverage: Option<&str>) -> Result<Vec<u8>> {
    let header = json!({
        "artifact": "aws-inventory.native-export",
        "version": 2,
        "projection": "records",
        "catalog_digest": x05::catalog_digest(catalog),
    });
    let record = Record::encode(&Value::Map(Default::default()))?;
    let hash = record.content_hash(&Exclusions::none())?;
    let observation = coverage.map(|inner_coverage| {
        json!({
            "coverage": inner_coverage,
            "observed_at_ms": 7,
            "last_complete_at_ms": null,
        })
    });
    let row = json!({
        "account": "000000000000",
        "region": "us-east-1",
        "kind": "AWS::S3::Bucket",
        "id": "portable-bucket",
        "name": "portable-bucket",
        "content_hash": base16ct::lower::encode_string(hash.as_bytes()),
        "first_seen_ms": 1,
        "last_changed_ms": 2,
        "record_cbor_hex": base16ct::lower::encode_string(record.as_bytes()),
        "tags": [],
        "tags_truncated": false,
        "tag_observation": observation,
    });
    let mut bytes = encode(&header)?;
    bytes.extend(encode(&row)?);

    fn rewire(row: serde_json::Value, patch: serde_json::Value) -> Result<serde_json::Value> {
        let mut patched = row;
        let serde_json::Value::Object(fields) = &mut patched else {
            return Err(anyhow!("fixture row is not a JSON object"));
        };
        let serde_json::Value::Object(changes) = patch else {
            return Err(anyhow!("fixture patch is not a JSON object"));
        };
        for (name, value) in changes {
            fields.insert(name, value);
        }
        Ok(patched)
    }

    let earlier = rewire(
        row.clone(),
        json!({"id": "a-portable-bucket", "name": "a-portable-bucket"}),
    )?;
    bytes.extend(encode(&earlier)?);
    let excluded = rewire(
        row.clone(),
        json!({"kind": "AWS::ApiOnly::Ec2AccountAttribute", "id": "excluded-account-limit"}),
    )?;
    let unclassified = rewire(
        row.clone(),
        json!({"kind": "AWS::Fictional::Resource", "id": "unknown-kind"}),
    )?;
    let unreadable = rewire(
        row,
        json!({"id": "unreadable-bucket", "record_cbor_hex": "zz"}),
    )?;
    let mut later_rows = vec![excluded, unclassified, unreadable];
    if coverage == Some("failed") {
        for later in &mut later_rows {
            *later = rewire(
                later.clone(),
                json!({"tag_observation": {
                    "coverage": "complete",
                    "observed_at_ms": 8,
                    "last_complete_at_ms": 8,
                }}),
            )?;
        }
    }
    for later in later_rows {
        bytes.extend(encode(&later)?);
    }
    Ok(bytes)
}

fn fixture(catalog: &[u8], coverage: Option<&str>) -> Result<Vec<u8>> {
    fixture_row(catalog, coverage)
}

fn emitted_resources(bytes: &[u8]) -> Result<Vec<StoredResource>> {
    let mut input = Cursor::new(bytes);
    let mut resources = Vec::new();
    while let Some(row) = read_export_item::<Row>(&mut input, None)? {
        resources.push(row.stored_resource()?);
    }
    resources.sort_unstable_by(|left, right| {
        (
            left.key.account.as_str(),
            left.key.region.as_str(),
            left.key.kind.as_str(),
            left.key.id.as_str(),
        )
            .cmp(&(
                right.key.account.as_str(),
                right.key.region.as_str(),
                right.key.kind.as_str(),
                right.key.id.as_str(),
            ))
    });
    Ok(resources)
}

#[test]
fn public_cli_and_desktop_entries_emit_the_same_deployed_results() -> Result<()> {
    run_public_cli_and_desktop_entries()?;
    Ok(())
}

fn run_public_cli_and_desktop_entries() -> Result<()> {
    let catalog = include_bytes!("../../catalog/aws-api.catalog");
    let directory = tempfile::tempdir()?;
    let config = PortableConfig {
        input: directory.path().join("estate.cborseq"),
        catalog: directory.path().join("aws.catalog"),
    };
    std::fs::write(&config.catalog, catalog)?;
    std::fs::write(&config.input, fixture(catalog, Some("complete"))?)?;

    let mut emitted = Vec::new();
    let cli = deployed_command::run(&config.input, &config.catalog, &mut emitted)?;
    let desktop = read(&config)?;
    let desktop_counts = desktop.deployed.counts();

    anyhow::ensure!(
        cli.cli_counts() == desktop_counts,
        "CLI and desktop counts differ"
    );
    anyhow::ensure!(
        (cli.deployed, cli.excluded, cli.unclassified, cli.unreadable) == (2, 1, 1, 1),
        "CLI counts do not match the fixture"
    );
    anyhow::ensure!(
        emitted_resources(&emitted)?.as_slice() == desktop.resources.as_slice(),
        "CLI emitted resources differ from desktop resources"
    );
    anyhow::ensure!(
        desktop.deployed.rows().len() == desktop.resources.len(),
        "desktop deployment and stored resource lengths differ"
    );
    anyhow::ensure!(
        desktop.estate.excluded == cli.excluded,
        "excluded count differs"
    );
    anyhow::ensure!(
        desktop.estate.unclassified == cli.unclassified,
        "unknown count differs"
    );
    anyhow::ensure!(
        desktop.estate.unreadable == cli.unreadable,
        "unreadable count differs"
    );
    anyhow::ensure!(
        desktop.catalog.as_slice() == catalog,
        "desktop catalog differs"
    );

    std::fs::write(&config.input, fixture(catalog, Some("failed"))?)?;
    let failed = match read(&config) {
        Ok(_) => return Err(anyhow!("failed tag evidence published a desktop snapshot")),
        Err(error) => error,
    };
    anyhow::ensure!(
        failed.kind == PortableRejection::FailedTagEvidence,
        "failed tag evidence was not rejected"
    );
    anyhow::ensure!(
        !failed.preserve_view(),
        "failed tag evidence preserved the view"
    );
    anyhow::ensure!(
        desktop.deployed.counts() == desktop_counts,
        "failed refresh mutated the prior desktop snapshot"
    );

    std::fs::write(&config.input, b"")?;
    let empty = match read(&config) {
        Ok(_) => return Err(anyhow!("empty input published a desktop snapshot")),
        Err(error) => error,
    };
    anyhow::ensure!(
        empty.kind == PortableRejection::EmptyInput,
        "empty input was not rejected"
    );
    anyhow::ensure!(
        empty.preserve_view(),
        "empty input did not preserve the view"
    );

    let mut malformed = fixture(catalog, Some("complete"))?;
    malformed.push(0xf5);
    std::fs::write(&config.input, malformed)?;
    let mut output = Vec::new();
    anyhow::ensure!(
        deployed_command::run(&config.input, &config.catalog, &mut output).is_err(),
        "malformed CLI input was accepted"
    );
    anyhow::ensure!(output.is_empty(), "fatal input leaked a deployed prefix");
    Ok(())
}
