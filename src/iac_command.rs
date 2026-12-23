use crate::cli::IacCommand;
use anyhow::{Context, Result, bail};
use inventory_assessment::iac::{
    cloudformation_resources::parse_template,
    pulumi_export::parse_pulumi_export,
    terraform_state::{TfInstanceKey, TfMode, parse_tf_state},
};
use serde_json::{Value, json};
use std::{fs::File, io::Read, path::Path};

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
    let mut options = File::options();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY);
    }
    let file = options
        .open(path)
        .with_context(|| format!("open {}", path.display()))?;
    if !file
        .metadata()
        .with_context(|| format!("inspect {}", path.display()))?
        .is_file()
    {
        bail!("{} is not a regular file", path.display());
    }
    let mut bytes = Vec::new();
    file.take(MAX_INPUT_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .with_context(|| format!("read {}", path.display()))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_INPUT_BYTES {
        bail!("{} is larger than 64 MiB", path.display());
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

    #[cfg(unix)]
    #[test]
    fn read_bounded_rejects_a_writerless_fifo() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("template.json");
        anyhow::ensure!(
            std::process::Command::new("mkfifo")
                .arg(&path)
                .status()?
                .success(),
            "could not create FIFO fixture"
        );
        anyhow::ensure!(read_bounded(&path).is_err());
        Ok(())
    }
    #[cfg(unix)]
    #[test]
    fn read_bounded_reads_a_regular_file() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("template.json");
        let expected: &[u8] = br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket"}}}"#;
        std::fs::write(&path, expected)?;
        let bytes = read_bounded(&path)?;
        anyhow::ensure!(bytes.as_slice() == expected, "returned bytes differ");
        Ok(())
    }
    #[test]
    fn read_bounded_enforces_the_size_boundary() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let sparse = |name: &str, len: u64| -> Result<std::path::PathBuf> {
            let path = directory.path().join(name);
            let file = std::fs::File::create(&path)?;
            file.set_len(len)?;
            Ok(path)
        };

        for (name, len) in [
            ("below-limit", MAX_INPUT_BYTES.saturating_sub(1)),
            ("at-limit", MAX_INPUT_BYTES),
        ] {
            let path = sparse(name, len)?;
            let bytes = read_bounded(&path)?;
            anyhow::ensure!(
                bytes.len() == usize::try_from(len)?,
                "wrong byte count for {name}: {}",
                bytes.len()
            );
            anyhow::ensure!(
                bytes.iter().all(|byte| *byte == 0),
                "returned bytes differ for {name}"
            );
        }

        let path = sparse("over-limit", MAX_INPUT_BYTES.saturating_add(1))?;
        let error = match read_bounded(&path) {
            Ok(_) => anyhow::bail!("one byte over the limit was accepted"),
            Err(error) => error,
        };
        anyhow::ensure!(
            error.to_string().contains("larger than 64 MiB"),
            "unexpected error: {error}"
        );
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
