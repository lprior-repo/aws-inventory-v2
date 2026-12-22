use crate::cli::IacCommand;
use crate::command_bounds::input_size_allowed;
use anyhow::{Context, Result, bail};
use inventory_assessment::iac::{
    cloudformation_resources::parse_template,
    pulumi_export::parse_pulumi_export,
    terraform_state::{TfInstanceKey, TfMode, parse_tf_state},
};
use serde_json::{Value, json};
use std::{io::Read, path::Path};

/// Largest declaration file read, matching the largest Terraform state the parser admits.
const MAX_INPUT_BYTES: u64 = 64 * 1024 * 1024;

pub(super) fn run(command: &IacCommand) -> Result<String> {
    let report = match command {
        IacCommand::Cloudformation { template } => cloudformation(&read_bounded(template)?)?,
        IacCommand::Terraform { state } => terraform(&read_bounded(state)?)?,
        IacCommand::Pulumi { export } => pulumi(&read_bounded(export)?)?,
    };
    let mut text = serde_json::to_string_pretty(&report)?;
    text.push('\n');
    Ok(text)
}

fn read_bounded(path: &Path) -> Result<Vec<u8>> {
    read_bounded_limit(path, MAX_INPUT_BYTES)
}

fn read_bounded_limit(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let file = std::fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .with_context(|| format!("read {}", path.display()))?;
    let size = u64::try_from(bytes.len()).context("input length is not representable")?;
    if !input_size_allowed(size, limit) {
        bail!("{} exceeds the {limit}-byte input limit", path.display());
    }
    Ok(bytes)
}

pub(crate) fn cloudformation(bytes: &[u8]) -> Result<Value> {
    let declarations =
        parse_template(bytes).context("could not read the CloudFormation template")?;
    let resources = declarations
        .iter()
        .map(|declaration| {
            json!({
                "logical_id": declaration.logical_id.as_str(),
                "type": declaration.resource_type.as_str(),
                "physical_id": declaration.physical_id.as_ref().map(|id| id.as_str()),
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "source": "cloudformation",
        "resource_count": resources.len(),
        "resources": resources,
    }))
}

pub(crate) fn terraform(bytes: &[u8]) -> Result<Value> {
    let state = parse_tf_state(bytes).context("could not read the Terraform or OpenTofu state")?;
    let resources = state
        .resources()
        .iter()
        .map(|resource| {
            json!({
                "address": resource.address(),
                "type": resource.resource_type(),
                "provider": resource.provider(),
                "mode": match resource.mode() {
                    TfMode::Managed => "managed",
                    TfMode::DataSource => "data",
                },
                "instance_key": resource.instance_key().map(|key| match key {
                    TfInstanceKey::Index(index) => json!(index),
                    TfInstanceKey::Key(key) => json!(key),
                }),
                "id": resource.id(),
                "deposed": resource.deposed().map(|key| key.as_str()),
            })
        })
        .collect::<Vec<_>>();
    let managed = state
        .resources()
        .iter()
        .filter(|resource| resource.mode() == TfMode::Managed)
        .count();
    Ok(json!({
        "source": "terraform",
        "version": state.version(),
        "serial": state.serial(),
        "lineage": state.lineage(),
        "resource_count": resources.len(),
        "managed_count": managed,
        "resources": resources,
    }))
}

pub(crate) fn pulumi(bytes: &[u8]) -> Result<Value> {
    let export = parse_pulumi_export(bytes).context("could not read the Pulumi stack export")?;
    let resources = export
        .resources()
        .iter()
        .map(|resource| {
            json!({
                "urn": resource.urn().as_str(),
                "type": resource.resource_type(),
                "id": resource.id(),
                "provider": resource.provider().map(|provider| provider.as_str()),
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "source": "pulumi",
        "stack": export.stack().map(|stack| stack.as_str()),
        "resource_count": resources.len(),
        "declared_count": export.declarations().count(),
        "resources": resources,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_reader_rejects_oversized_input_and_recovers_for_valid_input() -> Result<()> {
        let path = std::env::temp_dir().join(format!(
            "aws-inventory-iac-bounds-{}",
            std::process::id()
        ));
        std::fs::write(&path, b"1234")?;
        let at_limit = read_bounded_limit(&path, 4)?;
        anyhow::ensure!(at_limit == b"1234", "boundary input changed");
        std::fs::write(&path, b"12345")?;
        let oversized = read_bounded_limit(&path, 4);
        std::fs::write(&path, b"ok")?;
        let recovered = read_bounded_limit(&path, 4)?;
        let missing = path.with_extension("missing");
        let unavailable = read_bounded_limit(&missing, 4);
        std::fs::remove_file(&path)?;
        anyhow::ensure!(oversized.is_err(), "over-limit input was accepted");
        anyhow::ensure!(recovered == b"ok", "valid input did not recover after rejection");
        anyhow::ensure!(unavailable.is_err(), "missing input was accepted");
        Ok(())
    }

    #[test]
    fn cloudformation_lists_each_declared_resource() -> Result<()> {
        let template = br#"{
            "Resources": {
                "Bucket": {"Type": "AWS::S3::Bucket"},
                "Queue": {"Type": "AWS::SQS::Queue", "Properties": {"QueueName": "jobs"}}
            }
        }"#;
        let report = cloudformation(template)?;
        anyhow::ensure!(report["resource_count"] == 2, "{report}");
        let types = report["resources"]
            .as_array()
            .context("resources")?
            .iter()
            .filter_map(|row| row["type"].as_str())
            .collect::<Vec<_>>();
        anyhow::ensure!(types.contains(&"AWS::S3::Bucket"), "{report}");
        anyhow::ensure!(types.contains(&"AWS::SQS::Queue"), "{report}");
        Ok(())
    }

    #[test]
    fn cloudformation_rejects_a_template_without_resources() {
        assert!(cloudformation(br#"{"Outputs": {}}"#).is_err());
    }

    #[test]
    fn terraform_lists_managed_and_data_resources() -> Result<()> {
        let state = br#"{
            "version": 4,
            "terraform_version": "1.9.0",
            "serial": 7,
            "lineage": "3f1c1e1a-0000-4000-8000-000000000001",
            "outputs": {},
            "resources": [
                {
                    "mode": "managed",
                    "type": "aws_s3_bucket",
                    "name": "logs",
                    "provider": "provider[\"registry.terraform.io/hashicorp/aws\"]",
                    "instances": [{"schema_version": 0, "attributes": {"id": "my-logs"}}]
                },
                {
                    "mode": "data",
                    "type": "aws_caller_identity",
                    "name": "current",
                    "provider": "provider[\"registry.terraform.io/hashicorp/aws\"]",
                    "instances": [{"schema_version": 0, "attributes": {"id": "123456789012"}}]
                }
            ]
        }"#;
        let report = terraform(state)?;
        anyhow::ensure!(report["resource_count"] == 2, "{report}");
        anyhow::ensure!(report["managed_count"] == 1, "{report}");
        anyhow::ensure!(report["serial"] == 7, "{report}");
        let addresses = report["resources"]
            .as_array()
            .context("resources")?
            .iter()
            .filter_map(|row| row["address"].as_str())
            .collect::<Vec<_>>();
        anyhow::ensure!(addresses.contains(&"aws_s3_bucket.logs"), "{report}");
        Ok(())
    }

    #[test]
    fn terraform_rejects_text_that_is_not_state() {
        assert!(terraform(b"not json").is_err());
    }

    #[test]
    fn pulumi_lists_each_stack_resource() -> Result<()> {
        let export = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","custom":true,"provider":"urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id","id":"bucket-1"}]}}"#;
        let report = pulumi(export)?;
        anyhow::ensure!(report["resource_count"] == 1, "{report}");
        anyhow::ensure!(report["resources"][0]["id"] == "bucket-1", "{report}");
        anyhow::ensure!(
            report["resources"][0]["type"] == "aws:s3/bucket:Bucket",
            "{report}"
        );
        Ok(())
    }

    #[test]
    fn pulumi_rejects_text_that_is_not_an_export() {
        assert!(pulumi(b"{}").is_err());
    }
}
